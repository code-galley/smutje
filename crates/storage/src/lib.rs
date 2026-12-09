// SPDX-License-Identifier: AGPL-3.0-or-later
//! Persistence layer for Smutje.
//!
//! The [`PgStore`] type implements the repository traits below on top of
//! Postgres and sqlx. The traits exist so the agent, sync, and server layers
//! depend on behaviour rather than on Postgres directly, and so tests can
//! substitute fakes.
//!
//! All SQL uses runtime-checked `sqlx::query` calls (no compile-time database
//! access is required to build the workspace).

#![forbid(unsafe_code)]

use async_trait::async_trait;

use smutje_protocol::{
    Author, DeviceId, Event, EventId, EventPayload, Message, MessageId, MessageRole, Part, PartId,
    Project, ProjectId, ProviderApi, Session, SessionId, SessionStatus, User, UserId,
};
use sqlx::{
    PgPool, Row,
    postgres::{PgPoolOptions, PgRow},
};
use uuid::Uuid;

/// Advisory-lock key for the boot repair (`"smutjebt"` as a big-endian i64).
const BOOT_REPAIR_LOCK: i64 = 0x736d_7574_6a65_6274;

mod auth;
pub mod crypto;
mod error;

pub use auth::{
    AuthStateRecord, AuthStateRepository, AuthToken, DeviceRepository, Identity,
    IdentityRepository, NewAuthToken, NewDevice, NewIdentity, TokenKind, TokenRepository,
};
pub use crypto::SecretCipher;
pub use error::{Result, StorageError};

/// Default maximum number of messages returned by a history query.
pub const DEFAULT_MESSAGE_LIMIT: u32 = 200;
/// Default maximum number of events returned by a replay query.
pub const DEFAULT_EVENT_LIMIT: u32 = 500;
/// Hard upper bound for any list query, to keep responses bounded.
pub const MAX_LIST_LIMIT: u32 = 2_000;

/// Fields needed to create a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProject {
    /// Project name.
    pub name: String,
    /// Optional description.
    pub description: Option<String>,
    /// Container image for the project sandbox.
    pub sandbox_image: Option<String>,
}

impl NewProject {
    /// Creates a new project description with only a name.
    #[must_use]
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: None,
            sandbox_image: None,
        }
    }
}

/// Fields needed to create a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSession {
    /// Project the session belongs to.
    pub project_id: ProjectId,
    /// Optional title.
    pub title: Option<String>,
    /// Agent/mode name.
    pub agent: Option<String>,
    /// Model identifier.
    pub model: Option<String>,
}

/// Fields needed to append a message.
#[derive(Debug, Clone, PartialEq)]
pub struct NewMessage {
    /// Message role.
    pub role: MessageRole,
    /// Ordered message parts.
    pub parts: Vec<Part>,
    /// Message author.
    pub author: Option<Author>,
}

/// A decrypted provider credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCredential {
    /// API key, when one is stored.
    pub api_key: Option<String>,
    /// Base URL override, when configured.
    pub base_url: Option<String>,
}

/// Metadata about a stored provider credential. Never contains the secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderCredentialSummary {
    /// Provider id.
    pub provider_id: String,
    /// Whether an API key is stored.
    pub has_api_key: bool,
    /// Base URL override, when configured.
    pub base_url: Option<String>,
}

/// A provider the user defined themselves.
///
/// Unlike a credential override, this supplies the id, display name and wire
/// protocol, so it can materialize a provider that has no server-side preset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderDefinition {
    /// Provider id.
    pub id: String,
    /// Human readable name.
    pub name: String,
    /// Wire protocol the endpoint speaks.
    pub api: ProviderApi,
    /// Base URL of the API.
    pub base_url: String,
    /// Whether an API key is stored. The key itself is never returned.
    pub has_secret: bool,
}

/// Fields needed to create a user-defined provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProviderDefinition {
    /// Provider id.
    pub id: String,
    /// Human readable name.
    pub name: String,
    /// Wire protocol the endpoint speaks.
    pub api: ProviderApi,
    /// Base URL of the API.
    pub base_url: String,
}

/// How an update changes the stored secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderSecretUpdate {
    /// Leave the stored secret untouched.
    Keep,
    /// Replace it with new ciphertext, already encrypted by the caller.
    Replace(Vec<u8>),
    /// Remove the stored secret.
    Clear,
}

/// User-defined provider persistence.
///
/// Secrets are encrypted by the caller with the server's [`SecretCipher`] and
/// passed here as ciphertext; the repository never sees or returns plaintext.
#[async_trait]
pub trait ProviderDefinitionRepository: Send + Sync {
    /// Lists the user's own provider definitions, sorted by provider id.
    async fn list_user_provider_definitions(&self, user: UserId)
    -> Result<Vec<ProviderDefinition>>;

    /// Loads one user-defined provider, or `None` when the user has not
    /// defined that id (a credential-only preset row does not count).
    async fn get_user_provider_definition(
        &self,
        user: UserId,
        provider_id: &str,
    ) -> Result<Option<ProviderDefinition>>;

    /// Creates a definition.
    ///
    /// An existing credential-only row for the same preset id is promoted to a
    /// definition, keeping its secret when `secret_ciphertext` is `None`;
    /// creating a second definition is rejected by the route before this runs.
    async fn create_user_provider_definition(
        &self,
        user: UserId,
        new: NewProviderDefinition,
        secret_ciphertext: Option<&[u8]>,
    ) -> Result<ProviderDefinition>;

    /// Updates name, base URL and/or the secret of a definition. Returns
    /// `None` when the user has no definition for `provider_id`.
    async fn update_user_provider_definition(
        &self,
        user: UserId,
        provider_id: &str,
        name: Option<&str>,
        base_url: Option<&str>,
        secret: ProviderSecretUpdate,
    ) -> Result<Option<ProviderDefinition>>;

    /// Deletes a definition, returning whether one existed. A credential-only
    /// preset row is never touched.
    async fn delete_user_provider_definition(
        &self,
        user: UserId,
        provider_id: &str,
    ) -> Result<bool>;
}

/// Provider credential persistence, encrypted at rest with a [`SecretCipher`].
#[async_trait]
pub trait ProviderCredentialRepository: Send + Sync {
    /// Stores or updates a credential. Passing `None` for `api_key` keeps the
    /// existing secret and only updates the base URL.
    async fn upsert_provider_credential(
        &self,
        user: UserId,
        provider_id: &str,
        cipher: &SecretCipher,
        api_key: Option<&str>,
        base_url: Option<&str>,
    ) -> Result<()>;

    /// Loads and decrypts a credential.
    async fn get_provider_credential(
        &self,
        user: UserId,
        provider_id: &str,
        cipher: &SecretCipher,
    ) -> Result<Option<StoredCredential>>;

    /// Deletes a credential, returning whether one existed.
    async fn delete_provider_credential(&self, user: UserId, provider_id: &str) -> Result<bool>;

    /// Lists credential metadata for a user, sorted by provider id.
    async fn list_provider_credentials(
        &self,
        user: UserId,
    ) -> Result<Vec<ProviderCredentialSummary>>;
}

/// User persistence.
#[async_trait]
pub trait UserRepository: Send + Sync {
    /// Inserts the user or updates the display name of an existing one.
    async fn upsert_user(&self, id: UserId, display_name: &str) -> Result<User>;

    /// Loads a user by id.
    async fn get_user(&self, id: UserId) -> Result<Option<User>>;

    /// Deletes a user only when no projects or identities remain, returning
    /// whether a row was removed. Used to clean up merged accounts.
    async fn delete_user_if_orphan(&self, id: UserId) -> Result<bool>;
}

/// Project persistence.
#[async_trait]
pub trait ProjectRepository: Send + Sync {
    /// Creates a project owned by `owner`.
    async fn create_project(&self, owner: UserId, new: NewProject) -> Result<Project>;

    /// Loads a project by id.
    async fn get_project(&self, id: ProjectId) -> Result<Option<Project>>;

    /// Lists all projects owned by `owner`, newest first.
    async fn list_projects(&self, owner: UserId) -> Result<Vec<Project>>;
}

/// Session persistence.
#[async_trait]
pub trait SessionRepository: Send + Sync {
    /// Creates a session. Fails with [`StorageError::NotFound`] when the
    /// project does not exist.
    async fn create_session(&self, new: NewSession) -> Result<Session>;

    /// Loads a session by id.
    async fn get_session(&self, id: SessionId) -> Result<Option<Session>>;

    /// Lists the sessions of a project, newest first.
    async fn list_sessions(&self, project_id: ProjectId) -> Result<Vec<Session>>;

    /// Updates a session's lifecycle status and returns the new state.
    async fn set_session_status(&self, id: SessionId, status: SessionStatus) -> Result<Session>;

    /// Assigns the session to an executor device, or to the server with
    /// `None`, and returns the new state.
    async fn set_session_executor(
        &self,
        id: SessionId,
        device: Option<DeviceId>,
    ) -> Result<Session>;

    /// Sets the session's model, or clears it with `None` so the
    /// agent/config/default chain applies again, and returns the new state.
    ///
    /// `updated_at` moves because this is a user action, exactly like
    /// [`SessionRepository::set_session_status`] and
    /// [`SessionRepository::set_session_executor`]; `list_sessions` orders by
    /// `created_at`, so the session list does not reorder.
    ///
    /// This is the only writer of `sessions.model` after creation. The agent
    /// loop reads the row once per turn (`resolve_model_id`) and never writes
    /// it, so choosing a model mid-turn applies to the next turn and cannot
    /// overwrite the user's choice with whatever model happened to run last.
    async fn set_session_model(&self, id: SessionId, model: Option<String>) -> Result<Session>;

    /// Lists sessions currently assigned to an executor device.
    ///
    /// Used when a device disappears and its work has to be reclaimed.
    async fn list_sessions_for_executor(&self, device: DeviceId) -> Result<Vec<Session>>;

    /// Lists assigned sessions whose newest message is from the user.
    ///
    /// Heartbeat responses carry these as the device's assignments. A finished
    /// turn leaves an assistant message last, so the executor is not asked to
    /// answer the same user message again on every beat; a new user message
    /// makes the session runnable again.
    async fn list_sessions_awaiting_turn(&self, device: DeviceId) -> Result<Vec<Session>>;
}

/// Message persistence.
#[async_trait]
pub trait MessageRepository: Send + Sync {
    /// Appends a message and its `message_created` event atomically, returning
    /// both. The session's `updated_at` timestamp is bumped in the same
    /// transaction.
    async fn append_message_with_event(
        &self,
        session_id: SessionId,
        new: NewMessage,
    ) -> Result<(Message, Event)>;

    /// Lists the newest `limit` messages of a session, oldest first.
    async fn list_messages(
        &self,
        session_id: SessionId,
        limit: Option<u32>,
    ) -> Result<Vec<Message>>;

    /// Replaces the parts of an existing message, for example when a streamed
    /// assistant message finishes.
    async fn update_message_parts(&self, id: MessageId, parts: Vec<Part>) -> Result<Message>;
}

/// Event-log persistence.
#[async_trait]
pub trait EventRepository: Send + Sync {
    /// Appends an event and returns it with its server-assigned id.
    async fn append_event(&self, session_id: SessionId, payload: EventPayload) -> Result<Event>;

    /// Lists events with an id greater than `after`, oldest first.
    async fn list_events(
        &self,
        session_id: SessionId,
        after: Option<EventId>,
        limit: Option<u32>,
    ) -> Result<Vec<Event>>;
}

/// Postgres-backed store implementing every repository trait.
#[derive(Debug, Clone)]
pub struct PgStore {
    pool: PgPool,
}

impl PgStore {
    /// Connects to `database_url` with a small connection pool.
    pub async fn connect(database_url: &str) -> Result<Self> {
        let pool = PgPoolOptions::new()
            .max_connections(10)
            .connect(database_url)
            .await?;
        Ok(Self { pool })
    }

    /// Wraps an existing pool, for tests and embedding.
    #[must_use]
    pub fn from_pool(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Returns the underlying pool.
    #[must_use]
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Runs all embedded migrations.
    pub async fn migrate(&self) -> Result<()> {
        sqlx::migrate!("./migrations").run(&self.pool).await?;
        Ok(())
    }

    /// Lists the sessions a previous process left mid-turn, oldest id first.
    ///
    /// This is `reset_orphaned_sessions`'s predicate, exposed so the boot path
    /// can inspect the event logs *before* the reset flips the rows to `idle`.
    /// The permission broker keeps its pending prompts in memory only, so a
    /// session left `waiting_for_permission` may still carry an unanswered
    /// `PermissionAsked` that a replayed log would paint.
    ///
    /// Change this predicate together with `reset_orphaned_sessions` and
    /// `migrations/0005_session_status_default_idle.sql`.
    pub async fn orphaned_session_ids(&self) -> Result<Vec<SessionId>> {
        let rows = sqlx::query(
            "SELECT id FROM sessions \
             WHERE status IN ($1, $2, $3) AND executor_device_id IS NULL \
             ORDER BY id",
        )
        .bind(status_to_str(SessionStatus::Active))
        .bind(status_to_str(SessionStatus::WaitingForPermission))
        .bind(status_to_str(SessionStatus::Migrating))
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| Ok(SessionId::from_uuid(row.try_get("id")?)))
            .collect()
    }

    /// Lists sessions whose most recent permission event is an ask.
    ///
    /// This is the candidate set for boot healing: a session can be `idle` yet
    /// still carry a `PermissionAsked` the event log never resolved (legacy
    /// state from before the repair, or any path that idles a session without
    /// settling its prompt). [`EventRepository`] has no "open prompt" query, so
    /// this window over `payload->>'type'` finds the sessions worth scanning in
    /// one pass.
    ///
    /// It is a filter, not the source of truth. Asks are sequential, so the
    /// newest permission event being an ask is the only cheap necessary
    /// condition; the per-session event scan in the boot path is still the
    /// authority on whether a prompt is actually unresolved. A false positive
    /// (an ask whose resolution was ordered strangely, or a later unrelated
    /// event) costs exactly one scan and appends nothing.
    ///
    /// Cost: one window query per boot, then one log scan per returned session.
    pub async fn dangling_permission_ask_session_ids(&self) -> Result<Vec<SessionId>> {
        let rows = sqlx::query(
            "SELECT session_id FROM ( \
                 SELECT session_id, payload->>'type' AS kind, \
                        row_number() OVER (PARTITION BY session_id ORDER BY event_log.id DESC) AS rn \
                 FROM event_log \
                 WHERE payload->>'type' IN ('permission_asked', 'permission_resolved') \
             ) latest \
             WHERE rn = 1 AND kind = 'permission_asked' \
             ORDER BY session_id",
        )
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| Ok(SessionId::from_uuid(row.try_get("session_id")?)))
            .collect()
    }

    /// Resets sessions a previous process left mid-turn, returning how many.
    ///
    /// A turn cannot survive a restart: `active_sessions` and the permission
    /// broker's pending prompts live in memory and start empty, so nothing can
    /// finish or answer a session the last process left `active`,
    /// `waiting_for_permission` or `migrating` — and the client queues on those
    /// statuses, which makes the session's composer silently stop sending.
    ///
    /// Device-assigned sessions are excluded: their executor owns the status and
    /// may genuinely still be running them (`handoff::reclaim_sessions` is what
    /// repairs those, when the device is reaped).
    ///
    /// The predicate is the one-shot backfill in
    /// `migrations/0005_session_status_default_idle.sql`; that migration heals
    /// deployment day and this runs again on every boot. Change both together.
    /// `updated_at` is deliberately untouched: a boot repair is not
    /// user-visible activity, and bumping it would reorder every stale
    /// conversation in the sidebar and the project list.
    ///
    /// Only `ids` are reset — the rows the caller read with
    /// [`Self::orphaned_session_ids`] and will announce. Resetting every match
    /// would let a concurrent boot against the same database (the test suite
    /// shares one) idle a row it never read and so never announced.
    pub async fn reset_orphaned_sessions(&self, ids: &[SessionId]) -> Result<u64> {
        let ids: Vec<Uuid> = ids.iter().map(|id| id.as_uuid()).collect();
        let result = sqlx::query(
            "UPDATE sessions SET status = $1 \
             WHERE status IN ($2, $3, $4) AND executor_device_id IS NULL \
               AND id = ANY($5)",
        )
        .bind(status_to_str(SessionStatus::Idle))
        .bind(status_to_str(SessionStatus::Active))
        .bind(status_to_str(SessionStatus::WaitingForPermission))
        .bind(status_to_str(SessionStatus::Migrating))
        .bind(&ids)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected())
    }

    /// Takes the cluster-wide advisory lock that serialises boot repairs.
    ///
    /// The lock is session-scoped, so it lives on the returned connection;
    /// pass that connection to [`Self::unlock_boot_repair`] on every path.
    pub async fn lock_boot_repair(&self) -> Result<sqlx::pool::PoolConnection<sqlx::Postgres>> {
        let mut conn = self.pool.acquire().await?;
        sqlx::query("SELECT pg_advisory_lock($1)")
            .bind(BOOT_REPAIR_LOCK)
            .execute(&mut *conn)
            .await?;
        Ok(conn)
    }

    /// Releases the lock taken by [`Self::lock_boot_repair`].
    pub async fn unlock_boot_repair(
        &self,
        mut conn: sqlx::pool::PoolConnection<sqlx::Postgres>,
    ) -> Result<()> {
        sqlx::query("SELECT pg_advisory_unlock($1)")
            .bind(BOOT_REPAIR_LOCK)
            .execute(&mut *conn)
            .await?;
        Ok(())
    }

    /// Returns `true` when the database answers a trivial query.
    pub async fn ping(&self) -> bool {
        sqlx::query_scalar::<_, i32>("SELECT 1")
            .fetch_one(&self.pool)
            .await
            .is_ok()
    }
}

#[async_trait]
impl UserRepository for PgStore {
    async fn upsert_user(&self, id: UserId, display_name: &str) -> Result<User> {
        let row = sqlx::query(
            "INSERT INTO users (id, display_name) VALUES ($1, $2) \
             ON CONFLICT (id) DO UPDATE SET display_name = EXCLUDED.display_name, updated_at = now() \
             RETURNING id, display_name, created_at, updated_at",
        )
        .bind(id.as_uuid())
        .bind(display_name)
        .fetch_one(&self.pool)
        .await?;
        map_user(&row)
    }

    async fn get_user(&self, id: UserId) -> Result<Option<User>> {
        let row =
            sqlx::query("SELECT id, display_name, created_at, updated_at FROM users WHERE id = $1")
                .bind(id.as_uuid())
                .fetch_optional(&self.pool)
                .await?;
        row.as_ref().map(map_user).transpose()
    }

    async fn delete_user_if_orphan(&self, id: UserId) -> Result<bool> {
        let result = sqlx::query(
            "DELETE FROM users WHERE id = $1 \
             AND NOT EXISTS (SELECT 1 FROM projects WHERE owner_id = $1) \
             AND NOT EXISTS (SELECT 1 FROM identities WHERE user_id = $1)",
        )
        .bind(id.as_uuid())
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() > 0)
    }
}

#[async_trait]
impl ProjectRepository for PgStore {
    async fn create_project(&self, owner: UserId, new: NewProject) -> Result<Project> {
        let row = sqlx::query(
            "INSERT INTO projects (id, owner_id, name, description, sandbox_image) \
             VALUES ($1, $2, $3, $4, $5) \
             RETURNING id, owner_id, name, description, sandbox_image, created_at, updated_at",
        )
        .bind(Uuid::new_v4())
        .bind(owner.as_uuid())
        .bind(new.name)
        .bind(new.description)
        .bind(new.sandbox_image)
        .fetch_one(&self.pool)
        .await?;
        map_project(&row)
    }

    async fn get_project(&self, id: ProjectId) -> Result<Option<Project>> {
        let row = sqlx::query(
            "SELECT id, owner_id, name, description, sandbox_image, created_at, updated_at \
             FROM projects WHERE id = $1",
        )
        .bind(id.as_uuid())
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(map_project).transpose()
    }

    async fn list_projects(&self, owner: UserId) -> Result<Vec<Project>> {
        let rows = sqlx::query(
            "SELECT id, owner_id, name, description, sandbox_image, created_at, updated_at \
             FROM projects WHERE owner_id = $1 ORDER BY created_at DESC, id DESC",
        )
        .bind(owner.as_uuid())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(map_project).collect()
    }
}

#[async_trait]
impl SessionRepository for PgStore {
    async fn create_session(&self, new: NewSession) -> Result<Session> {
        let project_exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM projects WHERE id = $1)")
                .bind(new.project_id.as_uuid())
                .fetch_one(&self.pool)
                .await?;
        if !project_exists {
            return Err(StorageError::NotFound("project"));
        }

        let title = new.title.unwrap_or_else(|| "New session".to_string());
        // The status is written, never inherited: `Active` means "a turn is in
        // flight" to every reader (the client queues on it, `send_plan` in
        // `bins/client/src/app.rs`), so a fresh session must be `Idle` or its first
        // message is queued into a flush that a never-run turn can never trigger
        // (`04-UAT.md` test 13).
        let row = sqlx::query(
            "INSERT INTO sessions (id, project_id, title, status, agent, model) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             RETURNING id, project_id, title, status, executor_device_id, agent, model, \
                       created_at, updated_at",
        )
        .bind(Uuid::new_v4())
        .bind(new.project_id.as_uuid())
        .bind(title)
        .bind(status_to_str(SessionStatus::Idle))
        .bind(new.agent)
        .bind(new.model)
        .fetch_one(&self.pool)
        .await?;
        map_session(&row)
    }

    async fn get_session(&self, id: SessionId) -> Result<Option<Session>> {
        let row = sqlx::query(
            "SELECT id, project_id, title, status, executor_device_id, agent, model, \
                    created_at, updated_at \
             FROM sessions WHERE id = $1",
        )
        .bind(id.as_uuid())
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(map_session).transpose()
    }

    async fn list_sessions(&self, project_id: ProjectId) -> Result<Vec<Session>> {
        let rows = sqlx::query(
            "SELECT id, project_id, title, status, executor_device_id, agent, model, \
                    created_at, updated_at \
             FROM sessions WHERE project_id = $1 ORDER BY created_at DESC, id DESC",
        )
        .bind(project_id.as_uuid())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(map_session).collect()
    }

    async fn set_session_status(&self, id: SessionId, status: SessionStatus) -> Result<Session> {
        let row = sqlx::query(
            "UPDATE sessions SET status = $2, updated_at = now() WHERE id = $1 \
             RETURNING id, project_id, title, status, executor_device_id, agent, model, \
                       created_at, updated_at",
        )
        .bind(id.as_uuid())
        .bind(status_to_str(status))
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref()
            .map(map_session)
            .transpose()?
            .ok_or(StorageError::NotFound("session"))
    }

    async fn set_session_executor(
        &self,
        id: SessionId,
        device: Option<DeviceId>,
    ) -> Result<Session> {
        let row = sqlx::query(
            "UPDATE sessions SET executor_device_id = $2, updated_at = now() WHERE id = $1 \
             RETURNING id, project_id, title, status, executor_device_id, agent, model, \
                       created_at, updated_at",
        )
        .bind(id.as_uuid())
        .bind(device.map(DeviceId::as_uuid))
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref()
            .map(map_session)
            .transpose()?
            .ok_or(StorageError::NotFound("session"))
    }

    async fn set_session_model(&self, id: SessionId, model: Option<String>) -> Result<Session> {
        let row = sqlx::query(
            "UPDATE sessions SET model = $2, updated_at = now() WHERE id = $1 \
             RETURNING id, project_id, title, status, executor_device_id, agent, model, \
                       created_at, updated_at",
        )
        .bind(id.as_uuid())
        .bind(model)
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref()
            .map(map_session)
            .transpose()?
            .ok_or(StorageError::NotFound("session"))
    }

    async fn list_sessions_for_executor(&self, device: DeviceId) -> Result<Vec<Session>> {
        let rows = sqlx::query(
            "SELECT id, project_id, title, status, executor_device_id, agent, model, \
                    created_at, updated_at \
             FROM sessions WHERE executor_device_id = $1 ORDER BY updated_at DESC, id DESC",
        )
        .bind(device.as_uuid())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(map_session).collect()
    }

    async fn list_sessions_awaiting_turn(&self, device: DeviceId) -> Result<Vec<Session>> {
        // The newest message decides whether there is work: after a turn the
        // assistant speaks last, and a new user message re-arms the session.
        let rows = sqlx::query(
            "SELECT s.id, s.project_id, s.title, s.status, s.executor_device_id, s.agent, \
                    s.model, s.created_at, s.updated_at \
             FROM sessions s \
             WHERE s.executor_device_id = $1 \
               AND ( \
                 SELECT m.role FROM messages m \
                 WHERE m.session_id = s.id \
                 ORDER BY m.created_at DESC, m.id DESC \
                 LIMIT 1 \
               ) = 'user' \
             ORDER BY s.updated_at DESC, s.id DESC",
        )
        .bind(device.as_uuid())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(map_session).collect()
    }
}

#[async_trait]
impl MessageRepository for PgStore {
    async fn append_message_with_event(
        &self,
        session_id: SessionId,
        new: NewMessage,
    ) -> Result<(Message, Event)> {
        let mut tx = self.pool.begin().await?;
        if !session_exists_tx(&mut tx, session_id).await? {
            return Err(StorageError::NotFound("session"));
        }

        let row = sqlx::query(
            "INSERT INTO messages (id, session_id, role, parts, author) \
             VALUES ($1, $2, $3, $4, $5) \
             RETURNING id, session_id, role, parts, author, created_at",
        )
        .bind(Uuid::new_v4())
        .bind(session_id.as_uuid())
        .bind(role_to_str(new.role))
        .bind(json_sanitized(&new.parts)?)
        .bind(new.author.as_ref().map(json_sanitized).transpose()?)
        .fetch_one(&mut *tx)
        .await?;
        let message = map_message(&row)?;

        let payload = EventPayload::MessageCreated {
            message: message.clone(),
        };
        let event_row = sqlx::query(
            "INSERT INTO event_log (session_id, payload) VALUES ($1, $2) \
             RETURNING id, created_at",
        )
        .bind(session_id.as_uuid())
        .bind(json_sanitized(&payload)?)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query("UPDATE sessions SET updated_at = now() WHERE id = $1")
            .bind(session_id.as_uuid())
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;

        let event = Event {
            id: EventId::new(event_row.try_get("id")?),
            session_id,
            created_at: event_row.try_get("created_at")?,
            payload,
        };
        Ok((message, event))
    }

    async fn list_messages(
        &self,
        session_id: SessionId,
        limit: Option<u32>,
    ) -> Result<Vec<Message>> {
        let limit = clamp_limit(limit, DEFAULT_MESSAGE_LIMIT);
        let rows = sqlx::query(
            "SELECT id, session_id, role, parts, author, created_at FROM ( \
                 SELECT id, session_id, role, parts, author, created_at \
                 FROM messages WHERE session_id = $1 \
                 ORDER BY created_at DESC, id DESC LIMIT $2 \
             ) recent ORDER BY created_at ASC, id ASC",
        )
        .bind(session_id.as_uuid())
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(map_message).collect()
    }

    async fn update_message_parts(&self, id: MessageId, parts: Vec<Part>) -> Result<Message> {
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query(
            "UPDATE messages SET parts = $2 WHERE id = $1 \
             RETURNING id, session_id, role, parts, author, created_at",
        )
        .bind(id.as_uuid())
        .bind(json_sanitized(&parts)?)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StorageError::NotFound("message"))?;
        let message = map_message(&row)?;
        sqlx::query("UPDATE sessions SET updated_at = now() WHERE id = $1")
            .bind(message.session_id.as_uuid())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(message)
    }
}

/// A stored AT Protocol (PDS) OAuth session.
///
/// `secrets` is the opaque, decrypted secret JSON the caller built
/// (`access_token`/`refresh_token`/`dpop_private`); the remaining fields are the
/// routing values a refresh needs.
#[derive(Debug, Clone)]
pub struct StoredAtProtoSession {
    /// Decrypted secret JSON produced by the caller.
    pub secrets: String,
    /// Authorization-server token endpoint.
    pub token_endpoint: String,
    /// OAuth client id.
    pub client_id: String,
    /// PDS base URL, when known.
    pub pds_url: Option<String>,
    /// Granted scope.
    pub scope: String,
    /// Access-token expiry, when known.
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl PgStore {
    /// Saves (or replaces) a user's AT Protocol PDS session, encrypting `secrets`.
    pub async fn save_atproto_session(
        &self,
        user: UserId,
        session: &StoredAtProtoSession,
        cipher: &SecretCipher,
    ) -> Result<()> {
        let encrypted = cipher.encrypt(&session.secrets)?;
        sqlx::query(
            "INSERT INTO atproto_sessions \
                (user_id, secret_ciphertext, token_endpoint, client_id, pds_url, scope, expires_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) \
             ON CONFLICT (user_id) DO UPDATE SET \
                 secret_ciphertext = EXCLUDED.secret_ciphertext, \
                 token_endpoint = EXCLUDED.token_endpoint, \
                 client_id = EXCLUDED.client_id, \
                 pds_url = EXCLUDED.pds_url, \
                 scope = EXCLUDED.scope, \
                 expires_at = EXCLUDED.expires_at, \
                 updated_at = now()",
        )
        .bind(user.as_uuid())
        .bind(encrypted)
        .bind(&session.token_endpoint)
        .bind(&session.client_id)
        .bind(&session.pds_url)
        .bind(&session.scope)
        .bind(session.expires_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Loads and decrypts a user's AT Protocol PDS session.
    pub async fn load_atproto_session(
        &self,
        user: UserId,
        cipher: &SecretCipher,
    ) -> Result<Option<StoredAtProtoSession>> {
        let row = sqlx::query(
            "SELECT secret_ciphertext, token_endpoint, client_id, pds_url, scope, expires_at \
             FROM atproto_sessions WHERE user_id = $1",
        )
        .bind(user.as_uuid())
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let blob: Vec<u8> = row.try_get("secret_ciphertext")?;
        Ok(Some(StoredAtProtoSession {
            secrets: cipher.decrypt(&blob)?,
            token_endpoint: row.try_get("token_endpoint")?,
            client_id: row.try_get("client_id")?,
            pds_url: row.try_get("pds_url")?,
            scope: row.try_get("scope")?,
            expires_at: row.try_get("expires_at")?,
        }))
    }

    /// Deletes a user's AT Protocol PDS session.
    pub async fn delete_atproto_session(&self, user: UserId) -> Result<bool> {
        let result = sqlx::query("DELETE FROM atproto_sessions WHERE user_id = $1")
            .bind(user.as_uuid())
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() > 0)
    }
}

#[async_trait]
impl ProviderCredentialRepository for PgStore {
    async fn upsert_provider_credential(
        &self,
        user: UserId,
        provider_id: &str,
        cipher: &SecretCipher,
        api_key: Option<&str>,
        base_url: Option<&str>,
    ) -> Result<()> {
        match api_key {
            Some(secret) => {
                let encrypted = cipher.encrypt(secret)?;
                sqlx::query(
                    "INSERT INTO provider_credentials (user_id, provider_id, secret_ciphertext, base_url) \
                     VALUES ($1, $2, $3, $4) \
                     ON CONFLICT (user_id, provider_id) DO UPDATE SET \
                         secret_ciphertext = EXCLUDED.secret_ciphertext, \
                         base_url = COALESCE(EXCLUDED.base_url, provider_credentials.base_url), \
                         updated_at = now()",
                )
                .bind(user.as_uuid())
                .bind(provider_id)
                .bind(encrypted)
                .bind(base_url)
                .execute(&self.pool)
                .await?;
            }
            None => {
                sqlx::query(
                    "INSERT INTO provider_credentials (user_id, provider_id, secret_ciphertext, base_url) \
                     VALUES ($1, $2, NULL, $3) \
                     ON CONFLICT (user_id, provider_id) DO UPDATE SET \
                         base_url = COALESCE(EXCLUDED.base_url, provider_credentials.base_url), \
                         updated_at = now()",
                )
                .bind(user.as_uuid())
                .bind(provider_id)
                .bind(base_url)
                .execute(&self.pool)
                .await?;
            }
        }
        Ok(())
    }

    async fn get_provider_credential(
        &self,
        user: UserId,
        provider_id: &str,
        cipher: &SecretCipher,
    ) -> Result<Option<StoredCredential>> {
        let row = sqlx::query(
            "SELECT secret_ciphertext, base_url FROM provider_credentials \
             WHERE user_id = $1 AND provider_id = $2",
        )
        .bind(user.as_uuid())
        .bind(provider_id)
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let blob: Option<Vec<u8>> = row.try_get("secret_ciphertext")?;
        let api_key = blob
            .map(|blob| cipher.decrypt(&blob))
            .transpose()?
            .filter(|key| !key.is_empty());
        Ok(Some(StoredCredential {
            api_key,
            base_url: row.try_get("base_url")?,
        }))
    }

    async fn delete_provider_credential(&self, user: UserId, provider_id: &str) -> Result<bool> {
        let result =
            sqlx::query("DELETE FROM provider_credentials WHERE user_id = $1 AND provider_id = $2")
                .bind(user.as_uuid())
                .bind(provider_id)
                .execute(&self.pool)
                .await?;
        Ok(result.rows_affected() > 0)
    }

    async fn list_provider_credentials(
        &self,
        user: UserId,
    ) -> Result<Vec<ProviderCredentialSummary>> {
        let rows = sqlx::query(
            "SELECT provider_id, secret_ciphertext IS NOT NULL AS has_api_key, base_url \
             FROM provider_credentials WHERE user_id = $1 ORDER BY provider_id ASC",
        )
        .bind(user.as_uuid())
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(ProviderCredentialSummary {
                    provider_id: row.try_get("provider_id")?,
                    has_api_key: row.try_get("has_api_key")?,
                    base_url: row.try_get("base_url")?,
                })
            })
            .collect()
    }
}

#[async_trait]
impl ProviderDefinitionRepository for PgStore {
    async fn list_user_provider_definitions(
        &self,
        user: UserId,
    ) -> Result<Vec<ProviderDefinition>> {
        let rows = sqlx::query(
            "SELECT provider_id, name, api, base_url, \
                    secret_ciphertext IS NOT NULL AS has_secret \
             FROM provider_credentials \
             WHERE user_id = $1 AND api IS NOT NULL \
             ORDER BY provider_id ASC",
        )
        .bind(user.as_uuid())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(map_provider_definition).collect()
    }

    async fn get_user_provider_definition(
        &self,
        user: UserId,
        provider_id: &str,
    ) -> Result<Option<ProviderDefinition>> {
        let row = sqlx::query(
            "SELECT provider_id, name, api, base_url, \
                    secret_ciphertext IS NOT NULL AS has_secret \
             FROM provider_credentials \
             WHERE user_id = $1 AND provider_id = $2 AND api IS NOT NULL",
        )
        .bind(user.as_uuid())
        .bind(provider_id)
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(map_provider_definition).transpose()
    }

    async fn create_user_provider_definition(
        &self,
        user: UserId,
        new: NewProviderDefinition,
        secret_ciphertext: Option<&[u8]>,
    ) -> Result<ProviderDefinition> {
        // A user may shadow a preset id. If they already have a credential
        // override row for it, promote that row instead of failing the primary
        // key; an existing definition is rejected by the route first.
        let row = sqlx::query(
            "INSERT INTO provider_credentials \
                 (user_id, provider_id, name, api, base_url, secret_ciphertext) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             ON CONFLICT (user_id, provider_id) DO UPDATE SET \
                 name = EXCLUDED.name, \
                 api = EXCLUDED.api, \
                 base_url = EXCLUDED.base_url, \
                 secret_ciphertext = COALESCE( \
                     EXCLUDED.secret_ciphertext, provider_credentials.secret_ciphertext \
                 ), \
                 updated_at = now() \
             RETURNING provider_id, name, api, base_url, \
                       secret_ciphertext IS NOT NULL AS has_secret",
        )
        .bind(user.as_uuid())
        .bind(&new.id)
        .bind(&new.name)
        .bind(provider_api_to_str(new.api))
        .bind(&new.base_url)
        .bind(secret_ciphertext.map(<[u8]>::to_vec))
        .fetch_one(&self.pool)
        .await?;
        map_provider_definition(&row)
    }

    async fn update_user_provider_definition(
        &self,
        user: UserId,
        provider_id: &str,
        name: Option<&str>,
        base_url: Option<&str>,
        secret: ProviderSecretUpdate,
    ) -> Result<Option<ProviderDefinition>> {
        let (clear_secret, new_secret) = match secret {
            ProviderSecretUpdate::Keep => (false, None),
            ProviderSecretUpdate::Replace(ciphertext) => (false, Some(ciphertext)),
            ProviderSecretUpdate::Clear => (true, None),
        };
        let row = sqlx::query(
            "UPDATE provider_credentials \
             SET name = COALESCE($3, name), \
                 base_url = COALESCE($4, base_url), \
                 secret_ciphertext = CASE \
                     WHEN $5 THEN NULL \
                     WHEN $6::bytea IS NOT NULL THEN $6 \
                     ELSE secret_ciphertext \
                 END, \
                 updated_at = now() \
             WHERE user_id = $1 AND provider_id = $2 AND api IS NOT NULL \
             RETURNING provider_id, name, api, base_url, \
                       secret_ciphertext IS NOT NULL AS has_secret",
        )
        .bind(user.as_uuid())
        .bind(provider_id)
        .bind(name)
        .bind(base_url)
        .bind(clear_secret)
        .bind(new_secret)
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(map_provider_definition).transpose()
    }

    async fn delete_user_provider_definition(
        &self,
        user: UserId,
        provider_id: &str,
    ) -> Result<bool> {
        let result = sqlx::query(
            "DELETE FROM provider_credentials \
             WHERE user_id = $1 AND provider_id = $2 AND api IS NOT NULL",
        )
        .bind(user.as_uuid())
        .bind(provider_id)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() > 0)
    }
}

#[async_trait]
impl EventRepository for PgStore {
    async fn append_event(&self, session_id: SessionId, payload: EventPayload) -> Result<Event> {
        if !session_exists(&self.pool, session_id).await? {
            return Err(StorageError::NotFound("session"));
        }
        // The payload is sanitised **before** it is stored and returned, so the
        // live subscribers see exactly what a reload would.
        let payload: EventPayload = sanitized(&payload)?;
        let row = sqlx::query(
            "INSERT INTO event_log (session_id, payload) VALUES ($1, $2) \
             RETURNING id, created_at",
        )
        .bind(session_id.as_uuid())
        .bind(serde_json::to_value(&payload)?)
        .fetch_one(&self.pool)
        .await?;
        Ok(Event {
            id: EventId::new(row.try_get("id")?),
            session_id,
            created_at: row.try_get("created_at")?,
            payload,
        })
    }

    async fn list_events(
        &self,
        session_id: SessionId,
        after: Option<EventId>,
        limit: Option<u32>,
    ) -> Result<Vec<Event>> {
        let limit = clamp_limit(limit, DEFAULT_EVENT_LIMIT);
        let rows = sqlx::query(
            "SELECT id, payload, created_at FROM event_log \
             WHERE session_id = $1 AND id > $2 ORDER BY id ASC LIMIT $3",
        )
        .bind(session_id.as_uuid())
        .bind(after.map_or(0, EventId::get))
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(Event {
                    id: EventId::new(row.try_get("id")?),
                    session_id,
                    created_at: row.try_get("created_at")?,
                    payload: serde_json::from_value(row.try_get("payload")?)?,
                })
            })
            .collect()
    }
}

fn clamp_limit(limit: Option<u32>, default: u32) -> u32 {
    limit.unwrap_or(default).clamp(1, MAX_LIST_LIMIT)
}

async fn session_exists(pool: &PgPool, session_id: SessionId) -> Result<bool> {
    let exists = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM sessions WHERE id = $1)")
        .bind(session_id.as_uuid())
        .fetch_one(pool)
        .await?;
    Ok(exists)
}

async fn session_exists_tx(tx: &mut sqlx::PgConnection, session_id: SessionId) -> Result<bool> {
    let exists = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM sessions WHERE id = $1)")
        .bind(session_id.as_uuid())
        .fetch_one(&mut *tx)
        .await?;
    Ok(exists)
}

pub(crate) fn map_user(row: &PgRow) -> Result<User> {
    Ok(User {
        id: UserId::from_uuid(row.try_get("id")?),
        display_name: row.try_get("display_name")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

fn map_project(row: &PgRow) -> Result<Project> {
    Ok(Project {
        id: ProjectId::from_uuid(row.try_get("id")?),
        owner_id: UserId::from_uuid(row.try_get("owner_id")?),
        name: row.try_get("name")?,
        description: row.try_get("description")?,
        sandbox_image: row.try_get("sandbox_image")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

fn map_session(row: &PgRow) -> Result<Session> {
    let status: String = row.try_get("status")?;
    let executor_device_id: Option<Uuid> = row.try_get("executor_device_id")?;
    Ok(Session {
        id: SessionId::from_uuid(row.try_get("id")?),
        project_id: ProjectId::from_uuid(row.try_get("project_id")?),
        title: row.try_get("title")?,
        status: status_from_str(&status)?,
        executor_device_id: executor_device_id.map(DeviceId::from_uuid),
        agent: row.try_get("agent")?,
        model: row.try_get("model")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

/// A JSON value whose strings can be stored in `jsonb`.
///
/// Postgres refuses a `\u0000` escape inside `jsonb` ("unsupported Unicode
/// escape sequence"), and tool output legitimately contains NUL bytes — a
/// `/proc` read, a binary file, a terminal stream. One NUL in a tool result used
/// to abort the whole turn at the store boundary, so every string written into
/// `parts` or `payload` goes through here first and the byte becomes U+FFFD.
fn json_sanitized<T: serde::Serialize>(value: &T) -> Result<serde_json::Value> {
    let mut json = serde_json::to_value(value)?;
    strip_nuls(&mut json);
    Ok(json)
}

/// [`json_sanitized`] for a value that is handed back to the caller.
fn sanitized<T>(value: &T) -> Result<T>
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    let mut json = serde_json::to_value(value)?;
    strip_nuls(&mut json);
    Ok(serde_json::from_value(json)?)
}

fn strip_nuls(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::String(text) if text.contains('\0') => {
            *text = text.replace('\0', "\u{FFFD}");
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(strip_nuls),
        serde_json::Value::Object(map) => map.values_mut().for_each(strip_nuls),
        _ => {}
    }
}

fn map_message(row: &PgRow) -> Result<Message> {
    let role: String = row.try_get("role")?;
    let parts: serde_json::Value = row.try_get("parts")?;
    let author: Option<serde_json::Value> = row.try_get("author")?;
    let parts: Vec<Part> = serde_json::from_value(parts)?;
    let author = author.map(serde_json::from_value).transpose()?;
    Ok(Message {
        id: MessageId::from_uuid(row.try_get("id")?),
        session_id: SessionId::from_uuid(row.try_get("session_id")?),
        role: role_from_str(&role)?,
        parts,
        author,
        created_at: row.try_get("created_at")?,
    })
}

fn map_provider_definition(row: &PgRow) -> Result<ProviderDefinition> {
    let api: String = row.try_get("api")?;
    let name: Option<String> = row.try_get("name")?;
    let base_url: Option<String> = row.try_get("base_url")?;
    Ok(ProviderDefinition {
        id: row.try_get("provider_id")?,
        name: name.ok_or_else(|| StorageError::InvalidData("provider name is null".into()))?,
        api: provider_api_from_str(&api)?,
        base_url: base_url
            .ok_or_else(|| StorageError::InvalidData("provider base_url is null".into()))?,
        has_secret: row.try_get("has_secret")?,
    })
}

const fn provider_api_to_str(api: ProviderApi) -> &'static str {
    match api {
        ProviderApi::Openai => "openai",
        ProviderApi::Anthropic => "anthropic",
    }
}

fn provider_api_from_str(value: &str) -> Result<ProviderApi> {
    match value {
        "openai" => Ok(ProviderApi::Openai),
        "anthropic" => Ok(ProviderApi::Anthropic),
        other => Err(StorageError::InvalidData(format!(
            "unknown provider api `{other}`"
        ))),
    }
}

const fn role_to_str(role: MessageRole) -> &'static str {
    match role {
        MessageRole::User => "user",
        MessageRole::Assistant => "assistant",
        MessageRole::System => "system",
        MessageRole::Tool => "tool",
    }
}

fn role_from_str(value: &str) -> Result<MessageRole> {
    match value {
        "user" => Ok(MessageRole::User),
        "assistant" => Ok(MessageRole::Assistant),
        "system" => Ok(MessageRole::System),
        "tool" => Ok(MessageRole::Tool),
        other => Err(StorageError::InvalidData(format!(
            "unknown message role `{other}`"
        ))),
    }
}

const fn status_to_str(status: SessionStatus) -> &'static str {
    match status {
        SessionStatus::Active => "active",
        SessionStatus::Idle => "idle",
        SessionStatus::WaitingForPermission => "waiting_for_permission",
        SessionStatus::Migrating => "migrating",
        SessionStatus::Archived => "archived",
    }
}

fn status_from_str(value: &str) -> Result<SessionStatus> {
    match value {
        "active" => Ok(SessionStatus::Active),
        "idle" => Ok(SessionStatus::Idle),
        "waiting_for_permission" => Ok(SessionStatus::WaitingForPermission),
        "migrating" => Ok(SessionStatus::Migrating),
        "archived" => Ok(SessionStatus::Archived),
        other => Err(StorageError::InvalidData(format!(
            "unknown session status `{other}`"
        ))),
    }
}

/// Builds a text-only message payload, the shape used by Phase 1 clients.
#[must_use]
pub fn text_part(text: impl Into<String>) -> Part {
    Part::Text {
        id: PartId::from_uuid(Uuid::new_v4()),
        text: text.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_are_clamped() {
        assert_eq!(clamp_limit(None, 10), 10);
        assert_eq!(clamp_limit(Some(0), 10), 1);
        assert_eq!(clamp_limit(Some(50), 10), 50);
        assert_eq!(clamp_limit(Some(u32::MAX), 10), MAX_LIST_LIMIT);
    }

    #[test]
    fn role_and_status_strings_round_trip() {
        for role in [
            MessageRole::User,
            MessageRole::Assistant,
            MessageRole::System,
            MessageRole::Tool,
        ] {
            assert_eq!(role_from_str(role_to_str(role)).unwrap(), role);
        }
        for status in [
            SessionStatus::Active,
            SessionStatus::Idle,
            SessionStatus::WaitingForPermission,
            SessionStatus::Migrating,
            SessionStatus::Archived,
        ] {
            assert_eq!(status_from_str(status_to_str(status)).unwrap(), status);
        }
    }

    #[test]
    fn unknown_values_are_rejected() {
        assert!(role_from_str("wizard").is_err());
        assert!(status_from_str("sleeping").is_err());
    }
}
