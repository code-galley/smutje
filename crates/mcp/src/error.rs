// SPDX-License-Identifier: AGPL-3.0-or-later
//! Errors raised by the MCP client.

use std::time::Duration;

/// Errors raised while configuring, connecting to, or talking to an MCP server.
#[derive(Debug, thiserror::Error)]
pub enum McpError {
    /// The server entry in configuration is malformed.
    #[error("invalid MCP config for server `{server}`: {message}")]
    Config {
        /// Configured server name.
        server: String,
        /// What is wrong with the entry.
        message: String,
    },

    /// The local server process could not be started.
    #[error("failed to spawn MCP server `{server}`: {source}")]
    Spawn {
        /// Configured server name.
        server: String,
        /// Error returned by the operating system.
        #[source]
        source: std::io::Error,
    },

    /// A local transport read or write failed.
    #[error("MCP server `{server}` transport error: {message}")]
    Transport {
        /// Configured server name.
        server: String,
        /// Human-readable description of the failure.
        message: String,
    },

    /// The remote server returned a non-success HTTP status.
    #[error("MCP server returned HTTP {status}: {body}")]
    Http {
        /// HTTP status code.
        status: u16,
        /// Truncated response body.
        body: String,
    },

    /// Reading or writing a local process pipe failed.
    #[error("MCP server I/O failed: {0}")]
    Io(#[from] std::io::Error),

    /// A JSON document was malformed.
    #[error("MCP JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// The server answered a request with a JSON-RPC error object.
    #[error("MCP server `{server}` returned error {code}: {message}")]
    Rpc {
        /// Configured server name.
        server: String,
        /// JSON-RPC error code.
        code: i64,
        /// JSON-RPC error message.
        message: String,
    },

    /// A request did not receive a response in time.
    #[error("MCP request {id} timed out after {timeout:?}")]
    Timeout {
        /// JSON-RPC request id.
        id: i64,
        /// How long the client waited.
        timeout: Duration,
    },

    /// The transport closed before a response arrived.
    #[error("MCP server `{server}` closed the connection")]
    Closed {
        /// Configured server name.
        server: String,
    },
}
