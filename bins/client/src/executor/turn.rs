// SPDX-License-Identifier: AGPL-3.0-or-later
//! Running one assigned session locally.
//!
//! This mirrors the server's `turn.rs`, with two differences: the agent store
//! and the permission broker speak HTTP instead of Postgres, and the provider
//! registry is built from secrets the server handed over rather than from the
//! process environment.

use std::{path::PathBuf, sync::Arc};

use anyhow::{Context as _, Result, bail};
use smutje_agent::{
    AgentError, AgentLoop, AgentRuntime, Cancellation, LoopSettings, PermissionEngine,
};
use smutje_config::ConfigLoader;
use smutje_protocol::{ExecutorSetStatusRequest, SessionId, SessionStatus};
use smutje_providers::{
    AnthropicConfig, AnthropicProvider, AuthStyle, OpenAiCompatConfig, OpenAiCompatibleProvider,
    Provider, ProviderRegistry, ollama, openai,
};
use smutje_tools::{MemoryTodoStore, ToolRegistry};

use crate::{
    api::Api,
    executor::store::{HttpAgentStore, HttpPermissionBroker},
};

/// Runs the agent loop for one session on this device.
///
/// `cancellation` is the token the executor's registry holds for the session;
/// a Stop on this device flips it instead of calling the server cancel route,
/// which only knows server-executed turns.
pub async fn run_turn(
    api: Api,
    session_id: SessionId,
    cancellation: Arc<Cancellation>,
) -> Result<()> {
    // The client API lists rather than fetches single rows, so the session is
    // found through its project. The assignment came from the server, so the
    // session is guaranteed to exist.
    let projects = api
        .projects()
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))
        .context("listing projects")?;
    let mut found = None;
    for project in projects {
        let sessions = api
            .sessions(project.id)
            .await
            .map_err(|error| anyhow::anyhow!("{error}"))
            .context("listing sessions")?;
        if let Some(session) = sessions.into_iter().find(|s| s.id == session_id) {
            found = Some((project, session));
            break;
        }
    }
    let Some((project, session)) = found else {
        bail!("session {session_id} is not visible to this executor");
    };

    let workspace = workspace_for(session.project_id)?;
    ensure_workspace(&api, session.project_id, &workspace).await?;

    let workspace_for_config = workspace.clone();
    let config =
        tokio::task::spawn_blocking(move || ConfigLoader::new(workspace_for_config).load())
            .await
            .context("config loader task")?
            .context("loading OpenCode configuration")?;
    let config = Arc::new(config);

    let registry = providers_from_secrets(&api).await?;
    if registry.providers().is_empty() {
        bail!("no model providers available to this executor");
    }

    let store = Arc::new(HttpAgentStore::new(api.clone()));
    let broker = Arc::new(HttpPermissionBroker::new(api.clone()));
    let permissions = Arc::new(PermissionEngine::new(
        config.config.permission.clone(),
        broker,
    ));
    let sandbox = smutje_sandbox::LocalSandbox::new(workspace.clone());

    let runtime = AgentRuntime {
        providers: Arc::new(registry),
        tools: Arc::new(ToolRegistry::builtin()),
        permissions,
        store,
        sandbox: Arc::new(sandbox),
        config,
        todos: Arc::new(MemoryTodoStore::default()),
        settings: LoopSettings::default(),
        diagnostics: None,
    };

    let agent =
        AgentLoop::new(runtime, session, project.name, workspace).with_cancellation(cancellation);
    match agent.run().await {
        Ok(_) => Ok(()),
        Err(AgentError::Cancelled) => {
            // A cancel is a clean stop, not an error. The loop writes `Idle`
            // itself on the way out, but a token flipped during setup (before
            // the loop starts) never reaches that write, so do it here for the
            // cancelled case at least; the controller must not sit on `Active`.
            if let Err(error) = api
                .executor_set_status(
                    session_id,
                    &ExecutorSetStatusRequest {
                        status: SessionStatus::Idle,
                    },
                )
                .await
            {
                tracing_warn(&format!(
                    "could not reset session {session_id} to idle after cancel: {error}"
                ));
            }
            Ok(())
        }
        Err(error) => Err(error).context("running the agent loop"),
    }
}

/// Builds a provider registry from the secrets the server delivered.
///
/// The keys stay in this registry and are never written anywhere: the spec
/// requires executors to hold them in memory only.
async fn providers_from_secrets(api: &Api) -> Result<ProviderRegistry> {
    let secrets = api
        .executor_secrets()
        .await
        .map_err(|error| anyhow::anyhow!("{error}"))
        .context("fetching provider secrets")?;

    let mut registry = ProviderRegistry::new();
    for secret in secrets.providers {
        let provider = match secret.provider_id.as_str() {
            "anthropic" => secret.api_key.clone().and_then(|key| {
                Some(Arc::new(
                    AnthropicProvider::new(AnthropicConfig {
                        api_key: key,
                        base_url: secret
                            .base_url
                            .clone()
                            .unwrap_or_else(|| "https://api.anthropic.com".to_owned()),
                        version: "2023-06-01".to_owned(),
                        models: Vec::new(),
                    })
                    .ok()?,
                ) as Arc<dyn Provider>)
            }),
            "ollama" => Some(
                Arc::new(ollama(secret.base_url.clone().unwrap_or_default())) as Arc<dyn Provider>,
            ),
            "openai" => secret
                .api_key
                .clone()
                .map(|key| Arc::new(openai(key)) as Arc<dyn Provider>),
            // Anything else is OpenAI-compatible: it needs a base URL, and a
            // key only when the endpoint asks for one.
            other => secret.base_url.clone().and_then(|base_url| {
                let auth = if secret.api_key.is_some() {
                    AuthStyle::Bearer
                } else {
                    AuthStyle::None
                };
                OpenAiCompatibleProvider::new(OpenAiCompatConfig {
                    id: other.to_owned(),
                    name: other.to_owned(),
                    base_url,
                    api_key: secret.api_key.clone(),
                    auth,
                    models: Vec::new(),
                    headers: Default::default(),
                    extra_body: Default::default(),
                })
                .ok()
                .map(|provider| Arc::new(provider) as Arc<dyn Provider>)
            }),
        };
        if let Some(provider) = provider {
            registry.register(provider);
        }
    }
    Ok(registry)
}

/// Clones the project on first use, and brings it up to date after that.
///
/// The executor fetches through the server's Git endpoint rather than the
/// filesystem, so it does not have to share a machine with the server. The
/// access token travels as an `Authorization` header supplied through the
/// environment, never written into the repository config.
async fn ensure_workspace(
    api: &Api,
    project: smutje_protocol::ProjectId,
    workspace: &std::path::Path,
) -> Result<()> {
    let config = sync_config(api, project);
    if workspace.join(".jj").is_dir() {
        let repo = smutje_sync::JjRepo::open(workspace, config)
            .await
            .context("opening the local working copy")?;
        repo.fetch().await.context("fetching from the server")?;
        // A failed rebase means local work conflicts with the remote; the
        // agent loop surfaces the conflict rather than this function.
        if let Err(error) = repo.rebase_onto_remote().await {
            tracing_warn(&format!("rebase after fetch failed: {error}"));
        }
        return Ok(());
    }

    if let Some(parent) = workspace.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    smutje_sync::JjRepo::clone(&git_url(api, project), workspace, config)
        .await
        .with_context(|| format!("cloning project {project} from the server"))?;
    Ok(())
}

/// Sync settings carrying this executor's credentials.
fn sync_config(api: &Api, _project: smutje_protocol::ProjectId) -> smutje_sync::SyncConfig {
    use base64::Engine as _;
    let encoded =
        base64::engine::general_purpose::STANDARD.encode(format!("executor:{}", api.token));
    smutje_sync::SyncConfig {
        http_auth_header: Some(format!("Basic {encoded}")),
        ..smutje_sync::SyncConfig::default()
    }
}

/// The project's Git endpoint on the server.
fn git_url(api: &Api, project: smutje_protocol::ProjectId) -> String {
    format!(
        "{}/api/v1/projects/{project}/git",
        api.base.trim_end_matches('/')
    )
}

fn tracing_warn(message: &str) {
    eprintln!("smutje executor: {message}");
}

/// Where this device keeps a project's working copy.
fn workspace_for(project: smutje_protocol::ProjectId) -> Result<PathBuf> {
    let base = std::env::var_os("SMUTJE_DATA_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::data_local_dir().map(|dir| dir.join("smutje")))
        .unwrap_or_else(std::env::temp_dir);
    Ok(base.join("executor").join(project.to_string()))
}
