// SPDX-License-Identifier: AGPL-3.0-or-later
//! Development file-seeding endpoint.
//!
//! Phase 2 has no upload or import UI yet, so end-to-end tests need a way to
//! put a file into a project workspace. Phase 6 replaces this with the real
//! file API; the endpoint stays behind the development bearer token.

use std::path::{Component, Path as FsPath, PathBuf};

use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use serde::Deserialize;
use smutje_protocol::{ProjectId, ReadFileResponse, WriteFileRequest, WriteFileResponse};

use crate::{
    auth_service::AuthContext, error::ApiError, routes::sessions::ensure_owned_project,
    state::AppState,
};

/// Query parameters of the file endpoint.
#[derive(Debug, Deserialize)]
pub struct FileQuery {
    /// Project-relative path.
    path: String,
}

/// `PUT /api/v1/projects/{project_id}/files?path=relative/path`
pub async fn write(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
    Query(query): Query<FileQuery>,
    Json(request): Json<WriteFileRequest>,
) -> Result<Json<WriteFileResponse>, ApiError> {
    ensure_owned_project(&state, project_id, context.user.id).await?;
    let root = state
        .ensure_workspace(project_id)
        .map_err(ApiError::internal)?;
    let path = safe_join(&root, &query.path)?;
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(ApiError::internal)?;
    }
    tokio::fs::write(&path, request.content.as_bytes())
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(WriteFileResponse {
        path: query.path,
        bytes: request.content.len() as u64,
    }))
}

/// `GET /api/v1/projects/{project_id}/files?path=relative/path`
pub async fn read(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
    Query(query): Query<FileQuery>,
) -> Result<Json<ReadFileResponse>, ApiError> {
    ensure_owned_project(&state, project_id, context.user.id).await?;
    let root = state
        .ensure_workspace(project_id)
        .map_err(ApiError::internal)?;
    let path = safe_join(&root, &query.path)?;
    let content = tokio::fs::read_to_string(&path)
        .await
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => ApiError::NotFound("file"),
            _ => ApiError::internal(error),
        })?;
    Ok(Json(ReadFileResponse {
        path: query.path,
        content,
    }))
}

fn safe_join(root: &FsPath, relative: &str) -> Result<PathBuf, ApiError> {
    if relative.trim().is_empty() {
        return Err(ApiError::BadRequest("path must not be empty".into()));
    }
    let relative = FsPath::new(relative);
    if relative.is_absolute() {
        return Err(ApiError::BadRequest("path must be relative".into()));
    }
    for component in relative.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            _ => {
                return Err(ApiError::BadRequest(
                    "path must not escape the project workspace".into(),
                ));
            }
        }
    }
    Ok(root.join(relative))
}
