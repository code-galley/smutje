// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shared application state and the live event hub.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex as StdMutex},
};

use anyhow::Context as _;
use smutje_agent::Cancellation;
use smutje_auth::{AuthClient, AuthConfig};
use smutje_config::ConfigLoader;
use smutje_protocol::{Event, EventId, EventPayload, PermissionDecision, SessionId, User};
use smutje_providers::MockProvider;
use smutje_storage::{EventRepository, PgStore, SecretCipher, SessionRepository, UserRepository};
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
    /// Cancellation tokens for the turns in `active_sessions`.
    ///
    /// Kept beside the set rather than inside it because the token must be
    /// handed to the spawned turn while the set only ever answers "is this
    /// session busy?". A missing token is what the cancel route reports as
    /// `409 no_turn`.
    pub active_turns: Arc<StdMutex<HashMap<smutje_protocol::SessionId, Arc<Cancellation>>>>,
    /// Devices currently registered as executors.
    pub executors: crate::executors::SharedExecutors,
}

/// Returns the request ids of prompts that have no later resolution.
///
/// Only the event log survives a restart, so a prompt asked and never resolved
/// is exactly what a replayed client still paints. Order is the ask order; a
/// resolution removes its request wherever it sits.
fn unresolved_permission_requests(events: &[Event]) -> Vec<String> {
    let mut open: Vec<String> = Vec::new();
    for event in events {
        match &event.payload {
            EventPayload::PermissionAsked { prompt } => open.push(prompt.request_id.clone()),
            EventPayload::PermissionResolved { request_id, .. } => {
                open.retain(|id| id != request_id);
            }
            _ => {}
        }
    }
    open
}

/// Appends a `DenyOnce` resolution for every prompt a previous run left open.
///
/// The broker's pending prompts live only in memory, and the turn that asked
/// was killed by the restart, so nothing can ever answer them in this process.
/// The event log still holds the `PermissionAsked`, though, and a client that
/// replays the log renders the card again; the resolution event is the only
/// thing that can settle it. `DenyOnce` is the safe decision: the action never
/// ran, and it is what the broker itself falls back to on a lost answer.
///
/// No hub publish: this runs during `assemble`, before any controller can
/// subscribe, and the appended event log is what a replayed client reads.
///
/// Returns the number of prompts closed and the sessions that had at least one,
/// so `assemble` can append the post-reset `SessionUpdated` for exactly those
/// sessions.
async fn close_orphaned_permissions(
    store: &PgStore,
    session_ids: &[SessionId],
) -> anyhow::Result<(u64, Vec<SessionId>)> {
    let mut resolved = 0;
    let mut healed = Vec::new();
    for &session_id in session_ids {
        let mut after: Option<EventId> = None;
        let mut events = Vec::new();
        loop {
            let page = store.list_events(session_id, after, Some(500)).await?;
            if page.is_empty() {
                break;
            }
            after = page.last().map(|event| event.id);
            events.extend(page);
        }
        let open = unresolved_permission_requests(&events);
        if open.is_empty() {
            continue;
        }
        healed.push(session_id);
        for request_id in open {
            store
                .append_event(
                    session_id,
                    EventPayload::PermissionResolved {
                        request_id,
                        decision: PermissionDecision::DenyOnce,
                        decided_by: None,
                    },
                )
                .await?;
            resolved += 1;
        }
    }
    Ok((resolved, healed))
}

/// How long the first database connection may keep failing before startup
/// gives up.
const DB_CONNECT_DEADLINE: std::time::Duration = std::time::Duration::from_secs(30);

/// Connects to Postgres, retrying while it is not accepting connections yet.
///
/// A database that a container runtime reports "ready" can still refuse TCP:
/// the official image's first boot runs a socket-only init server and then
/// restarts, and `pg_isready` inside the container passes during that window.
/// One refused connect used to end the process; now it waits up to
/// [`DB_CONNECT_DEADLINE`], then returns the last error.
async fn connect_with_retry(database_url: &str) -> anyhow::Result<PgStore> {
    let deadline = tokio::time::Instant::now() + DB_CONNECT_DEADLINE;
    let mut delay = std::time::Duration::from_millis(250);
    loop {
        match PgStore::connect(database_url).await {
            Ok(store) => return Ok(store),
            Err(error) if tokio::time::Instant::now() + delay < deadline => {
                tracing::warn!(%error, "database is not reachable yet; retrying");
                tokio::time::sleep(delay).await;
                delay = (delay * 2).min(std::time::Duration::from_secs(2));
            }
            Err(error) => return Err(error.into()),
        }
    }
}

impl AppState {
    /// Connects to the database, runs migrations, ensures the dev user exists,
    /// and returns the shared state.
    pub async fn init(settings: Settings) -> anyhow::Result<Self> {
        let store = connect_with_retry(&settings.database_url).await?;
        store.migrate().await?;
        Self::assemble(store, settings).await
    }

    /// Builds state around an existing store; used by tests and embedding.
    pub async fn from_store(store: PgStore, settings: Settings) -> anyhow::Result<Self> {
        store.migrate().await?;
        Self::assemble(store, settings).await
    }

    /// The boot repair: closes permission prompts and resets sessions the
    /// previous process left mid-turn, and appends each healed session's
    /// post-reset `SessionUpdated`. Runs under the boot lock.
    async fn repair_after_restart(store: &PgStore) -> anyhow::Result<()> {
        // Read the ids first: the reset below flips them to `idle`. Two sets can
        // hold a prompt the dead process never settled: the rows still
        // mid-turn, and rows that are already `idle` but whose newest
        // permission event is an ask (legacy state, or any path that idled a
        // session without resolving its prompt). The second query is a cheap
        // candidate filter; the per-session scan below is the authority.
        let orphaned = store.orphaned_session_ids().await?;
        let mut candidates = orphaned.clone();
        for id in store.dangling_permission_ask_session_ids().await? {
            if !candidates.contains(&id) {
                candidates.push(id);
            }
        }
        let (closed, healed) = close_orphaned_permissions(store, &candidates).await?;
        if closed > 0 {
            tracing::warn!(
                prompts = closed,
                sessions = healed.len(),
                "closed permission prompts left open by a previous run"
            );
        }
        let reset = store.reset_orphaned_sessions(&orphaned).await?;
        if reset > 0 {
            tracing::warn!(
                sessions = reset,
                "reset sessions left mid-turn by a previous run"
            );
        }
        // A client replays `SessionUpdated`, not the session row, so a repaired
        // log must end at the true status. Append the post-reset row for every
        // session this boot healed — the status-reset rows and the ones whose
        // prompt was closed: without this the replay stops at the stale
        // `active`/`waiting_for_permission` status and the client queues
        // forever, even though the turn died with the previous process.
        // Still a log-only boot repair — no hub publish, because no controller
        // can be subscribed yet.
        let mut announced = orphaned;
        for id in healed {
            if !announced.contains(&id) {
                announced.push(id);
            }
        }
        for session_id in announced {
            let Some(session) = store.get_session(session_id).await? else {
                continue;
            };
            store
                .append_event(session_id, EventPayload::SessionUpdated { session })
                .await?;
        }
        Ok(())
    }

    async fn assemble(store: PgStore, settings: Settings) -> anyhow::Result<Self> {
        // A turn cannot survive a restart, so anything the previous process left
        // mid-turn is unreachable — and the client queues on those statuses.
        // Heal it here, before the in-memory `active_sessions` set and the
        // permission broker build a world in which those turns are still alive.
        //
        // Concurrent boots against one database (replicas, or the test suite
        // sharing a Postgres) must not interleave: each would read the same
        // rows and announce or resolve them twice, or idle a row another boot
        // read and must announce. The repair is short; serialise it.
        let boot_lock = store.lock_boot_repair().await?;
        let repaired = Self::repair_after_restart(&store).await;
        store.unlock_boot_repair(boot_lock).await?;
        repaired?;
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
        // An unset auth config is a valid server (the development bearer token
        // still works), but it is a dead end for a human at the login screen:
        // say so once, at startup, rather than leaving them to read the form.
        if auth_client.config().providers().is_empty() && auth_client.config().atproto.is_none() {
            tracing::warn!(
                auth_config = ?settings.auth_config,
                "no login providers configured: controllers can only use the development bearer \
                 token. Set SMUTJE_AUTH_CONFIG, or run `make auth` for a local mock provider."
            );
        }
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
            active_turns: Arc::new(StdMutex::new(HashMap::new())),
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

    /// A loader for a project's OpenCode configuration.
    ///
    /// Both a turn and the MCP status route build it here so they see exactly
    /// the same merged config. `config_home` is only set by tests, which keep
    /// the developer's global config out of the result.
    #[must_use]
    pub fn config_loader(&self, workspace: impl Into<std::path::PathBuf>) -> ConfigLoader {
        let loader = ConfigLoader::new(workspace);
        match &self.settings.config_home {
            Some(home) => loader.with_home(home.clone()),
            None => loader,
        }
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

    fn asked_event(id: i64, request_id: &str) -> Event {
        Event {
            id: EventId::new(id),
            session_id: SessionId::from_uuid(Uuid::from_u128(1)),
            created_at: Utc::now(),
            payload: EventPayload::PermissionAsked {
                prompt: smutje_protocol::PermissionPrompt {
                    request_id: request_id.to_owned(),
                    tool: "bash".into(),
                    description: "Run the test suite?".into(),
                    choices: vec![
                        smutje_protocol::PermissionDecision::AllowOnce,
                        smutje_protocol::PermissionDecision::DenyOnce,
                    ],
                    any_editor: true,
                },
            },
        }
    }

    fn resolved_event(id: i64, request_id: &str) -> Event {
        Event {
            id: EventId::new(id),
            session_id: SessionId::from_uuid(Uuid::from_u128(1)),
            created_at: Utc::now(),
            payload: EventPayload::PermissionResolved {
                request_id: request_id.to_owned(),
                decision: PermissionDecision::AllowOnce,
                decided_by: None,
            },
        }
    }

    #[test]
    fn an_ask_without_a_resolution_stays_open() {
        let events = vec![asked_event(1, "perm-1")];
        assert_eq!(unresolved_permission_requests(&events), vec!["perm-1"]);
    }

    #[test]
    fn a_later_resolution_closes_its_ask() {
        let events = vec![asked_event(1, "perm-1"), resolved_event(2, "perm-1")];
        assert!(unresolved_permission_requests(&events).is_empty());
    }

    #[test]
    fn two_asks_one_resolved_leaves_only_the_other() {
        let events = vec![
            asked_event(1, "perm-1"),
            asked_event(2, "perm-2"),
            resolved_event(3, "perm-1"),
        ];
        assert_eq!(unresolved_permission_requests(&events), vec!["perm-2"]);
    }

    #[test]
    fn ask_order_is_preserved_across_a_resolution() {
        let events = vec![
            asked_event(1, "perm-1"),
            asked_event(2, "perm-2"),
            resolved_event(3, "perm-1"),
            asked_event(4, "perm-3"),
        ];
        assert_eq!(
            unresolved_permission_requests(&events),
            vec!["perm-2", "perm-3"]
        );
    }
}
