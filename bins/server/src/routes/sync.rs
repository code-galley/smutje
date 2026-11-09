// SPDX-License-Identifier: AGPL-3.0-or-later
//! Project sync endpoints.

use std::path::PathBuf;
use std::sync::Arc;

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};
use smutje_protocol::{
    ProjectId, SyncCheckpointRequest, SyncCheckpointResponse, SyncDiffResponse, SyncStatus,
};

use crate::{
    auth_service::AuthContext, error::ApiError, routes::sessions::ensure_owned_project,
    state::AppState, sync_service::SyncService,
};

async fn sync_context(
    state: &AppState,
    project_id: ProjectId,
    user: smutje_protocol::UserId,
) -> Result<(Arc<SyncService>, PathBuf), ApiError> {
    ensure_owned_project(state, project_id, user).await?;
    let Some(sync) = state.sync.clone() else {
        return Err(ApiError::Unavailable(
            "project sync is disabled on this server".into(),
        ));
    };
    let workspace = state
        .ensure_workspace(project_id)
        .map_err(ApiError::internal)?;
    sync.ensure_project(project_id, &workspace)
        .await
        .map_err(ApiError::internal)?;
    Ok((sync, workspace))
}

/// `GET /api/v1/projects/{project_id}/sync`
pub async fn status(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
) -> Result<Json<SyncStatus>, ApiError> {
    let (sync, workspace) = sync_context(&state, project_id, context.user.id).await?;
    let status = sync
        .status(project_id, &workspace)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(status))
}

/// `POST /api/v1/projects/{project_id}/sync/snapshot`
pub async fn snapshot(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
) -> Result<Json<SyncCheckpointResponse>, ApiError> {
    let (sync, workspace) = sync_context(&state, project_id, context.user.id).await?;
    let snapshot = sync
        .snapshot(project_id, &workspace)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(snapshot))
}

/// `POST /api/v1/projects/{project_id}/sync/checkpoint`
pub async fn checkpoint(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
    Json(request): Json<SyncCheckpointRequest>,
) -> Result<Json<SyncCheckpointResponse>, ApiError> {
    let (sync, workspace) = sync_context(&state, project_id, context.user.id).await?;
    let message = request
        .message
        .filter(|message| !message.trim().is_empty())
        .unwrap_or_else(|| "Smutje checkpoint".to_string());
    let checkpoint = sync
        .checkpoint(project_id, &workspace, &message)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(checkpoint))
}

/// `POST /api/v1/projects/{project_id}/sync/fetch`
pub async fn fetch(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
) -> Result<StatusCode, ApiError> {
    let (sync, workspace) = sync_context(&state, project_id, context.user.id).await?;
    sync.fetch(project_id, &workspace)
        .await
        .map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/v1/projects/{project_id}/sync/undo`
pub async fn undo(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
) -> Result<StatusCode, ApiError> {
    let (sync, workspace) = sync_context(&state, project_id, context.user.id).await?;
    sync.undo(project_id, &workspace)
        .await
        .map_err(ApiError::internal)?;
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/v1/projects/{project_id}/sync/diff`
pub async fn diff(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
) -> Result<Json<SyncDiffResponse>, ApiError> {
    let (sync, workspace) = sync_context(&state, project_id, context.user.id).await?;
    let diff = sync
        .diff(project_id, &workspace)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(diff))
}
