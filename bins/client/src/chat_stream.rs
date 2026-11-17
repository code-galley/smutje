// SPDX-License-Identifier: AGPL-3.0-or-later
//! The derived transcript stream (D-38, D-39, D-40, D-43).
//!
//! This module turns protocol parts into the ordered rows the transcript
//! paints. It is deliberately free of egui types so it can be unit tested
//! without a window and reused unchanged by the focus mode (D-38):
//! [`items`] is the only mapping from [`SessionState`] to the transcript, and
//! [`presentation`] is the pure choice of which component a resolved tool call
//! becomes.
//!
//! - **D-39:** every item is keyed by its own part id, so the row a user is
//!   watching while a part streams is the same row once the part is committed.
//! - **D-40:** one [`StreamItem::ToolRun`] per call, carrying the result when
//!   it lands. The compact row is the same item before and after; a result
//!   whose call is absent is its own [`StreamItem::OrphanResult`] at the
//!   position it arrived, not appended to another call's row.
//! - **D-43:** the user's own message is [`StreamItem::Prose`] with
//!   `role == MessageRole::User`, so one flat ordered list covers both sides of
//!   the conversation.
//!
//! The painter never scans `SessionState::messages` for tool results: pairing,
//! ordering and orphan placement are facts this module owns.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use smutje_protocol::{MessageId, MessageRole, Part, PartId};

use crate::reducer::SessionState;

/// The identity of one painted row.
///
/// A part id is stable from a part's first delta through its commit (D-39), so
/// `push_id(item.key())` keeps per-item egui state across a commit. This plan
/// declares exactly one variant; plan 04 adds the compaction anchor in the same
/// edit that constructs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKey {
    /// A row derived from one protocol part.
    Part(PartId),
}

/// The header facts of the message an item belongs to.
///
/// Carried on every item so the painter never looks a message up by id — that
/// lookup would be the second walk D-38 forbids.
#[derive(Debug, Clone, Copy)]
pub struct MessageRef<'a> {
    /// Message the part belongs to.
    pub id: MessageId,
    /// Who authored the message.
    pub role: MessageRole,
    /// Creation timestamp, for the header's time.
    pub at: DateTime<Utc>,
    /// Cached display name of the author, when the server sent one.
    pub author: Option<&'a str>,
}

/// A tool call, as a row needs it.
///
/// It does not carry the call id: the id is only needed by the pairing pass
/// inside [`items`], and the row is keyed by its part id (D-39/D-40).
#[derive(Debug, Clone, Copy)]
pub struct ToolRef<'a> {
    /// Tool name, e.g. `read` or `bash`.
    pub tool: &'a str,
    /// Input the model supplied, validated against the tool's schema.
    pub input: &'a serde_json::Value,
}

/// A tool result, as a row needs it.
#[derive(Debug, Clone, Copy)]
pub struct ToolResultRef<'a> {
    /// Tool name, e.g. `read` or `bash`.
    pub tool: &'a str,
    /// Textual output shown to the user.
    pub output: &'a str,
    /// Whether the tool reported a failure.
    pub is_error: bool,
}

/// One row of the transcript.
///
/// D-41's sixth variant, `CompactionMarker`, arrives in plan 04 together with
/// the reducer anchor it reads.
#[derive(Debug, Clone)]
pub enum StreamItem<'a> {
    /// A message's prose; `message.role` decides the ground it paints on.
    Prose {
        /// Row identity.
        key: ItemKey,
        /// The message this row belongs to.
        message: MessageRef<'a>,
        /// The text itself.
        text: &'a str,
    },
    /// Model reasoning, painted as a collapsible block.
    Thinking {
        /// Row identity.
        key: ItemKey,
        /// The message this row belongs to.
        message: MessageRef<'a>,
        /// The reasoning text.
        text: &'a str,
    },
    /// One tool call, with its result when it has landed (D-40).
    ToolRun {
        /// Row identity.
        key: ItemKey,
        /// The message this row belongs to.
        message: MessageRef<'a>,
        /// The call itself.
        call: ToolRef<'a>,
        /// The result, once it has arrived.
        result: Option<ToolResultRef<'a>>,
    },
    /// A result whose call is absent from the conversation (D-40).
    OrphanResult {
        /// Row identity.
        key: ItemKey,
        /// The message this row belongs to.
        message: MessageRef<'a>,
        /// The result that has no call.
        result: ToolResultRef<'a>,
    },
    /// A `Part::FileDiff`, for totality over [`Part`].
    ///
    /// No production source emits this part this milestone (Pitfall 6): live
    /// diffs arrive as an event into `SessionState::live_diffs`. The arm exists
    /// so a protocol-legal part can never fall through unpainted.
    FileDiff {
        /// Row identity.
        key: ItemKey,
        /// The message this row belongs to.
        message: MessageRef<'a>,
        /// Project-relative path.
        path: &'a str,
        /// Unified diff text.
        patch: &'a str,
        /// Added lines.
        additions: u32,
        /// Removed lines.
        deletions: u32,
    },
}

impl<'a> StreamItem<'a> {
    /// The row's identity, used as the egui id salt for its state.
    #[must_use]
    pub const fn key(&self) -> ItemKey {
        match self {
            Self::Prose { key, .. }
            | Self::Thinking { key, .. }
            | Self::ToolRun { key, .. }
            | Self::OrphanResult { key, .. }
            | Self::FileDiff { key, .. } => *key,
        }
    }

    /// The message this row belongs to.
    ///
    /// Every variant in this plan is message-bearing; the `Option` is the
    /// type-level place plan 04's compaction marker returns `None`.
    #[must_use]
    pub fn message(&self) -> Option<MessageRef<'a>> {
        match self {
            Self::Prose { message, .. }
            | Self::Thinking { message, .. }
            | Self::ToolRun { message, .. }
            | Self::OrphanResult { message, .. }
            | Self::FileDiff { message, .. } => Some(*message),
        }
    }
}

/// Which component a tool call becomes.
///
/// A pure function of the tool name and whether a result exists, so the choice
/// is unit-testable and Phase 5 reuses it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presentation {
    /// The compact `→ verb target · detail` line.
    Line,
    /// A command and its output.
    Shell,
    /// A card with a diff or text body.
    Card,
}

/// Chooses the component a tool call paints as.
///
/// `bash` is a [`Presentation::Line`] while running and only resolves into a
/// [`Presentation::Shell`], because a shell block with no output would print an
/// empty card. The edit family and `task` are cards from the first frame;
/// everything else stays a line.
#[must_use]
pub fn presentation(tool: &str, resolved: bool) -> Presentation {
    match tool {
        "bash" if resolved => Presentation::Shell,
        "edit" | "write" | "multiedit" | "patch" | "task" => Presentation::Card,
        _ => Presentation::Line,
    }
}

/// Returns the transcript rows for `state`, in paint order.
///
/// Two passes and no special cases after them: index results and call ids
/// first, then emit in message and part order. `state.messages` is already
/// `created_at`-sorted by `reducer::upsert`, so the walk is the paint order.
#[must_use]
pub fn items(state: &SessionState) -> Vec<StreamItem<'_>> {
    // First pass: every result by call id (first wins) and every call id, so a
    // result can be attached to its call's row and an orphan can be told apart
    // from a result that merely arrived late.
    let mut results: HashMap<&str, &Part> = HashMap::new();
    let mut calls: HashSet<&str> = HashSet::new();
    for message in &state.messages {
        for part in &message.parts {
            match part {
                Part::ToolCall { call_id, .. } => {
                    calls.insert(call_id.as_str());
                }
                Part::ToolResult { call_id, .. } => {
                    results.entry(call_id.as_str()).or_insert(part);
                }
                _ => {}
            }
        }
    }

    // Second pass: emit one item per paintable part, at its own position.
    let mut items = Vec::new();
    for message in &state.messages {
        let message_ref = MessageRef {
            id: message.id,
            role: message.role,
            at: message.created_at,
            author: message
                .author
                .as_ref()
                .and_then(|author| author.display_name.as_deref()),
        };
        for part in &message.parts {
            match part {
                Part::Text { id, text } => {
                    // A fresh message carries an empty text part; painting it
                    // would be a blank row (kept from the old painter).
                    if text.is_empty() {
                        continue;
                    }
                    items.push(StreamItem::Prose {
                        key: ItemKey::Part(*id),
                        message: message_ref,
                        text,
                    });
                }
                Part::Reasoning { id, text } => {
                    if text.trim().is_empty() {
                        continue;
                    }
                    items.push(StreamItem::Thinking {
                        key: ItemKey::Part(*id),
                        message: message_ref,
                        text,
                    });
                }
                Part::ToolCall {
                    id,
                    call_id,
                    tool,
                    input,
                } => {
                    // D-41 makes the todo list chrome; a row that resolves into
                    // nothing would be noise.
                    if tool == "todowrite" || tool == "todoread" {
                        continue;
                    }
                    items.push(StreamItem::ToolRun {
                        key: ItemKey::Part(*id),
                        message: message_ref,
                        call: ToolRef { tool, input },
                        result: results
                            .get(call_id.as_str())
                            .and_then(|part| tool_result_ref(part)),
                    });
                }
                Part::ToolResult { id, call_id, .. } => {
                    // Attached to its call's row above: that is what makes the
                    // row resolve in place instead of appending a second one.
                    if calls.contains(call_id.as_str()) {
                        continue;
                    }
                    let Some(result) = tool_result_ref(part) else {
                        continue;
                    };
                    items.push(StreamItem::OrphanResult {
                        key: ItemKey::Part(*id),
                        message: message_ref,
                        result,
                    });
                }
                Part::FileDiff {
                    id,
                    path,
                    patch,
                    additions,
                    deletions,
                } => {
                    items.push(StreamItem::FileDiff {
                        key: ItemKey::Part(*id),
                        message: message_ref,
                        path,
                        patch,
                        additions: *additions,
                        deletions: *deletions,
                    });
                }
            }
        }
    }
    items
}

/// Projects a [`Part`] into a [`ToolResultRef`], or `None` for any other part.
fn tool_result_ref(part: &Part) -> Option<ToolResultRef<'_>> {
    match part {
        Part::ToolResult {
            tool,
            output,
            is_error,
            ..
        } => Some(ToolResultRef {
            tool,
            output,
            is_error: *is_error,
        }),
        _ => None,
    }
}
