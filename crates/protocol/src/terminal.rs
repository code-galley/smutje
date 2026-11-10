// SPDX-License-Identifier: AGPL-3.0-or-later
//! Interactive terminal wire types.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::ids::{ProjectId, SessionId, TerminalId};

/// Metadata about a terminal session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalInfo {
    /// Terminal identifier.
    pub id: TerminalId,
    /// Project that owns the terminal.
    pub project_id: ProjectId,
    /// Optional session the terminal was opened from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// User-visible title.
    pub title: String,
    /// Columns.
    pub cols: u16,
    /// Rows.
    pub rows: u16,
    /// Whether the shell is still running.
    pub alive: bool,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
}

/// Request body for `POST /api/v1/projects/{id}/terminals`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateTerminalRequest {
    /// Optional session link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
    /// Optional title.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Initial columns.
    pub cols: u16,
    /// Initial rows.
    pub rows: u16,
}

impl Default for CreateTerminalRequest {
    fn default() -> Self {
        Self {
            session_id: None,
            title: None,
            cols: 100,
            rows: 30,
        }
    }
}

/// Wrapper for terminal lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalList {
    /// Terminals of the project.
    pub items: Vec<TerminalInfo>,
}

/// Client-to-server terminal frames (WebSocket text frames).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TerminalClientMessage {
    /// Bytes typed or pasted into the terminal, base64-encoded.
    Input {
        /// Base64 (standard, no padding required) bytes.
        data: String,
    },
    /// Resize the PTY.
    Resize {
        /// Columns.
        cols: u16,
        /// Rows.
        rows: u16,
    },
    /// Close the terminal.
    Close,
}

/// Server-to-client terminal frames.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TerminalServerMessage {
    /// Terminal metadata, sent once on connect.
    Info {
        /// Metadata.
        terminal: TerminalInfo,
    },
    /// Output bytes, base64-encoded.
    Output {
        /// Base64 (standard, no padding required) bytes.
        data: String,
    },
    /// The shell exited.
    Exit {
        /// Exit code when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        code: Option<i32>,
    },
    /// A server-side error.
    Error {
        /// Human readable message.
        message: String,
    },
}

/// Query parameters for the terminal WebSocket.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalSocketQuery {
    /// Replay scrollback from this byte offset when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_frames_round_trip() {
        let message = TerminalClientMessage::Resize {
            cols: 120,
            rows: 40,
        };
        let json = serde_json::to_string(&message).unwrap();
        assert!(json.contains("\"type\":\"resize\""));
        let back: TerminalClientMessage = serde_json::from_str(&json).unwrap();
        assert_eq!(back, message);

        let output = TerminalServerMessage::Output {
            data: "aGVsbG8=".into(),
        };
        let json = serde_json::to_string(&output).unwrap();
        assert!(json.contains("\"type\":\"output\""));
        let back: TerminalServerMessage = serde_json::from_str(&json).unwrap();
        assert_eq!(back, output);
    }
}
