// SPDX-License-Identifier: AGPL-3.0-or-later
//! Container-backed sandbox driven by Podman or Docker.

use std::{
    path::{Component, Path, PathBuf},
    process::Stdio,
};

use tokio::process::Command;

use crate::{ExecOutput, ExecRequest, Sandbox, SandboxError, process::run_command};

/// Supported container runtimes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerRuntime {
    /// Rootless Podman, the preferred runtime.
    Podman,
    /// Docker, used as a fallback.
    Docker,
}

impl ContainerRuntime {
    /// Executable name for this runtime.
    #[must_use]
    pub const fn binary(self) -> &'static str {
        match self {
            Self::Podman => "podman",
            Self::Docker => "docker",
        }
    }
}

/// Configuration for a container sandbox.
#[derive(Debug, Clone)]
pub struct ContainerConfig {
    /// Runtime used to manage the container.
    pub runtime: ContainerRuntime,
    /// Image to create the container from.
    pub image: String,
    /// Stable container name; an existing container is reused.
    pub container_name: String,
    /// Host directory bind-mounted into the container.
    pub root: PathBuf,
    /// Mount point of [`Self::root`] inside the container.
    pub workspace_path: PathBuf,
    /// Whether the container gets network access. Defaults to `false`.
    pub network: bool,
    /// Extra arguments inserted before the image name.
    pub extra_args: Vec<String>,
}

impl ContainerConfig {
    /// Creates a config with networking disabled and `/workspace` as mount.
    #[must_use]
    pub fn new(
        runtime: ContainerRuntime,
        image: impl Into<String>,
        container_name: impl Into<String>,
        root: impl Into<PathBuf>,
    ) -> Self {
        Self {
            runtime,
            image: image.into(),
            container_name: container_name.into(),
            root: root.into(),
            workspace_path: PathBuf::from("/workspace"),
            network: false,
            extra_args: Vec::new(),
        }
    }
}

/// A long-lived container that executes project commands.
#[derive(Debug, Clone)]
pub struct ContainerSandbox {
    id: String,
    config: ContainerConfig,
}

impl ContainerSandbox {
    /// Starts (or reuses) the configured container.
    pub async fn start(config: ContainerConfig) -> Result<Self, SandboxError> {
        let runtime = config.runtime;
        let name = &config.container_name;

        let exists = Command::new(runtime.binary())
            .arg("inspect")
            .arg(name)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await
            .map(|status| status.success())
            .unwrap_or(false);

        if exists {
            tracing::debug!(container = %name, "reusing existing sandbox container");
            // A stopped container is started; an already running one makes this
            // fail harmlessly, which is why the result is ignored.
            let _ = Command::new(runtime.binary())
                .arg("start")
                .arg(name)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .await;
        } else {
            let args = run_args(&config);
            let output = Command::new(runtime.binary())
                .args(&args)
                .output()
                .await
                .map_err(|error| {
                    SandboxError::Container(format!("failed to run {}: {error}", runtime.binary()))
                })?;
            if !output.status.success() {
                return Err(SandboxError::Container(format!(
                    "{} exited with {}: {}",
                    runtime.binary(),
                    output.status,
                    String::from_utf8_lossy(&output.stderr).trim()
                )));
            }
        }

        Ok(Self {
            id: format!("{}:{name}", runtime.binary()),
            config,
        })
    }

    /// Forces removal of the container.
    pub async fn stop(&self) -> Result<(), SandboxError> {
        let status = Command::new(self.config.runtime.binary())
            .arg("rm")
            .arg("-f")
            .arg(&self.config.container_name)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .await?;
        if !status.success() {
            return Err(SandboxError::Container(format!(
                "failed to remove container {}",
                self.config.container_name
            )));
        }
        Ok(())
    }

    fn container_cwd(&self, cwd: Option<&Path>) -> Result<PathBuf, SandboxError> {
        let Some(cwd) = cwd else {
            return Ok(self.config.workspace_path.clone());
        };

        let mut resolved = self.config.workspace_path.clone();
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
impl Sandbox for ContainerSandbox {
    fn id(&self) -> &str {
        &self.id
    }

    fn root(&self) -> &Path {
        &self.config.root
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, SandboxError> {
        let cwd = self.container_cwd(request.cwd.as_deref())?;
        let mut command = Command::new(self.config.runtime.binary());
        command.arg("exec").arg("-w").arg(&cwd);
        for (key, value) in &request.env {
            command.arg("-e").arg(format!("{key}={value}"));
        }
        command
            .arg(&self.config.container_name)
            .arg("sh")
            .arg("-lc")
            .arg(&request.command);

        run_command(command, request.timeout, request.max_output_bytes).await
    }

    fn interactive_command(&self) -> Vec<String> {
        vec![
            self.config.runtime.binary().to_owned(),
            "exec".to_owned(),
            "-i".to_owned(),
            "-t".to_owned(),
            "-w".to_owned(),
            self.config.workspace_path.display().to_string(),
            self.config.container_name.clone(),
            "sh".to_owned(),
        ]
    }
}

/// Arguments for `runtime run` that create the sandbox container.
pub(crate) fn run_args(config: &ContainerConfig) -> Vec<String> {
    let mut args = vec![
        "run".to_owned(),
        "-d".to_owned(),
        "--name".to_owned(),
        config.container_name.clone(),
        "--workdir".to_owned(),
        config.workspace_path.display().to_string(),
        "-v".to_owned(),
        format!(
            "{}:{}:Z",
            config.root.display(),
            config.workspace_path.display()
        ),
    ];

    if !config.network {
        args.push("--network".to_owned());
        args.push("none".to_owned());
    }

    args.extend(config.extra_args.iter().cloned());
    args.push(config.image.clone());
    args.push("sleep".to_owned());
    args.push("infinity".to_owned());
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> ContainerConfig {
        ContainerConfig::new(
            ContainerRuntime::Podman,
            "smutje/base:latest",
            "smutje-test",
            "/tmp/project",
        )
    }

    #[test]
    fn builds_run_arguments() {
        let args = run_args(&config());
        assert_eq!(
            args,
            vec![
                "run",
                "-d",
                "--name",
                "smutje-test",
                "--workdir",
                "/workspace",
                "-v",
                "/tmp/project:/workspace:Z",
                "--network",
                "none",
                "smutje/base:latest",
                "sleep",
                "infinity",
            ]
        );
    }

    #[test]
    fn omits_network_none_when_enabled() {
        let mut config = config();
        config.network = true;
        let args = run_args(&config);
        assert!(!args.iter().any(|arg| arg == "--network"));
    }

    #[test]
    fn extra_args_precede_image() {
        let mut config = config();
        config.extra_args = vec!["--memory".into(), "1g".into()];
        let args = run_args(&config);
        let memory = args.iter().position(|arg| arg == "--memory").unwrap();
        let image = args
            .iter()
            .position(|arg| arg == "smutje/base:latest")
            .unwrap();
        assert!(memory < image);
    }

    #[test]
    fn interactive_command_execs_into_the_container() {
        let sandbox = ContainerSandbox {
            id: "podman:test".into(),
            config: config(),
        };
        assert_eq!(
            sandbox.interactive_command(),
            vec![
                "podman",
                "exec",
                "-i",
                "-t",
                "-w",
                "/workspace",
                "smutje-test",
                "sh",
            ]
        );
    }

    #[test]
    fn rejects_container_cwd_escape() {
        let sandbox = ContainerSandbox {
            id: "podman:test".into(),
            config: config(),
        };
        assert!(matches!(
            sandbox.container_cwd(Some(Path::new("../etc"))),
            Err(SandboxError::PathEscape(_))
        ));
        assert_eq!(
            sandbox.container_cwd(Some(Path::new("src"))).unwrap(),
            PathBuf::from("/workspace/src")
        );
    }
}
