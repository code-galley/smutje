// SPDX-License-Identifier: AGPL-3.0-or-later
//! Authentication and account DTOs.

use serde::{Deserialize, Serialize};

use crate::{
    ids::UserId,
    model::{Device, Platform, User},
};

/// Client-supplied device information sent when starting a login.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    /// Human readable device name.
    pub name: String,
    /// Platform.
    #[serde(default)]
    pub platform: Platform,
    /// What the device can do.
    #[serde(default)]
    pub capabilities: crate::model::DeviceCapabilities,
}

impl Default for DeviceInfo {
    fn default() -> Self {
        Self {
            name: "API client".to_string(),
            platform: Platform::Unknown,
            capabilities: crate::model::DeviceCapabilities::controller_only(),
        }
    }
}

/// Request body for `POST /api/v1/auth/atproto/start`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AtProtoLoginStartRequest {
    /// Handle or DID.
    pub handle: String,
    /// Device information.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceInfo>,
    /// Web app URL to redirect to after login with a one-time code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_redirect: Option<String>,
}

/// Request body for OIDC login and link starts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OidcLoginStartRequest {
    /// Device information.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<DeviceInfo>,
    /// Web app URL to redirect to after login with a one-time code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_redirect: Option<String>,
}

/// Response of a login/link start endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginStartResponse {
    /// URL the user (or test harness) must visit.
    pub authorization_url: String,
    /// Opaque state value echoed back to the callback.
    pub state: String,
}

/// One linked identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityInfo {
    /// Provider id (`atproto` or an OIDC/GitHub provider id).
    pub provider: String,
    /// Stable subject (DID, OIDC sub, GitHub id).
    pub subject: String,
    /// Handle or username.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    /// Email.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// Display name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
}

/// Successful login/link/refresh result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthSessionResponse {
    /// Account.
    pub user: User,
    /// Linked identities.
    #[serde(default)]
    pub identities: Vec<IdentityInfo>,
    /// Device bound to this session.
    pub device: Device,
    /// Opaque access token for the API.
    pub access_token: String,
    /// Opaque refresh token.
    pub refresh_token: String,
    /// Access-token lifetime in seconds.
    pub expires_in: u64,
    /// Refresh-token lifetime in seconds.
    pub refresh_expires_in: u64,
}

/// Request body for `POST /api/v1/auth/refresh`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefreshTokenRequest {
    /// Refresh token to rotate.
    pub refresh_token: String,
}

/// Response of `GET /api/v1/auth/me`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeResponse {
    /// Account.
    pub user: User,
    /// Linked identities.
    pub identities: Vec<IdentityInfo>,
    /// Active devices.
    pub devices: Vec<Device>,
}

/// Wrapper for device lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceList {
    /// Active devices.
    pub items: Vec<Device>,
}

/// Request body for `POST /api/v1/auth/exchange`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthExchangeRequest {
    /// One-time code appended to the app redirect URL.
    pub code: String,
}

/// Response of `GET /api/v1/auth/providers`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginProviderList {
    /// Configured providers.
    pub items: Vec<LoginProviderInfo>,
}

/// One configured login provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoginProviderInfo {
    /// Provider id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Kind: `oidc`, `github`, or `atproto`.
    pub kind: String,
}

/// Minimal response used by the AT Proto client metadata endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OAuthClientMetadata {
    /// Public client id (URL).
    pub client_id: String,
    /// Human readable client name.
    pub client_name: String,
    /// Allowed redirect URIs.
    pub redirect_uris: Vec<String>,
    /// Grant types.
    pub grant_types: Vec<String>,
    /// Response types.
    pub response_types: Vec<String>,
    /// Scopes.
    pub scope: String,
    /// Whether access tokens are DPoP-bound.
    pub dpop_bound_access_tokens: bool,
    /// Token endpoint authentication method.
    pub token_endpoint_auth_method: String,
    /// Application type.
    pub application_type: String,
}

/// Convenience conversion for identity rows.
#[must_use]
pub fn identity_info(
    provider: impl Into<String>,
    subject: impl Into<String>,
    handle: Option<String>,
    email: Option<String>,
    display_name: Option<String>,
) -> IdentityInfo {
    IdentityInfo {
        provider: provider.into(),
        subject: subject.into(),
        handle,
        email,
        display_name,
    }
}

/// Marker for a user id returned by auth endpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthenticatedUser {
    /// The user id.
    pub user_id: UserId,
}
