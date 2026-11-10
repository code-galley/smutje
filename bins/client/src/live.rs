// SPDX-License-Identifier: AGPL-3.0-or-later
//! Session event WebSocket.
//!
//! One connection per open session. The first frame is always a protocol
//! `hello`; afterwards the server replays from `after` and streams live events.
//! Reconnects use exponential backoff and resume from the last applied event id.

use ewebsock::{Options, WsEvent, WsMessage, WsReceiver, WsSender};
use serde::Deserialize;
use serde_json::Value;
use smutje_protocol::{
    ClientInfo, ClientMessage, EventId, PROTOCOL_VERSION, ServerHello, SessionId,
};

use crate::{platform, reducer::SessionState};

/// One parsed frame from the server.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerFrame {
    /// Protocol handshake result.
    Hello {
        /// Version negotiation result.
        server: ServerHello,
    },
    /// A session event.
    Event {
        /// Event envelope.
        event: RawEvent,
    },
    /// Fatal protocol or authorization error.
    Error {
        /// Stable error code.
        code: String,
        /// Human readable explanation.
        message: String,
    },
}

/// Event envelope with an untyped payload.
///
/// We parse the payload separately so a newer server's unknown event type does
/// not make the whole frame unreadable - and so the resume cursor still
/// advances.
#[derive(Debug, Deserialize)]
pub struct RawEvent {
    /// Server-assigned id.
    pub id: EventId,
    /// Raw payload, decoded on a best-effort basis.
    #[serde(default)]
    pub payload: Value,
}

/// Parses a text frame.
pub fn parse_server_frame(text: &str) -> Result<ServerFrame, String> {
    serde_json::from_str(text).map_err(|error| error.to_string())
}

/// State of the live connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LinkState {
    /// No session is open.
    #[default]
    Idle,
    /// TCP/WebSocket connect in progress.
    Connecting,
    /// Socket open, waiting for the server hello.
    Handshake,
    /// Receiving events.
    Open,
    /// Waiting to reconnect.
    Retrying,
    /// Gave up (protocol mismatch or server error).
    Failed,
}

impl LinkState {
    /// Short status label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Connecting => "connecting",
            Self::Handshake => "handshake",
            Self::Open => "live",
            Self::Retrying => "reconnecting",
            Self::Failed => "failed",
        }
    }

    /// Whether events are currently flowing.
    #[must_use]
    pub const fn is_open(self) -> bool {
        matches!(self, Self::Open)
    }
}

/// Result of a poll pass, used for one-shot toasts.
#[derive(Debug, Default)]
pub struct LiveOutcome {
    /// A new compaction marker was applied.
    pub compacted: bool,
    /// A fatal error worth showing to the user.
    pub error: Option<String>,
}

/// Live session socket state.
#[derive(Default)]
pub struct Live {
    sender: Option<WsSender>,
    receiver: Option<WsReceiver>,
    /// Session this socket belongs to.
    pub session_id: Option<SessionId>,
    /// Current link state.
    pub state: LinkState,
    /// Server handshake reply.
    pub hello: Option<ServerHello>,
    /// Last error, kept for the status bar.
    pub error: Option<String>,
    /// Last event id applied to the session state.
    pub last_event_id: Option<EventId>,
    retry_at: f64,
    attempt: u32,
}

impl Live {
    /// Closes any socket and forgets the session.
    pub fn close(&mut self) {
        self.receiver = None;
        self.sender = None;
        self.session_id = None;
        self.state = LinkState::Idle;
        self.hello = None;
        self.error = None;
        self.last_event_id = None;
        self.retry_at = 0.0;
        self.attempt = 0;
    }

    /// Opens a session socket and resumes after `after`.
    pub fn connect(
        &mut self,
        ctx: &egui::Context,
        base: &str,
        token: &str,
        session_id: SessionId,
        after: Option<EventId>,
        now: f64,
    ) {
        self.receiver = None;
        self.sender = None;
        self.session_id = Some(session_id);
        self.last_event_id = after;
        self.hello = None;
        self.error = None;
        self.state = LinkState::Connecting;

        let Some(url) = session_socket_url(base, token, session_id, after) else {
            self.state = LinkState::Failed;
            self.error = Some("invalid server URL for the event stream".to_owned());
            return;
        };

        let wake_ctx = ctx.clone();
        let wake = move || wake_ctx.request_repaint();
        match ewebsock::connect_with_wakeup(url, Options::default(), wake) {
            Ok((sender, receiver)) => {
                self.sender = Some(sender);
                self.receiver = Some(receiver);
            }
            Err(error) => {
                self.error = Some(redact_token(&error, token));
                self.schedule_retry(now);
            }
        }
    }

    /// Reconnects immediately, resuming from the last applied event.
    pub fn reconnect(&mut self, ctx: &egui::Context, base: &str, token: &str, now: f64) {
        let Some(session_id) = self.session_id else {
            return;
        };
        let after = self.last_event_id;
        self.attempt = 0;
        self.connect(ctx, base, token, session_id, after, now);
    }

    /// Polls the socket and folds events into `session`.
    pub fn poll(
        &mut self,
        ctx: &egui::Context,
        base: &str,
        token: &str,
        session: &mut SessionState,
        now: f64,
    ) -> LiveOutcome {
        let mut outcome = LiveOutcome::default();
        let mut events = Vec::new();
        if let Some(receiver) = &self.receiver {
            while let Some(event) = receiver.try_recv() {
                events.push(event);
            }
        }

        for event in events {
            match event {
                WsEvent::Opened => {
                    self.state = LinkState::Handshake;
                    self.send_hello();
                }
                WsEvent::Message(WsMessage::Text(text)) => {
                    self.handle_text(&text, session, &mut outcome);
                }
                WsEvent::Message(_) => {
                    // Binary and control frames carry no session data.
                }
                WsEvent::Error(message) => {
                    let message = redact_token(&message, token);
                    self.error = Some(message.clone());
                    let first = self.attempt == 0;
                    self.schedule_retry(now);
                    if first {
                        outcome.error = Some(message);
                    }
                }
                WsEvent::Closed => {
                    self.receiver = None;
                    self.sender = None;
                    if self.state != LinkState::Failed {
                        self.schedule_retry(now);
                    }
                }
            }
        }

        if self.state == LinkState::Retrying
            && now >= self.retry_at
            && let Some(session_id) = self.session_id
        {
            let after = self.last_event_id;
            self.connect(ctx, base, token, session_id, after, now);
        }

        outcome
    }

    fn handle_text(&mut self, text: &str, session: &mut SessionState, outcome: &mut LiveOutcome) {
        let frame = match parse_server_frame(text) {
            Ok(frame) => frame,
            Err(error) => {
                self.error = Some(format!("malformed server frame: {error}"));
                return;
            }
        };

        match frame {
            ServerFrame::Hello { server } => {
                if server.compatibility.is_accepted() {
                    self.hello = Some(server);
                    self.state = LinkState::Open;
                    self.attempt = 0;
                    self.error = None;
                } else {
                    self.state = LinkState::Failed;
                    self.error = Some(format!(
                        "incompatible protocol: client {} / server {}",
                        PROTOCOL_VERSION, server.protocol_version
                    ));
                    self.receiver = None;
                    self.sender = None;
                }
            }
            ServerFrame::Event { event } => {
                if let Some(id) = self.last_event_id {
                    if event.id > id {
                        self.last_event_id = Some(event.id);
                    }
                } else {
                    self.last_event_id = Some(event.id);
                }
                session.last_event_id = self.last_event_id;

                let before = session.compacted.len();
                session.apply_payload_json(&event.payload);
                if session.compacted.len() > before {
                    outcome.compacted = true;
                }
            }
            ServerFrame::Error { code, message } => {
                self.state = LinkState::Failed;
                self.error = Some(format!("{code}: {message}"));
                outcome.error = Some(format!("{code}: {message}"));
                self.receiver = None;
                self.sender = None;
            }
        }
    }

    fn send_hello(&mut self) {
        let hello = ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            client: ClientInfo::new(
                "smutje-client",
                env!("CARGO_PKG_VERSION"),
                platform::platform(),
            ),
        };
        let Ok(text) = serde_json::to_string(&hello) else {
            self.error = Some("could not encode the handshake".to_owned());
            return;
        };
        if let Some(sender) = &mut self.sender {
            sender.send(WsMessage::Text(text));
        }
    }

    fn schedule_retry(&mut self, now: f64) {
        self.receiver = None;
        self.sender = None;
        self.state = LinkState::Retrying;
        let delay = match self.attempt {
            0 => 1.0,
            1 => 2.0,
            2 => 4.0,
            3 => 8.0,
            4 => 16.0,
            _ => 30.0,
        };
        self.attempt = self.attempt.saturating_add(1);
        self.retry_at = now + delay;
    }
}

/// Removes the bearer token from an error string before it reaches the UI.
fn redact_token(text: &str, token: &str) -> String {
    if token.is_empty() {
        text.to_owned()
    } else {
        text.replace(token, "<redacted>")
    }
}

/// Builds the socket URL with the token and resume cursor.
#[must_use]
pub fn session_socket_url(
    base: &str,
    token: &str,
    session_id: SessionId,
    after: Option<EventId>,
) -> Option<String> {
    let raw = format!(
        "{}/api/v1/sessions/{session_id}/events/ws",
        base.trim_end_matches('/')
    );
    let mut url = url::Url::parse(&raw).ok()?;
    let scheme: &'static str = match url.scheme() {
        "https" => "wss",
        "http" => "ws",
        "ws" => "ws",
        "wss" => "wss",
        _ => return None,
    };
    url.set_scheme(scheme).ok()?;
    if !token.is_empty() {
        url.query_pairs_mut().append_pair("token", token);
    }
    if let Some(after) = after {
        url.query_pairs_mut()
            .append_pair("after", &after.get().to_string());
    }
    Some(url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_frames_parse() {
        let frame = parse_server_frame(
            r#"{"type":"hello","server":{"protocol_version":1,"min_supported_protocol_version":1,"compatibility":"compatible"}}"#,
        )
        .expect("hello");
        match frame {
            ServerFrame::Hello { server } => {
                assert!(server.compatibility.is_accepted());
            }
            _ => panic!("expected hello"),
        }
    }

    #[test]
    fn unknown_event_payloads_are_ignored_but_keep_the_cursor() {
        let frame = parse_server_frame(
            r#"{"type":"event","event":{"id":42,"payload":{"type":"a_future_event"}}}"#,
        )
        .expect("event");
        match frame {
            ServerFrame::Event { event } => {
                assert_eq!(event.id.get(), 42);
                assert!(
                    serde_json::from_value::<smutje_protocol::EventPayload>(event.payload.clone())
                        .is_err()
                );
            }
            _ => panic!("expected event"),
        }
    }

    #[test]
    fn socket_url_uses_ws_and_encodes_resume() {
        let session = SessionId::from_uuid(uuid::Uuid::from_u128(7));
        let url = session_socket_url(
            "https://example.com/",
            "a b",
            session,
            Some(EventId::new(9)),
        )
        .expect("url");
        assert!(url.starts_with("wss://example.com/api/v1/sessions/"));
        assert!(url.contains("token=a+b"));
        assert!(url.contains("after=9"));
    }
}
