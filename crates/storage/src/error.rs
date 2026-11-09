// SPDX-License-Identifier: AGPL-3.0-or-later
//! Storage error type.

use thiserror::Error;

/// Errors returned by the storage layer.
#[derive(Debug, Error)]
pub enum StorageError {
    /// The database rejected or failed a query.
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    /// Migrations failed to run.
    #[error("migration error: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),

    /// A secret could not be encrypted or decrypted.
    #[error("crypto error: {0}")]
    Crypto(String),

    /// A value could not be encoded to or decoded from JSON.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    /// A required row does not exist.
    #[error("{0} not found")]
    NotFound(&'static str),

    /// A uniqueness or state conflict, for example an identity already linked
    /// to a different user.
    #[error("conflict: {0}")]
    Conflict(String),

    /// Stored data violated an invariant.
    #[error("invalid stored data: {0}")]
    InvalidData(String),
}

/// Convenience alias for storage results.
pub type Result<T> = std::result::Result<T, StorageError>;
