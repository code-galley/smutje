// SPDX-License-Identifier: AGPL-3.0-or-later
//! Local (host) sandbox implementation.

use std::path::{Component, Path, PathBuf};

use tokio::process::Command;

use crate::{ExecOutput, ExecRequest, Sandbox, SandboxError, process::run_command};

/// Runs commands directly on the host inside a single directory.
#[derive(Debug, Clone)]
pub struct LocalSandbox {
    id: String,
    root: PathBuf,
}

impl LocalSandbox {
    /// Creates a local sandbox without checking that `root` exists.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let id = format!("local:{}", root.display());
        Self { id, root }
    }

    /// Creates a local sandbox, requiring `root` to exist and be a directory.
    pub fn new_checked(root: impl Into<PathBuf>) -> Result<Self, SandboxError> {
        let root = root.into();
        if !root.is_dir() {
            return Err(SandboxError::InvalidRoot(root));
        }
        Ok(Self::new(root))
    }

    fn resolve_cwd(&self, cwd: Option<&Path>) -> Result<PathBuf, SandboxError> {
        let Some(cwd) = cwd else {
            return Ok(self.root.clone());
        };

        let mut resolved = self.root.clone();
        for component in cwd.components() {
            match component {
                Component::Normal(part) => resolved.push(part),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(SandboxError::PathEscape(cwd.to_path_buf()));
                }
            }
        }
        Ok(resolved)
    }
}

#[async_trait::async_trait]
impl Sandbox for LocalSandbox {
    fn id(&self) -> &str {
        &self.id
    }

    fn root(&self) -> &Path {
        &self.root
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, SandboxError> {
        let cwd = self.resolve_cwd(request.cwd.as_deref())?;
        let mut command = shell_command(&request.command);
        command.current_dir(&cwd).env_clear();

        inherit(&mut command, "PATH");
        inherit(&mut command, "HOME");
        #[cfg(windows)]
        for key in ["SYSTEMROOT", "PATHEXT", "TEMP", "TMP", "USERPROFILE"] {
            inherit(&mut command, key);
        }

        for (key, value) in &request.env {
            command.env(key, value);
        }

        run_command(command, request.timeout, request.max_output_bytes).await
    }

    fn interactive_command(&self) -> Vec<String> {
        if cfg!(windows) {
            vec!["cmd".to_owned()]
        } else {
            vec!["sh".to_owned()]
        }
    }
}

fn inherit(command: &mut Command, key: &str) {
    if let Ok(value) = std::env::var(key) {
        command.env(key, value);
    }
}

#[cfg(unix)]
fn shell_command(command: &str) -> Command {
    let mut process = Command::new("sh");
    process.arg("-lc").arg(command);
    process
}

#[cfg(windows)]
fn shell_command(command: &str) -> Command {
    let mut process = Command::new("cmd");
    process.arg("/C").arg(command);
    process
}

#[cfg(not(any(unix, windows)))]
fn shell_command(_command: &str) -> Command {
    // The workspace only targets Unix and Windows hosts. Keeping a fallback
    // makes the crate compile on exotic targets; exec will fail loudly.
    Command::new("sh")
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use crate::ExecRequest;

    use super::*;

    fn sandbox() -> (tempfile::TempDir, LocalSandbox) {
        let dir = tempfile::tempdir().unwrap();
        let sandbox = LocalSandbox::new_checked(dir.path()).unwrap();
        (dir, sandbox)
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn runs_printf_and_reports_exit_code() {
        let (_dir, sandbox) = sandbox();
        let output = sandbox
            .exec(ExecRequest::new("printf hello"))
            .await
            .unwrap();
        assert_eq!(output.stdout, "hello");
        assert_eq!(output.exit_code, Some(0));
        assert!(!output.timed_out);
        assert!(!output.truncated);

        let output = sandbox.exec(ExecRequest::new("exit 3")).await.unwrap();
        assert_eq!(output.exit_code, Some(3));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn runs_in_cwd_and_passes_env() {
        let (dir, sandbox) = sandbox();
        std::fs::create_dir_all(dir.path().join("sub")).unwrap();

        let expected = std::fs::canonicalize(dir.path().join("sub")).unwrap();
        let mut request = ExecRequest::new("pwd");
        request.cwd = Some(PathBuf::from("sub"));
        let output = sandbox.exec(request).await.unwrap();
        let actual = std::fs::canonicalize(output.stdout.trim()).unwrap();
        assert_eq!(actual, expected);

        let mut request = ExecRequest::new("printf \"$SMUTJE_TEST\"");
        request.env.insert("SMUTJE_TEST".into(), "value".into());
        let output = sandbox.exec(request).await.unwrap();
        assert_eq!(output.stdout, "value");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn captures_stderr() {
        let (_dir, sandbox) = sandbox();
        let output = sandbox
            .exec(ExecRequest::new("printf oops >&2"))
            .await
            .unwrap();
        assert_eq!(output.stderr, "oops");
        assert_eq!(output.exit_code, Some(0));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn times_out_and_kills_child() {
        let (_dir, sandbox) = sandbox();
        let mut request = ExecRequest::new("sleep 5");
        request.timeout = Duration::from_millis(100);
        let started = Instant::now();
        let output = sandbox.exec(request).await.unwrap();
        assert!(output.timed_out);
        assert_eq!(output.exit_code, None);
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "timeout was not enforced"
        );
    }

    /// A timed-out shell must not leave its background children running.
    ///
    /// The child leads its own process group, so the timeout kills the group.
    /// Without that, `sh -c 'server &'` returned `timed_out` while the server
    /// kept running — which is what led an agent to hunt the process down
    /// through `/proc`.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_timed_out_command_takes_its_grandchildren_with_it() {
        let (_dir, sandbox) = sandbox();
        let mut request = ExecRequest::new("sleep 30 & echo $!; sleep 30");
        // Long enough for the login shell (`sh -lc`; macOS runs `path_helper`)
        // to reach `echo $!` even on a loaded machine — at 300 ms the timeout
        // sometimes fired first and the pid line was empty. Both sleeps are
        // 30 s, so 2 s still proves the group kill.
        request.timeout = Duration::from_secs(2);
        let started = Instant::now();
        let output = sandbox.exec(request).await.unwrap();
        assert!(output.timed_out);
        // A surviving grandchild inherits stdout, so the reader waits for it and
        // the call hangs for as long as the orphan lives. The group kill closes
        // both at once.
        assert!(
            started.elapsed() < Duration::from_secs(6),
            "the timeout waited for a background child: {:?}",
            started.elapsed()
        );
        let child: i32 = output
            .stdout
            .lines()
            .next()
            .unwrap_or_default()
            .trim()
            .parse()
            .expect("the background pid");
        tokio::time::sleep(Duration::from_millis(400)).await;
        let alive = nix::sys::signal::kill(nix::unistd::Pid::from_raw(child), None).is_ok();
        assert!(!alive, "the grandchild {child} survived the timeout");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn truncates_output() {
        let (_dir, sandbox) = sandbox();
        let mut request = ExecRequest::new("printf abcdefghij");
        request.max_output_bytes = 4;
        let output = sandbox.exec(request).await.unwrap();
        assert_eq!(output.stdout, "abcd");
        assert!(output.truncated);
    }

    #[test]
    fn interactive_command_uses_the_platform_shell() {
        let sandbox = LocalSandbox::new(".");
        #[cfg(unix)]
        assert_eq!(sandbox.interactive_command(), vec!["sh"]);
        #[cfg(windows)]
        assert_eq!(sandbox.interactive_command(), vec!["cmd"]);
    }

    #[test]
    fn checked_root_must_be_a_directory() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing");
        assert!(matches!(
            LocalSandbox::new_checked(&missing),
            Err(SandboxError::InvalidRoot(_))
        ));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn rejects_cwd_escape() {
        let (_dir, sandbox) = sandbox();
        let mut request = ExecRequest::new("pwd");
        request.cwd = Some(PathBuf::from("../"));
        assert!(matches!(
            sandbox.exec(request).await,
            Err(SandboxError::PathEscape(_))
        ));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn reports_spawn_failure() {
        let (_dir, sandbox) = sandbox();
        let mut request = ExecRequest::new("pwd");
        request.cwd = Some(PathBuf::from("does-not-exist"));
        assert!(matches!(
            sandbox.exec(request).await,
            Err(SandboxError::Spawn(_) | SandboxError::Io(_))
        ));
    }
}
