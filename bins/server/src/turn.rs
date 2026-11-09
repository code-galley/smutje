// SPDX-License-Identifier: AGPL-3.0-or-later
//! Starts agent turns when a user message arrives.

use std::sync::Arc;

use anyhow::{Context, Result, anyhow, bail};
use smutje_agent::{
    AgentLoop, AgentRuntime, AgentStore, LoopSettings, NewAgentMessage, PermissionEngine,
};
use smutje_config::ConfigLoader;
use smutje_protocol::{EventPayload, Part, PartId, Session, SessionId, SessionStatus};
use smutje_sandbox::{ContainerConfig, ContainerRuntime, ContainerSandbox, LocalSandbox, Sandbox};
use uuid::Uuid;

use smutje_storage::{ProjectRepository, SessionRepository};

use crate::{providers_setup, state::AppState};

/// Starts a turn for the session when a model is configured. The turn runs in
/// the background; controllers follow it over the event stream.
pub async fn maybe_start(state: &AppState, session: &Session) {
    if session.model.is_none() && state.settings.default_model.is_none() {
        return;
    }
    let session_id = session.id;
    {
        let Ok(mut active) = state.active_sessions.lock() else {
            return;
        };
        if !active.insert(session_id) {
            tracing::debug!(%session_id, "turn already running; message left for the next turn");
            return;
        }
    }

    let state = state.clone();
    tokio::spawn(async move {
        if let Err(error) = run_turn(&state, session_id).await {
            tracing::error!(%session_id, %error, "agent turn failed");
            append_reply(&state, session_id, format!("Agent error: {error}")).await;
            let _ = state
                .agent_store
                .set_session_status(session_id, SessionStatus::Idle)
                .await;
        }
        if let Ok(mut active) = state.active_sessions.lock() {
            active.remove(&session_id);
        }
    });
}

async fn run_turn(state: &AppState, session_id: SessionId) -> Result<()> {
    let session = state
        .store
        .get_session(session_id)
        .await
        .context("loading session")?
        .ok_or_else(|| anyhow!("session {session_id} disappeared"))?;
    let project = state
        .store
        .get_project(session.project_id)
        .await
        .context("loading project")?
        .ok_or_else(|| anyhow!("project for session {session_id} disappeared"))?;
    let workspace = state
        .ensure_workspace(project.id)
        .context("creating project workspace")?;

    let workspace_for_config = workspace.clone();
    let config =
        tokio::task::spawn_blocking(move || ConfigLoader::new(workspace_for_config).load())
            .await
            .context("config loader task")?
            .context("loading OpenCode configuration")?;
    let config = Arc::new(config);

    let registry = providers_setup::build_registry(
        &config,
        &state.store,
        &state.cipher,
        state.dev_user.id,
        state.mock.clone(),
    )
    .await
    .context("building provider registry")?;
    if registry.providers().is_empty() {
        bail!(
            "no model providers configured; set OPENAI_API_KEY, ANTHROPIC_API_KEY, \
             SMUTJE_OLLAMA_BASE_URL, or use SMUTJE_MOCK_SCRIPT"
        );
    }

    let tooling = state
        .tooling
        .get_or_init(project.id, &workspace, &config)
        .await;
    let tool_registry = tooling.tool_registry();
    let diagnostics = tooling.diagnostics();

    if let Some(sync) = &state.sync {
        if let Err(error) = sync.ensure_project(project.id, &workspace).await {
            tracing::warn!(%session_id, %error, "sync setup failed");
        } else if let Err(error) = sync.fetch(project.id, &workspace).await {
            tracing::warn!(%session_id, %error, "sync fetch failed");
        }
    }

    let sandbox = make_sandbox(state, project.id, &workspace).await;
    let permissions = Arc::new(PermissionEngine::new(
        config.config.permission.clone(),
        state.broker.clone(),
    ));

    let runtime = AgentRuntime {
        providers: Arc::new(registry),
        tools: Arc::new(tool_registry),
        permissions,
        store: state.agent_store.clone(),
        sandbox,
        config,
        todos: state.todos.clone(),
        settings: LoopSettings {
            default_model: state.settings.default_model.clone(),
            ..LoopSettings::default()
        },
        diagnostics,
    };

    let workspace_for_agent = workspace.clone();
    let agent = AgentLoop::new(runtime, session, project.name, workspace_for_agent);
    let result = agent.run().await;
    match &result {
        Ok(result) => {
            tracing::info!(
                %session_id,
                steps = result.steps,
                text = %preview(&result.text),
                "agent turn finished"
            );
        }
        Err(error) => {
            tracing::warn!(%session_id, %error, "agent turn stopped");
            append_reply(state, session_id, format!("Agent error: {error}")).await;
        }
    }

    if let Some(sync) = &state.sync {
        match sync.checkpoint(project.id, &workspace, "Agent turn").await {
            Ok(checkpoint) => {
                let _ = state
                    .agent_store
                    .append_event(
                        session_id,
                        EventPayload::SyncCheckpoint {
                            change: checkpoint.change,
                            conflicts: checkpoint.conflicts,
                            pushed: checkpoint.pushed,
                        },
                    )
                    .await;
            }
            Err(error) => tracing::warn!(%session_id, %error, "sync checkpoint failed"),
        }
    }
    Ok(())
}

async fn make_sandbox(
    state: &AppState,
    project_id: smutje_protocol::ProjectId,
    workspace: &std::path::Path,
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

async fn detect_runtime() -> ContainerRuntime {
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

async fn append_reply(state: &AppState, session_id: SessionId, text: String) {
    let message = NewAgentMessage::new(
        smutje_protocol::MessageRole::Assistant,
        vec![Part::Text {
            id: PartId::from_uuid(Uuid::new_v4()),
            text,
        }],
    );
    if let Err(error) = state.agent_store.append_message(session_id, message).await {
        tracing::error!(%session_id, %error, "failed to append agent reply");
    }
}

fn preview(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();
    if line.chars().count() > 120 {
        let truncated: String = line.chars().take(120).collect();
        format!("{truncated}…")
    } else {
        line.to_string()
    }
}
