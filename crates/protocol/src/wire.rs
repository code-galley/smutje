// SPDX-License-Identifier: AGPL-3.0-or-later
//! WebSocket framing and the connection handshake.

use serde::{Deserialize, Serialize};

use crate::{
    MIN_SUPPORTED_PROTOCOL_VERSION, PROTOCOL_VERSION,
    event::{Event, PermissionDecision},
    model::Platform,
};

/// Descriptive information about the connecting client or executor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientInfo {
    /// Client name, for example `smutje-client` or `smutje-devcli`.
    pub name: String,
    /// Client package version.
    pub version: String,
    /// Platform the client runs on.
    #[serde(default)]
    pub platform: Platform,
}

impl ClientInfo {
    /// Builds client info for this process.
    #[must_use]
    pub fn new(name: impl Into<String>, version: impl Into<String>, platform: Platform) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
            platform,
        }
    }
}

/// How well a peer's protocol version matches this server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Compatibility {
    /// The peer speaks exactly the server's protocol version.
    Compatible,
    /// The peer speaks an older but still supported version.
    Outdated,
    /// The peer cannot talk to this server.
    Incompatible,
}

impl Compatibility {
    /// Returns whether the connection may proceed.
    #[must_use]
    pub const fn is_accepted(self) -> bool {
        matches!(self, Self::Compatible | Self::Outdated)
    }
}

/// Classifies a peer protocol version against this build.
///
/// * below [`MIN_SUPPORTED_PROTOCOL_VERSION`] - incompatible (too old),
/// * between the minimum and [`PROTOCOL_VERSION`] - outdated but accepted,
/// * exactly [`PROTOCOL_VERSION`] - compatible,
/// * above [`PROTOCOL_VERSION`] - incompatible (server must be upgraded).
#[must_use]
pub const fn compatibility_for(peer_version: u32) -> Compatibility {
    if peer_version < MIN_SUPPORTED_PROTOCOL_VERSION || peer_version > PROTOCOL_VERSION {
        Compatibility::Incompatible
    } else if peer_version < PROTOCOL_VERSION {
        Compatibility::Outdated
    } else {
        Compatibility::Compatible
    }
}

/// First frame sent by a client after the WebSocket is open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    /// Protocol handshake. Must be the first frame.
    Hello {
        /// Protocol version the client implements.
        protocol_version: u32,
        /// Client description.
        client: ClientInfo,
    },
    /// Answer to a permission prompt.
    PermissionResponse {
        /// Prompt being answered.
        request_id: String,
        /// Chosen decision.
        decision: PermissionDecision,
    },
}

/// First frame sent by the server after receiving [`ClientMessage::Hello`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    /// Handshake result.
    Hello {
        /// Version negotiation result.
        server: ServerHello,
    },
    /// One live or replayed session event.
    Event {
        /// The event.
        event: Event,
    },
    /// A protocol or authorization error; the server closes the socket after
    /// sending it.
    Error {
        /// Stable error code.
        code: String,
        /// Human readable explanation.
        message: String,
    },
}

/// Contents of [`ServerMessage::Hello`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerHello {
    /// Protocol version the server implements.
    pub protocol_version: u32,
    /// Oldest protocol version the server accepts.
    pub min_supported_protocol_version: u32,
    /// Compatibility classification for the peer.
    pub compatibility: Compatibility,
}

impl ServerHello {
    /// Builds the handshake response for a peer version.
    #[must_use]
    pub fn for_peer(peer_version: u32) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            min_supported_protocol_version: MIN_SUPPORTED_PROTOCOL_VERSION,
            compatibility: compatibility_for(peer_version),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compatibility_matrix() {
        assert_eq!(compatibility_for(0), Compatibility::Incompatible);
        assert_eq!(
            compatibility_for(MIN_SUPPORTED_PROTOCOL_VERSION.saturating_sub(1)),
            Compatibility::Incompatible
        );
        assert_eq!(
            compatibility_for(PROTOCOL_VERSION),
            Compatibility::Compatible
        );
        assert_eq!(
            compatibility_for(PROTOCOL_VERSION + 1),
            Compatibility::Incompatible
        );
    }

    #[test]
    fn outdated_when_min_is_below_current() {
        if MIN_SUPPORTED_PROTOCOL_VERSION < PROTOCOL_VERSION {
            assert_eq!(
                compatibility_for(MIN_SUPPORTED_PROTOCOL_VERSION),
                Compatibility::Outdated
            );
        }
    }

    #[test]
    fn handshake_frames_round_trip() {
        let hello = ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            client: ClientInfo::new("devcli", "0.1.0", Platform::Macos),
        };
        let json = serde_json::to_value(&hello).unwrap();
        assert_eq!(json["type"], "hello");
        assert_eq!(json["protocol_version"], PROTOCOL_VERSION);
        let back: ClientMessage = serde_json::from_value(json).unwrap();
        assert_eq!(back, hello);

        let reply = ServerMessage::Hello {
            server: ServerHello::for_peer(PROTOCOL_VERSION),
        };
        let json = serde_json::to_value(&reply).unwrap();
        assert_eq!(json["server"]["compatibility"], "compatible");
        let back: ServerMessage = serde_json::from_value(json).unwrap();
        assert_eq!(back, reply);
    }
}
