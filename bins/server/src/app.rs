// SPDX-License-Identifier: AGPL-3.0-or-later
//! Router assembly.

use axum::http::HeaderValue;
use axum::{
    Router, middleware,
    routing::{get, patch, post, put},
};
use tower_http::{
    cors::{Any, CorsLayer},
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

use crate::{auth, routes, state::AppState, web};

/// Builds the complete HTTP application.
///
/// Health and metadata endpoints are public; everything under `/api/v1` except
/// `/api/v1/meta` requires the development bearer token.
pub fn build_app(state: AppState) -> Router {
    let protected = Router::new()
        .route(
            "/api/v1/projects",
            get(routes::projects::list).post(routes::projects::create),
        )
        .route("/api/v1/projects/{project_id}", get(routes::projects::get))
        .route(
            "/api/v1/sessions",
            get(routes::sessions::list).post(routes::sessions::create),
        )
        .route(
            "/api/v1/sessions/{session_id}",
            get(routes::sessions::get).patch(routes::sessions::update),
        )
        .route(
            "/api/v1/sessions/{session_id}/cancel",
            post(routes::sessions::cancel),
        )
        .route(
            "/api/v1/sessions/{session_id}/messages",
            get(routes::messages::list).post(routes::messages::create),
        )
        .route(
            "/api/v1/sessions/{session_id}/events",
            get(routes::events::list),
        )
        .route(
            "/api/v1/sessions/{session_id}/events/ws",
            get(routes::ws::session_events),
        )
        .route(
            "/api/v1/sessions/{session_id}/permissions/{request_id}",
            post(routes::permissions::respond),
        )
        .route(
            "/api/v1/projects/{project_id}/files",
            get(routes::files::read).put(routes::files::write),
        )
        .route("/api/v1/projects/{project_id}/mcp", get(routes::mcp::list))
        .route(
            "/api/v1/projects/{project_id}/tree",
            get(routes::files::tree),
        )
        .route(
            "/api/v1/projects/{project_id}/sync",
            get(routes::sync::status),
        )
        .route(
            "/api/v1/projects/{project_id}/sync/snapshot",
            post(routes::sync::snapshot),
        )
        .route(
            "/api/v1/projects/{project_id}/sync/checkpoint",
            post(routes::sync::checkpoint),
        )
        .route(
            "/api/v1/projects/{project_id}/sync/fetch",
            post(routes::sync::fetch),
        )
        .route(
            "/api/v1/projects/{project_id}/sync/undo",
            post(routes::sync::undo),
        )
        .route(
            "/api/v1/projects/{project_id}/sync/diff",
            get(routes::sync::diff),
        )
        .route(
            "/api/v1/projects/{project_id}/terminals",
            get(routes::terminal::list).post(routes::terminal::create),
        )
        .route(
            "/api/v1/projects/{project_id}/terminals/{terminal_id}",
            axum::routing::delete(routes::terminal::delete),
        )
        .route(
            "/api/v1/projects/{project_id}/terminals/{terminal_id}/ws",
            get(routes::terminal::websocket),
        )
        .route("/api/v1/executors", get(routes::executors::list))
        .route(
            "/api/v1/executors/register",
            post(routes::executors::register),
        )
        .route(
            "/api/v1/executors/heartbeat",
            post(routes::executors::heartbeat),
        )
        .route("/api/v1/executors/secrets", get(routes::executors::secrets))
        .route(
            "/api/v1/projects/{project_id}/git/info/refs",
            get(routes::git::info_refs),
        )
        .route(
            "/api/v1/projects/{project_id}/git/git-upload-pack",
            post(routes::git::upload_pack),
        )
        .route(
            "/api/v1/projects/{project_id}/git/git-receive-pack",
            post(routes::git::receive_pack),
        )
        .route(
            "/api/v1/executors/sessions/{session_id}/messages",
            post(routes::executors::append_message),
        )
        .route(
            "/api/v1/executors/messages/{message_id}",
            axum::routing::patch(routes::executors::update_message),
        )
        .route(
            "/api/v1/executors/sessions/{session_id}/events",
            post(routes::executors::append_event),
        )
        .route(
            "/api/v1/executors/sessions/{session_id}/status",
            axum::routing::patch(routes::executors::set_status),
        )
        .route(
            "/api/v1/executors/sessions/{session_id}/permission",
            post(routes::executors::permission),
        )
        .route(
            "/api/v1/sessions/{session_id}/executor",
            post(routes::executors::set_session_executor),
        )
        .route(
            "/api/v1/projects/{project_id}/lsp/completion",
            post(routes::editor::completion),
        )
        .route(
            "/api/v1/projects/{project_id}/lsp/hover",
            post(routes::editor::hover),
        )
        .route(
            "/api/v1/projects/{project_id}/lsp/definition",
            post(routes::editor::definition),
        )
        .route(
            "/api/v1/projects/{project_id}/lsp/references",
            post(routes::editor::references),
        )
        .route(
            "/api/v1/projects/{project_id}/lsp/rename",
            post(routes::editor::rename),
        )
        .route(
            "/api/v1/projects/{project_id}/lsp/format",
            post(routes::editor::format),
        )
        .route(
            "/api/v1/projects/{project_id}/lsp/diagnostics",
            post(routes::editor::diagnostics),
        )
        .route(
            "/api/v1/providers",
            get(routes::providers::list).post(routes::providers::create),
        )
        .route(
            "/api/v1/providers/{provider_id}",
            patch(routes::providers::update).delete(routes::providers::delete),
        )
        .route(
            "/api/v1/providers/{provider_id}/test",
            post(routes::providers::test_provider),
        )
        .route(
            "/api/v1/providers/{provider_id}/credentials",
            put(routes::providers::put_credentials).delete(routes::providers::delete_credentials),
        )
        .route("/api/v1/models", get(routes::providers::models))
        .route(
            "/api/v1/auth/link/atproto/start",
            post(routes::auth::atproto_link_start),
        )
        .route(
            "/api/v1/auth/link/oidc/{provider}/start",
            post(routes::auth::oidc_link_start),
        )
        .route("/api/v1/auth/logout", post(routes::auth::logout))
        .route("/api/v1/auth/me", get(routes::auth::me))
        .route("/api/v1/devices", get(routes::auth::devices))
        .route(
            "/api/v1/devices/{device_id}",
            axum::routing::delete(routes::auth::revoke_device),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_token,
        ));

    let static_state = state.clone();
    let app = Router::new()
        .route("/healthz", get(routes::health::live))
        .route("/readyz", get(routes::health::ready))
        .route("/api/v1/meta", get(routes::meta::get))
        .route("/api/v1/auth/providers", get(routes::auth::providers))
        .route(
            "/api/v1/auth/atproto/start",
            post(routes::auth::atproto_start),
        )
        .route(
            "/api/v1/auth/oidc/{provider}/start",
            post(routes::auth::oidc_start),
        )
        .route(
            "/api/v1/auth/callback/atproto",
            get(routes::auth::atproto_callback),
        )
        .route(
            "/api/v1/auth/callback/oidc/{provider}",
            get(routes::auth::oidc_callback),
        )
        .route("/api/v1/auth/refresh", post(routes::auth::refresh))
        .route("/api/v1/auth/exchange", post(routes::auth::exchange))
        .route(
            "/oauth/client-metadata.json",
            get(routes::auth::client_metadata),
        )
        .merge(protected)
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let app = if static_state.settings.cors_origins.is_empty() {
        app
    } else {
        app.layer(cors_layer(&static_state.settings.cors_origins))
    };

    match &static_state.settings.web_dir {
        // Development override: serve a bundle from disk so `trunk serve`-style
        // edits show up without recompiling the server.
        Some(dir) if dir.join("index.html").exists() => {
            let index = dir.join("index.html");
            app.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)))
        }
        // Otherwise serve the bundle embedded at build time.
        _ => app.fallback(web::serve),
    }
}

fn cors_layer(origins: &[String]) -> CorsLayer {
    let layer = CorsLayer::new().allow_methods(Any).allow_headers(Any);
    if origins.iter().any(|origin| origin == "*") {
        layer.allow_origin(Any)
    } else {
        let allowed: Vec<HeaderValue> = origins
            .iter()
            .filter_map(|origin| origin.parse().ok())
            .collect();
        layer.allow_origin(allowed)
    }
}
