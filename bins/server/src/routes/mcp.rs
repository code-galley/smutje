// SPDX-License-Identifier: AGPL-3.0-or-later
//! MCP server status endpoint.
//!
//! The server owns the connections, so a controller cannot know which
//! configured MCP servers are actually live without asking here. The cache is
//! the same one a turn uses: the first call connects the servers exactly as a
//! turn would, and later calls read that shared outcome. Opening the pane
//! therefore cannot report a state a turn would not also produce.

use axum::{
    Extension, Json,
    extract::{Path, State},
};
use smutje_protocol::{McpServerList, ProjectId};

use crate::{
    auth_service::AuthContext, error::ApiError, routes::sessions::ensure_owned_project,
    state::AppState,
};

/// `GET /api/v1/projects/{project_id}/mcp`
pub async fn list(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
) -> Result<Json<McpServerList>, ApiError> {
    ensure_owned_project(&state, project_id, context.user.id).await?;
    let workspace = state
        .ensure_workspace(project_id)
        .map_err(ApiError::internal)?;

    // Same load a turn performs (`bins/server/src/turn.rs`), on the blocking
    // pool because it touches the filesystem. The tooling cache then connects
    // the servers on first use and shares that result with turns.
    let workspace_for_config = workspace.clone();
    let loader = state.config_loader(workspace_for_config);
    let config = tokio::task::spawn_blocking(move || loader.load())
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?;

    let tooling = state
        .tooling
        .get_or_init(project_id, &workspace, &config)
        .await;
    Ok(Json(McpServerList {
        items: tooling.mcp_report.clone(),
    }))
}
