// SPDX-License-Identifier: AGPL-3.0-or-later
//! Error type shared by every authentication flow.

/// Errors returned while configuring or running an authentication flow.
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    /// The configuration could not be read or is internally inconsistent.
    #[error("configuration error: {0}")]
    Config(String),
    /// No provider with the requested id is configured.
    #[error("unknown authentication provider: {0}")]
    UnknownProvider(String),
    /// The caller-supplied state or another input is invalid.
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    /// An HTTP request could not be performed.
    #[error("HTTP request failed: {0}")]
    Http(String),
    /// A server returned a response that does not match the expected shape.
    #[error("invalid server response: {0}")]
    InvalidResponse(String),
    /// An authorization server reported an OAuth error.
    #[error("OAuth error: {0}")]
    OAuth(String),
    /// A URL was rejected because it is not HTTPS (and not localhost).
    #[error("insecure URL rejected: {0}")]
    InsecureUrl(String),
    /// The identity does not match the configured allowlist.
    #[error("identity is not allowed by the allowlist")]
    NotAllowed,
    /// A DPoP key or proof could not be created or parsed.
    #[error("DPoP error: {0}")]
    Dpop(String),
    /// The `iss` value does not match the issuer captured when the flow started.
    #[error("issuer mismatch: expected {expected}, got {actual}")]
    IssuerMismatch {
        /// Issuer stored in the login state.
        expected: String,
        /// Issuer echoed by the authorization server.
        actual: String,
    },
    /// A file could not be read.
    #[error("I/O error: {0}")]
    Io(String),
}
