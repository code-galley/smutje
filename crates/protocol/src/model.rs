// SPDX-License-Identifier: AGPL-3.0-or-later
//! Core domain model: users, devices, projects, sessions, messages, and parts.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::ids::{DeviceId, MessageId, PartId, ProjectId, SessionId, UserId};

/// A user account.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    /// Stable account identifier.
    pub id: UserId,
    /// Human readable display name.
    pub display_name: String,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last modification timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Operating system or runtime a device runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    /// Linux desktop.
    Linux,
    /// macOS desktop.
    Macos,
    /// Windows desktop.
    Windows,
    /// Android.
    Android,
    /// iOS.
    Ios,
    /// Browser (WebAssembly).
    Web,
    /// Headless server node.
    Server,
    /// Unknown or unreported platform.
    #[default]
    Unknown,
}

/// What a device is able to do in the harness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DeviceCapabilities {
    /// Whether the device can host an executor (run the agent loop and tools).
    pub can_execute: bool,
    /// Whether the device can spawn shell processes.
    pub has_shell: bool,
    /// Whether the device can run language servers.
    pub has_lsp: bool,
    /// Whether the device can run MCP servers.
    pub has_mcp: bool,
}

impl DeviceCapabilities {
    /// Capabilities of a full desktop executor.
    #[must_use]
    pub const fn desktop_executor() -> Self {
        Self {
            can_execute: true,
            has_shell: true,
            has_lsp: true,
            has_mcp: true,
        }
    }

    /// Capabilities of a controller-only device such as a phone or browser.
    #[must_use]
    pub const fn controller_only() -> Self {
        Self {
            can_execute: false,
            has_shell: false,
            has_lsp: false,
            has_mcp: false,
        }
    }
}

/// A registered device belonging to a user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    /// Stable device identifier.
    pub id: DeviceId,
    /// Owning user.
    pub user_id: UserId,
    /// User-chosen device name.
    pub name: String,
    /// Platform the device runs on.
    pub platform: Platform,
    /// What the device can do.
    pub capabilities: DeviceCapabilities,
    /// Last time the device was seen by the server.
    pub last_seen_at: Option<DateTime<Utc>>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
}

/// A project: a Jujutsu repository plus its configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// Stable project identifier.
    pub id: ProjectId,
    /// User who owns the project.
    pub owner_id: UserId,
    /// Display name.
    pub name: String,
    /// Optional description.
    pub description: Option<String>,
    /// Container image used for the project sandbox, if configured.
    pub sandbox_image: Option<String>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last modification timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Lifecycle state of a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    /// A turn is in flight: the server has accepted a turn for this session
    /// and has not finished it. A session that has never run a turn is
    /// `Idle` — `Active` is never the state of a fresh session.
    #[default]
    Active,
    /// No work in flight; waiting for the next user message.
    Idle,
    /// The agent is blocked on a permission prompt.
    WaitingForPermission,
    /// The session is moving between executors.
    Migrating,
    /// The session was archived by the user.
    Archived,
}

/// A conversation between a user and the agent inside a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// Stable session identifier.
    pub id: SessionId,
    /// Project the session belongs to.
    pub project_id: ProjectId,
    /// Human readable title.
    pub title: String,
    /// Current lifecycle state.
    pub status: SessionStatus,
    /// Device currently executing the agent loop, if any.
    pub executor_device_id: Option<DeviceId>,
    /// Agent/mode name (for example `build` or `plan`).
    pub agent: Option<String>,
    /// Model identifier in `provider/model` form.
    pub model: Option<String>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last modification timestamp.
    pub updated_at: DateTime<Utc>,
}

/// Who authored a message.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Author {
    /// User that sent the message, if it came from a person.
    pub user_id: Option<UserId>,
    /// Device that sent the message, if known.
    pub device_id: Option<DeviceId>,
    /// Cached display name for rendering.
    pub display_name: Option<String>,
}

/// Role of a message in the conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    /// A message written by a human.
    #[default]
    User,
    /// A message produced by the model.
    Assistant,
    /// System or harness instructions.
    System,
    /// Tool output promoted to a message.
    Tool,
}

/// One atomic piece of a message.
///
/// Parts are self-describing on the wire so clients can render unknown part
/// types gracefully in future protocol versions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Part {
    /// Plain or markdown text.
    Text {
        /// Part identifier.
        id: PartId,
        /// Text content.
        text: String,
    },
    /// Model reasoning / thinking output.
    Reasoning {
        /// Part identifier.
        id: PartId,
        /// Reasoning text.
        text: String,
    },
    /// A request by the model to run a tool.
    ToolCall {
        /// Part identifier.
        id: PartId,
        /// Provider-assigned call id used to correlate the result.
        call_id: String,
        /// Tool name.
        tool: String,
        /// Tool input, validated against the tool's JSON schema.
        input: serde_json::Value,
    },
    /// The result of a tool call.
    ToolResult {
        /// Part identifier.
        id: PartId,
        /// Call id this result belongs to.
        call_id: String,
        /// Tool name.
        tool: String,
        /// Textual output shown to the model and the user.
        output: String,
        /// Whether the tool reported a failure.
        #[serde(default)]
        is_error: bool,
        /// Optional structured metadata (exit code, duration, ...).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        metadata: Option<serde_json::Value>,
    },
    /// A unified diff of a file change.
    FileDiff {
        /// Part identifier.
        id: PartId,
        /// Project-relative file path.
        path: String,
        /// Unified diff text.
        patch: String,
        /// Number of added lines.
        #[serde(default)]
        additions: u32,
        /// Number of removed lines.
        #[serde(default)]
        deletions: u32,
    },
}

impl Part {
    /// Returns the part's identifier.
    #[must_use]
    pub const fn id(&self) -> PartId {
        match self {
            Self::Text { id, .. }
            | Self::Reasoning { id, .. }
            | Self::ToolCall { id, .. }
            | Self::ToolResult { id, .. }
            | Self::FileDiff { id, .. } => *id,
        }
    }
}

/// A full message with its ordered parts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// Stable message identifier.
    pub id: MessageId,
    /// Session the message belongs to.
    pub session_id: SessionId,
    /// Message role.
    pub role: MessageRole,
    /// Ordered message content.
    pub parts: Vec<Part>,
    /// Who sent the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<Author>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
}

impl Message {
    /// Concatenates the text of all text parts, ignoring other part types.
    #[must_use]
    pub fn text(&self) -> String {
        let mut out = String::new();
        for part in &self.parts {
            if let Part::Text { text, .. } = part {
                out.push_str(text);
            }
        }
        out
    }
}

/// Current state of an executor node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutorState {
    /// Connected and able to accept work.
    Online,
    /// Connected but currently running a session.
    Busy,
    /// Not connected.
    #[default]
    Offline,
}

/// Broadcast status of an executor device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExecutorStatus {
    /// Device acting as the executor; `None` for the built-in server executor
    /// when it is not tied to a registered device.
    pub device_id: Option<DeviceId>,
    /// Current state.
    pub state: ExecutorState,
    /// Coarse load indicator in the range `0.0..=1.0`, if reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load: Option<f32>,
    /// When the executor was last seen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen_at: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use uuid::Uuid;

    use super::*;

    fn ts() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap()
    }

    fn part_id() -> PartId {
        PartId::from_uuid(Uuid::from_u128(7))
    }

    #[test]
    fn parts_are_tagged_and_round_trip() {
        let parts = vec![
            Part::Text {
                id: part_id(),
                text: "hello".into(),
            },
            Part::Reasoning {
                id: part_id(),
                text: "thinking".into(),
            },
            Part::ToolCall {
                id: part_id(),
                call_id: "call-1".into(),
                tool: "read".into(),
                input: serde_json::json!({ "path": "README.md" }),
            },
            Part::ToolResult {
                id: part_id(),
                call_id: "call-1".into(),
                tool: "read".into(),
                output: "contents".into(),
                is_error: false,
                metadata: None,
            },
            Part::FileDiff {
                id: part_id(),
                path: "src/lib.rs".into(),
                patch: "@@ -1 +1 @@".into(),
                additions: 1,
                deletions: 1,
            },
        ];

        for part in parts {
            let json = serde_json::to_value(&part).unwrap();
            assert!(json.get("type").is_some(), "part must be tagged: {json}");
            let back: Part = serde_json::from_value(json).unwrap();
            assert_eq!(back, part);
        }
    }

    #[test]
    fn message_text_concatenates_text_parts_only() {
        let msg = Message {
            id: MessageId::from_uuid(Uuid::from_u128(1)),
            session_id: SessionId::from_uuid(Uuid::from_u128(2)),
            role: MessageRole::Assistant,
            parts: vec![
                Part::Text {
                    id: part_id(),
                    text: "a".into(),
                },
                Part::Reasoning {
                    id: part_id(),
                    text: "ignored".into(),
                },
                Part::Text {
                    id: part_id(),
                    text: "b".into(),
                },
            ],
            author: None,
            created_at: ts(),
        };
        assert_eq!(msg.text(), "ab");
    }

    #[test]
    fn sessions_round_trip_and_defaults_are_stable() {
        let session = Session {
            id: SessionId::from_uuid(Uuid::from_u128(3)),
            project_id: ProjectId::from_uuid(Uuid::from_u128(4)),
            title: "First session".into(),
            status: SessionStatus::Idle,
            executor_device_id: Some(DeviceId::from_uuid(Uuid::from_u128(5))),
            agent: Some("build".into()),
            model: None,
            created_at: ts(),
            updated_at: ts(),
        };
        let json = serde_json::to_string(&session).unwrap();
        let back: Session = serde_json::from_str(&json).unwrap();
        assert_eq!(back, session);
    }
}
