// SPDX-License-Identifier: AGPL-3.0-or-later
//! HTTP error mapping.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use smutje_protocol::ErrorResponse;
use smutje_storage::StorageError;

/// Errors that can be returned from an API handler.
#[derive(Debug)]
pub enum ApiError {
    /// The addressed resource does not exist.
    NotFound(&'static str),
    /// The request was malformed or failed validation.
    BadRequest(String),
    /// The caller is not authenticated.
    Unauthorized,
    /// The requested feature is not configured on this server.
    Unavailable(String),
    /// The request conflicts with the current resource state.
    Conflict(String),
    /// The session has no running turn to cancel or act on.
    NoRunningTurn,
    /// An unexpected server-side failure. Details are logged, never returned.
    Internal(anyhow::Error),
}

impl ApiError {
    /// Creates an internal error from anything convertible into [`anyhow::Error`].
    pub fn internal(error: impl Into<anyhow::Error>) -> Self {
        Self::Internal(error.into())
    }
}

impl From<StorageError> for ApiError {
    fn from(error: StorageError) -> Self {
        match error {
            StorageError::NotFound(what) => Self::NotFound(what),
            other => Self::Internal(other.into()),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = match self {
            Self::NotFound(what) => (
                StatusCode::NOT_FOUND,
                "not_found".to_string(),
                format!("{what} not found"),
            ),
            Self::BadRequest(message) => {
                (StatusCode::BAD_REQUEST, "bad_request".to_string(), message)
            }
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "unauthorized".to_string(),
                "missing or invalid bearer token".to_string(),
            ),
            Self::Unavailable(message) => (
                StatusCode::SERVICE_UNAVAILABLE,
                "unavailable".to_string(),
                message,
            ),
            Self::Conflict(message) => (StatusCode::CONFLICT, "conflict".to_string(), message),
            Self::NoRunningTurn => (
                StatusCode::CONFLICT,
                "no_turn".to_string(),
                "no agent turn is running for this session".to_string(),
            ),
            Self::Internal(error) => {
                tracing::error!(error = ?error, "request failed");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal".to_string(),
                    "internal server error".to_string(),
                )
            }
        };
        (status, Json(ErrorResponse::new(code, message))).into_response()
    }
}
