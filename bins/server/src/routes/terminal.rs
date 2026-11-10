// SPDX-License-Identifier: AGPL-3.0-or-later
//! Terminal lifecycle and streaming endpoints.

use axum::{
    Extension, Json,
    extract::{
        Path, Query, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::StatusCode,
    response::Response,
};
use futures_util::{SinkExt, StreamExt, stream::SplitSink};
use serde::Deserialize;
use smutje_protocol::{
    CreateTerminalRequest, ProjectId, TerminalClientMessage, TerminalId, TerminalInfo,
    TerminalList, TerminalServerMessage, TerminalSocketQuery,
};
use uuid::Uuid;

use crate::{
    auth_service::AuthContext, error::ApiError, routes::sessions::ensure_owned_project,
    state::AppState, terminals::base64_decode,
};

#[derive(Debug, Default, Deserialize)]
pub struct TerminalWsQuery {
    #[serde(default)]
    after: Option<u64>,
}

/// `POST /api/v1/projects/{project_id}/terminals`
pub async fn create(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
    Json(request): Json<CreateTerminalRequest>,
) -> Result<(StatusCode, Json<TerminalInfo>), ApiError> {
    ensure_owned_project(&state, project_id, context.user.id).await?;
    let workspace = state
        .ensure_workspace(project_id)
        .map_err(ApiError::internal)?;
    let sandbox = state.sandbox_for(project_id, &workspace).await;
    let info = state
        .terminals
        .create(project_id, &workspace, sandbox, request)
        .await
        .map_err(|error| ApiError::BadRequest(format!("cannot start terminal: {error}")))?;
    Ok((StatusCode::CREATED, Json(info)))
}

/// `GET /api/v1/projects/{project_id}/terminals`
pub async fn list(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
) -> Result<Json<TerminalList>, ApiError> {
    ensure_owned_project(&state, project_id, context.user.id).await?;
    Ok(Json(TerminalList {
        items: state.terminals.list(project_id).await,
    }))
}

/// `DELETE /api/v1/projects/{project_id}/terminals/{terminal_id}`
pub async fn delete(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path((project_id, terminal_id)): Path<(ProjectId, TerminalId)>,
) -> Result<StatusCode, ApiError> {
    ensure_owned_project(&state, project_id, context.user.id).await?;
    if state.terminals.kill(project_id, terminal_id).await {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound("terminal"))
    }
}

/// `GET /api/v1/projects/{project_id}/terminals/{terminal_id}/ws?after=`
pub async fn websocket(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path((project_id, terminal_id)): Path<(ProjectId, Uuid)>,
    Query(query): Query<TerminalWsQuery>,
    ws: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    ensure_owned_project(&state, project_id, context.user.id).await?;
    let terminal_id = TerminalId::from_uuid(terminal_id);
    let session = state
        .terminals
        .get(terminal_id)
        .await
        .ok_or(ApiError::NotFound("terminal"))?;
    if session.info().project_id != project_id {
        return Err(ApiError::NotFound("terminal"));
    }
    let after = query.after.unwrap_or(0);
    Ok(ws.on_upgrade(move |socket| handle_socket(socket, session, after)))
}

async fn handle_socket(
    socket: WebSocket,
    session: std::sync::Arc<crate::terminals::TerminalSession>,
    after: u64,
) {
    let (mut sender, mut receiver) = socket.split();

    if !send_terminal(
        &mut sender,
        &TerminalServerMessage::Info {
            terminal: session.info(),
        },
    )
    .await
    {
        return;
    }

    let (_, replay) = session.snapshot(after);
    if !replay.is_empty()
        && !send_terminal(
            &mut sender,
            &TerminalServerMessage::Output {
                data: base64_encode(&replay),
            },
        )
        .await
    {
        return;
    }

    let mut live = session.subscribe();
    loop {
        tokio::select! {
            frame = receiver.next() => {
                match frame {
                    None | Some(Ok(Message::Close(_))) => break,
                    Some(Ok(Message::Text(text))) => {
                        match serde_json::from_str::<TerminalClientMessage>(&text) {
                            Ok(TerminalClientMessage::Input { data }) => {
                                if let Some(bytes) = base64_decode(&data) {
                                    session.write(bytes).await;
                                }
                            }
                            Ok(TerminalClientMessage::Resize { cols, rows }) => {
                                session.resize(cols, rows).await;
                            }
                            Ok(TerminalClientMessage::Close) => {
                                session.close().await;
                                break;
                            }
                            Err(error) => {
                                tracing::debug!(%error, "malformed terminal frame");
                            }
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        if sender.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(_)) => {}
                    Some(Err(_)) => break,
                }
            }
            event = live.recv() => {
                match event {
                    Ok(message) => {
                        let exit = matches!(message, TerminalServerMessage::Exit { .. });
                        if !send_terminal(&mut sender, &message).await || exit {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                        tracing::warn!(skipped, "terminal subscriber lagged");
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }

    let _ = sender.send(Message::Close(None)).await;
}

async fn send_terminal(
    sender: &mut SplitSink<WebSocket, Message>,
    message: &TerminalServerMessage,
) -> bool {
    let Ok(text) = serde_json::to_string(message) else {
        return false;
    };
    sender.send(Message::Text(text.into())).await.is_ok()
}

fn base64_encode(bytes: &[u8]) -> String {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    STANDARD.encode(bytes)
}

/// Keep the query type referenced from the route documentation.
pub type SocketQuery = TerminalSocketQuery;
