// SPDX-License-Identifier: AGPL-3.0-or-later
//! Model Context Protocol client.
//!
//! Supports the two transports named by the spec: local servers speaking
//! newline-delimited JSON-RPC over a child process's stdio, and remote servers
//! using the streamable HTTP transport with either JSON or SSE responses.
//!
//! Remote servers are authenticated with the headers configured in
//! `opencode.json` (for example `Authorization: Bearer …`). OAuth discovery is
//! deliberately not implemented; deployments that need OAuth must supply a
//! valid token through the configured headers.
//!
//! ```no_run
//! # async fn example(configs: Vec<smutje_mcp::McpServerConfig>) {
//! let connections = smutje_mcp::connect_all(configs).await;
//! for error in connections.errors {
//!     eprintln!("MCP server unavailable: {error}");
//! }
//! # }
//! ```

#![forbid(unsafe_code)]

mod adapter;
mod client;
mod config;
mod error;
pub mod jsonrpc;
pub mod sse;
mod transport;

pub use adapter::{McpToolAdapter, register_mcp_tools};
pub use client::{McpClient, McpConnections, McpTool, McpToolResult, connect_all};
pub use config::{McpServerConfig, McpTransportConfig};
pub use error::McpError;
