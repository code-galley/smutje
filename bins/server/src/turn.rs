// SPDX-License-Identifier: AGPL-3.0-or-later
//! Starts agent turns when a user message arrives.

use std::sync::Arc;

use anyhow::{Context, Result, anyhow, bail};
use smutje_agent::{
    AgentError, AgentLoop, AgentRuntime, AgentStore, Cancellation, LoopSettings, NewAgentMessage,
    PermissionEngine,
};
use smutje_protocol::{EventPayload, Part, PartId, Session, SessionId, SessionStatus};
use uuid::Uuid;

use smutje_storage::{ProjectRepository, SessionRepository};

use crate::{providers_setup, state::AppState};

/// Starts a turn for the session when a model is configured. The turn runs in
/// the background; controllers follow it over the event stream.
pub async fn maybe_start(state: &AppState, session: &Session) {
    if session.model.is_none() && state.settings.default_model.is_none() {
        return;
    }
    // A session assigned to a device runs there, not here. The executor picks
    // the work up from its heartbeat; the server only steps in when the
    // device is gone and the reaper has reclaimed the session.
    if let Some(device) = session.executor_device_id
        && state.executors.is_online(device).await
    {
        tracing::debug!(
            session_id = %session.id,
            %device,
            "session is assigned to a remote executor; not running it here"
        );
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

    // The cancel route needs the token before the spawned task builds its
    // runtime, and the spawn removes it in the same cleanup that releases
    // `active_sessions`.
    let cancellation = Arc::new(Cancellation::new());
    if let Ok(mut turns) = state.active_turns.lock() {
        turns.insert(session_id, cancellation.clone());
    }

    // An accepted turn is `Active` from this moment, not from the moment the
    // agent loop starts: the spawned task loads config, builds the provider
    // registry, initialises tooling, fetches sync state and creates a sandbox
    // before `AgentLoop::run` writes the same status
    // (`crates/agent/src/run.rs:131-136`). Across that window a client reads
    // `Idle` and sends a second message, which this function then refuses
    // (`active_sessions` above) and nothing re-reads.
    if let Err(error) = state
        .agent_store
        .set_session_status(session_id, SessionStatus::Active)
        .await
    {
        // Not fatal: `AgentLoop::run` writes it again before the first model
        // call, and losing the message over a status write would be worse than
        // a short idle window.
        tracing::warn!(%session_id, %error, "failed to mark an accepted turn active");
    }

    let state = state.clone();
    tokio::spawn(async move {
        if let Err(error) = run_turn(&state, session_id, cancellation).await {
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
        if let Ok(mut turns) = state.active_turns.lock() {
            turns.remove(&session_id);
        }
    });
}

async fn run_turn(
    state: &AppState,
    session_id: SessionId,
    cancellation: Arc<Cancellation>,
) -> Result<()> {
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
    let loader = state.config_loader(workspace_for_config);
    let config = tokio::task::spawn_blocking(move || loader.load())
        .await
        .context("config loader task")?
        .context("loading OpenCode configuration")?;
    let config = Arc::new(config);

    // The registry belongs to the project's owner, not to the development user:
    // a provider defined in Settings is stored under the user who defined it, so
    // building for `dev_user` made every real account's provider invisible to
    // its own turns ("no model providers configured" after a successful setup).
    let registry = providers_setup::build_registry(
        &config,
        &state.store,
        &state.cipher,
        project.owner_id,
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

    let sandbox = crate::sandbox_setup::for_project(state, project.id, &workspace).await;
    let permissions = Arc::new(PermissionEngine::new(
        config.config.permission.clone(),
        state.broker.clone(),
    ));

    // Read `small_model` before `config` moves into the runtime.
    let small_model = config.config.small_model.clone();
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
            // The OpenCode config's `small_model`, documented "for titles and
            // summaries". Unused until now; summaries fall back to the session
            // model when it is absent or does not resolve.
            small_model,
            ..LoopSettings::default()
        },
        diagnostics,
    };

    let workspace_for_agent = workspace.clone();
    let agent = AgentLoop::new(runtime, session, project.name, workspace_for_agent)
        .with_cancellation(cancellation);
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
        Err(AgentError::Cancelled) => {
            // A cancel is not a failure: the partial output already streamed
            // stays, the session is idle (the loop's own cleanup wrote it), and
            // no `Agent error:` line is appended.
            tracing::info!(%session_id, "agent turn cancelled");
            let _ = state
                .agent_store
                .set_session_status(session_id, SessionStatus::Idle)
                .await;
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
