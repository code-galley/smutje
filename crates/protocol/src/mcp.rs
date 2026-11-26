// SPDX-License-Identifier: AGPL-3.0-or-later
//! MCP server status, as reported to controllers.
//!
//! The server owns the connections: it reads `opencode.json`'s `mcp` object,
//! starts the enabled servers per project and caches them with the project's
//! tooling. These types are that cache's public face — what a controller needs
//! to say which servers exist, which are actually connected, how many tools
//! each offers, and why one did not start.

use serde::{Deserialize, Serialize};

/// How the server reaches an MCP server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpTransport {
    /// A child process speaking newline-delimited JSON-RPC over stdio.
    Stdio,
    /// A streamable HTTP endpoint.
    Http,
}

impl McpTransport {
    /// The word a controller prints.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Stdio => "stdio",
            Self::Http => "http",
        }
    }
}

/// What the server knows about one configured MCP server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpServerState {
    /// Connected and its tools are registered for turns.
    Connected,
    /// Configured and enabled, but the connection failed.
    Failed,
    /// Turned off in configuration; the server never tried.
    Disabled,
}

impl McpServerState {
    /// The word a controller prints.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Connected => "connected",
            Self::Failed => "failed",
            Self::Disabled => "disabled",
        }
    }
}

/// One MCP server the project's configuration names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerSummary {
    /// Configured name, which also namespaces its tools.
    pub name: String,
    /// How the server is reached.
    pub transport: McpTransport,
    /// Whether configuration enables it.
    pub enabled: bool,
    /// What the server knows: connected, failed or disabled.
    pub state: McpServerState,
    /// Number of tools the server advertised. Zero unless connected.
    pub tools: u32,
    /// The failure, verbatim, when `state` is [`McpServerState::Failed`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Response body for `GET /api/v1/projects/{id}/mcp`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerList {
    /// Configured servers, in configuration order.
    pub items: Vec<McpServerSummary>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_server_list_round_trips() {
        let list = McpServerList {
            items: vec![
                McpServerSummary {
                    name: "files".into(),
                    transport: McpTransport::Stdio,
                    enabled: true,
                    state: McpServerState::Connected,
                    tools: 7,
                    error: None,
                },
                McpServerSummary {
                    name: "search".into(),
                    transport: McpTransport::Http,
                    enabled: true,
                    state: McpServerState::Failed,
                    tools: 0,
                    error: Some("connection refused".into()),
                },
                McpServerSummary {
                    name: "off".into(),
                    transport: McpTransport::Stdio,
                    enabled: false,
                    state: McpServerState::Disabled,
                    tools: 0,
                    error: None,
                },
            ],
        };
        let json = serde_json::to_string(&list).unwrap();
        assert!(json.contains("\"stdio\"") && json.contains("\"failed\""));
        assert!(
            !json.contains("\"error\":null"),
            "an absent failure is omitted, not null"
        );
        let back: McpServerList = serde_json::from_str(&json).unwrap();
        assert_eq!(back, list);
        assert_eq!(McpServerState::Connected.label(), "connected");
        assert_eq!(McpTransport::Http.label(), "http");
    }
}
