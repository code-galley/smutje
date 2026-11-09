// SPDX-License-Identifier: AGPL-3.0-or-later
//! Session endpoints.

use axum::{
    Extension, Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use smutje_protocol::{
    CreateSessionRequest, ListSessionsQuery, Session, SessionId, SessionList, UserId,
};
use smutje_storage::{NewSession, ProjectRepository, SessionRepository};

use crate::{auth_service::AuthContext, error::ApiError, state::AppState};

/// `POST /api/v1/sessions`
pub async fn create(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Json(request): Json<CreateSessionRequest>,
) -> Result<(StatusCode, Json<Session>), ApiError> {
    ensure_owned_project(&state, request.project_id, context.user.id).await?;

    let session = state
        .store
        .create_session(NewSession {
            project_id: request.project_id,
            title: request.title,
            agent: request.agent,
            model: request.model,
        })
        .await?;
    Ok((StatusCode::CREATED, Json(session)))
}

/// `GET /api/v1/sessions?project_id=...`
pub async fn list(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Query(query): Query<ListSessionsQuery>,
) -> Result<Json<SessionList>, ApiError> {
    let project_id = query
        .project_id
        .ok_or_else(|| ApiError::BadRequest("project_id query parameter is required".into()))?;
    ensure_owned_project(&state, project_id, context.user.id).await?;
    let items = state.store.list_sessions(project_id).await?;
    Ok(Json(SessionList { items }))
}

/// `GET /api/v1/sessions/{session_id}`
pub async fn get(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(session_id): Path<SessionId>,
) -> Result<Json<Session>, ApiError> {
    let session = load_owned_session(&state, session_id, context.user.id).await?;
    Ok(Json(session))
}

/// Loads a session and verifies the development user owns its project.
pub async fn load_owned_session(
    state: &AppState,
    session_id: SessionId,
    user: UserId,
) -> Result<Session, ApiError> {
    let session = state
        .store
        .get_session(session_id)
        .await?
        .ok_or(ApiError::NotFound("session"))?;
    ensure_owned_project(state, session.project_id, user).await?;
    Ok(session)
}

/// Verifies the development user owns the project.
pub async fn ensure_owned_project(
    state: &AppState,
    project_id: smutje_protocol::ProjectId,
    user: UserId,
) -> Result<(), ApiError> {
    let project = state
        .store
        .get_project(project_id)
        .await?
        .ok_or(ApiError::NotFound("project"))?;
    if project.owner_id != user {
        return Err(ApiError::NotFound("project"));
    }
    Ok(())
}
