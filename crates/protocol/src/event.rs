// SPDX-License-Identifier: AGPL-3.0-or-later
//! Session event stream shared by the event log and the WebSocket hub.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    ids::{EventId, MessageId, PartId, SessionId},
    model::{Author, ExecutorStatus, Message, Session},
};

/// One entry in a session's ordered event log.
///
/// Event ids are assigned by the server and strictly increasing. A controller
/// can resume a stream by passing the id of the last event it has processed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// Server-assigned monotonic id.
    pub id: EventId,
    /// Session the event belongs to.
    pub session_id: SessionId,
    /// Server timestamp.
    pub created_at: DateTime<Utc>,
    /// Event body.
    pub payload: EventPayload,
}

/// Body of an [`Event`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventPayload {
    /// A complete message was appended to the session.
    MessageCreated {
        /// The new message.
        message: Message,
    },
    /// An existing message changed (for example after streaming finished).
    MessageUpdated {
        /// The updated message.
        message: Message,
    },
    /// Incremental text appended to a part while a model response streams.
    PartDelta {
        /// Message being streamed.
        message_id: MessageId,
        /// Part being streamed.
        part_id: PartId,
        /// Appended text.
        delta: String,
    },
    /// Session metadata changed (status, title, executor, ...).
    SessionUpdated {
        /// The updated session.
        session: Session,
    },
    /// The agent is blocked until a controller answers a permission prompt.
    PermissionAsked {
        /// Prompt to display and answer.
        prompt: PermissionPrompt,
    },
    /// A permission prompt was answered.
    PermissionResolved {
        /// Id of the prompt that was answered.
        request_id: String,
        /// The decision that won.
        decision: PermissionDecision,
        /// Who answered, when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decided_by: Option<Author>,
    },
    /// A handoff between executors made progress.
    HandoffProgress {
        /// Where the session is moving and how far it has got.
        progress: crate::executor::HandoffProgress,
    },
    /// Executor status for this session changed.
    ExecutorStatusChanged {
        /// New status.
        status: ExecutorStatus,
    },
    /// One model call finished and reported usage/cost.
    Usage {
        /// Qualified model identifier.
        model: String,
        /// Usage of the call.
        usage: crate::provider::TokenUsage,
    },
    /// Older conversation history was summarised to stay inside the context window.
    SessionCompacted {
        /// Summary inserted in place of the older messages.
        summary: String,
        /// Number of messages folded into the summary.
        removed_messages: u32,
    },
    /// A file changed during the turn, streamed for live diff display.
    FileDiff {
        /// Project-relative path.
        path: String,
        /// Unified diff.
        patch: String,
        /// Added lines.
        additions: u32,
        /// Removed lines.
        deletions: u32,
    },
    /// The executor checkpointed the project in jj and (possibly) pushed it.
    SyncCheckpoint {
        /// The checkpointed change.
        change: crate::sync::SyncChange,
        /// Conflicts present after the checkpoint.
        #[serde(default)]
        conflicts: Vec<crate::sync::SyncConflict>,
        /// Whether the change reached the authoritative remote.
        pushed: bool,
    },
}

/// A question routed to all connected controllers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionPrompt {
    /// Stable id used to answer the prompt.
    pub request_id: String,
    /// Tool that triggered the prompt.
    pub tool: String,
    /// Human readable description of the requested action.
    pub description: String,
    /// Choices offered to the user; the first is the default.
    pub choices: Vec<PermissionDecision>,
    /// Whether any Editor may answer (multiplayer) or only the requester.
    #[serde(default = "default_true")]
    pub any_editor: bool,
}

fn default_true() -> bool {
    true
}

/// Outcome of a permission prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDecision {
    /// Run the action once.
    AllowOnce,
    /// Run the action and remember the decision for the session.
    AllowSession,
    /// Run the action and remember it permanently for the project.
    AllowAlways,
    /// Refuse the action once.
    DenyOnce,
    /// Refuse the action and remember the decision for the session.
    DenySession,
    /// Refuse the action permanently for the project.
    DenyAlways,
}

impl PermissionDecision {
    /// Returns whether the decision grants the requested action.
    #[must_use]
    pub const fn is_allow(self) -> bool {
        matches!(
            self,
            Self::AllowOnce | Self::AllowSession | Self::AllowAlways
        )
    }
}

/// Convenience constructor for message-created events.
#[must_use]
pub fn message_created(message: Message) -> EventPayload {
    EventPayload::MessageCreated { message }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use uuid::Uuid;

    use super::*;
    use crate::{
        ids::{MessageId, PartId},
        model::{MessageRole, Part},
    };

    fn ts() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 2, 3, 4, 5, 6).unwrap()
    }

    fn sample_message(session_id: SessionId) -> Message {
        let part_id = PartId::from_uuid(Uuid::from_u128(11));
        Message {
            id: MessageId::from_uuid(Uuid::from_u128(12)),
            session_id,
            role: MessageRole::User,
            parts: vec![Part::Text {
                id: part_id,
                text: "hi".into(),
            }],
            author: Some(Author {
                user_id: None,
                device_id: None,
                display_name: Some("tester".into()),
            }),
            created_at: ts(),
        }
    }

    #[test]
    fn payloads_are_tagged_and_round_trip() {
        let session_id = SessionId::from_uuid(Uuid::from_u128(1));
        let payloads = vec![
            EventPayload::MessageCreated {
                message: sample_message(session_id),
            },
            EventPayload::PartDelta {
                message_id: MessageId::from_uuid(Uuid::from_u128(2)),
                part_id: PartId::from_uuid(Uuid::from_u128(3)),
                delta: "chunk".into(),
            },
            EventPayload::PermissionAsked {
                prompt: PermissionPrompt {
                    request_id: "req-1".into(),
                    tool: "bash".into(),
                    description: "run cargo test".into(),
                    choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
                    any_editor: true,
                },
            },
            EventPayload::PermissionResolved {
                request_id: "req-1".into(),
                decision: PermissionDecision::AllowSession,
                decided_by: None,
            },
            EventPayload::ExecutorStatusChanged {
                status: ExecutorStatus {
                    device_id: None,
                    state: crate::model::ExecutorState::Online,
                    load: Some(0.25),
                    last_seen_at: Some(ts()),
                },
            },
        ];

        for payload in payloads {
            let json = serde_json::to_value(&payload).unwrap();
            assert!(json.get("type").is_some(), "payload must be tagged: {json}");
            let back: EventPayload = serde_json::from_value(json).unwrap();
            assert_eq!(back, payload);
        }
    }

    #[test]
    fn decision_helpers() {
        assert!(PermissionDecision::AllowAlways.is_allow());
        assert!(!PermissionDecision::DenyOnce.is_allow());
    }
}
