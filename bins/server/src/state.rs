// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shared application state and the live event hub.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex as StdMutex},
};

use anyhow::Context as _;
use smutje_auth::{AuthClient, AuthConfig};
use smutje_protocol::{Event, User};
use smutje_providers::MockProvider;
use smutje_storage::{PgStore, SecretCipher, UserRepository};
use smutje_tools::MemoryTodoStore;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::{
    agent_support::{ServerAgentStore, ServerPermissionBroker},
    auth_service::AuthService,
    config::Settings,
};

/// Deterministic id of the Phase 1 development user.
///
/// Phase 5 replaces this with real authenticated identities; the fixed id keeps
/// the dev data stable across restarts and container recreations.
pub const DEV_USER_ID: Uuid = Uuid::from_bytes([
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
]);

/// State shared by every request handler.
#[derive(Clone)]
pub struct AppState {
    /// Persistence layer.
    pub store: Arc<PgStore>,
    /// Live session event broadcast hub.
    pub hub: Arc<EventHub>,
    /// Server configuration.
    pub settings: Arc<Settings>,
    /// The user that Phase 1 development auth maps to.
    pub dev_user: Arc<User>,
    /// Per-project MCP and LSP tooling.
    pub tooling: Arc<crate::tooling::ToolingCache>,
    /// Jujutsu sync, when enabled and available.
    pub sync: Option<Arc<crate::sync_service::SyncService>>,
    /// Authentication protocol client.
    pub auth_client: Arc<AuthClient>,
    /// Token, device, and login-state service.
    pub auth_svc: Arc<AuthService>,
    /// Interactive terminal sessions.
    pub terminals: Arc<crate::terminals::TerminalRegistry>,
    /// Permission prompts routed to controllers.
    pub broker: Arc<ServerPermissionBroker>,
    /// Persistence adapter for the agent loop.
    pub agent_store: Arc<ServerAgentStore>,
    /// In-memory todo lists per session.
    pub todos: Arc<MemoryTodoStore>,
    /// Cipher for secrets at rest.
    pub cipher: Arc<SecretCipher>,
    /// Scripted provider for end-to-end tests, when configured.
    pub mock: Option<Arc<MockProvider>>,
    /// Sessions with a turn currently running, to avoid concurrent loops.
    pub active_sessions: Arc<StdMutex<HashSet<smutje_protocol::SessionId>>>,
    /// Devices currently registered as executors.
    pub executors: crate::executors::SharedExecutors,
}

impl AppState {
    /// Connects to the database, runs migrations, ensures the dev user exists,
    /// and returns the shared state.
    pub async fn init(settings: Settings) -> anyhow::Result<Self> {
        let store = PgStore::connect(&settings.database_url).await?;
        store.migrate().await?;
        Self::assemble(store, settings).await
    }

    /// Builds state around an existing store; used by tests and embedding.
    pub async fn from_store(store: PgStore, settings: Settings) -> anyhow::Result<Self> {
        store.migrate().await?;
        Self::assemble(store, settings).await
    }

    async fn assemble(store: PgStore, settings: Settings) -> anyhow::Result<Self> {
        // A turn cannot survive a restart, so anything the previous process left
        // mid-turn is unreachable — and the client queues on those statuses.
        // Heal it here, before the in-memory `active_sessions` set and the
        // permission broker build a world in which those turns are still alive.
        let reset = store.reset_orphaned_sessions().await?;
        if reset > 0 {
            tracing::warn!(
                sessions = reset,
                "reset sessions left mid-turn by a previous run"
            );
        }
        let executor_timeout = settings.executor_timeout;
        let dev_user = store
            .upsert_user(
                smutje_protocol::UserId::from_uuid(DEV_USER_ID),
                &settings.dev_user,
            )
            .await?;
        let hub = Arc::new(EventHub::new(settings.event_buffer));
        let store = Arc::new(store);
        let cipher = Arc::new(match &settings.encryption_key {
            Some(encoded) => SecretCipher::from_base64(encoded)?,
            None => {
                tracing::warn!(
                    "SMUTJE_ENCRYPTION_KEY is unset; deriving a development key from \
                     SMUTJE_DEV_TOKEN. Stored provider keys will not survive a token change."
                );
                SecretCipher::from_passphrase(&settings.dev_token)
            }
        });
        let auth_config = match &settings.auth_config {
            Some(path) => AuthConfig::from_path(path)
                .with_context(|| format!("loading auth config {}", path.display()))?,
            None => AuthConfig::default(),
        };
        let auth_client =
            Arc::new(AuthClient::new(auth_config).context("building authentication client")?);
        let auth_svc = Arc::new(AuthService::new(store.clone(), cipher.clone(), &settings));
        let mock = match &settings.mock_script {
            Some(path) => Some(Arc::new(crate::mock::load_mock_provider(path)?)),
            None => None,
        };
        let workspace_root = settings.data_dir.join("projects");
        std::fs::create_dir_all(&workspace_root).with_context(|| {
            format!(
                "creating data directory {} (set SMUTJE_DATA_DIR to a writable path)",
                workspace_root.display()
            )
        })?;
        let todos = Arc::new(MemoryTodoStore::default());
        let tooling = Arc::new(crate::tooling::ToolingCache::default());
        let sync = if settings.sync_enabled {
            let service = crate::sync_service::SyncService::new(&settings);
            if service.available().await {
                Some(Arc::new(service))
            } else {
                tracing::warn!(
                    binary = %settings.jj_binary.display(),
                    "SMUTJE_SYNC is enabled but jj is not runnable; project sync disabled"
                );
                None
            }
        } else {
            None
        };
        let agent_store = Arc::new(ServerAgentStore::new(store.clone(), hub.clone()));
        let broker = Arc::new(ServerPermissionBroker::new(
            store.clone(),
            hub.clone(),
            settings.permission_timeout,
            settings.auto_approve,
        ));
        Ok(Self {
            store,
            hub,
            settings: Arc::new(settings),
            dev_user: Arc::new(dev_user),
            tooling,
            sync,
            auth_client,
            auth_svc,
            terminals: Arc::new(crate::terminals::TerminalRegistry::default()),
            broker,
            agent_store,
            todos,
            cipher,
            mock,
            active_sessions: Arc::new(StdMutex::new(HashSet::new())),
            executors: Arc::new(crate::executors::ExecutorRegistry::new(executor_timeout)),
        })
    }

    /// Project workspace root on disk.
    #[must_use]
    pub fn workspace_for(&self, project_id: smutje_protocol::ProjectId) -> std::path::PathBuf {
        self.settings
            .data_dir
            .join("projects")
            .join(project_id.to_string())
    }

    /// Ensures the project workspace exists.
    pub fn ensure_workspace(
        &self,
        project_id: smutje_protocol::ProjectId,
    ) -> std::io::Result<std::path::PathBuf> {
        let path = self.workspace_for(project_id);
        std::fs::create_dir_all(&path)?;
        Ok(path)
    }
}

/// Fan-out point for live session events.
///
/// Every WebSocket subscriber receives every event and filters by session id.
/// Phase 1 runs one server process, so a process-local broadcast is enough; the
/// database event log provides durability and replay.
#[derive(Debug)]
pub struct EventHub {
    sender: broadcast::Sender<Event>,
}

impl EventHub {
    /// Creates a hub with the given buffer capacity.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let (sender, _) = broadcast::channel(capacity.max(1));
        Self { sender }
    }

    /// Subscribes to live events.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.sender.subscribe()
    }

    /// Publishes an event to all subscribers. Returns the number of receivers
    /// that were reached; zero is fine when no controller is connected.
    pub fn publish(&self, event: Event) -> usize {
        self.sender.send(event).unwrap_or(0)
    }

    /// Number of currently connected subscribers.
    #[must_use]
    pub fn subscriber_count(&self) -> usize {
        self.sender.receiver_count()
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use smutje_protocol::{EventId, EventPayload, SessionId};

    use super::*;

    #[tokio::test]
    async fn hub_fans_out_events() {
        let hub = EventHub::new(8);
        let mut first = hub.subscribe();
        let mut second = hub.subscribe();
        assert_eq!(hub.subscriber_count(), 2);

        let session_id = SessionId::from_uuid(Uuid::new_v4());
        let event = Event {
            id: EventId::new(1),
            session_id,
            created_at: Utc::now(),
            payload: EventPayload::PartDelta {
                message_id: smutje_protocol::MessageId::from_uuid(Uuid::new_v4()),
                part_id: smutje_protocol::PartId::from_uuid(Uuid::new_v4()),
                delta: "x".into(),
            },
        };
        assert_eq!(hub.publish(event.clone()), 2);
        assert_eq!(first.recv().await.unwrap(), event);
        assert_eq!(second.recv().await.unwrap(), event);
    }
}
