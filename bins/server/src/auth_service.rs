// SPDX-License-Identifier: AGPL-3.0-or-later
//! Token issuance, device sessions, and login-state persistence.

use std::{sync::Arc, time::Duration};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Duration as ChronoDuration, Utc};
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use smutje_auth::{AtProtoSession, LoginState};
use smutje_protocol::{
    AuthSessionResponse, Device, DeviceId, DeviceInfo, IdentityInfo, MeResponse, User, UserId,
};
use smutje_storage::{
    AuthStateRecord, AuthStateRepository, DeviceRepository, Identity, IdentityRepository,
    NewAuthToken, NewDevice, NewIdentity, PgStore, ProjectRepository, SecretCipher, StorageError,
    StoredAtProtoSession, TokenKind, TokenRepository, UserRepository,
};
use uuid::Uuid;

use crate::config::Settings;

/// Request-scoped authentication context.
#[derive(Clone, Debug)]
pub struct AuthContext {
    /// Authenticated user.
    pub user: Arc<User>,
    /// Device bound to the token, when the token came from a login.
    pub device: Option<Device>,
    /// Token row id, for logout/attribution.
    pub token_id: Option<Uuid>,
}

/// Freshly issued token pair.
#[derive(Debug, Clone)]
pub struct IssuedTokens {
    /// Access token.
    pub access_token: String,
    /// Rotating refresh token.
    pub refresh_token: String,
    /// Access lifetime in seconds.
    pub expires_in: u64,
    /// Refresh lifetime in seconds.
    pub refresh_expires_in: u64,
}

/// The secret half of a stored AT Protocol session (encrypted at rest).
#[derive(Debug, Serialize, Deserialize)]
struct AtProtoSecrets {
    access_token: String,
    refresh_token: String,
    /// Base64 (URL-safe, unpadded) serialized DPoP private key.
    dpop_private: String,
}

/// Decrypted login state plus server-only bookkeeping.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredLoginState {
    /// Protocol state from the auth crate.
    pub login: LoginState,
    /// When set, the callback links the identity to this user instead of
    /// creating or finding an account.
    pub link_user: Option<UserId>,
    /// Device information supplied at start.
    pub device: DeviceInfo,
    /// Web app URL to receive a one-time login code, when set.
    pub app_redirect: Option<String>,
}

/// Server authentication service.
#[derive(Clone)]
pub struct AuthService {
    store: Arc<PgStore>,
    cipher: Arc<SecretCipher>,
    access_ttl: Duration,
    refresh_ttl: Duration,
    state_ttl: Duration,
}

impl AuthService {
    /// Builds the service from server settings.
    #[must_use]
    pub fn new(store: Arc<PgStore>, cipher: Arc<SecretCipher>, settings: &Settings) -> Self {
        Self {
            store,
            cipher,
            access_ttl: settings.access_token_ttl,
            refresh_ttl: settings.refresh_token_ttl,
            state_ttl: settings.auth_state_ttl,
        }
    }

    /// Creates a device for a login.
    pub async fn create_device(
        &self,
        user: UserId,
        info: &DeviceInfo,
    ) -> Result<Device, StorageError> {
        self.store
            .create_device(
                user,
                NewDevice {
                    name: info.name.clone(),
                    platform: info.platform,
                    capabilities: info.capabilities,
                },
            )
            .await
    }

    /// Issues an access/refresh pair bound to a device.
    pub async fn issue_session(
        &self,
        user: UserId,
        device: DeviceId,
        rotated_from: Option<Uuid>,
    ) -> Result<IssuedTokens, StorageError> {
        let now = Utc::now();
        let access_token = generate_token();
        let refresh_token = generate_token();
        let access_expires = now + ChronoDuration::seconds(self.access_ttl.as_secs() as i64);
        let refresh_expires = now + ChronoDuration::seconds(self.refresh_ttl.as_secs() as i64);

        self.store
            .store_token(NewAuthToken {
                user_id: user,
                device_id: Some(device),
                kind: TokenKind::Access,
                token_hash: hash_token(&access_token),
                expires_at: access_expires,
                rotated_from: None,
            })
            .await?;
        self.store
            .store_token(NewAuthToken {
                user_id: user,
                device_id: Some(device),
                kind: TokenKind::Refresh,
                token_hash: hash_token(&refresh_token),
                expires_at: refresh_expires,
                rotated_from,
            })
            .await?;

        Ok(IssuedTokens {
            access_token,
            refresh_token,
            expires_in: self.access_ttl.as_secs(),
            refresh_expires_in: self.refresh_ttl.as_secs(),
        })
    }

    /// Persists an AT Protocol PDS session (encrypted) so it can be refreshed.
    pub async fn save_atproto_session(
        &self,
        user: UserId,
        session: &AtProtoSession,
    ) -> Result<(), StorageError> {
        let secrets = AtProtoSecrets {
            access_token: session.access_token.clone(),
            refresh_token: session.refresh_token.clone(),
            dpop_private: URL_SAFE_NO_PAD.encode(&session.dpop_private),
        };
        let secrets = serde_json::to_string(&secrets).map_err(|error| {
            StorageError::Crypto(format!("could not serialize AT Protocol session: {error}"))
        })?;
        let expires_at = session
            .expires_in
            .map(|seconds| Utc::now() + ChronoDuration::seconds(seconds as i64));
        self.store
            .save_atproto_session(
                user,
                &StoredAtProtoSession {
                    secrets,
                    token_endpoint: session.token_endpoint.clone(),
                    client_id: session.client_id.clone(),
                    pds_url: session.pds_url.clone(),
                    scope: session.scope.clone(),
                    expires_at,
                },
                &self.cipher,
            )
            .await
    }

    /// Resolves an access token to a context, touching the device.
    pub async fn authenticate(&self, token: &str) -> Option<AuthContext> {
        let hash = hash_token(token);
        let row = self.store.find_token_by_hash(&hash).await.ok().flatten()?;
        if row.kind != TokenKind::Access || !row.is_valid(Utc::now()) {
            return None;
        }
        let user = self.store.get_user(row.user_id).await.ok().flatten()?;
        let device = match row.device_id {
            Some(device_id) => self.store.get_device(device_id).await.ok().flatten(),
            None => None,
        };
        if let Some(device) = &device {
            let _ = self.store.touch_device(device.id).await;
        }
        Some(AuthContext {
            user: Arc::new(user),
            device,
            token_id: Some(row.id),
        })
    }

    /// Rotates a refresh token and returns a new pair plus its binding.
    pub async fn refresh(
        &self,
        token: &str,
    ) -> Result<(IssuedTokens, UserId, DeviceId), AuthError> {
        let hash = hash_token(token);
        let row = self
            .store
            .find_token_by_hash(&hash)
            .await
            .map_err(AuthError::Storage)?
            .ok_or(AuthError::InvalidToken)?;
        if row.kind != TokenKind::Refresh || !row.is_valid(Utc::now()) {
            return Err(AuthError::InvalidToken);
        }
        self.store
            .revoke_token(row.id)
            .await
            .map_err(AuthError::Storage)?;
        let device = row.device_id.ok_or(AuthError::InvalidToken)?;
        let tokens = self
            .issue_session(row.user_id, device, Some(row.id))
            .await
            .map_err(AuthError::Storage)?;
        Ok((tokens, row.user_id, device))
    }

    /// Loads a user by id.
    pub async fn user(&self, id: UserId) -> Result<Option<User>, StorageError> {
        self.store.get_user(id).await
    }

    /// Loads a device by id.
    pub async fn device(&self, id: DeviceId) -> Result<Option<Device>, StorageError> {
        self.store.get_device(id).await
    }

    /// Revokes the access token used for a request.
    pub async fn logout(&self, token: &str) {
        let hash = hash_token(token);
        if let Ok(Some(row)) = self.store.find_token_by_hash(&hash).await {
            let _ = self.store.revoke_token(row.id).await;
        }
    }

    /// Stores encrypted login state for a start request.
    pub async fn store_login_state(
        &self,
        state: &str,
        provider: &str,
        value: &StoredLoginState,
    ) -> Result<(), AuthError> {
        let json =
            serde_json::to_vec(value).map_err(|error| AuthError::Internal(error.to_string()))?;
        let blob = self
            .cipher
            .encrypt(&String::from_utf8_lossy(&json))
            .map_err(|error| AuthError::Internal(error.to_string()))?;
        let payload = URL_SAFE_NO_PAD.encode(blob);
        let expires_at = Utc::now() + ChronoDuration::seconds(self.state_ttl.as_secs() as i64);
        self.store
            .put_auth_state(AuthStateRecord {
                state: state.to_string(),
                provider: provider.to_string(),
                payload_ciphertext: payload,
                expires_at,
            })
            .await
            .map_err(AuthError::Storage)?;
        let _ = self.store.delete_expired_auth_states(Utc::now()).await;
        Ok(())
    }

    /// Removes and decrypts single-use login state.
    pub async fn take_login_state(
        &self,
        state: &str,
    ) -> Result<Option<StoredLoginState>, AuthError> {
        let Some(record) = self
            .store
            .take_auth_state(state)
            .await
            .map_err(AuthError::Storage)?
        else {
            return Ok(None);
        };
        if record.expires_at < Utc::now() {
            return Ok(None);
        }
        let blob = URL_SAFE_NO_PAD
            .decode(record.payload_ciphertext)
            .map_err(|error| AuthError::Internal(error.to_string()))?;
        let json = self
            .cipher
            .decrypt(&blob)
            .map_err(|error| AuthError::Internal(error.to_string()))?;
        serde_json::from_str(&json)
            .map(Some)
            .map_err(|error| AuthError::Internal(error.to_string()))
    }

    /// Stores a completed session behind a one-time exchange code.
    pub async fn store_exchange(&self, session: &AuthSessionResponse) -> Result<String, AuthError> {
        let code = generate_token();
        let json =
            serde_json::to_vec(session).map_err(|error| AuthError::Internal(error.to_string()))?;
        let blob = self
            .cipher
            .encrypt(&String::from_utf8_lossy(&json))
            .map_err(|error| AuthError::Internal(error.to_string()))?;
        let payload = URL_SAFE_NO_PAD.encode(blob);
        let expires_at = Utc::now() + ChronoDuration::seconds(120);
        self.store
            .put_auth_state(AuthStateRecord {
                state: code.clone(),
                provider: "exchange".to_string(),
                payload_ciphertext: payload,
                expires_at,
            })
            .await
            .map_err(AuthError::Storage)?;
        Ok(code)
    }

    /// Redeems a one-time login code.
    pub async fn take_exchange(
        &self,
        code: &str,
    ) -> Result<Option<AuthSessionResponse>, AuthError> {
        let Some(record) = self
            .store
            .take_auth_state(code)
            .await
            .map_err(AuthError::Storage)?
        else {
            return Ok(None);
        };
        if record.provider != "exchange" || record.expires_at < Utc::now() {
            return Ok(None);
        }
        let blob = URL_SAFE_NO_PAD
            .decode(record.payload_ciphertext)
            .map_err(|error| AuthError::Internal(error.to_string()))?;
        let json = self
            .cipher
            .decrypt(&blob)
            .map_err(|error| AuthError::Internal(error.to_string()))?;
        serde_json::from_str(&json)
            .map(Some)
            .map_err(|error| AuthError::Internal(error.to_string()))
    }

    /// Builds the login/refresh response.
    pub async fn session_response(
        &self,
        user: &User,
        device: Device,
        tokens: IssuedTokens,
    ) -> Result<AuthSessionResponse, StorageError> {
        let identities = self
            .store
            .list_identities(user.id)
            .await?
            .into_iter()
            .map(identity_to_wire)
            .collect();
        Ok(AuthSessionResponse {
            user: user.clone(),
            identities,
            device,
            access_token: tokens.access_token,
            refresh_token: tokens.refresh_token,
            expires_in: tokens.expires_in,
            refresh_expires_in: tokens.refresh_expires_in,
        })
    }

    /// Loads `/auth/me` data.
    pub async fn me(&self, context: &AuthContext) -> Result<MeResponse, StorageError> {
        Ok(MeResponse {
            user: (*context.user).clone(),
            identities: self
                .store
                .list_identities(context.user.id)
                .await?
                .into_iter()
                .map(identity_to_wire)
                .collect(),
            devices: self.store.list_devices(context.user.id).await?,
        })
    }

    /// Lists a user's active devices.
    pub async fn devices(&self, user: UserId) -> Result<Vec<Device>, StorageError> {
        self.store.list_devices(user).await
    }

    /// Revokes a device and every token bound to it.
    pub async fn revoke_device(
        &self,
        user: UserId,
        device: DeviceId,
    ) -> Result<bool, StorageError> {
        let revoked = self.store.revoke_device(user, device).await?;
        if revoked {
            let _ = self.store.revoke_tokens_for_device(device).await?;
        }
        Ok(revoked)
    }

    /// Finds or creates the account for an identity.
    pub async fn resolve_identity(
        &self,
        identity: &smutje_auth::Identity,
        link_user: Option<UserId>,
    ) -> Result<User, AuthError> {
        let new = NewIdentity {
            provider: identity.provider.clone(),
            subject: identity.subject.clone(),
            handle: identity.handle.clone(),
            email: identity.email.clone(),
            display_name: identity.display_name.clone(),
        };

        if let Some(target) = link_user {
            let existing = self
                .store
                .find_identity(&identity.provider, &identity.subject)
                .await
                .map_err(AuthError::Storage)?;
            if let Some(existing) = existing {
                if existing.user_id == target {
                    return self
                        .store
                        .get_user(target)
                        .await
                        .map_err(AuthError::Storage)?
                        .ok_or(AuthError::InvalidToken);
                }
                return self.merge_identity(existing, target).await;
            }
            let _ = self
                .store
                .link_identity(target, new)
                .await
                .map_err(AuthError::Storage)?;
            return self
                .store
                .get_user(target)
                .await
                .map_err(AuthError::Storage)?
                .ok_or(AuthError::InvalidToken);
        }

        if let Some(existing) = self
            .store
            .find_identity(&identity.provider, &identity.subject)
            .await
            .map_err(AuthError::Storage)?
        {
            return self
                .store
                .get_user(existing.user_id)
                .await
                .map_err(AuthError::Storage)?
                .ok_or(AuthError::InvalidToken);
        }

        let (user, _) = self
            .store
            .create_user_with_identity(new)
            .await
            .map_err(AuthError::Storage)?;
        Ok(user)
    }

    /// Merges a one-identity, project-less account into the target account.
    async fn merge_identity(&self, existing: Identity, target: UserId) -> Result<User, AuthError> {
        let source = existing.user_id;
        let source_identities = self
            .store
            .list_identities(source)
            .await
            .map_err(AuthError::Storage)?;
        let projects = self
            .store
            .list_projects(source)
            .await
            .map_err(AuthError::Storage)?;
        if source_identities.len() != 1 || !projects.is_empty() {
            return Err(AuthError::Conflict(
                "identity already belongs to an account with data".to_string(),
            ));
        }
        self.store
            .reassign_identity(existing.id, target)
            .await
            .map_err(AuthError::Storage)?;
        let _ = self.store.delete_user_if_orphan(source).await;
        self.store
            .get_user(target)
            .await
            .map_err(AuthError::Storage)?
            .ok_or(AuthError::InvalidToken)
    }
}

fn identity_to_wire(identity: Identity) -> IdentityInfo {
    IdentityInfo {
        provider: identity.provider,
        subject: identity.subject,
        handle: identity.handle,
        email: identity.email,
        display_name: identity.display_name,
    }
}

fn generate_token() -> String {
    let mut bytes = [0_u8; 32];
    let mut rng = OsRng;
    rng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// Authentication failures.
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    /// Storage failure.
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    /// Token missing, expired, revoked, or of the wrong kind.
    #[error("invalid or expired token")]
    InvalidToken,
    /// Identity belongs to an account that cannot be merged.
    #[error("account conflict: {0}")]
    Conflict(String),
    /// Unexpected server-side failure.
    #[error("internal auth error: {0}")]
    Internal(String),
}
