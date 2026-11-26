// SPDX-License-Identifier: AGPL-3.0-or-later
//! Per-project MCP connections and language-server manager.

use std::{collections::HashMap, path::Path, sync::Arc};

use smutje_config::LoadedConfig;
use smutje_lsp::{LspManager, LspServerConfig, language_tools};
use smutje_mcp::{
    McpClient, McpConnections, McpServerConfig, McpTransportConfig, connect_all, register_mcp_tools,
};
use smutje_protocol::{McpServerState, McpServerSummary, McpTransport, ProjectId};
use smutje_tools::{DiagnosticsProvider, ToolRegistry};
use tokio::sync::Mutex;

/// The message reported for an enabled server that neither connected nor left a
/// recorded failure. Silently omitting a configured server is the failure mode
/// this report exists to prevent, so it is surfaced as `Failed` instead.
const DID_NOT_CONNECT: &str = "did not connect";

/// External tooling attached to one project.
pub struct ProjectTooling {
    /// Connected MCP servers.
    pub mcp: Vec<Arc<McpClient>>,
    /// Per-server status for controllers, in configuration order.
    pub mcp_report: Vec<McpServerSummary>,
    /// Language-server manager (may have no usable servers).
    pub lsp: Option<Arc<LspManager>>,
}

impl ProjectTooling {
    /// Builds the tool registry for a turn: built-ins, MCP adapters, and LSP
    /// tools.
    #[must_use]
    pub fn tool_registry(&self) -> ToolRegistry {
        let mut registry = ToolRegistry::builtin();
        register_mcp_tools(&mut registry, &self.mcp);
        if let Some(lsp) = &self.lsp {
            for tool in language_tools(lsp.clone()) {
                registry.register(tool);
            }
        }
        registry
    }

    /// Diagnostics provider for the agent loop.
    #[must_use]
    pub fn diagnostics(&self) -> Option<Arc<dyn DiagnosticsProvider>> {
        self.lsp
            .clone()
            .map(|manager| manager as Arc<dyn DiagnosticsProvider>)
    }
}

/// Builds the per-server report a controller sees, in configuration order.
///
/// The mapping is the milestone's contract: a disabled server is `Disabled`; an
/// enabled server that produced a client is `Connected` with its tool count; one
/// with a recorded failure is `Failed` with the error verbatim; and one that is
/// enabled but neither connected nor failed is `Failed` with a plain
/// "did not connect" message rather than vanishing from the list.
#[must_use]
pub fn mcp_report(
    configs: &[McpServerConfig],
    connections: &McpConnections,
) -> Vec<McpServerSummary> {
    configs
        .iter()
        .map(|config| {
            let transport = match config.transport {
                McpTransportConfig::Local { .. } => McpTransport::Stdio,
                McpTransportConfig::Remote { .. } => McpTransport::Http,
            };
            if !config.enabled {
                return McpServerSummary {
                    name: config.name.clone(),
                    transport,
                    enabled: false,
                    state: McpServerState::Disabled,
                    tools: 0,
                    error: None,
                };
            }
            if let Some(client) = connections
                .clients
                .iter()
                .find(|client| client.name() == config.name)
            {
                return McpServerSummary {
                    name: config.name.clone(),
                    transport,
                    enabled: true,
                    state: McpServerState::Connected,
                    tools: u32::try_from(client.tools().len()).unwrap_or(u32::MAX),
                    error: None,
                };
            }
            let error = connections
                .failures
                .iter()
                .find(|(name, _)| name == &config.name)
                .map(|(_, message)| message.clone())
                .unwrap_or_else(|| DID_NOT_CONNECT.to_owned());
            McpServerSummary {
                name: config.name.clone(),
                transport,
                enabled: true,
                state: McpServerState::Failed,
                tools: 0,
                error: Some(error),
            }
        })
        .collect()
}

/// Caches tooling per project so MCP servers and language servers are started
/// once per project and reused across turns.
#[derive(Default)]
pub struct ToolingCache {
    entries: Mutex<HashMap<ProjectId, Arc<ProjectTooling>>>,
}

impl ToolingCache {
    /// Returns the project's tooling, connecting MCP servers on first use.
    pub async fn get_or_init(
        &self,
        project_id: ProjectId,
        workspace: &Path,
        config: &LoadedConfig,
    ) -> Arc<ProjectTooling> {
        let mut entries = self.entries.lock().await;
        if let Some(existing) = entries.get(&project_id) {
            return existing.clone();
        }

        let configs = McpServerConfig::from_loaded_config(config);
        let connections = connect_all(configs.clone()).await;
        for error in &connections.errors {
            tracing::warn!(%project_id, %error, "MCP server failed to start");
        }
        for client in &connections.clients {
            tracing::info!(
                %project_id,
                server = client.name(),
                tools = client.tools().len(),
                "MCP server connected"
            );
        }
        let mcp_report = mcp_report(&configs, &connections);

        let lsp = LspManager::new(
            workspace.to_path_buf(),
            LspServerConfig::from_loaded_config(config),
        );
        let available = lsp.available_servers();
        if !available.is_empty() {
            tracing::info!(%project_id, servers = ?available, "language servers available");
        }

        let tooling = Arc::new(ProjectTooling {
            mcp: connections.clients,
            mcp_report,
            lsp: Some(lsp),
        });
        entries.insert(project_id, tooling.clone());
        tooling
    }

    /// Drops cached tooling for a project (used when a project is deleted or
    /// its config changes in a later phase).
    pub async fn invalidate(&self, project_id: ProjectId) -> Option<Arc<ProjectTooling>> {
        self.entries.lock().await.remove(&project_id)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use smutje_mcp::{McpConnections, McpServerConfig, McpTransportConfig};

    use super::mcp_report;
    use smutje_protocol::{McpServerState, McpTransport};

    fn local(name: &str, enabled: bool) -> McpServerConfig {
        McpServerConfig {
            name: name.to_owned(),
            enabled,
            transport: McpTransportConfig::Local {
                command: vec![name.to_owned()],
                environment: Default::default(),
                cwd: None,
            },
            request_timeout: Duration::from_secs(1),
            startup_timeout: Duration::from_secs(1),
        }
    }

    fn remote(name: &str, enabled: bool) -> McpServerConfig {
        McpServerConfig {
            name: name.to_owned(),
            enabled,
            transport: McpTransportConfig::Remote {
                url: "https://example.test/mcp".to_owned(),
                headers: Default::default(),
            },
            request_timeout: Duration::from_secs(1),
            startup_timeout: Duration::from_secs(1),
        }
    }

    #[test]
    fn report_maps_disabled_servers_in_order() {
        let configs = vec![local("alpha", false), remote("beta", false)];
        let connections = McpConnections::default();

        let report = mcp_report(&configs, &connections);

        assert_eq!(report.len(), 2);
        assert_eq!(report[0].name, "alpha");
        assert_eq!(report[0].transport, McpTransport::Stdio);
        assert_eq!(report[0].state, McpServerState::Disabled);
        assert!(!report[0].enabled);
        assert_eq!(report[0].tools, 0);
        assert_eq!(report[0].error, None);
        assert_eq!(report[1].name, "beta");
        assert_eq!(report[1].transport, McpTransport::Http);
        assert_eq!(report[1].state, McpServerState::Disabled);
        assert_eq!(report[1].error, None);
    }

    #[test]
    fn report_maps_failed_servers_with_the_error_verbatim() {
        let configs = vec![local("broken", true)];
        let connections = McpConnections {
            clients: Vec::new(),
            errors: vec!["broken: spawn failed".to_owned()],
            failures: vec![("broken".to_owned(), "spawn failed".to_owned())],
        };

        let report = mcp_report(&configs, &connections);

        assert_eq!(report.len(), 1);
        assert_eq!(report[0].name, "broken");
        assert!(report[0].enabled);
        assert_eq!(report[0].state, McpServerState::Failed);
        assert_eq!(report[0].tools, 0);
        assert_eq!(report[0].error.as_deref(), Some("spawn failed"));
    }

    #[test]
    fn an_enabled_server_with_no_client_and_no_failure_reports_failed_not_missing() {
        let configs = vec![local("ghost", true)];
        let connections = McpConnections::default();

        let report = mcp_report(&configs, &connections);

        assert_eq!(report.len(), 1, "a configured server must never vanish");
        assert_eq!(report[0].name, "ghost");
        assert_eq!(report[0].state, McpServerState::Failed);
        assert_eq!(report[0].tools, 0);
        assert_eq!(report[0].error.as_deref(), Some("did not connect"));
    }
}
