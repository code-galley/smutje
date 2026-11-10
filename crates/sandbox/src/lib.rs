// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sandbox abstraction for running project commands.
//!
//! Commands always run either in a local directory ([`LocalSandbox`]) or inside
//! a dedicated container ([`ContainerSandbox`]) driven by rootless Podman or
//! Docker. Both implementations share the same timeout, environment, and output
//! limiting semantics so callers do not have to care which one is active.

mod container;
mod local;
mod process;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

pub use container::{ContainerConfig, ContainerRuntime, ContainerSandbox};
pub use local::LocalSandbox;

/// Default timeout for a command when none is chosen by the caller.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);

/// Default per-stream output limit.
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 100_000;

/// A command to run inside a sandbox.
#[derive(Debug, Clone)]
pub struct ExecRequest {
    /// Shell command line, interpreted by `sh -lc` (or `cmd /C` on Windows).
    pub command: String,
    /// Working directory relative to the sandbox root. Defaults to the root.
    pub cwd: Option<PathBuf>,
    /// Extra environment variables visible to the command.
    pub env: BTreeMap<String, String>,
    /// Maximum run time before the child is killed.
    pub timeout: Duration,
    /// Maximum bytes captured per stream (stdout and stderr separately).
    pub max_output_bytes: usize,
}

impl ExecRequest {
    /// Creates a request with the default timeout and output limit.
    #[must_use]
    pub fn new(command: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            cwd: None,
            env: BTreeMap::new(),
            timeout: DEFAULT_TIMEOUT,
            max_output_bytes: DEFAULT_MAX_OUTPUT_BYTES,
        }
    }
}

/// Result of a sandboxed command.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExecOutput {
    /// Captured standard output, possibly truncated.
    pub stdout: String,
    /// Captured standard error, possibly truncated.
    pub stderr: String,
    /// Exit code, or `None` when the process was signalled or timed out.
    pub exit_code: Option<i32>,
    /// Whether the timeout fired and the child was killed.
    pub timed_out: bool,
    /// Whether either captured stream was truncated.
    pub truncated: bool,
}

/// A place where project commands can be executed.
#[async_trait::async_trait]
pub trait Sandbox: Send + Sync {
    /// Stable identifier for this sandbox instance.
    fn id(&self) -> &str;

    /// Workspace root visible to commands.
    fn root(&self) -> &Path;

    /// Runs a single command with the request's timeout and output limits.
    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, SandboxError>;

    /// Command vector for an interactive shell in this sandbox.
    ///
    /// The server passes this to the terminal crate's PTY wrapper; the
    /// sandbox itself never spawns a PTY. The default is `sh` on Unix and
    /// `cmd` on Windows.
    fn interactive_command(&self) -> Vec<String> {
        if cfg!(windows) {
            vec!["cmd".to_owned()]
        } else {
            vec!["sh".to_owned()]
        }
    }
}

/// How a sandbox should be created.
#[derive(Debug, Clone)]
pub enum SandboxConfig {
    /// Run commands directly on the host in the given root.
    Local,
    /// Run commands inside a container.
    Container(ContainerConfig),
}

/// Creates a sandbox for `root` according to `config`.
///
/// For [`SandboxConfig::Container`] the `root` argument overrides
/// [`ContainerConfig::root`] so the workspace mount always matches the
/// requested root.
pub async fn connect(
    root: impl Into<PathBuf>,
    config: SandboxConfig,
) -> Result<Arc<dyn Sandbox>, SandboxError> {
    let root = root.into();
    match config {
        SandboxConfig::Local => Ok(Arc::new(LocalSandbox::new_checked(root)?)),
        SandboxConfig::Container(mut config) => {
            config.root = root;
            Ok(Arc::new(ContainerSandbox::start(config).await?))
        }
    }
}

/// Errors produced while creating or using a sandbox.
#[derive(Debug, thiserror::Error)]
pub enum SandboxError {
    /// The requested root does not exist or is not a directory.
    #[error("sandbox root is not a directory: {0}")]
    InvalidRoot(PathBuf),

    /// A relative path escaped the sandbox root.
    #[error("path escapes the sandbox root: {0}")]
    PathEscape(PathBuf),

    /// The child process could not be spawned.
    #[error("failed to spawn command: {0}")]
    Spawn(String),

    /// An I/O operation failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),

    /// The container runtime reported an error.
    #[error("container runtime error: {0}")]
    Container(String),

    /// A background task failed.
    #[error("sandbox task failed: {0}")]
    Other(String),
}
