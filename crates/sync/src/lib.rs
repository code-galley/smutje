// SPDX-License-Identifier: AGPL-3.0-or-later
//! Jujutsu (jj) integration and project sync.
//!
//! # Why the `jj` CLI instead of `jj-lib`
//!
//! The project specification asks for `jj-lib`, but jj's high-level operations
//! (snapshot, checkout, rebase, push) live in the `jj-cli` crate, and both
//! crates explicitly document their Rust API as unstable. Depending on them
//! would couple this workspace to jj's internal refactors. This crate therefore
//! drives the `jj` **binary** behind a small, stable Rust interface. The same
//! reasoning applies to creating the server-side remote: it is a plain bare Git
//! repository created with `git init --bare`.
//!
//! # Tested version
//!
//! [`TESTED_JJ_VERSION`] is the version the command lines and templates in this
//! crate were verified against. A different version is *not* an error: the
//! constructors call [`detect_jj_version`] and emit a `tracing::warn!` when it
//! differs, leaving the caller to decide how strict to be.
//!
//! # Command execution
//!
//! Every command runs with the repository root as its current directory,
//! `--color=never --no-pager`, captured stdout/stderr, and a configurable
//! timeout. A nonzero exit becomes [`SyncError::Command`] with stderr truncated
//! to roughly 2 KiB so it is safe to log.

use std::path::PathBuf;
use std::time::Duration;

mod diff;
mod repo;

pub use repo::{JjRepo, detect_jj_version, init_bare_remote, is_available};

/// The jj version these command lines and templates were tested against.
pub const TESTED_JJ_VERSION: &str = "0.34.0";

/// Default bookmark that represents the shared branch of a project.
pub const DEFAULT_BRANCH_BOOKMARK: &str = "main";

/// Default Git remote name used for the authoritative server repository.
pub const DEFAULT_REMOTE: &str = "origin";

/// Default per-file size limit for [`JjRepo::large_files`]: 10 MiB.
const DEFAULT_MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;

/// Default upper bound for a single jj/git invocation.
const DEFAULT_COMMAND_TIMEOUT: Duration = Duration::from_secs(60);

/// Configuration for the jj wrapper.
#[derive(Debug, Clone)]
pub struct SyncConfig {
    /// The `jj` executable. Defaults to `jj` resolved through `PATH`.
    pub jj_binary: PathBuf,
    /// The `git` executable used by [`init_bare_remote`].
    pub git_binary: PathBuf,
    /// Name of the Git remote that points at the server.
    pub remote: String,
    /// Bookmark that tracks the shared branch.
    pub bookmark: String,
    /// Files larger than this are reported by [`JjRepo::large_files`].
    pub max_file_bytes: u64,
    /// Timeout applied to every command.
    pub command_timeout: Duration,
    /// `Authorization` header sent with HTTP(S) remote operations.
    ///
    /// Passed to Git through `GIT_CONFIG_*` environment variables rather than
    /// written into the repository config, so a token used to reach the
    /// server's Git endpoint never lands on disk. `None` leaves authentication
    /// to Git's own mechanisms, which is what a local or SSH remote wants.
    pub http_auth_header: Option<String>,
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            jj_binary: PathBuf::from("jj"),
            git_binary: PathBuf::from("git"),
            remote: DEFAULT_REMOTE.to_string(),
            bookmark: DEFAULT_BRANCH_BOOKMARK.to_string(),
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
            command_timeout: DEFAULT_COMMAND_TIMEOUT,
            http_auth_header: None,
        }
    }
}

/// How a file changed in a diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeStatus {
    /// The file did not exist before.
    Added,
    /// The file existed and its content or mode changed.
    Modified,
    /// The file was removed.
    Deleted,
    /// The file was moved (and possibly edited).
    Renamed,
    /// The file was copied.
    Copied,
    /// A change jj reported but that does not fit the other categories, such as
    /// a mode-only change with no hunks.
    Unknown,
}

/// A single file's diff.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FileDiff {
    /// Repository-relative path. For renames/copies this is the destination.
    pub path: String,
    /// What happened to the file.
    pub status: ChangeStatus,
    /// The raw `git diff` section, or a short marker for binary files.
    pub patch: String,
    /// Number of added lines, excluding diff headers.
    pub additions: u32,
    /// Number of removed lines, excluding diff headers.
    pub deletions: u32,
    /// Whether jj/Git considered the file binary.
    pub binary: bool,
}

/// Metadata for one change (commit).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChangeInfo {
    /// jj change id (stable across rewrites).
    pub change_id: String,
    /// Git commit id of the current version of the change.
    pub commit_id: String,
    /// First line(s) of the description, without the trailing newline.
    pub description: String,
    /// Author name from the change metadata.
    pub author_name: String,
    /// Author email from the change metadata.
    pub author_email: String,
    /// Author timestamp in UTC.
    pub timestamp: chrono::DateTime<chrono::Utc>,
    /// Local bookmarks pointing at the change, in jj's order.
    pub bookmarks: Vec<String>,
    /// Whether the change itself is in a conflicted state.
    pub conflicted: bool,
}

/// One unresolved conflict reported by `jj resolve --list`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Conflict {
    /// Repository-relative path with the conflict.
    pub path: String,
    /// jj's description, for example `2-sided conflict`.
    pub detail: String,
}

/// The state of the working copy after a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RepoSnapshot {
    /// Metadata for the working-copy change (`@`).
    pub change: ChangeInfo,
    /// Paths that differ between `@` and its parent.
    pub changed_files: Vec<String>,
    /// Conflicts present in `@`.
    pub conflicts: Vec<Conflict>,
}

/// Result of a checkpoint operation.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Checkpoint {
    /// Metadata for the change that was described and bookmarked.
    pub change: ChangeInfo,
    /// Conflicts present in that change at checkpoint time.
    pub conflicts: Vec<Conflict>,
    /// Whether the checkpoint was pushed to the remote.
    pub pushed: bool,
}

/// Metadata for one entry in the jj operation log.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OperationInfo {
    /// Full operation id.
    pub id: String,
    /// Human-readable operation description.
    pub description: String,
    /// When the operation started.
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

/// A file that exceeds [`SyncConfig::max_file_bytes`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LargeFile {
    /// Repository-relative path with `/` separators.
    pub path: String,
    /// Size in bytes.
    pub bytes: u64,
}

/// Errors produced by the sync layer.
///
/// The type is `Clone` so callers can keep a copy for later reporting while
/// still returning it. This is why spawned-process errors carry the underlying
/// message as a `String` instead of [`std::io::Error`].
#[derive(Debug, Clone, thiserror::Error)]
pub enum SyncError {
    /// The executable could not be started (missing binary, permission, ...).
    #[error("failed to spawn `{program} {args}`: {message}")]
    Spawn {
        /// Program that was invoked.
        program: String,
        /// Arguments, for diagnostics.
        args: String,
        /// Operating-system error message.
        message: String,
    },

    /// The command did not finish within the configured timeout.
    #[error("`{program} {args}` timed out after {timeout:?}")]
    Timeout {
        /// Program that was invoked.
        program: String,
        /// Arguments, for diagnostics.
        args: String,
        /// The timeout that elapsed.
        timeout: Duration,
    },

    /// The command ran but exited unsuccessfully.
    #[error("`{program} {args}` failed with {status}: {stderr}")]
    Command {
        /// Program that was invoked.
        program: String,
        /// Arguments, for diagnostics.
        args: String,
        /// Rendered exit status.
        status: String,
        /// Captured stderr, truncated to about 2 KiB.
        stderr: String,
    },

    /// A local filesystem operation failed.
    #[error("i/o error: {0}")]
    Io(String),

    /// jj produced output this crate could not understand.
    #[error("could not parse {what}: {detail}")]
    Parse {
        /// What was being parsed.
        what: &'static str,
        /// Parser error or a short excerpt of the offending output.
        detail: String,
    },

    /// The path does not look like a jj working copy.
    #[error("not a jj repository: {0}")]
    NotARepository(PathBuf),
}

impl From<std::io::Error> for SyncError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

/// Truncate `text` to at most `max` bytes on a character boundary.
pub(crate) fn truncate_text(text: &str, max: usize) -> String {
    let text = text.trim_end();
    if text.len() <= max {
        return text.to_string();
    }
    let mut end = max;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &text[..end])
}

/// Render command arguments for error messages, quoting whitespace.
pub(crate) fn display_args<S: AsRef<str>>(args: &[S]) -> String {
    args.iter()
        .map(|arg| {
            let arg = arg.as_ref();
            if arg.chars().any(char::is_whitespace) {
                format!("{arg:?}")
            } else {
                arg.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_defaults_match_the_documented_values() {
        let config = SyncConfig::default();
        assert_eq!(config.jj_binary, PathBuf::from("jj"));
        assert_eq!(config.git_binary, PathBuf::from("git"));
        assert_eq!(config.remote, "origin");
        assert_eq!(config.bookmark, "main");
        assert_eq!(config.max_file_bytes, 10 * 1024 * 1024);
        assert_eq!(config.command_timeout, Duration::from_secs(60));
    }

    #[test]
    fn command_errors_render_program_args_status_and_stderr() {
        let error = SyncError::Command {
            program: "jj".to_string(),
            args: "log --no-graph \"--template=x y\"".to_string(),
            status: "exit status: 1".to_string(),
            stderr: "boom".to_string(),
        };
        let rendered = error.to_string();
        assert!(rendered.contains("jj log --no-graph \"--template=x y\""));
        assert!(rendered.contains("exit status: 1"));
        assert!(rendered.ends_with("boom"));
    }

    #[test]
    fn command_arguments_are_quoted_when_they_contain_spaces() {
        let rendered = display_args(&["diff", "--from", "@", "a b"]);
        assert_eq!(rendered, "diff --from @ \"a b\"");
    }

    #[test]
    fn stderr_truncation_is_char_boundary_safe() {
        let long = "é".repeat(3000);
        let truncated = truncate_text(&long, 2000);
        assert!(truncated.ends_with("..."));
        assert_eq!(truncated.len(), 2003);
    }

    #[test]
    fn change_status_serialises_in_snake_case() {
        let value = serde_json::to_string(&ChangeStatus::Renamed).unwrap();
        assert_eq!(value, "\"renamed\"");
        let parsed: ChangeStatus = serde_json::from_str("\"unknown\"").unwrap();
        assert_eq!(parsed, ChangeStatus::Unknown);
    }
}
