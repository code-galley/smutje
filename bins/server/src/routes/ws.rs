// SPDX-License-Identifier: AGPL-3.0-or-later
//! Session event WebSocket: handshake, durable replay, then live streaming.

use std::time::Duration;

use axum::{
    extract::{
        Path, Query, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    response::Response,
};
use futures_util::{SinkExt, StreamExt, stream::SplitSink};
use serde::Deserialize;
use smutje_protocol::{ClientMessage, Event, EventId, ServerHello, ServerMessage, SessionId};
use smutje_storage::EventRepository;
use tokio::sync::broadcast::error::RecvError;
use uuid::Uuid;

use crate::{error::ApiError, routes::sessions::load_owned_session, state::AppState};

/// Events fetched per replay query while catching a client up.
const REPLAY_PAGE: u32 = 500;
/// How long the server waits for the client's hello frame.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

/// Query parameters of the WebSocket endpoint.
#[derive(Debug, Default, Deserialize)]
pub struct WsQuery {
    /// Resume strictly after this event id.
    #[serde(default)]
    after: Option<i64>,
}

/// `GET /api/v1/sessions/{session_id}/events/ws?after=&token=`
pub async fn session_events(
    State(state): State<AppState>,
    Path(session_id): Path<Uuid>,
    Query(query): Query<WsQuery>,
    ws: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let session_id = SessionId::from_uuid(session_id);
    load_owned_session(&state, session_id).await?;
    Ok(ws.on_upgrade(move |socket| handle_socket(state, socket, session_id, query)))
}

async fn handle_socket(state: AppState, socket: WebSocket, session_id: SessionId, query: WsQuery) {
    let (mut sender, mut receiver) = socket.split();

    let Some(peer_version) = handshake(&mut sender, &mut receiver).await else {
        let _ = sender.send(Message::Close(None)).await;
        return;
    };

    let hello = ServerHello::for_peer(peer_version);
    tracing::debug!(
        %session_id,
        peer_version,
        ?hello.compatibility,
        "websocket client connected"
    );
    if !send_json(
        &mut sender,
        &ServerMessage::Hello {
            server: hello.clone(),
        },
    )
    .await
    {
        return;
    }
    if !hello.compatibility.is_accepted() {
        let _ = send_json(
            &mut sender,
            &ServerMessage::Error {
                code: "incompatible_protocol".to_string(),
                message: format!(
                    "server speaks protocol {} (minimum {}), client sent {peer_version}",
                    hello.protocol_version, hello.min_supported_protocol_version
                ),
            },
        )
        .await;
        let _ = sender.send(Message::Close(None)).await;
        return;
    }

    // Subscribe before replaying so no event can slip between the database
    // read and the live stream. Duplicates are filtered by event id.
    let mut live = state.hub.subscribe();
    let mut last_sent = query.after.unwrap_or(0);
    let Some(cursor) = replay(&state, session_id, last_sent, &mut sender).await else {
        return;
    };
    last_sent = cursor;

    loop {
        tokio::select! {
            frame = receiver.next() => {
                match frame {
                    None | Some(Ok(Message::Close(_))) => break,
                    Some(Ok(Message::Text(text))) => {
                        if !handle_client_frame(&text) {
                            break;
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        if sender.send(Message::Pong(payload)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Binary(_))) => {
                        if !send_json(
                            &mut sender,
                            &ServerMessage::Error {
                                code: "unsupported_frame".to_string(),
                                message: "binary frames are not supported".to_string(),
                            },
                        )
                        .await
                        {
                            break;
                        }
                    }
                    Some(Ok(_)) => {}
                    Some(Err(error)) => {
                        tracing::debug!(%session_id, %error, "websocket read error");
                        break;
                    }
                }
            }
            received = live.recv() => {
                match received {
                    Ok(event) => {
                        if forward(&mut sender, &mut last_sent, session_id, event).await.is_err() {
                            break;
                        }
                    }
                    Err(RecvError::Lagged(skipped)) => {
                        tracing::warn!(%session_id, skipped, "websocket client lagged; replaying");
                        match replay(&state, session_id, last_sent, &mut sender).await {
                            Some(cursor) => last_sent = last_sent.max(cursor),
                            None => break,
                        }
                    }
                    Err(RecvError::Closed) => break,
                }
            }
        }
    }

    let _ = sender.send(Message::Close(None)).await;
}

/// Waits for and validates the client's hello frame, returning its protocol
/// version. Sends an error frame and returns `None` on failure.
async fn handshake(
    sender: &mut SplitSink<WebSocket, Message>,
    receiver: &mut futures_util::stream::SplitStream<WebSocket>,
) -> Option<u32> {
    let frame = match tokio::time::timeout(HANDSHAKE_TIMEOUT, receiver.next()).await {
        Ok(Some(Ok(Message::Text(text)))) => text,
        Ok(Some(Ok(Message::Close(_))) | None) => return None,
        Ok(Some(Ok(_))) => {
            send_protocol_error(sender, "the first frame must be a text hello").await;
            return None;
        }
        Ok(Some(Err(error))) => {
            tracing::debug!(%error, "websocket failed before handshake");
            return None;
        }
        Err(_) => {
            send_protocol_error(sender, "handshake timed out").await;
            return None;
        }
    };

    match serde_json::from_str::<ClientMessage>(&frame) {
        Ok(ClientMessage::Hello {
            protocol_version,
            client,
        }) => {
            tracing::debug!(
                name = %client.name,
                version = %client.version,
                ?client.platform,
                protocol_version,
                "websocket hello"
            );
            Some(protocol_version)
        }
        Ok(other) => {
            tracing::debug!(?other, "unexpected first client frame");
            send_protocol_error(sender, "expected a hello frame").await;
            None
        }
        Err(error) => {
            tracing::debug!(%error, "malformed client hello");
            send_protocol_error(sender, "malformed hello frame").await;
            None
        }
    }
}

async fn send_protocol_error(sender: &mut SplitSink<WebSocket, Message>, message: &str) {
    let _ = send_json(
        sender,
        &ServerMessage::Error {
            code: "protocol_error".to_string(),
            message: message.to_string(),
        },
    )
    .await;
}

async fn send_json(sender: &mut SplitSink<WebSocket, Message>, message: &ServerMessage) -> bool {
    let Ok(text) = serde_json::to_string(message) else {
        tracing::error!("failed to serialize server frame");
        return false;
    };
    sender.send(Message::Text(text.into())).await.is_ok()
}

/// Sends all events after `after`, paging until caught up. Returns the id of the
/// last event sent, or `None` if the socket failed.
async fn replay(
    state: &AppState,
    session_id: SessionId,
    after: i64,
    sender: &mut SplitSink<WebSocket, Message>,
) -> Option<i64> {
    let mut cursor = after;
    loop {
        let batch = match state
            .store
            .list_events(session_id, Some(EventId::new(cursor)), Some(REPLAY_PAGE))
            .await
        {
            Ok(batch) => batch,
            Err(error) => {
                tracing::error!(%session_id, %error, "failed to replay events");
                return None;
            }
        };
        if batch.is_empty() {
            return Some(cursor);
        }
        let count = batch.len();
        for event in batch {
            cursor = event.id.get();
            if !send_json(sender, &ServerMessage::Event { event }).await {
                return None;
            }
        }
        if count < REPLAY_PAGE as usize {
            return Some(cursor);
        }
    }
}

/// Forwards one live event if it belongs to the session and has not been sent.
async fn forward(
    sender: &mut SplitSink<WebSocket, Message>,
    last_sent: &mut i64,
    session_id: SessionId,
    event: Event,
) -> Result<(), ()> {
    if event.session_id != session_id || event.id.get() <= *last_sent {
        return Ok(());
    }
    *last_sent = event.id.get();
    if send_json(sender, &ServerMessage::Event { event }).await {
        Ok(())
    } else {
        Err(())
    }
}

/// Handles a client frame after the handshake. Returns `false` to close.
fn handle_client_frame(text: &str) -> bool {
    match serde_json::from_str::<ClientMessage>(text) {
        Ok(ClientMessage::Hello { .. }) => {
            tracing::debug!("ignoring duplicate hello frame");
            true
        }
        Ok(ClientMessage::PermissionResponse {
            request_id,
            decision,
        }) => {
            // The permission engine arrives in Phase 2; log the answer so the
            // wire format is already exercised end to end.
            tracing::debug!(%request_id, ?decision, "permission response received");
            true
        }
        Err(error) => {
            tracing::debug!(%error, "ignoring malformed client frame");
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_frames_are_tolerated_after_handshake() {
        assert!(handle_client_frame(
            r#"{"type":"permission_response","request_id":"r","decision":"allow_once"}"#
        ));
        assert!(handle_client_frame("not json"));
        assert!(handle_client_frame(
            r#"{"type":"hello","protocol_version":1,"client":{"name":"x","version":"1","platform":"unknown"}}"#
        ));
    }
}
