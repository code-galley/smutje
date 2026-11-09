// SPDX-License-Identifier: AGPL-3.0-or-later
//! Liveness and readiness probes.

use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};

use crate::state::AppState;
use smutje_protocol::HealthResponse;

/// Liveness: the process is up and serving.
pub async fn live() -> Json<HealthResponse> {
    Json(HealthResponse::ok())
}

/// Readiness: the database answers a probe.
pub async fn ready(State(state): State<AppState>) -> impl IntoResponse {
    if state.store.ping().await {
        (StatusCode::OK, Json(HealthResponse::ready(true)))
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(HealthResponse::ready(false)),
        )
    }
}
