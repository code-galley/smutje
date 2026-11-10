// SPDX-License-Identifier: AGPL-3.0-or-later
//! Builds the sandbox used for agent tools and terminal sessions.

use std::{path::Path, sync::Arc};

use smutje_sandbox::{ContainerConfig, ContainerRuntime, ContainerSandbox, LocalSandbox, Sandbox};

use crate::{config::Settings, state::AppState};

/// Creates the sandbox for a project workspace.
pub async fn for_project(
    state: &AppState,
    project_id: smutje_protocol::ProjectId,
    workspace: &Path,
) -> Arc<dyn Sandbox> {
    let Some(image) = state.settings.sandbox_image.clone() else {
        tracing::warn!(
            project = %project_id,
            "SMUTJE_SANDBOX_IMAGE is unset; running tools in the working copy without a \
             container sandbox (development mode)"
        );
        return Arc::new(LocalSandbox::new(workspace));
    };
    let runtime = detect_runtime().await;
    let config = ContainerConfig::new(runtime, image, format!("smutje-{project_id}"), workspace);
    match ContainerSandbox::start(config).await {
        Ok(sandbox) => Arc::new(sandbox),
        Err(error) => {
            tracing::warn!(
                project = %project_id,
                %error,
                "container sandbox unavailable; falling back to the local working copy"
            );
            Arc::new(LocalSandbox::new(workspace))
        }
    }
}

/// Picks Podman when it runs, otherwise Docker.
pub(crate) async fn detect_runtime() -> ContainerRuntime {
    for (runtime, binary) in [
        (ContainerRuntime::Podman, "podman"),
        (ContainerRuntime::Docker, "docker"),
    ] {
        if tokio::process::Command::new(binary)
            .arg("--version")
            .output()
            .await
            .is_ok_and(|output| output.status.success())
        {
            return runtime;
        }
    }
    ContainerRuntime::Podman
}

impl AppState {
    /// Sandbox for a project workspace (used by terminals and tools).
    pub async fn sandbox_for(
        &self,
        project_id: smutje_protocol::ProjectId,
        workspace: &Path,
    ) -> Arc<dyn Sandbox> {
        for_project(self, project_id, workspace).await
    }
}

/// Settings-derived helper retained for tests.
#[must_use]
pub fn uses_container(settings: &Settings) -> bool {
    settings.sandbox_image.is_some()
}
