// SPDX-License-Identifier: AGPL-3.0-or-later
//! WebSocket connection, protocol handshake, and frame decoding.

use anyhow::{Context, Result, bail};
use futures_util::{SinkExt, StreamExt};
use smutje_protocol::{
    ClientInfo, ClientMessage, Compatibility, PROTOCOL_VERSION, Platform, ServerMessage,
};
use tokio::net::TcpStream;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

/// WebSocket stream used for a session's event subscription.
pub type SessionSocket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Opens a WebSocket and completes the protocol version handshake.
///
/// Returns an error when the server classifies the connection as
/// `incompatible`, rejects it, or times out at the transport level.
pub async fn connect(url: &str) -> Result<SessionSocket> {
    let (mut socket, _response) = connect_async(url)
        .await
        .with_context(|| format!("connecting websocket to {url}"))?;

    let hello = ClientMessage::Hello {
        protocol_version: PROTOCOL_VERSION,
        client: ClientInfo::new(
            "smutje-devcli",
            env!("CARGO_PKG_VERSION"),
            Platform::Unknown,
        ),
    };
    let frame = serde_json::to_string(&hello).context("encoding hello frame")?;
    socket
        .send(Message::text(frame))
        .await
        .context("sending hello frame")?;

    let reply = next_message(&mut socket)
        .await?
        .context("server closed the socket during the handshake")?;

    match reply {
        ServerMessage::Hello { server } => {
            if server.compatibility == Compatibility::Incompatible {
                bail!(
                    "server rejected the handshake as incompatible (server protocol {}, minimum {}); upgrade smutje-devcli",
                    server.protocol_version,
                    server.min_supported_protocol_version
                );
            }
            Ok(socket)
        }
        ServerMessage::Error { code, message } => {
            bail!("server rejected the handshake: {code}: {message}")
        }
        other => bail!("unexpected first server frame: {other:?}"),
    }
}

/// Reads the next decoded server frame, answering pings along the way.
///
/// Returns `Ok(None)` when the server closes the socket.
pub async fn next_message(socket: &mut SessionSocket) -> Result<Option<ServerMessage>> {
    loop {
        let Some(frame) = socket.next().await else {
            return Ok(None);
        };
        match frame.context("reading websocket frame")? {
            Message::Text(text) => {
                let text = text.as_str();
                let message = serde_json::from_str(text)
                    .with_context(|| format!("decoding server frame: {text}"))?;
                return Ok(Some(message));
            }
            Message::Binary(_) | Message::Pong(_) | Message::Frame(_) => {}
            Message::Ping(payload) => {
                socket
                    .send(Message::Pong(payload))
                    .await
                    .context("replying to websocket ping")?;
            }
            Message::Close(_) => return Ok(None),
        }
    }
}

/// Sends a close frame and shuts the socket down.
pub async fn close(socket: &mut SessionSocket) -> Result<()> {
    socket.close(None).await.context("closing websocket")
}
