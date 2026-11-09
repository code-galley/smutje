// SPDX-License-Identifier: AGPL-3.0-or-later
//! Permission prompt resolution.

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};
use smutje_protocol::{PermissionResponseRequest, SessionId};

use crate::{
    auth_service::AuthContext, error::ApiError, routes::sessions::load_owned_session,
    state::AppState,
};

/// `POST /api/v1/sessions/{session_id}/permissions/{request_id}`
pub async fn respond(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path((session_id, request_id)): Path<(SessionId, String)>,
    Json(request): Json<PermissionResponseRequest>,
) -> Result<StatusCode, ApiError> {
    load_owned_session(&state, session_id, context.user.id).await?;
    if state
        .broker
        .resolve(session_id, &request_id, request.decision)
        .await
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound("permission request"))
    }
}
