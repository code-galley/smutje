// SPDX-License-Identifier: AGPL-3.0-or-later
//! Session endpoints.

use axum::{
    Extension, Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use smutje_protocol::{
    CreateSessionRequest, ListSessionsQuery, PermissionDecision, Session, SessionId, SessionList,
    UpdateSessionRequest, UserId,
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

/// `PATCH /api/v1/sessions/{session_id}`
///
/// Writes through `ServerAgentStore` so the `SessionUpdated` event reaches
/// every controller; the row is authoritative and the caller applies the
/// returned session to its own state.
pub async fn update(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(session_id): Path<SessionId>,
    Json(request): Json<UpdateSessionRequest>,
) -> Result<Json<Session>, ApiError> {
    load_owned_session(&state, session_id, context.user.id).await?;

    let Some(model) = request.model else {
        return Err(ApiError::BadRequest("no updatable fields".into()));
    };

    let model = match model {
        Some(model) => {
            let trimmed = model.trim();
            if trimmed.is_empty() {
                return Err(ApiError::BadRequest("model must not be empty".into()));
            }
            Some(trimmed.to_owned())
        }
        None => None,
    };

    let session = state
        .agent_store
        .set_session_model(session_id, model)
        .await?;
    Ok(Json(session))
}

/// `POST /api/v1/sessions/{session_id}/cancel`
///
/// Signals the running turn's cooperative token and settles every prompt that
/// turn is parked on. The status is left to the turn: cancellation is `Idle`,
/// not a new status, and the partial output already streamed stays.
pub async fn cancel(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(session_id): Path<SessionId>,
) -> Result<StatusCode, ApiError> {
    load_owned_session(&state, session_id, context.user.id).await?;

    let token = state
        .active_turns
        .lock()
        .ok()
        .and_then(|turns| turns.get(&session_id).cloned());
    let Some(token) = token else {
        return Err(ApiError::NoRunningTurn);
    };

    token.cancel();
    // A turn parked in the broker only observes the token after its prompt
    // answers, so close the prompts too. `DenyOnce` is the safe decision: the
    // tool never ran, and it is what a lost answer already falls back to.
    state
        .broker
        .deny_pending(session_id, PermissionDecision::DenyOnce)
        .await;
    Ok(StatusCode::NO_CONTENT)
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
