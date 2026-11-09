// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bridges MCP tools into Smutje's tool registry.

use std::sync::Arc;

use smutje_tools::{Tool, ToolContext, ToolError, ToolOutput, ToolRegistry};

use crate::client::{McpClient, McpTool};

/// Adapts one MCP tool to the [`Tool`] trait.
pub struct McpToolAdapter {
    client: Arc<McpClient>,
    tool: McpTool,
    namespaced: String,
}

impl McpToolAdapter {
    /// Wraps `tool`, served by `client`.
    #[must_use]
    pub fn new(client: Arc<McpClient>, tool: McpTool) -> Self {
        let namespaced = tool.namespaced_name();
        Self {
            client,
            tool,
            namespaced,
        }
    }
}

#[async_trait::async_trait]
impl Tool for McpToolAdapter {
    fn name(&self) -> &str {
        &self.namespaced
    }

    fn description(&self) -> &str {
        &self.tool.description
    }

    fn input_schema(&self) -> serde_json::Value {
        self.tool.input_schema.clone()
    }

    async fn execute(
        &self,
        _ctx: &ToolContext,
        input: serde_json::Value,
    ) -> Result<ToolOutput, ToolError> {
        match self.client.call_tool(&self.tool.name, input).await {
            Ok(result) => {
                let mut output = if result.is_error {
                    ToolOutput::error(result.content)
                } else {
                    ToolOutput::ok(result.content)
                };
                output.metadata = result.structured;
                Ok(output)
            }
            // A transport or protocol failure is surfaced to the model as a
            // tool-level error so the agent can adapt instead of aborting.
            Err(error) => Ok(ToolOutput::error(format!(
                "MCP tool `{}` on server `{}` failed: {error}",
                self.tool.name, self.tool.server
            ))),
        }
    }
}

/// Registers every tool from every connected server.
pub fn register_mcp_tools(registry: &mut ToolRegistry, clients: &[Arc<McpClient>]) {
    for client in clients {
        for tool in client.tools() {
            registry.register(Arc::new(McpToolAdapter::new(Arc::clone(client), tool)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tool(server: &str, name: &str, description: &str) -> McpTool {
        McpTool {
            server: server.to_owned(),
            name: name.to_owned(),
            description: description.to_owned(),
            input_schema: json!({
                "type": "object",
                "properties": {"text": {"type": "string"}},
                "required": ["text"]
            }),
        }
    }

    #[test]
    fn adapter_exposes_namespaced_metadata() {
        let client = McpClient::for_test(
            "Files Server",
            vec![tool("Files Server", "Read-File", "Read a file")],
        );
        let tool = tool("Files Server", "Read-File", "Read a file");
        let adapter = McpToolAdapter::new(client, tool);

        assert_eq!(adapter.name(), "mcp__files_server__read_file");
        assert_eq!(adapter.description(), "Read a file");
        assert_eq!(adapter.input_schema()["required"], json!(["text"]));
    }

    #[test]
    fn register_mcp_tools_adds_every_tool() {
        let client = McpClient::for_test(
            "srv",
            vec![tool("srv", "one", "first"), tool("srv", "two", "second")],
        );
        let mut registry = ToolRegistry::new();
        register_mcp_tools(&mut registry, &[client]);

        assert_eq!(registry.names(), vec!["mcp__srv__one", "mcp__srv__two"]);
        assert!(registry.get("mcp__srv__one").is_some());
    }
}
