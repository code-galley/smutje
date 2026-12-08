// SPDX-License-Identifier: AGPL-3.0-or-later
//! AT Protocol and OpenID Connect authentication.
//!
//! The crate implements the browser-facing halves of the login flows:
//! authorization-url construction (PKCE, nonce, PAR), authorization-code
//! exchange, DPoP-bound AT Protocol sessions, and the optional login allowlist.
//! Persisting sessions, users, and device tokens belongs to the server/storage
//! layers; this crate only turns an OAuth callback into an [`Identity`].

mod atproto;
mod config;
mod dpop;
mod error;
mod oidc;
mod util;

pub use atproto::{AtProtoLogin, AtProtoSession};
pub use config::{
    Allowlist, AtProtoConfig, AuthConfig, Identity, OidcProviderConfig, ProviderKind,
    ProviderSummary,
};
pub use dpop::DpopKey;
pub use error::AuthError;
pub use oidc::{AuthClient, AuthorizationStart, LoginState};
pub use util::{pkce_pair, random_state, sha256_base64url};
