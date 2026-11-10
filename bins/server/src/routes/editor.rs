// SPDX-License-Identifier: AGPL-3.0-or-later
//! Language-service endpoints used by the editor.

use std::path::PathBuf;
use std::sync::Arc;

use axum::{
    Extension, Json,
    extract::{Path, State},
};
use smutje_config::ConfigLoader;
use smutje_lsp::LspManager;
use smutje_protocol::{
    CodeLocation, CompletionItem, CompletionResponse, DiagnosticsRequest, DiagnosticsResponse,
    EditorDiagnostic, EditorSeverity, FormatRequest, FormatResponse, HoverResponse,
    LocationsResponse, LspPositionRequest, ProjectId, RenameRequest, TextEdit, TextPosition,
    TextRange, WorkspaceEditResponse,
};

use crate::{
    auth_service::AuthContext,
    error::ApiError,
    routes::{files::safe_join, sessions::ensure_owned_project},
    state::AppState,
};

async fn lsp_for(
    state: &AppState,
    project_id: ProjectId,
    user: smutje_protocol::UserId,
) -> Result<(Arc<LspManager>, PathBuf), ApiError> {
    ensure_owned_project(state, project_id, user).await?;
    let workspace = state
        .ensure_workspace(project_id)
        .map_err(ApiError::internal)?;
    let config = ConfigLoader::new(&workspace)
        .load()
        .map_err(ApiError::internal)?;
    let tooling = state
        .tooling
        .get_or_init(project_id, &workspace, &config)
        .await;
    let lsp = tooling
        .lsp
        .clone()
        .ok_or_else(|| ApiError::Unavailable("no language server manager available".into()))?;
    Ok((lsp, workspace))
}

fn content_for(
    request: &LspPositionRequest,
    workspace: &std::path::Path,
) -> Result<(PathBuf, String), ApiError> {
    let path = safe_join(workspace, &request.path)?;
    let content = match &request.content {
        Some(content) => content.clone(),
        None => std::fs::read_to_string(&path)
            .map_err(|error| ApiError::BadRequest(format!("cannot read file: {error}")))?,
    };
    Ok((path, content))
}

fn position_of(position: TextPosition) -> (u32, u32) {
    (position.line, position.character)
}

/// `POST /api/v1/projects/{project_id}/lsp/completion`
pub async fn completion(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
    Json(request): Json<LspPositionRequest>,
) -> Result<Json<CompletionResponse>, ApiError> {
    let (lsp, workspace) = lsp_for(&state, project_id, context.user.id).await?;
    let (path, content) = content_for(&request, &workspace)?;
    let (line, character) = position_of(request.position);
    let items = lsp
        .completion(&path, &content, line, character)
        .await
        .map_err(|error| ApiError::BadRequest(error.to_string()))?
        .into_iter()
        .map(|item| CompletionItem {
            label: item.label,
            kind: item.kind,
            detail: item.detail,
            documentation: item.documentation,
            insert_text: item.insert_text,
        })
        .collect();
    Ok(Json(CompletionResponse {
        items,
        is_incomplete: false,
    }))
}

/// `POST /api/v1/projects/{project_id}/lsp/hover`
pub async fn hover(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
    Json(request): Json<LspPositionRequest>,
) -> Result<Json<HoverResponse>, ApiError> {
    let (lsp, workspace) = lsp_for(&state, project_id, context.user.id).await?;
    let path = safe_join(&workspace, &request.path)?;
    let (line, character) = position_of(request.position);
    let contents = lsp
        .hover(&path, line + 1, character + 1)
        .await
        .map_err(|error| ApiError::BadRequest(error.to_string()))?;
    Ok(Json(HoverResponse { contents }))
}

/// `POST /api/v1/projects/{project_id}/lsp/definition`
pub async fn definition(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
    Json(request): Json<LspPositionRequest>,
) -> Result<Json<LocationsResponse>, ApiError> {
    let (lsp, workspace) = lsp_for(&state, project_id, context.user.id).await?;
    let path = safe_join(&workspace, &request.path)?;
    let (line, character) = position_of(request.position);
    let locations = lsp
        .definition(&path, line + 1, character + 1)
        .await
        .map_err(|error| ApiError::BadRequest(error.to_string()))?;
    Ok(Json(LocationsResponse {
        locations: locations
            .into_iter()
            .map(|location| CodeLocation {
                path: relative_path(&workspace, &location.path),
                position: TextPosition {
                    line: location.line.saturating_sub(1),
                    character: location.column.saturating_sub(1),
                },
                preview: None,
            })
            .collect(),
    }))
}

/// `POST /api/v1/projects/{project_id}/lsp/references`
pub async fn references(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
    Json(request): Json<LspPositionRequest>,
) -> Result<Json<LocationsResponse>, ApiError> {
    let (lsp, workspace) = lsp_for(&state, project_id, context.user.id).await?;
    let path = safe_join(&workspace, &request.path)?;
    let (line, character) = position_of(request.position);
    let locations = lsp
        .references(&path, line + 1, character + 1)
        .await
        .map_err(|error| ApiError::BadRequest(error.to_string()))?;
    Ok(Json(LocationsResponse {
        locations: locations
            .into_iter()
            .map(|location| CodeLocation {
                path: relative_path(&workspace, &location.path),
                position: TextPosition {
                    line: location.line.saturating_sub(1),
                    character: location.column.saturating_sub(1),
                },
                preview: None,
            })
            .collect(),
    }))
}

/// `POST /api/v1/projects/{project_id}/lsp/rename`
pub async fn rename(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
    Json(request): Json<RenameRequest>,
) -> Result<Json<WorkspaceEditResponse>, ApiError> {
    let (lsp, workspace) = lsp_for(&state, project_id, context.user.id).await?;
    let position_request = LspPositionRequest {
        path: request.path.clone(),
        content: request.content.clone(),
        position: request.position,
    };
    let (path, content) = content_for(&position_request, &workspace)?;
    let (line, character) = position_of(request.position);
    let edits = lsp
        .rename(&path, &content, line, character, &request.new_name)
        .await
        .map_err(|error| ApiError::BadRequest(error.to_string()))?;
    Ok(Json(WorkspaceEditResponse {
        edits: edits
            .into_iter()
            .map(|edit| TextEdit {
                path: edit.path,
                range: TextRange {
                    start: TextPosition {
                        line: edit.start_line,
                        character: edit.start_character,
                    },
                    end: TextPosition {
                        line: edit.end_line,
                        character: edit.end_character,
                    },
                },
                new_text: edit.new_text,
            })
            .collect(),
    }))
}

/// `POST /api/v1/projects/{project_id}/lsp/diagnostics`
pub async fn diagnostics(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
    Json(request): Json<DiagnosticsRequest>,
) -> Result<Json<DiagnosticsResponse>, ApiError> {
    let (lsp, workspace) = lsp_for(&state, project_id, context.user.id).await?;
    let path = safe_join(&workspace, &request.path)?;
    let content = match &request.content {
        Some(content) => content.clone(),
        None => std::fs::read_to_string(&path)
            .map_err(|error| ApiError::BadRequest(format!("cannot read file: {error}")))?,
    };
    let diagnostics = lsp.diagnostics(&path, &content).await;
    Ok(Json(DiagnosticsResponse {
        items: diagnostics
            .into_iter()
            .map(|diagnostic| EditorDiagnostic {
                path: request.path.clone(),
                range: TextRange {
                    start: TextPosition {
                        line: diagnostic.line.saturating_sub(1),
                        character: diagnostic.column.saturating_sub(1),
                    },
                    end: TextPosition {
                        line: diagnostic.line.saturating_sub(1),
                        character: diagnostic.column.saturating_sub(1),
                    },
                },
                severity: match diagnostic.severity {
                    smutje_tools::DiagnosticSeverity::Error => EditorSeverity::Error,
                    smutje_tools::DiagnosticSeverity::Warning => EditorSeverity::Warning,
                    smutje_tools::DiagnosticSeverity::Information => EditorSeverity::Information,
                    smutje_tools::DiagnosticSeverity::Hint => EditorSeverity::Hint,
                },
                message: diagnostic.message,
                source: diagnostic.source,
                code: diagnostic.code,
            })
            .collect(),
    }))
}

/// `POST /api/v1/projects/{project_id}/lsp/format`
pub async fn format(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
    Json(request): Json<FormatRequest>,
) -> Result<Json<FormatResponse>, ApiError> {
    let (lsp, workspace) = lsp_for(&state, project_id, context.user.id).await?;
    let path = safe_join(&workspace, &request.path)?;
    let content = match &request.content {
        Some(content) => content.clone(),
        None => std::fs::read_to_string(&path)
            .map_err(|error| ApiError::BadRequest(format!("cannot read file: {error}")))?,
    };
    let edits = lsp
        .format(&path, &content, request.tab_size, request.insert_spaces)
        .await
        .map_err(|error| ApiError::BadRequest(error.to_string()))?;
    Ok(Json(FormatResponse {
        edits: edits
            .into_iter()
            .map(|edit| TextEdit {
                path: request.path.clone(),
                range: TextRange {
                    start: TextPosition {
                        line: edit.start_line,
                        character: edit.start_character,
                    },
                    end: TextPosition {
                        line: edit.end_line,
                        character: edit.end_character,
                    },
                },
                new_text: edit.new_text,
            })
            .collect(),
    }))
}

fn relative_path(root: &std::path::Path, path: &std::path::Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .to_string()
}
