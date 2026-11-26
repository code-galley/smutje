// SPDX-License-Identifier: AGPL-3.0-or-later
//! MCP client: handshake, tool discovery, tool calls, and connection fan-out.

use std::{sync::Arc, time::Duration};

use serde_json::{Value, json};

use crate::{
    config::{McpServerConfig, McpTransportConfig},
    error::McpError,
    transport::{Backend, HttpBackend, StdioBackend},
};

/// A tool advertised by an MCP server.
#[derive(Debug, Clone, PartialEq)]
pub struct McpTool {
    /// Server that owns the tool.
    pub server: String,
    /// Original tool name, as used in `tools/call`.
    pub name: String,
    /// Description shown to the model.
    pub description: String,
    /// JSON schema of the tool's input object.
    pub input_schema: Value,
}

impl McpTool {
    /// Name used in Smutje's tool registry.
    ///
    /// `mcp__{server}__{tool}` with both components reduced to lowercase
    /// `[a-z0-9_]`; every other character becomes `_`. Namespacing prevents an
    /// MCP tool from shadowing a built-in tool with the same name.
    #[must_use]
    pub fn namespaced_name(&self) -> String {
        format!(
            "mcp__{}__{}",
            sanitize_name(&self.server),
            sanitize_name(&self.name)
        )
    }
}

fn sanitize_name(component: &str) -> String {
    component
        .chars()
        .map(|character| {
            let lowered = character.to_ascii_lowercase();
            if lowered.is_ascii_lowercase() || lowered.is_ascii_digit() || lowered == '_' {
                lowered
            } else {
                '_'
            }
        })
        .collect()
}

/// The result of a `tools/call` request.
#[derive(Debug, Clone, PartialEq)]
pub struct McpToolResult {
    /// Text blocks joined with `\n`; non-text blocks are JSON-encoded.
    pub content: String,
    /// Whether the server reported a tool-level failure.
    pub is_error: bool,
    /// Optional structured result for controllers.
    pub structured: Option<Value>,
}

/// A connected MCP server.
pub struct McpClient {
    name: String,
    tools: Vec<McpTool>,
    backend: Backend,
    request_timeout: Duration,
}

impl std::fmt::Debug for McpClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpClient")
            .field("name", &self.name)
            .field("tools", &self.tools.len())
            .finish_non_exhaustive()
    }
}

impl McpClient {
    /// Connects to a server, performs the `initialize` handshake, and lists
    /// every tool.
    pub async fn connect(config: McpServerConfig) -> Result<Arc<Self>, McpError> {
        let McpServerConfig {
            name,
            enabled: _,
            transport,
            request_timeout,
            startup_timeout,
        } = config;

        let backend = match transport {
            McpTransportConfig::Local {
                command,
                environment,
                cwd,
            } => Backend::Stdio(StdioBackend::spawn(&name, command, environment, cwd).await?),
            McpTransportConfig::Remote { url, headers } => {
                Backend::Http(HttpBackend::new(&name, url, headers)?)
            }
        };

        let tools = handshake(&backend, &name, request_timeout, startup_timeout).await?;

        Ok(Arc::new(Self {
            name,
            tools,
            backend,
            request_timeout,
        }))
    }

    /// Configured server name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Snapshot of the tools advertised when the client connected.
    #[must_use]
    pub fn tools(&self) -> Vec<McpTool> {
        self.tools.clone()
    }

    /// Calls `name` with `arguments` on this server.
    pub async fn call_tool(&self, name: &str, arguments: Value) -> Result<McpToolResult, McpError> {
        let params = json!({"name": name, "arguments": arguments});
        let result = self
            .backend
            .request(&self.name, "tools/call", params, self.request_timeout)
            .await?;
        Ok(parse_tool_result(result))
    }

    /// Test-only client with a detached HTTP backend, used to check adapter
    /// metadata without opening a socket.
    #[cfg(test)]
    pub(crate) fn for_test(name: &str, tools: Vec<McpTool>) -> Arc<Self> {
        let backend = Backend::Http(
            HttpBackend::new(name, "http://127.0.0.1:1".to_owned(), Default::default())
                .expect("test HTTP backend"),
        );
        Arc::new(Self {
            name: name.to_owned(),
            tools,
            backend,
            request_timeout: Duration::from_millis(50),
        })
    }
}

/// Result of connecting to every enabled server.
#[derive(Debug, Default)]
pub struct McpConnections {
    /// Successfully connected clients.
    pub clients: Vec<Arc<McpClient>>,
    /// One human-readable message per server that failed to connect.
    pub errors: Vec<String>,
    /// Structured failures as `(server name, message)`, populated beside
    /// [`Self::errors`] so callers can report per server without parsing the
    /// formatted strings.
    pub failures: Vec<(String, String)>,
}

/// Connects to every enabled server, collecting failures instead of aborting.
pub async fn connect_all(configs: Vec<McpServerConfig>) -> McpConnections {
    let mut connections = McpConnections::default();

    for config in configs {
        if !config.enabled {
            tracing::debug!(server = %config.name, "skipping disabled MCP server");
            continue;
        }
        let name = config.name.clone();
        match McpClient::connect(config).await {
            Ok(client) => {
                tracing::info!(
                    server = %name,
                    tools = client.tools().len(),
                    "connected MCP server"
                );
                connections.clients.push(client);
            }
            Err(error) => {
                tracing::warn!(server = %name, %error, "failed to connect MCP server");
                connections.errors.push(format!("{name}: {error}"));
                connections.failures.push((name, error.to_string()));
            }
        }
    }

    connections
}

async fn handshake(
    backend: &Backend,
    server: &str,
    request_timeout: Duration,
    startup_timeout: Duration,
) -> Result<Vec<McpTool>, McpError> {
    let params = json!({
        "protocolVersion": "2024-11-05",
        "capabilities": {},
        "clientInfo": {
            "name": "smutje",
            "version": env!("CARGO_PKG_VERSION"),
        }
    });
    // Any protocol version the server returns is accepted; the client only
    // relies on the tool primitives present since the first revision.
    backend
        .request(server, "initialize", params, startup_timeout)
        .await?;
    backend
        .notify(
            server,
            "notifications/initialized",
            json!({}),
            request_timeout,
        )
        .await?;

    let mut tools = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let params = match &cursor {
            Some(cursor) => json!({ "cursor": cursor }),
            None => json!({}),
        };
        let result = backend
            .request(server, "tools/list", params, request_timeout)
            .await?;

        if let Some(list) = result.get("tools").and_then(Value::as_array) {
            for item in list {
                tools.push(parse_tool(server, item)?);
            }
        }

        match result.get("nextCursor").and_then(Value::as_str) {
            Some(next) => cursor = Some(next.to_owned()),
            None => break,
        }
    }

    Ok(tools)
}

fn parse_tool(server: &str, value: &Value) -> Result<McpTool, McpError> {
    let object = value.as_object().ok_or_else(|| McpError::Transport {
        server: server.to_owned(),
        message: "tool entry is not an object".to_owned(),
    })?;
    let name = object
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| McpError::Transport {
            server: server.to_owned(),
            message: "tool entry has no name".to_owned(),
        })?;
    let description = object
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let input_schema = object
        .get("inputSchema")
        .cloned()
        .unwrap_or_else(|| json!({"type": "object"}));

    Ok(McpTool {
        server: server.to_owned(),
        name: name.to_owned(),
        description,
        input_schema,
    })
}

fn parse_tool_result(value: Value) -> McpToolResult {
    let is_error = value
        .get("isError")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let structured = value.get("structuredContent").cloned();

    let mut parts = Vec::new();
    if let Some(content) = value.get("content").and_then(Value::as_array) {
        for block in content {
            match block.get("type").and_then(Value::as_str) {
                Some("text") => parts.push(
                    block
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                ),
                _ => parts.push(serde_json::to_string(block).unwrap_or_default()),
            }
        }
    }

    McpToolResult {
        content: parts.join("\n"),
        is_error,
        structured,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(server: &str, name: &str) -> McpTool {
        McpTool {
            server: server.to_owned(),
            name: name.to_owned(),
            description: String::new(),
            input_schema: json!({"type": "object"}),
        }
    }

    #[test]
    fn namespaced_name_is_lowercased_and_sanitized() {
        let tool = tool("My Server", "Read-File");
        assert_eq!(tool.namespaced_name(), "mcp__my_server__read_file");
    }

    #[test]
    fn punctuation_becomes_underscore() {
        assert_eq!(tool("A.B!", "x/y").namespaced_name(), "mcp__a_b___x_y");
    }

    #[test]
    fn keeps_digits_and_underscores() {
        assert_eq!(
            tool("srv_2", "tool_2").namespaced_name(),
            "mcp__srv_2__tool_2"
        );
    }

    #[test]
    fn parses_all_content_blocks() {
        let result = parse_tool_result(json!({
            "content": [
                {"type": "text", "text": "hello"},
                {"type": "image", "data": "AAAA", "mimeType": "image/png"},
                {"type": "text", "text": "world"}
            ],
            "isError": true,
            "structuredContent": {"ok": false}
        }));

        assert!(result.is_error);
        assert_eq!(result.structured, Some(json!({"ok": false})));
        let lines: Vec<_> = result.content.lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "hello");
        assert!(lines[1].contains("\"image\""));
        assert_eq!(lines[2], "world");
    }

    #[test]
    fn missing_content_is_empty_and_not_an_error() {
        let result = parse_tool_result(json!({}));
        assert_eq!(result.content, "");
        assert!(!result.is_error);
        assert_eq!(result.structured, None);
    }

    #[test]
    fn parses_tool_defaults() {
        let tool = parse_tool("srv", &json!({"name": "echo"})).unwrap();
        assert_eq!(tool.description, "");
        assert_eq!(tool.input_schema, json!({"type": "object"}));
    }
}
