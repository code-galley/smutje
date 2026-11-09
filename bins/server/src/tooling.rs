// SPDX-License-Identifier: AGPL-3.0-or-later
//! Per-project MCP connections and language-server manager.

use std::{collections::HashMap, path::Path, sync::Arc};

use smutje_config::LoadedConfig;
use smutje_lsp::{LspManager, LspServerConfig, language_tools};
use smutje_mcp::{McpClient, McpServerConfig, connect_all, register_mcp_tools};
use smutje_protocol::ProjectId;
use smutje_tools::{DiagnosticsProvider, ToolRegistry};
use tokio::sync::Mutex;

/// External tooling attached to one project.
pub struct ProjectTooling {
    /// Connected MCP servers.
    pub mcp: Vec<Arc<McpClient>>,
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
        let connections = connect_all(configs).await;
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
