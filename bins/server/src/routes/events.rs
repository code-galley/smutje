// SPDX-License-Identifier: AGPL-3.0-or-later
//! REST access to the session event log.
//!
//! The same data is available over the WebSocket; this endpoint is useful for
//! simple clients, debugging, and tests.

use axum::{
    Extension, Json,
    extract::{Path, Query, State},
};
use smutje_protocol::{EventList, ListEventsQuery, SessionId};
use smutje_storage::EventRepository;

use crate::{
    auth_service::AuthContext, error::ApiError, routes::sessions::load_owned_session,
    state::AppState,
};

/// `GET /api/v1/sessions/{session_id}/events?after=&limit=`
pub async fn list(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(session_id): Path<SessionId>,
    Query(query): Query<ListEventsQuery>,
) -> Result<Json<EventList>, ApiError> {
    load_owned_session(&state, session_id, context.user.id).await?;
    let items = state
        .store
        .list_events(session_id, query.after, query.limit)
        .await?;
    Ok(Json(EventList { items }))
}
