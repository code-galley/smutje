// SPDX-License-Identifier: AGPL-3.0-or-later
//! Authentication and account persistence: identities, devices, tokens, and
//! one-time OAuth state records.
//!
//! The repository traits keep the server independent of Postgres. All SQL uses
//! runtime-checked `sqlx::query` calls, matching the rest of the crate.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use smutje_protocol::{Device, DeviceCapabilities, DeviceId, Platform, User, UserId};
use sqlx::{Row, postgres::PgRow};
use uuid::Uuid;

use crate::{Result, StorageError, map_user};

/// A third-party identity linked to a user account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// Identity row id.
    pub id: Uuid,
    /// Owning user.
    pub user_id: UserId,
    /// Provider id, for example `atproto` or a configured OIDC provider.
    pub provider: String,
    /// Provider-stable subject, such as a DID or OIDC `sub`.
    pub subject: String,
    /// Handle reported by the provider, when available.
    pub handle: Option<String>,
    /// Email reported by the provider, when available.
    pub email: Option<String>,
    /// Display name reported by the provider, when available.
    pub display_name: Option<String>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last modification timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Fields needed to link a new identity.
#[derive(Debug, Clone)]
pub struct NewIdentity {
    /// Provider id.
    pub provider: String,
    /// Provider-stable subject.
    pub subject: String,
    /// Handle reported by the provider.
    pub handle: Option<String>,
    /// Email reported by the provider.
    pub email: Option<String>,
    /// Display name reported by the provider.
    pub display_name: Option<String>,
}

/// Fields needed to register a device.
#[derive(Debug, Clone)]
pub struct NewDevice {
    /// User-chosen device name.
    pub name: String,
    /// Platform the device runs on.
    pub platform: Platform,
    /// What the device can do.
    pub capabilities: DeviceCapabilities,
}

/// Kind of authentication token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    /// Short-lived token used to authenticate requests.
    Access,
    /// Long-lived token used to obtain new access tokens.
    Refresh,
}

/// A stored authentication token.
///
/// The raw token is never stored; only its hash lives in the database and is
/// deliberately omitted from this type.
#[derive(Debug, Clone, PartialEq)]
pub struct AuthToken {
    /// Token row id.
    pub id: Uuid,
    /// Owning user.
    pub user_id: UserId,
    /// Device this token was issued to, when bound to one.
    pub device_id: Option<DeviceId>,
    /// Access or refresh token.
    pub kind: TokenKind,
    /// Expiry instant.
    pub expires_at: DateTime<Utc>,
    /// Token this one replaced during refresh rotation.
    pub rotated_from: Option<Uuid>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Revocation timestamp, when revoked.
    pub revoked_at: Option<DateTime<Utc>>,
}

impl AuthToken {
    /// Returns whether the token is unrevoked and not yet expired at `now`.
    #[must_use]
    pub fn is_valid(&self, now: DateTime<Utc>) -> bool {
        self.revoked_at.is_none() && now < self.expires_at
    }
}

/// Fields needed to store an authentication token.
#[derive(Debug, Clone)]
pub struct NewAuthToken {
    /// Owning user.
    pub user_id: UserId,
    /// Device the token is bound to.
    pub device_id: Option<DeviceId>,
    /// Access or refresh token.
    pub kind: TokenKind,
    /// Hash of the opaque token.
    pub token_hash: Vec<u8>,
    /// Expiry instant.
    pub expires_at: DateTime<Utc>,
    /// Token this one replaces during refresh rotation.
    pub rotated_from: Option<Uuid>,
}

/// A pending OAuth/PKCE state record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthStateRecord {
    /// Opaque state parameter.
    pub state: String,
    /// Provider the login is for.
    pub provider: String,
    /// Encrypted provider-specific payload (verifier, nonce, redirect, ...).
    pub payload_ciphertext: String,
    /// Expiry instant.
    pub expires_at: DateTime<Utc>,
}

/// Identity persistence and the user/identity link.
#[async_trait]
pub trait IdentityRepository: Send + Sync {
    /// Finds an identity by provider and subject.
    async fn find_identity(&self, provider: &str, subject: &str) -> Result<Option<Identity>>;

    /// Creates a user (display name from display_name/handle/email/subject) and
    /// links the identity atomically.
    async fn create_user_with_identity(&self, new: NewIdentity) -> Result<(User, Identity)>;

    /// Links the identity to an existing user. Idempotent when already linked to
    /// that user; errors with [`StorageError::Conflict`] when linked elsewhere.
    async fn link_identity(&self, user: UserId, new: NewIdentity) -> Result<Identity>;

    /// Lists the identities of a user, oldest first.
    async fn list_identities(&self, user: UserId) -> Result<Vec<Identity>>;

    /// Moves an identity to another user (used when merging a one-identity,
    /// project-less account during explicit linking).
    async fn reassign_identity(&self, identity: Uuid, user: UserId) -> Result<Identity>;
}

/// Device registry persistence.
#[async_trait]
pub trait DeviceRepository: Send + Sync {
    /// Registers a new device for a user.
    async fn create_device(&self, user: UserId, new: NewDevice) -> Result<Device>;

    /// Loads a device by id, including revoked devices.
    async fn get_device(&self, id: DeviceId) -> Result<Option<Device>>;

    /// Lists a user's active (not revoked) devices, newest first.
    async fn list_devices(&self, user: UserId) -> Result<Vec<Device>>;

    /// Updates the device's last-seen timestamp.
    async fn touch_device(&self, id: DeviceId) -> Result<()>;

    /// Revokes a device owned by `user`, returning whether it changed state.
    async fn revoke_device(&self, user: UserId, id: DeviceId) -> Result<bool>;
}

/// Authentication token persistence.
#[async_trait]
pub trait TokenRepository: Send + Sync {
    /// Stores a token and returns the persisted row.
    async fn store_token(&self, new: NewAuthToken) -> Result<AuthToken>;

    /// Looks up a token by hash, including revoked and expired tokens.
    async fn find_token_by_hash(&self, token_hash: &[u8]) -> Result<Option<AuthToken>>;

    /// Revokes a token, returning whether it was still active.
    async fn revoke_token(&self, id: Uuid) -> Result<bool>;

    /// Revokes every active token bound to a device, returning the count.
    async fn revoke_tokens_for_device(&self, device: DeviceId) -> Result<u64>;

    /// Revokes every active token of a user, returning the count.
    async fn revoke_user_tokens(&self, user: UserId) -> Result<u64>;

    /// Deletes tokens expired before `now`, returning the count.
    async fn delete_expired_tokens(&self, now: DateTime<Utc>) -> Result<u64>;
}

/// Pending OAuth state persistence.
#[async_trait]
pub trait AuthStateRepository: Send + Sync {
    /// Inserts or replaces a state record.
    async fn put_auth_state(&self, record: AuthStateRecord) -> Result<()>;

    /// Atomically removes and returns the record (single use).
    async fn take_auth_state(&self, state: &str) -> Result<Option<AuthStateRecord>>;

    /// Deletes state records expired before `now`, returning the count.
    async fn delete_expired_auth_states(&self, now: DateTime<Utc>) -> Result<u64>;
}

const IDENTITY_COLUMNS: &str = "id, user_id, provider, subject, handle, email, display_name, \
                                created_at, updated_at";
const DEVICE_COLUMNS: &str = "id, user_id, name, platform, capabilities, last_seen_at, created_at";
const TOKEN_COLUMNS: &str = "id, user_id, device_id, kind, expires_at, rotated_from, \
                             created_at, revoked_at";

#[async_trait]
impl IdentityRepository for crate::PgStore {
    async fn find_identity(&self, provider: &str, subject: &str) -> Result<Option<Identity>> {
        let row = sqlx::query(&format!(
            "SELECT {IDENTITY_COLUMNS} FROM identities WHERE provider = $1 AND subject = $2"
        ))
        .bind(provider)
        .bind(subject)
        .fetch_optional(self.pool())
        .await?;
        row.as_ref().map(map_identity).transpose()
    }

    async fn create_user_with_identity(&self, new: NewIdentity) -> Result<(User, Identity)> {
        let user_id = UserId::from_uuid(Uuid::new_v4());
        let display_name = display_name_for(&new);

        let mut tx = self.pool().begin().await?;
        let user_row = sqlx::query(
            "INSERT INTO users (id, display_name) VALUES ($1, $2) \
             RETURNING id, display_name, created_at, updated_at",
        )
        .bind(user_id.as_uuid())
        .bind(display_name)
        .fetch_one(&mut *tx)
        .await?;
        let user = map_user(&user_row)?;

        let identity_row = sqlx::query(&format!(
            "INSERT INTO identities (id, user_id, provider, subject, handle, email, display_name) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING {IDENTITY_COLUMNS}"
        ))
        .bind(Uuid::new_v4())
        .bind(user_id.as_uuid())
        .bind(&new.provider)
        .bind(&new.subject)
        .bind(&new.handle)
        .bind(&new.email)
        .bind(&new.display_name)
        .fetch_one(&mut *tx)
        .await
        .map_err(identity_write_error)?;
        let identity = map_identity(&identity_row)?;

        tx.commit().await?;
        Ok((user, identity))
    }

    async fn link_identity(&self, user: UserId, new: NewIdentity) -> Result<Identity> {
        let row = sqlx::query(&format!(
            "INSERT INTO identities (id, user_id, provider, subject, handle, email, display_name) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) \
             ON CONFLICT (provider, subject) DO NOTHING RETURNING {IDENTITY_COLUMNS}"
        ))
        .bind(Uuid::new_v4())
        .bind(user.as_uuid())
        .bind(&new.provider)
        .bind(&new.subject)
        .bind(&new.handle)
        .bind(&new.email)
        .bind(&new.display_name)
        .fetch_optional(self.pool())
        .await?;

        if let Some(row) = row {
            return map_identity(&row);
        }

        // The identity already exists: idempotent when it belongs to this user.
        let existing = self
            .find_identity(&new.provider, &new.subject)
            .await?
            .ok_or_else(|| {
                StorageError::Conflict(format!(
                    "identity {}/{} disappeared during link",
                    new.provider, new.subject
                ))
            })?;
        if existing.user_id == user {
            Ok(existing)
        } else {
            Err(StorageError::Conflict(format!(
                "identity {}/{} is already linked to another user",
                new.provider, new.subject
            )))
        }
    }

    async fn list_identities(&self, user: UserId) -> Result<Vec<Identity>> {
        let rows = sqlx::query(&format!(
            "SELECT {IDENTITY_COLUMNS} FROM identities WHERE user_id = $1 \
             ORDER BY created_at ASC, id ASC"
        ))
        .bind(user.as_uuid())
        .fetch_all(self.pool())
        .await?;
        rows.iter().map(map_identity).collect()
    }

    async fn reassign_identity(&self, identity: Uuid, user: UserId) -> Result<Identity> {
        let row = sqlx::query(&format!(
            "UPDATE identities SET user_id = $2, updated_at = now() WHERE id = $1 \
             RETURNING {IDENTITY_COLUMNS}"
        ))
        .bind(identity)
        .bind(user.as_uuid())
        .fetch_optional(self.pool())
        .await?;
        row.as_ref()
            .map(map_identity)
            .transpose()?
            .ok_or(StorageError::NotFound("identity"))
    }
}

#[async_trait]
impl DeviceRepository for crate::PgStore {
    async fn create_device(&self, user: UserId, new: NewDevice) -> Result<Device> {
        let row = sqlx::query(&format!(
            "INSERT INTO devices (id, user_id, name, platform, capabilities, last_seen_at) \
             VALUES ($1, $2, $3, $4, $5, now()) RETURNING {DEVICE_COLUMNS}"
        ))
        .bind(Uuid::new_v4())
        .bind(user.as_uuid())
        .bind(new.name)
        .bind(platform_to_str(new.platform)?)
        .bind(serde_json::to_value(new.capabilities)?)
        .fetch_one(self.pool())
        .await?;
        map_device(&row)
    }

    async fn get_device(&self, id: DeviceId) -> Result<Option<Device>> {
        let row = sqlx::query(&format!(
            "SELECT {DEVICE_COLUMNS} FROM devices WHERE id = $1"
        ))
        .bind(id.as_uuid())
        .fetch_optional(self.pool())
        .await?;
        row.as_ref().map(map_device).transpose()
    }

    async fn list_devices(&self, user: UserId) -> Result<Vec<Device>> {
        let rows = sqlx::query(&format!(
            "SELECT {DEVICE_COLUMNS} FROM devices \
             WHERE user_id = $1 AND revoked_at IS NULL \
             ORDER BY created_at DESC, id DESC"
        ))
        .bind(user.as_uuid())
        .fetch_all(self.pool())
        .await?;
        rows.iter().map(map_device).collect()
    }

    async fn touch_device(&self, id: DeviceId) -> Result<()> {
        let result = sqlx::query("UPDATE devices SET last_seen_at = now() WHERE id = $1")
            .bind(id.as_uuid())
            .execute(self.pool())
            .await?;
        if result.rows_affected() == 0 {
            return Err(StorageError::NotFound("device"));
        }
        Ok(())
    }

    async fn revoke_device(&self, user: UserId, id: DeviceId) -> Result<bool> {
        let result = sqlx::query(
            "UPDATE devices SET revoked_at = now() \
             WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL",
        )
        .bind(id.as_uuid())
        .bind(user.as_uuid())
        .execute(self.pool())
        .await?;
        Ok(result.rows_affected() > 0)
    }
}

#[async_trait]
impl TokenRepository for crate::PgStore {
    async fn store_token(&self, new: NewAuthToken) -> Result<AuthToken> {
        let row = sqlx::query(&format!(
            "INSERT INTO auth_tokens \
                 (id, user_id, device_id, kind, token_hash, expires_at, rotated_from) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING {TOKEN_COLUMNS}"
        ))
        .bind(Uuid::new_v4())
        .bind(new.user_id.as_uuid())
        .bind(new.device_id.map(DeviceId::as_uuid))
        .bind(token_kind_to_str(new.kind))
        .bind(new.token_hash)
        .bind(new.expires_at)
        .bind(new.rotated_from)
        .fetch_one(self.pool())
        .await
        .map_err(token_write_error)?;
        map_auth_token(&row)
    }

    async fn find_token_by_hash(&self, token_hash: &[u8]) -> Result<Option<AuthToken>> {
        let row = sqlx::query(&format!(
            "SELECT {TOKEN_COLUMNS} FROM auth_tokens WHERE token_hash = $1"
        ))
        .bind(token_hash)
        .fetch_optional(self.pool())
        .await?;
        row.as_ref().map(map_auth_token).transpose()
    }

    async fn revoke_token(&self, id: Uuid) -> Result<bool> {
        let result = sqlx::query(
            "UPDATE auth_tokens SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL",
        )
        .bind(id)
        .execute(self.pool())
        .await?;
        Ok(result.rows_affected() > 0)
    }

    async fn revoke_tokens_for_device(&self, device: DeviceId) -> Result<u64> {
        let result = sqlx::query(
            "UPDATE auth_tokens SET revoked_at = now() \
             WHERE device_id = $1 AND revoked_at IS NULL",
        )
        .bind(device.as_uuid())
        .execute(self.pool())
        .await?;
        Ok(result.rows_affected())
    }

    async fn revoke_user_tokens(&self, user: UserId) -> Result<u64> {
        let result = sqlx::query(
            "UPDATE auth_tokens SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL",
        )
        .bind(user.as_uuid())
        .execute(self.pool())
        .await?;
        Ok(result.rows_affected())
    }

    async fn delete_expired_tokens(&self, now: DateTime<Utc>) -> Result<u64> {
        let result = sqlx::query("DELETE FROM auth_tokens WHERE expires_at < $1")
            .bind(now)
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected())
    }
}

#[async_trait]
impl AuthStateRepository for crate::PgStore {
    async fn put_auth_state(&self, record: AuthStateRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO auth_states (state, provider, payload_ciphertext, expires_at) \
             VALUES ($1, $2, $3, $4) \
             ON CONFLICT (state) DO UPDATE SET \
                 provider = EXCLUDED.provider, \
                 payload_ciphertext = EXCLUDED.payload_ciphertext, \
                 expires_at = EXCLUDED.expires_at, \
                 created_at = now()",
        )
        .bind(record.state)
        .bind(record.provider)
        .bind(record.payload_ciphertext)
        .bind(record.expires_at)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    async fn take_auth_state(&self, state: &str) -> Result<Option<AuthStateRecord>> {
        let row = sqlx::query(
            "DELETE FROM auth_states WHERE state = $1 \
             RETURNING state, provider, payload_ciphertext, expires_at",
        )
        .bind(state)
        .fetch_optional(self.pool())
        .await?;
        row.as_ref().map(map_auth_state).transpose()
    }

    async fn delete_expired_auth_states(&self, now: DateTime<Utc>) -> Result<u64> {
        let result = sqlx::query("DELETE FROM auth_states WHERE expires_at < $1")
            .bind(now)
            .execute(self.pool())
            .await?;
        Ok(result.rows_affected())
    }
}

fn display_name_for(new: &NewIdentity) -> String {
    [&new.display_name, &new.handle, &new.email]
        .into_iter()
        .flatten()
        .map(String::as_str)
        .map(str::trim)
        .find(|candidate| !candidate.is_empty())
        .unwrap_or(&new.subject)
        .to_string()
}

fn identity_write_error(error: sqlx::Error) -> StorageError {
    if is_unique_violation(&error) {
        StorageError::Conflict("identity is already linked to a user".to_string())
    } else {
        StorageError::Database(error)
    }
}

fn token_write_error(error: sqlx::Error) -> StorageError {
    if is_unique_violation(&error) {
        StorageError::Conflict("token hash already exists".to_string())
    } else {
        StorageError::Database(error)
    }
}

fn is_unique_violation(error: &sqlx::Error) -> bool {
    matches!(error, sqlx::Error::Database(db) if db.code().as_deref() == Some("23505"))
}

fn platform_to_str(platform: Platform) -> Result<String> {
    match serde_json::to_value(platform)? {
        serde_json::Value::String(value) => Ok(value),
        _ => Err(StorageError::InvalidData(
            "platform did not serialize to a string".to_string(),
        )),
    }
}

fn platform_from_str(value: &str) -> Result<Platform> {
    serde_json::from_value(serde_json::Value::String(value.to_owned()))
        .map_err(|error| StorageError::InvalidData(format!("unknown platform `{value}`: {error}")))
}

const fn token_kind_to_str(kind: TokenKind) -> &'static str {
    match kind {
        TokenKind::Access => "access",
        TokenKind::Refresh => "refresh",
    }
}

fn token_kind_from_str(value: &str) -> Result<TokenKind> {
    match value {
        "access" => Ok(TokenKind::Access),
        "refresh" => Ok(TokenKind::Refresh),
        other => Err(StorageError::InvalidData(format!(
            "unknown token kind `{other}`"
        ))),
    }
}

fn map_identity(row: &PgRow) -> Result<Identity> {
    Ok(Identity {
        id: row.try_get("id")?,
        user_id: UserId::from_uuid(row.try_get("user_id")?),
        provider: row.try_get("provider")?,
        subject: row.try_get("subject")?,
        handle: row.try_get("handle")?,
        email: row.try_get("email")?,
        display_name: row.try_get("display_name")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

fn map_device(row: &PgRow) -> Result<Device> {
    let platform: String = row.try_get("platform")?;
    let capabilities: serde_json::Value = row.try_get("capabilities")?;
    Ok(Device {
        id: DeviceId::from_uuid(row.try_get("id")?),
        user_id: UserId::from_uuid(row.try_get("user_id")?),
        name: row.try_get("name")?,
        platform: platform_from_str(&platform)?,
        capabilities: serde_json::from_value(capabilities)?,
        last_seen_at: row.try_get("last_seen_at")?,
        created_at: row.try_get("created_at")?,
    })
}

fn map_auth_token(row: &PgRow) -> Result<AuthToken> {
    let kind: String = row.try_get("kind")?;
    let device_id: Option<Uuid> = row.try_get("device_id")?;
    Ok(AuthToken {
        id: row.try_get("id")?,
        user_id: UserId::from_uuid(row.try_get("user_id")?),
        device_id: device_id.map(DeviceId::from_uuid),
        kind: token_kind_from_str(&kind)?,
        expires_at: row.try_get("expires_at")?,
        rotated_from: row.try_get("rotated_from")?,
        created_at: row.try_get("created_at")?,
        revoked_at: row.try_get("revoked_at")?,
    })
}

fn map_auth_state(row: &PgRow) -> Result<AuthStateRecord> {
    Ok(AuthStateRecord {
        state: row.try_get("state")?,
        provider: row.try_get("provider")?,
        payload_ciphertext: row.try_get("payload_ciphertext")?,
        expires_at: row.try_get("expires_at")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn token(expires_at: DateTime<Utc>, revoked_at: Option<DateTime<Utc>>) -> AuthToken {
        AuthToken {
            id: Uuid::new_v4(),
            user_id: UserId::from_uuid(Uuid::new_v4()),
            device_id: None,
            kind: TokenKind::Access,
            expires_at,
            rotated_from: None,
            created_at: Utc::now(),
            revoked_at,
        }
    }

    #[test]
    fn token_validity_checks_expiry() {
        let now = Utc::now();
        assert!(token(now + Duration::hours(1), None).is_valid(now));
        assert!(!token(now - Duration::seconds(1), None).is_valid(now));
        assert!(!token(now, None).is_valid(now));
    }

    #[test]
    fn token_validity_checks_revocation() {
        let now = Utc::now();
        assert!(!token(now + Duration::hours(1), Some(now)).is_valid(now));
    }

    #[test]
    fn token_kind_strings_round_trip() {
        for kind in [TokenKind::Access, TokenKind::Refresh] {
            assert_eq!(token_kind_from_str(token_kind_to_str(kind)).unwrap(), kind);
        }
        assert!(token_kind_from_str("magic").is_err());
    }

    #[test]
    fn display_name_prefers_explicit_then_handle_then_email() {
        let mut new = NewIdentity {
            provider: "oidc".into(),
            subject: "sub".into(),
            handle: Some("handle".into()),
            email: Some("user@example.com".into()),
            display_name: Some("Display".into()),
        };
        assert_eq!(display_name_for(&new), "Display");
        new.display_name = None;
        assert_eq!(display_name_for(&new), "handle");
        new.handle = None;
        assert_eq!(display_name_for(&new), "user@example.com");
        new.email = None;
        assert_eq!(display_name_for(&new), "sub");
    }
}
