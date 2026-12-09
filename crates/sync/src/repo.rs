// SPDX-License-Identifier: AGPL-3.0-or-later
//! The `jj` command wrapper.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use chrono::{DateTime, Utc};
use ignore::WalkBuilder;
use tokio::process::Command;
use tokio::time::timeout;

use crate::diff::{parse_git_diff, unquote_git_path};
use crate::{
    ChangeInfo, Checkpoint, Conflict, FileDiff, LargeFile, OperationInfo, RepoSnapshot, SyncConfig,
    SyncError, TESTED_JJ_VERSION, display_args, truncate_text,
};

/// Commits reachable from `@`, excluding the root commit.
const CHANGES_REVSET: &str = "::@ & ~root()";

/// One change per line: JSON metadata, bookmarks, conflict flag. `\x1f` is used
/// because jj's template language does not accept `\u001f`.
const CHANGE_TEMPLATE: &str =
    r#"json(self) ++ "\x1f" ++ bookmarks.join(",") ++ "\x1f" ++ if(conflict, "1", "0") ++ "\n""#;

/// Operation id only.
const OP_ID_TEMPLATE: &str = r#"id ++ "\n""#;

/// One operation per line: id, description, start time.
const OP_LOG_TEMPLATE: &str =
    r#"id ++ "\x1f" ++ description ++ "\x1f" ++ time.start().format("%Y-%m-%dT%H:%M:%SZ") ++ "\n""#;

const DEFAULT_CHANGE_LIMIT: usize = 50;
const DEFAULT_OPERATION_LIMIT: usize = 50;
const MAX_ERROR_STDERR: usize = 2000;

/// A jj working copy rooted at a project directory.
#[derive(Debug, Clone)]
pub struct JjRepo {
    root: PathBuf,
    config: SyncConfig,
}

impl JjRepo {
    /// Initialise a new jj repository in `root` and connect it to a shared
    /// remote.
    ///
    /// The steps mirror the project checkpoint workflow: `jj git init`, add the
    /// remote, snapshot, describe the initial change, create the bookmark,
    /// push (passing `--allow-new` only where jj still needs it), and leave a
    /// fresh empty change for the agent to work in. If the repository already exists, initialisation is reused and
    /// an "already exists" remote error is ignored.
    ///
    /// The remote is expected to be a bare Git repository created by
    /// [`init_bare_remote`] for local development, but any URL jj understands
    /// works.
    pub async fn init_with_remote(
        root: impl Into<PathBuf>,
        remote_url: &str,
        config: SyncConfig,
    ) -> Result<Self, SyncError> {
        let root = root.into();
        tokio::fs::create_dir_all(&root).await?;
        let existed = root.join(".jj").is_dir();

        if !existed {
            run_command_with_auth(
                &config.jj_binary,
                &jj_argv(&["git", "init", "."]),
                Some(&root),
                config.command_timeout,
                config.http_auth_header.as_deref(),
            )
            .await?;
        }

        let root = tokio::fs::canonicalize(&root).await?;
        let repo = Self { root, config };
        repo.warn_version().await;

        let remote_result = repo
            .jj(&[
                "git",
                "remote",
                "add",
                repo.config.remote.as_str(),
                remote_url,
            ])
            .await;
        if let Err(error) = remote_result
            && !(existed && is_remote_already_exists(&error))
        {
            return Err(error);
        }

        repo.jj(&["status"]).await?;
        repo.jj(&["describe", "-m", "initial"]).await?;
        let change = repo.change_info("@").await?;
        repo.jj(&["bookmark", "set", repo.config.bookmark.as_str(), "-r", "@"])
            .await?;
        let change = repo.change_info(&change.change_id).await?;

        repo.push().await?;
        repo.ensure_fresh_change(&change.change_id).await?;

        Ok(repo)
    }

    /// Clone a shared remote into `dest`.
    ///
    /// Accepts local paths and `file://` URLs, matching `jj git clone`.
    pub async fn clone(
        remote_url: &str,
        dest: impl Into<PathBuf>,
        config: SyncConfig,
    ) -> Result<Self, SyncError> {
        let dest = dest.into();
        if let Some(parent) = dest.parent()
            && !parent.as_os_str().is_empty()
        {
            tokio::fs::create_dir_all(parent).await?;
        }
        let dest_str = dest.to_str().ok_or_else(|| SyncError::Parse {
            what: "clone destination",
            detail: "path is not valid UTF-8".to_string(),
        })?;
        run_command_with_auth(
            &config.jj_binary,
            &jj_argv(&["git", "clone", remote_url, dest_str]),
            None,
            config.command_timeout,
            config.http_auth_header.as_deref(),
        )
        .await?;
        let repo = Self::open(dest, config).await?;
        if repo.track_remote_bookmark().await? {
            // A clone that had to track the bookmark itself also based its
            // working copy on the root commit rather than the bookmark, so a
            // checkpoint would move `main` sideways; start on the bookmark, as
            // a clone of a `main`-headed remote does.
            repo.jj(&["new", repo.config.bookmark.as_str()]).await?;
        }
        repo.adopt_cloned_head().await?;
        Ok(repo)
    }

    /// Create the sync bookmark at the cloned head when the clone has none.
    ///
    /// Importing a repository whose default branch is not the sync bookmark
    /// (`master`, `trunk`) leaves no local `main`, so seeding the server remote
    /// with `push --bookmark main` fails with "No such bookmark: main". The
    /// clone's working copy sits on the default branch's head, so `@-` is the
    /// history to adopt. An empty clone (`@-` is the root) has nothing to name.
    async fn adopt_cloned_head(&self) -> Result<(), SyncError> {
        let bookmark = self.config.bookmark.as_str();
        let local = format!("{bookmark}:");
        let listed = self.jj(&["bookmark", "list", bookmark]).await?;
        if listed.lines().any(|line| line.starts_with(&local)) {
            return Ok(());
        }
        let head = self
            .jj(&["log", "--no-graph", "-r", "@- ~ root()", "-T", "commit_id"])
            .await?;
        if !head.trim().is_empty() {
            self.jj(&["bookmark", "create", bookmark, "-r", "@-"])
                .await?;
        }
        Ok(())
    }

    /// Track `<bookmark>@<remote>` when it exists but is untracked; returns
    /// whether it did.
    ///
    /// `jj git clone` only tracks the remote's default branch, read from the
    /// bare repo's `HEAD`. A remote created by a host git whose default is
    /// `master` leaves `main@origin` untracked, as does fetching after
    /// repointing a remote's URL (the import flow). A push then fails with
    /// "Non-tracking remote bookmark main@origin exists". An empty remote has
    /// no such bookmark, so there is nothing to track.
    pub async fn track_remote_bookmark(&self) -> Result<bool, SyncError> {
        let untracked = format!("{}@{}:", self.config.bookmark, self.config.remote);
        let listed = self
            .jj(&["bookmark", "list", "--all-remotes", &self.config.bookmark])
            .await?;
        if !listed.lines().any(|line| line.starts_with(&untracked)) {
            return Ok(false);
        }
        let remote_ref = format!("{}@{}", self.config.bookmark, self.config.remote);
        self.jj(&["bookmark", "track", &remote_ref]).await?;
        Ok(true)
    }

    /// Open an existing jj working copy.
    pub async fn open(root: impl Into<PathBuf>, config: SyncConfig) -> Result<Self, SyncError> {
        let root = root.into();
        if !root.join(".jj").is_dir() {
            return Err(SyncError::NotARepository(root));
        }
        let root = tokio::fs::canonicalize(&root).await?;
        let repo = Self { root, config };
        repo.warn_version().await;
        Ok(repo)
    }

    /// The canonical repository root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The configuration this handle was created with.
    pub fn config(&self) -> &SyncConfig {
        &self.config
    }

    /// The version reported by the configured `jj` binary.
    pub async fn version(&self) -> Result<String, SyncError> {
        detect_jj_version(&self.config.jj_binary).await
    }

    /// Snapshot the working copy (`jj status`) and read `@`'s metadata.
    pub async fn snapshot(&self) -> Result<RepoSnapshot, SyncError> {
        self.jj(&["status"]).await?;
        let change = self.change_info("@").await?;
        let changed_files = self.changed_files().await?;
        let conflicts = self.conflicts().await?;
        Ok(RepoSnapshot {
            change,
            changed_files,
            conflicts,
        })
    }

    /// Diff the working-copy change against its parent.
    pub async fn diff(&self) -> Result<Vec<FileDiff>, SyncError> {
        let output = self.jj(&["diff", "--git"]).await?;
        Ok(parse_git_diff(&output))
    }

    /// Diff two revisions with `jj diff --git --from <from> --to <to>`.
    pub async fn diff_range(&self, from: &str, to: &str) -> Result<Vec<FileDiff>, SyncError> {
        let output = self
            .jj(&["diff", "--git", "--from", from, "--to", to])
            .await?;
        Ok(parse_git_diff(&output))
    }

    /// List changes reachable from `@`, newest first.
    ///
    /// `limit` defaults to 50. A limit of zero returns an empty list without
    /// invoking jj.
    pub async fn list_changes(&self, limit: Option<usize>) -> Result<Vec<ChangeInfo>, SyncError> {
        let limit = limit.unwrap_or(DEFAULT_CHANGE_LIMIT);
        if limit == 0 {
            return Ok(Vec::new());
        }
        let limit = limit.to_string();
        let output = self
            .jj(&[
                "log",
                "--no-graph",
                "-r",
                CHANGES_REVSET,
                "--limit",
                &limit,
                "-T",
                CHANGE_TEMPLATE,
            ])
            .await?;
        parse_changes(&output)
    }

    /// Current conflict paths from `jj resolve --list`.
    pub async fn conflicts(&self) -> Result<Vec<Conflict>, SyncError> {
        self.resolve_list("@").await
    }

    /// Describe and bookmark the current change, then push it.
    ///
    /// The change remains reachable at the bookmark and the working copy is
    /// moved to a fresh empty change. A failed push is returned as an error;
    /// [`Self::checkpoint_local`] is the fallback for offline work.
    pub async fn checkpoint(&self, message: &str) -> Result<Checkpoint, SyncError> {
        let (change, conflicts) = self.describe_and_bookmark(message).await?;
        self.push().await?;
        self.ensure_fresh_change(&change.change_id).await?;
        Ok(Checkpoint {
            change,
            conflicts,
            pushed: true,
        })
    }

    /// Describe and bookmark the current change without pushing.
    pub async fn checkpoint_local(&self, message: &str) -> Result<Checkpoint, SyncError> {
        let (change, conflicts) = self.describe_and_bookmark(message).await?;
        self.ensure_fresh_change(&change.change_id).await?;
        Ok(Checkpoint {
            change,
            conflicts,
            pushed: false,
        })
    }

    /// `jj git fetch --remote <remote>`.
    /// Points an existing remote at a new URL.
    pub async fn set_remote_url(&self, name: &str, url: &str) -> Result<(), SyncError> {
        self.jj(&["git", "remote", "set-url", name, url]).await?;
        Ok(())
    }

    /// Pushes the configured bookmark to a named remote, creating it if needed.
    pub async fn push_remote(&self, remote: &str) -> Result<(), SyncError> {
        let mut args = vec![
            "git",
            "push",
            "--remote",
            remote,
            "--bookmark",
            self.config.bookmark.as_str(),
        ];
        if self.needs_allow_new().await? {
            args.push("--allow-new");
        }
        self.jj(&args).await?;
        Ok(())
    }

    /// Adds a remote, replacing its URL when it already exists.
    pub async fn ensure_remote(&self, name: &str, url: &str) -> Result<(), SyncError> {
        let remotes = self.jj(&["git", "remote", "list"]).await?;
        let exists = remotes
            .lines()
            .any(|line| line.split_whitespace().next() == Some(name));
        if exists {
            self.set_remote_url(name, url).await
        } else {
            self.jj(&["git", "remote", "add", name, url]).await?;
            Ok(())
        }
    }

    pub async fn fetch(&self) -> Result<(), SyncError> {
        self.jj(&["git", "fetch", "--remote", self.config.remote.as_str()])
            .await?;
        Ok(())
    }

    /// Rebase the working-copy branch onto `<bookmark>@<remote>`.
    ///
    /// jj's default rebase source is the whole branch containing `@`, so a
    /// checkpointed parent change is rebased together with the fresh empty
    /// working-copy change.
    pub async fn rebase_onto_remote(&self) -> Result<(), SyncError> {
        let destination = format!("{}@{}", self.config.bookmark, self.config.remote);
        self.jj(&["rebase", "-d", &destination]).await?;
        Ok(())
    }

    /// Push the configured bookmark, creating it on the remote if needed.
    pub async fn push(&self) -> Result<(), SyncError> {
        let mut args = vec![
            "git",
            "push",
            "--remote",
            self.config.remote.as_str(),
            "--bookmark",
            self.config.bookmark.as_str(),
        ];
        if self.needs_allow_new().await? {
            args.push("--allow-new");
        }
        self.jj(&args).await?;
        Ok(())
    }

    /// Whether this `jj` still needs `--allow-new` to push a new bookmark (see
    /// [`jj_needs_allow_new`]). Runs `jj --version` without the tested-version
    /// warning that [`detect_jj_version`] emits.
    async fn needs_allow_new(&self) -> Result<bool, SyncError> {
        let output = run_command(
            &self.config.jj_binary,
            &["--version".to_string()],
            None,
            Duration::from_secs(10),
        )
        .await?;
        let text = output.trim();
        let version = text.strip_prefix("jj ").unwrap_or(text).trim();
        Ok(jj_needs_allow_new(version))
    }

    /// Undo the most recent jj operation.
    pub async fn undo(&self) -> Result<(), SyncError> {
        self.jj(&["undo"]).await?;
        Ok(())
    }

    /// The full id of the current operation.
    pub async fn operation_id(&self) -> Result<String, SyncError> {
        let output = self
            .jj(&["op", "log", "-n", "1", "--no-graph", "-T", OP_ID_TEMPLATE])
            .await?;
        let id = output.trim();
        if id.is_empty() {
            return Err(SyncError::Parse {
                what: "jj operation id",
                detail: "empty output".to_string(),
            });
        }
        Ok(id.to_string())
    }

    /// Restore the repository to the state after `operation_id`.
    pub async fn restore_operation(&self, operation_id: &str) -> Result<(), SyncError> {
        if operation_id.trim().is_empty() {
            return Err(SyncError::Parse {
                what: "jj operation id",
                detail: "empty".to_string(),
            });
        }
        self.jj(&["op", "restore", operation_id]).await?;
        Ok(())
    }

    /// List operations newest first. `limit` defaults to 50.
    pub async fn list_operations(
        &self,
        limit: Option<usize>,
    ) -> Result<Vec<OperationInfo>, SyncError> {
        let limit = limit.unwrap_or(DEFAULT_OPERATION_LIMIT);
        if limit == 0 {
            return Ok(Vec::new());
        }
        let limit = limit.to_string();
        let output = self
            .jj(&[
                "op",
                "log",
                "--no-graph",
                "-n",
                &limit,
                "-T",
                OP_LOG_TEMPLATE,
            ])
            .await?;
        parse_operations(&output)
    }

    /// Snapshot the working copy and report whether `path` is still conflicted.
    ///
    /// Editing a conflicted file down to a single version makes jj clear the
    /// conflict during the snapshot, so this returns `true` after a successful
    /// manual resolution.
    pub async fn mark_conflict_resolved(&self, path: &str) -> Result<bool, SyncError> {
        self.jj(&["status"]).await?;
        let conflicts = self.conflicts().await?;
        let normalized = normalize_path(path);
        Ok(!conflicts
            .iter()
            .any(|conflict| normalize_path(&conflict.path) == normalized))
    }

    /// Files larger than [`SyncConfig::max_file_bytes`], ignoring `.gitignore`
    /// rules and skipping `.jj`/`.git`.
    pub async fn large_files(&self) -> Result<Vec<LargeFile>, SyncError> {
        Ok(scan_large_files(&self.root, self.config.max_file_bytes))
    }

    async fn warn_version(&self) {
        if let Err(error) = detect_jj_version(&self.config.jj_binary).await {
            tracing::warn!(%error, "could not determine jj version");
        }
    }

    async fn jj<S: AsRef<str>>(&self, args: &[S]) -> Result<String, SyncError> {
        let mut argv = vec!["--color=never".to_string(), "--no-pager".to_string()];
        argv.extend(args.iter().map(|arg| arg.as_ref().to_string()));
        run_command_with_auth(
            &self.config.jj_binary,
            &argv,
            Some(&self.root),
            self.config.command_timeout,
            self.config.http_auth_header.as_deref(),
        )
        .await
    }

    async fn change_info(&self, rev: &str) -> Result<ChangeInfo, SyncError> {
        let output = self
            .jj(&["log", "--no-graph", "-r", rev, "-T", CHANGE_TEMPLATE])
            .await?;
        parse_changes(&output)?
            .into_iter()
            .next()
            .ok_or_else(|| SyncError::Parse {
                what: "jj change",
                detail: format!("no commit found for revset `{rev}`"),
            })
    }

    async fn changed_files(&self) -> Result<Vec<String>, SyncError> {
        let output = self.jj(&["diff", "--name-only"]).await?;
        Ok(output
            .lines()
            .map(str::trim_end)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect())
    }

    async fn resolve_list(&self, rev: &str) -> Result<Vec<Conflict>, SyncError> {
        match self.jj(&["resolve", "--list", "-r", rev]).await {
            Ok(output) => Ok(parse_conflicts(&output)),
            // jj exits with status 2 and this message when there is nothing to
            // report; that is not an error for our callers.
            Err(SyncError::Command { stderr, .. }) if stderr.contains("No conflicts found") => {
                Ok(Vec::new())
            }
            Err(error) => Err(error),
        }
    }

    async fn describe_and_bookmark(
        &self,
        message: &str,
    ) -> Result<(ChangeInfo, Vec<Conflict>), SyncError> {
        self.jj(&["status"]).await?;
        self.jj(&["describe", "-m", message]).await?;
        // Author the checkpoint as the service identity. jj 0.42+ refuses to
        // push commits with no author, and working-copy commits created before
        // the JJ_USER/JJ_EMAIL identity existed carry none.
        self.jj(&["metaedit", "-r", "@", "--update-author"]).await?;
        let change = self.change_info("@").await?;
        let conflicts = self.conflicts().await?;

        self.jj(&["bookmark", "set", self.config.bookmark.as_str(), "-r", "@"])
            .await?;
        // Re-read so the returned metadata includes the bookmark we just set.
        let change = self.change_info(&change.change_id).await?;
        Ok((change, conflicts))
    }

    /// Ensure a fresh empty change is checked out after a checkpoint.
    ///
    /// `jj git push` can make `@` immutable once the remote bookmark points at
    /// it, which makes jj create a new working-copy commit by itself. In that
    /// case an explicit `jj new` would add a second empty change, so it only
    /// runs when `@` is still the checkpointed change.
    async fn ensure_fresh_change(&self, checkpoint_change_id: &str) -> Result<(), SyncError> {
        let current = self.change_info("@").await?;
        if current.change_id == checkpoint_change_id {
            self.jj(&["new"]).await?;
        }
        Ok(())
    }
}

/// Create a bare Git repository used as the authoritative server remote.
///
/// `HEAD` points at `bookmark` rather than the host git's `init.defaultBranch`
/// (often `master`), so `jj git clone` tracks the sync bookmark.
pub async fn init_bare_remote(
    path: &Path,
    git_binary: &Path,
    bookmark: &str,
) -> Result<(), SyncError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        tokio::fs::create_dir_all(parent).await?;
    }
    let path = path.to_str().ok_or_else(|| SyncError::Parse {
        what: "remote path",
        detail: "path is not valid UTF-8".to_string(),
    })?;
    run_command(
        git_binary,
        &[
            "init".to_string(),
            "--bare".to_string(),
            "--quiet".to_string(),
            format!("--initial-branch={bookmark}"),
            path.to_string(),
        ],
        None,
        Duration::from_secs(60),
    )
    .await?;
    Ok(())
}

/// True when the `jj` binary runs and reports a version.
pub async fn is_available(jj_binary: &Path) -> bool {
    let mut command = Command::new(jj_binary);
    command
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    matches!(
        timeout(Duration::from_secs(10), command.status()).await,
        Ok(Ok(status)) if status.success()
    )
}

/// Run `jj --version` and return the version string (for example `0.34.0`).
///
/// Emits a tracing warning when the version differs from
/// [`TESTED_JJ_VERSION`], but never fails because of the version itself.
pub async fn detect_jj_version(jj_binary: &Path) -> Result<String, SyncError> {
    let output = run_command(
        jj_binary,
        &["--version".to_string()],
        None,
        Duration::from_secs(10),
    )
    .await?;
    let text = output.trim();
    let version = text.strip_prefix("jj ").unwrap_or(text).trim().to_string();
    if version != TESTED_JJ_VERSION {
        tracing::warn!(
            expected = TESTED_JJ_VERSION,
            found = %version,
            "jj version differs from the tested version"
        );
    }
    Ok(version)
}

/// Whether jj needs the `--allow-new` flag to push a bookmark that does not yet
/// exist on the remote.
///
/// jj has auto-tracked a `--bookmark` push since 0.38.0, and removed
/// `--allow-new` (and the `git.push-new-bookmarks` setting) in 0.42.0. So only
/// jj older than 0.38 needs the flag; a newer jj rejects it with "unexpected
/// argument '--allow-new'". Unknown versions are treated as modern so a newer
/// jj never fails on the flag.
fn jj_needs_allow_new(version: &str) -> bool {
    let mut parts = version.split('.');
    let parse = |part: Option<&str>| part.and_then(|value| value.parse::<u64>().ok());
    match (parse(parts.next()), parse(parts.next())) {
        (Some(major), Some(minor)) => (major, minor) < (0, 38),
        _ => false,
    }
}

fn jj_argv(args: &[&str]) -> Vec<String> {
    let mut argv = vec!["--color=never".to_string(), "--no-pager".to_string()];
    argv.extend(args.iter().map(|arg| (*arg).to_string()));
    argv
}

async fn run_command(
    program: &Path,
    args: &[String],
    current_dir: Option<&Path>,
    timeout_duration: Duration,
) -> Result<String, SyncError> {
    run_command_with_auth(program, args, current_dir, timeout_duration, None).await
}

/// Runs a command, optionally supplying an HTTP `Authorization` header to Git.
///
/// Git reads configuration from `GIT_CONFIG_COUNT` / `GIT_CONFIG_KEY_n` /
/// `GIT_CONFIG_VALUE_n`, so the header reaches `git` (directly, or as the
/// subprocess jj runs for remote work) without being written anywhere.
async fn run_command_with_auth(
    program: &Path,
    args: &[String],
    current_dir: Option<&Path>,
    timeout_duration: Duration,
    auth_header: Option<&str>,
) -> Result<String, SyncError> {
    let program_display = program.display().to_string();
    let args_display = display_args(args);

    let mut command = Command::new(program);
    // Give jj a stable author/committer identity. jj 0.42+ validates pushed
    // commits and refuses ones without an author; git ignores these variables.
    let jj_user = std::env::var("SMUTJE_JJ_USER").unwrap_or_else(|_| "Smutje Executor".to_string());
    let jj_email =
        std::env::var("SMUTJE_JJ_EMAIL").unwrap_or_else(|_| "executor@smutje.invalid".to_string());
    command
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("NO_COLOR", "1")
        .env("JJ_USER", &jj_user)
        .env("JJ_EMAIL", &jj_email)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(dir) = current_dir {
        command.current_dir(dir);
    }
    if let Some(header) = auth_header {
        command
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "http.extraHeader")
            .env("GIT_CONFIG_VALUE_0", format!("Authorization: {header}"));
    }

    let output = match timeout(timeout_duration, command.output()).await {
        Ok(Ok(output)) => output,
        Ok(Err(error)) => {
            return Err(SyncError::Spawn {
                program: program_display,
                args: args_display,
                message: error.to_string(),
            });
        }
        Err(_) => {
            return Err(SyncError::Timeout {
                program: program_display,
                args: args_display,
                timeout: timeout_duration,
            });
        }
    };

    if !output.status.success() {
        return Err(SyncError::Command {
            program: program_display,
            args: args_display,
            status: output.status.to_string(),
            stderr: truncate_text(&String::from_utf8_lossy(&output.stderr), MAX_ERROR_STDERR),
        });
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn is_remote_already_exists(error: &SyncError) -> bool {
    matches!(error, SyncError::Command { stderr, .. } if stderr.contains("already exists"))
}

fn normalize_path(path: &str) -> String {
    path.replace('\\', "/")
        .trim_start_matches("./")
        .trim_start_matches('/')
        .to_string()
}

fn parse_changes(output: &str) -> Result<Vec<ChangeInfo>, SyncError> {
    let mut changes = Vec::new();
    for line in output.lines() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        changes.push(parse_change(line)?);
    }
    Ok(changes)
}

#[derive(serde::Deserialize)]
struct RawChange {
    change_id: String,
    commit_id: String,
    description: String,
    author: RawAuthor,
}

#[derive(serde::Deserialize)]
struct RawAuthor {
    name: String,
    email: String,
    timestamp: String,
}

fn parse_change(line: &str) -> Result<ChangeInfo, SyncError> {
    let mut parts = line.splitn(3, '\u{1f}');
    let json = parts.next().unwrap_or_default();
    let bookmarks = parts.next().unwrap_or_default();
    let conflicted = parts.next().unwrap_or_default();

    let raw: RawChange = serde_json::from_str(json).map_err(|error| SyncError::Parse {
        what: "jj change JSON",
        detail: error.to_string(),
    })?;
    let timestamp = DateTime::parse_from_rfc3339(&raw.author.timestamp)
        .map_err(|error| SyncError::Parse {
            what: "jj author timestamp",
            detail: format!("{}: {error}", raw.author.timestamp),
        })?
        .with_timezone(&Utc);

    Ok(ChangeInfo {
        change_id: raw.change_id,
        commit_id: raw.commit_id,
        description: raw.description.trim_end_matches(['\n', '\r']).to_string(),
        author_name: raw.author.name,
        author_email: raw.author.email,
        timestamp,
        bookmarks: bookmarks
            .split(',')
            .filter(|bookmark| !bookmark.is_empty())
            // jj decorates tracked bookmarks with `*` and conflicted ones with
            // `?` in templates; neither character is valid in a ref name.
            .map(|bookmark| bookmark.trim_end_matches(['*', '?']).to_string())
            .collect(),
        conflicted: conflicted.trim() == "1",
    })
}

fn parse_conflicts(output: &str) -> Vec<Conflict> {
    output.lines().filter_map(parse_conflict).collect()
}

fn parse_conflict(line: &str) -> Option<Conflict> {
    let line = line.trim_end_matches('\r').trim();
    if line.is_empty() {
        return None;
    }
    let (path, detail) = split_conflict_line(line);
    Some(Conflict {
        path: unquote_git_path(&path),
        detail,
    })
}

/// Split `"<path>    <detail>"`, honouring a quoted path that contains spaces.
fn split_conflict_line(line: &str) -> (String, String) {
    if line.starts_with('"') {
        let mut escaped = false;
        for (index, ch) in line.char_indices().skip(1) {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                return (
                    line[..=index].to_string(),
                    line[index + 1..].trim().to_string(),
                );
            }
        }
    }
    // Unquoted output separates path and detail with a run of spaces.
    // Splitting on the first run of two spaces keeps single spaces inside a
    // path intact.
    if let Some(index) = line.find("  ") {
        return (
            line[..index].trim_end().to_string(),
            line[index..].trim().to_string(),
        );
    }
    match line.find(char::is_whitespace) {
        Some(index) => (line[..index].to_string(), line[index..].trim().to_string()),
        None => (line.to_string(), String::new()),
    }
}

fn parse_operations(output: &str) -> Result<Vec<OperationInfo>, SyncError> {
    let mut operations = Vec::new();
    for line in output.lines() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.splitn(3, '\u{1f}');
        let id = parts.next().unwrap_or_default().trim().to_string();
        let description = parts.next().unwrap_or_default().trim().to_string();
        let timestamp = parts.next().unwrap_or_default().trim();
        let timestamp = DateTime::parse_from_rfc3339(timestamp)
            .map_err(|error| SyncError::Parse {
                what: "jj operation timestamp",
                detail: format!("{timestamp}: {error}"),
            })?
            .with_timezone(&Utc);
        operations.push(OperationInfo {
            id,
            description,
            timestamp,
        });
    }
    Ok(operations)
}

fn scan_large_files(root: &Path, max_file_bytes: u64) -> Vec<LargeFile> {
    let mut builder = WalkBuilder::new(root);
    builder
        .hidden(true)
        .git_ignore(true)
        .git_exclude(true)
        .git_global(false)
        .follow_links(false)
        // jj repositories created with `jj git init` have no `.git` directory,
        // so Git ignore files must still apply.
        .require_git(false);
    builder.filter_entry(|entry| {
        let name = entry.file_name().to_string_lossy();
        name != ".jj" && name != ".git"
    });

    let mut files = Vec::new();
    for entry in builder.build().flatten() {
        if !entry
            .file_type()
            .is_some_and(|file_type| file_type.is_file())
        {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if metadata.len() <= max_file_bytes {
            continue;
        }
        let relative = entry.path().strip_prefix(root).unwrap_or(entry.path());
        files.push(LargeFile {
            path: relative.to_string_lossy().replace('\\', "/"),
            bytes: metadata.len(),
        });
    }
    files.sort_by(|left, right| left.path.cmp(&right.path));
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_old_jj_needs_allow_new() {
        // < 0.38 needs the flag; 0.38-0.41 auto-tracks; >= 0.42 rejects it.
        assert!(jj_needs_allow_new("0.34.0"));
        assert!(jj_needs_allow_new("0.37.2"));
        assert!(!jj_needs_allow_new("0.38.0"));
        assert!(!jj_needs_allow_new("0.42.0"));
        assert!(!jj_needs_allow_new("0.47.1"));
        assert!(!jj_needs_allow_new("1.0.0"));
        assert!(!jj_needs_allow_new("garbage"));
    }

    #[test]
    fn parses_change_metadata_line() {
        let line = concat!(
            r#"{"commit_id":"abc","change_id":"xyz","description":"hello\n","author":{"name":"A","email":"a@example.com","timestamp":"2026-11-09T23:32:04+01:00"}}"#,
            "\u{1f}",
            "main,other",
            "\u{1f}",
            "1"
        );
        let change = parse_change(line).unwrap();
        assert_eq!(change.change_id, "xyz");
        assert_eq!(change.commit_id, "abc");
        assert_eq!(change.description, "hello");
        assert_eq!(change.author_name, "A");
        assert_eq!(change.author_email, "a@example.com");
        assert_eq!(change.timestamp.to_rfc3339(), "2026-11-09T22:32:04+00:00");
        assert_eq!(change.bookmarks, vec!["main", "other"]);
        assert!(change.conflicted);
    }

    #[test]
    fn parses_conflict_lines() {
        let conflicts = parse_conflicts("src/lib.rs    2-sided conflict\n");
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].path, "src/lib.rs");
        assert_eq!(conflicts[0].detail, "2-sided conflict");
    }

    #[test]
    fn parses_quoted_conflict_paths() {
        let conflicts = parse_conflicts("\"space name.txt\"    2-sided conflict\n");
        assert_eq!(conflicts[0].path, "space name.txt");
    }

    #[test]
    fn parses_unquoted_conflict_paths_with_single_spaces() {
        let conflicts = parse_conflicts("space name.txt    2-sided conflict\n");
        assert_eq!(conflicts[0].path, "space name.txt");
        assert_eq!(conflicts[0].detail, "2-sided conflict");
    }

    #[test]
    fn parses_operations() {
        let line = "abcd\u{1f}describe commit\u{1f}2026-11-09T23:32:15Z";
        let operations = parse_operations(line).unwrap();
        assert_eq!(operations[0].id, "abcd");
        assert_eq!(operations[0].description, "describe commit");
        assert_eq!(
            operations[0].timestamp.to_rfc3339(),
            "2026-11-09T23:32:15+00:00"
        );
    }

    #[test]
    fn normalises_relative_paths() {
        assert_eq!(normalize_path("./a/b"), "a/b");
        assert_eq!(normalize_path("a\\b"), "a/b");
        assert_eq!(normalize_path("/a/b"), "a/b");
    }
}
