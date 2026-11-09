// SPDX-License-Identifier: AGPL-3.0-or-later
//! Message endpoints.

use axum::{
    Extension, Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use smutje_protocol::{
    Author, ListMessagesQuery, MessageList, MessageRole, PostMessageRequest, PostMessageResponse,
    SessionId,
};
use smutje_storage::{MessageRepository, NewMessage, text_part};

use crate::{
    auth_service::AuthContext, error::ApiError, routes::sessions::load_owned_session,
    state::AppState,
};

const MAX_TEXT_LENGTH: usize = 1_000_000;

/// `GET /api/v1/sessions/{session_id}/messages`
pub async fn list(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(session_id): Path<SessionId>,
    Query(query): Query<ListMessagesQuery>,
) -> Result<Json<MessageList>, ApiError> {
    load_owned_session(&state, session_id, context.user.id).await?;
    let items = state.store.list_messages(session_id, query.limit).await?;
    Ok(Json(MessageList { items }))
}

/// `POST /api/v1/sessions/{session_id}/messages`
///
/// Phase 1 only stores the message and emits an event; the agent loop that
/// answers it lands in Phase 2.
pub async fn create(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(session_id): Path<SessionId>,
    Json(request): Json<PostMessageRequest>,
) -> Result<(StatusCode, Json<PostMessageResponse>), ApiError> {
    let session = load_owned_session(&state, session_id, context.user.id).await?;
    let starts_turn = request.role == MessageRole::User;

    if request.text.trim().is_empty() {
        return Err(ApiError::BadRequest(
            "message text must not be empty".into(),
        ));
    }
    if request.text.len() > MAX_TEXT_LENGTH {
        return Err(ApiError::BadRequest(format!(
            "message text must be at most {MAX_TEXT_LENGTH} bytes"
        )));
    }

    let author = request.author.or_else(|| {
        Some(Author {
            user_id: Some(context.user.id),
            device_id: None,
            display_name: Some(state.dev_user.display_name.clone()),
        })
    });

    let text = if starts_turn {
        match state.ensure_workspace(session.project_id) {
            Ok(workspace) => crate::commands::expand_slash_command(&workspace, &request.text)
                .unwrap_or(request.text),
            Err(_) => request.text,
        }
    } else {
        request.text
    };

    let (message, event) = state
        .store
        .append_message_with_event(
            session_id,
            NewMessage {
                role: request.role,
                parts: vec![text_part(text)],
                author,
            },
        )
        .await?;

    state.hub.publish(event.clone());
    tracing::debug!(
        %session_id,
        event_id = event.id.get(),
        "message appended"
    );

    if starts_turn {
        crate::turn::maybe_start(&state, &session).await;
    }

    Ok((
        StatusCode::CREATED,
        Json(PostMessageResponse { message, event }),
    ))
}
