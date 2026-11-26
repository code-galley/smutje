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
use smutje_protocol::{MessageId, MessageRole, Part, PartId, PermissionDecision, PermissionPrompt};

use crate::reducer::SessionState;

/// The identity of one painted row.
///
/// A part id is stable from a part's first delta through its commit (D-39), so
/// `push_id(item.key())` keeps per-item egui state across a commit. A
/// compaction marker has no part: it is keyed by its own index into
/// [`SessionState::compacted`], which is stable for as long as the marker is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKey {
    /// A row derived from one protocol part.
    Part(PartId),
    /// A row derived from the compaction marker at this index.
    Compaction(usize),
    /// A permission prompt, keyed by a stable hash of its request id.
    ///
    /// The request id is the prompt's identity on the wire and survives the
    /// open → settled move; a hash keeps [`ItemKey`] `Copy` without adding a
    /// string to every item.
    Permission(u64),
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

/// The answer a settled permission row carries.
///
/// `None` on [`StreamItem::Permission`] means the prompt is still open; the
/// optimistic answer a click posts lives in the app, not in the reducer, so it
/// is layered on by the painter without duplicating the prompt.
#[derive(Debug, Clone, Copy)]
pub struct PermissionAnswer<'a> {
    /// The decision that won.
    pub decision: PermissionDecision,
    /// Display name of the decider, when the event named one.
    pub decided_by: Option<&'a str>,
}

/// One row of the transcript.
///
/// D-41's sixth variant, the compaction-marker row, is a history item: its
/// position is the one [`SessionState::compacted`]'s anchor names, never a
/// painter-side guess.
///
/// A permission prompt is a row too (2026-11-26): it is emitted immediately
/// after the part it interrupted, so a settled card stays where the user
/// answered it rather than floating at the transcript's end.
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
    /// A compaction boundary: the summary that replaced older messages (D-41).
    ///
    /// It is an item, not chrome, so it paints immediately before the message it
    /// preceded — or at the end when nothing followed. The reducer stamped that
    /// position (`CompactionMarker::before` in `reducer`); the painter never
    /// infers it.
    CompactionMarker {
        /// Row identity.
        key: ItemKey,
        /// The summary that replaced the removed messages.
        summary: &'a str,
        /// How many older messages the summary stands in for.
        removed_messages: u32,
    },
    /// A permission prompt (open while `answer` is `None`).
    ///
    /// The prompt is borrowed from [`SessionState::permissions`] or
    /// [`SessionState::resolved`]; the row itself carries no copy of it.
    Permission {
        /// Row identity.
        key: ItemKey,
        /// The prompt to title and, while open, offer choices for.
        prompt: &'a PermissionPrompt,
        /// The settled answer, or `None` while the prompt is open.
        answer: Option<PermissionAnswer<'a>>,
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
            | Self::FileDiff { key, .. }
            | Self::CompactionMarker { key, .. }
            | Self::Permission { key, .. } => *key,
        }
    }

    /// The message this row belongs to.
    ///
    /// Every message-bearing variant returns `Some`; a compaction marker sits
    /// between messages, so it returns `None` — which is why the painter treats
    /// it as starting no message header.
    #[must_use]
    pub fn message(&self) -> Option<MessageRef<'a>> {
        match self {
            Self::Prose { message, .. }
            | Self::Thinking { message, .. }
            | Self::ToolRun { message, .. }
            | Self::OrphanResult { message, .. }
            | Self::FileDiff { message, .. } => Some(*message),
            // A marker sits between messages; a prompt sits inside one but
            // never starts it, so neither draws a header.
            Self::CompactionMarker { .. } | Self::Permission { .. } => None,
        }
    }
}

/// A stable [`ItemKey`] for a prompt's request id.
///
/// `DefaultHasher` uses fixed keys, so the same id yields the same key across
/// replay and sessions; the row keeps its egui state from the open card to the
/// settled one, exactly as a part key does across a commit.
fn permission_key(request_id: &str) -> ItemKey {
    use std::hash::{Hash, Hasher};

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    request_id.hash(&mut hasher);
    ItemKey::Permission(hasher.finish())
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
    //
    // A compaction marker's position is the message the reducer anchored it to
    // (`CompactionMarker::before`), so the anchor table is built once and the
    // markers are emitted before that message's own items. The `Vec` preserves
    // `compacted` order, so two markers on one message stay in arrival order.
    let mut anchors: HashMap<MessageId, Vec<usize>> = HashMap::new();
    for (index, marker) in state.compacted.iter().enumerate() {
        if let Some(before) = marker.before {
            anchors.entry(before).or_default().push(index);
        }
    }

    // Prompts split by where they were asked: an anchored one is emitted right
    // after its part's row, an unanchored one at the end (the pre-anchor
    // behaviour). `seq` orders several prompts that interrupted the same part;
    // open prompts and settled cards share one sequence because both stamped it
    // at ask time.
    let mut anchored: HashMap<PartId, Vec<(u64, StreamItem<'_>)>> = HashMap::new();
    let mut unanchored: Vec<StreamItem<'_>> = Vec::new();
    for prompt in &state.permissions {
        let item = StreamItem::Permission {
            key: permission_key(&prompt.request_id),
            prompt,
            answer: None,
        };
        match state
            .permission_anchors
            .get(&prompt.request_id)
            .copied()
            .flatten()
        {
            Some(anchor) => anchored
                .entry(anchor.part)
                .or_default()
                .push((anchor.seq, item)),
            None => unanchored.push(item),
        }
    }
    for settled in &state.resolved {
        let item = StreamItem::Permission {
            key: permission_key(&settled.prompt.request_id),
            prompt: &settled.prompt,
            answer: Some(PermissionAnswer {
                decision: settled.decision,
                decided_by: settled
                    .decided_by
                    .as_ref()
                    .and_then(|author| author.display_name.as_deref()),
            }),
        };
        match settled.anchor {
            Some(anchor) => anchored
                .entry(anchor.part)
                .or_default()
                .push((anchor.seq, item)),
            None => unanchored.push(item),
        }
    }
    for rows in anchored.values_mut() {
        rows.sort_by_key(|(seq, _)| *seq);
    }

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
        if let Some(indices) = anchors.get(&message.id) {
            for index in indices {
                items.push(StreamItem::CompactionMarker {
                    key: ItemKey::Compaction(*index),
                    summary: &state.compacted[*index].summary,
                    removed_messages: state.compacted[*index].removed_messages,
                });
            }
        }
        for part in &message.parts {
            let part_id = part.id();
            let item = match part {
                Part::Text { id, text } => {
                    // A fresh message carries an empty text part; painting it
                    // would be a blank row (kept from the old painter).
                    if text.is_empty() {
                        None
                    } else {
                        Some(StreamItem::Prose {
                            key: ItemKey::Part(*id),
                            message: message_ref,
                            text,
                        })
                    }
                }
                Part::Reasoning { id, text } => {
                    if text.trim().is_empty() {
                        None
                    } else {
                        Some(StreamItem::Thinking {
                            key: ItemKey::Part(*id),
                            message: message_ref,
                            text,
                        })
                    }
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
                        None
                    } else {
                        Some(StreamItem::ToolRun {
                            key: ItemKey::Part(*id),
                            message: message_ref,
                            call: ToolRef { tool, input },
                            result: results
                                .get(call_id.as_str())
                                .and_then(|part| tool_result_ref(part)),
                        })
                    }
                }
                Part::ToolResult { id, call_id, .. } => {
                    // Attached to its call's row above: that is what makes the
                    // row resolve in place instead of appending a second one.
                    if calls.contains(call_id.as_str()) {
                        None
                    } else {
                        tool_result_ref(part).map(|result| StreamItem::OrphanResult {
                            key: ItemKey::Part(*id),
                            message: message_ref,
                            result,
                        })
                    }
                }
                Part::FileDiff {
                    id,
                    path,
                    patch,
                    additions,
                    deletions,
                } => Some(StreamItem::FileDiff {
                    key: ItemKey::Part(*id),
                    message: message_ref,
                    path,
                    patch,
                    additions: *additions,
                    deletions: *deletions,
                }),
            };
            if let Some(item) = item {
                items.push(item);
            }
            // A prompt anchored to this part is emitted immediately after its
            // row — even when the part painted nothing, so the ask never
            // disappears; in ask order for several on one part.
            if let Some(rows) = anchored.remove(&part_id) {
                items.extend(rows.into_iter().map(|(_, item)| item));
            }
        }
    }

    // A marker with nothing after it is still a fact about the log — "compacted,
    // then nothing happened" — so it belongs at the end of the transcript, not
    // hidden. Index order keeps several such markers in arrival order.
    for (index, marker) in state.compacted.iter().enumerate() {
        if marker.before.is_none() {
            items.push(StreamItem::CompactionMarker {
                key: ItemKey::Compaction(index),
                summary: &marker.summary,
                removed_messages: marker.removed_messages,
            });
        }
    }

    // A prompt with no anchor (asked before any part existed) keeps the
    // pre-anchor placement: appended at the end, open prompts then settled
    // cards, in arrival order.
    items.extend(unanchored);
    // An anchored prompt whose part is no longer in the transcript — the
    // message was compacted away, or a replay trimmed it — must still paint:
    // an open ask with no card can never be answered. Append the leftovers in
    // ask order.
    let mut leftovers: Vec<(u64, StreamItem<'_>)> = anchored.into_values().flatten().collect();
    leftovers.sort_by_key(|(seq, _)| *seq);
    items.extend(leftovers.into_iter().map(|(_, item)| item));
    items
}

/// A tool call the transcript has not resolved yet (D-56).
#[derive(Debug, Clone, Copy)]
pub struct InFlight<'a> {
    /// The tool's own name, e.g. `edit` or `bash`.
    pub tool: &'a str,
    /// The input the model supplied — the only source of the line's subject.
    pub input: &'a serde_json::Value,
}

/// The call running right now, or `None` (D-56).
///
/// Three facts must agree, and each is load-bearing:
/// - the newest `Part::ToolCall` (todo calls included) has no
///   `Part::ToolResult` carrying its `call_id` — nothing has answered it yet;
/// - **no `Part::Text` and no `Part::Reasoning` comes after that call.** A turn
///   can end with a call whose result never arrived; the session goes `Idle`
///   (the line correctly silent), and the next turn flips it back to `Active`
///   — so without this clause, the first frames of that next turn would claim
///   `Writing …` over prose the model is only just starting to write. A prose
///   part after the call means the call's moment has passed;
/// - the server still reports the session `Active`. A call with no result on
///   an `Idle` session is a lost result, not activity, and
///   `WaitingForPermission` is a person being asked, not the agent working.
///
/// A todo call still counts as the *newest* call, so an unresolved one means no
/// line at all rather than a line naming an older, probably-finished call —
/// and it is never named, because the todo list is chrome and
/// "Running todowrite…" would describe a row that never paints.
#[must_use]
pub fn in_flight(state: &SessionState) -> Option<InFlight<'_>> {
    use smutje_protocol::SessionStatus;
    if state.status() != SessionStatus::Active {
        return None;
    }
    let mut answered: HashSet<&str> = HashSet::new();
    let mut newest: Option<(&str, &str, &serde_json::Value)> = None;
    // Set when prose follows the newest call. Reset by a newer call, because
    // the question is about *the* call in flight, not about the transcript.
    let mut prose_after = false;
    for message in &state.messages {
        for part in &message.parts {
            match part {
                Part::ToolResult { call_id, .. } => {
                    answered.insert(call_id.as_str());
                }
                Part::ToolCall {
                    call_id,
                    tool,
                    input,
                    ..
                } => {
                    // Every call is recorded, todo calls included: the newest
                    // call is what "in flight" means, even when it cannot be
                    // named.
                    newest = Some((tool.as_str(), call_id.as_str(), input));
                    prose_after = false;
                }
                Part::Text { .. } | Part::Reasoning { .. } if newest.is_some() => {
                    prose_after = true;
                }
                _ => {}
            }
        }
    }
    let (tool, call_id, input) = newest?;
    // A later result answers an earlier call, so the checks are after the walk,
    // not inside it. Checking as you go would report every call as in flight.
    if answered.contains(call_id) || prose_after || tool == "todowrite" || tool == "todoread" {
        return None;
    }
    Some(InFlight { tool, input })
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

#[cfg(test)]
mod tests {
    use chrono::{Duration, TimeZone};
    use serde_json::json;
    use smutje_protocol::{EventPayload, Message, ProjectId, Session, SessionId, SessionStatus};
    use uuid::Uuid;

    use super::*;
    use crate::reducer::{CompactionMarker, PermissionAnchor};

    fn ts() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 10, 12, 0, 0)
            .single()
            .unwrap()
    }

    fn session() -> Session {
        Session {
            id: SessionId::from_uuid(Uuid::from_u128(1)),
            project_id: ProjectId::from_uuid(Uuid::from_u128(2)),
            title: "Test".into(),
            status: SessionStatus::Idle,
            executor_device_id: None,
            agent: Some("build".into()),
            model: Some("test/model".into()),
            created_at: ts(),
            updated_at: ts(),
        }
    }

    fn state(messages: Vec<Message>) -> SessionState {
        let mut state = SessionState::new(session());
        state.messages = messages;
        state
    }

    fn part(n: u128) -> PartId {
        PartId::from_uuid(Uuid::from_u128(n))
    }

    fn message(id: u128, role: MessageRole, parts: Vec<Part>) -> Message {
        Message {
            id: MessageId::from_uuid(Uuid::from_u128(id)),
            session_id: SessionId::from_uuid(Uuid::from_u128(1)),
            role,
            parts,
            author: None,
            created_at: ts() + Duration::seconds(id as i64),
        }
    }

    fn text(id: u128, value: &str) -> Part {
        Part::Text {
            id: part(id),
            text: value.to_owned(),
        }
    }

    fn tool_call(id: u128, call_id: &str, tool: &str) -> Part {
        Part::ToolCall {
            id: part(id),
            call_id: call_id.to_owned(),
            tool: tool.to_owned(),
            input: json!({ "path": "src/lib.rs" }),
        }
    }

    fn tool_result(id: u128, call_id: &str, tool: &str, output: &str) -> Part {
        Part::ToolResult {
            id: part(id),
            call_id: call_id.to_owned(),
            tool: tool.to_owned(),
            output: output.to_owned(),
            is_error: false,
            metadata: None,
        }
    }

    fn compaction(summary: &str, removed_messages: u32, before: Option<u128>) -> CompactionMarker {
        CompactionMarker {
            summary: summary.to_owned(),
            removed_messages,
            before: before.map(|id| MessageId::from_uuid(Uuid::from_u128(id))),
        }
    }

    #[test]
    fn items_follow_the_order_of_the_parts() {
        let state = state(vec![
            message(1, MessageRole::User, vec![text(10, "hello")]),
            message(
                2,
                MessageRole::Assistant,
                vec![text(11, "hi"), tool_call(12, "call-1", "read")],
            ),
        ]);
        let items = items(&state);
        let keys: Vec<ItemKey> = items.iter().map(StreamItem::key).collect();
        assert_eq!(
            keys,
            vec![
                ItemKey::Part(part(10)),
                ItemKey::Part(part(11)),
                ItemKey::Part(part(12)),
            ],
            "items must follow message and part order: {items:?}"
        );
    }

    #[test]
    fn a_result_attaches_to_its_call_in_a_later_message() {
        let state = state(vec![
            message(
                1,
                MessageRole::Assistant,
                vec![tool_call(10, "call-1", "read")],
            ),
            message(
                2,
                MessageRole::Tool,
                vec![tool_result(11, "call-1", "read", "contents")],
            ),
        ]);
        let items = items(&state);
        assert_eq!(
            items.len(),
            1,
            "the result must not contribute a second row: {items:?}"
        );
        let StreamItem::ToolRun { result, .. } = &items[0] else {
            panic!("the call must become a ToolRun: {items:?}");
        };
        let result = result.expect("the result must attach to its call");
        assert_eq!(result.output, "contents");
    }

    #[test]
    fn an_orphan_result_keeps_its_position_between_its_neighbours() {
        let state = state(vec![
            message(1, MessageRole::User, vec![text(10, "before")]),
            message(
                2,
                MessageRole::Tool,
                vec![tool_result(11, "missing-call", "read", "orphan")],
            ),
            message(3, MessageRole::Assistant, vec![text(12, "after")]),
        ]);
        let items = items(&state);
        assert_eq!(
            items.len(),
            3,
            "the orphan must paint as its own row: {items:?}"
        );
        assert_eq!(
            items[1].key(),
            ItemKey::Part(part(11)),
            "the orphan must sit between its neighbours, not be appended: {items:?}"
        );
        assert!(
            matches!(items[1], StreamItem::OrphanResult { .. }),
            "the middle row must be the orphan: {items:?}"
        );
    }

    #[test]
    fn the_first_result_wins_for_a_duplicate_call_id() {
        let state = state(vec![
            message(
                1,
                MessageRole::Assistant,
                vec![tool_call(10, "call-1", "read")],
            ),
            message(
                2,
                MessageRole::Tool,
                vec![tool_result(11, "call-1", "read", "first")],
            ),
            message(
                3,
                MessageRole::Tool,
                vec![tool_result(12, "call-1", "read", "second")],
            ),
        ]);
        let items = items(&state);
        let StreamItem::ToolRun { result, .. } = &items[0] else {
            panic!("the call must become a ToolRun: {items:?}");
        };
        let result = result.expect("one of the duplicate results must attach");
        assert_eq!(
            result.output, "first",
            "the first result for a call id must win: {items:?}"
        );
    }

    #[test]
    fn a_tool_run_keeps_its_key_when_its_result_lands() {
        let before = state(vec![message(
            1,
            MessageRole::Assistant,
            vec![tool_call(10, "call-1", "read")],
        )]);
        let before_items = items(&before);
        assert_eq!(before_items.len(), 1, "one call is one row");
        let before_key = before_items[0].key();
        let StreamItem::ToolRun { result, .. } = &before_items[0] else {
            panic!("the call must become a ToolRun: {before_items:?}");
        };
        assert!(result.is_none(), "the call has no result yet");

        let after = state(vec![
            message(
                1,
                MessageRole::Assistant,
                vec![tool_call(10, "call-1", "read")],
            ),
            message(
                2,
                MessageRole::Tool,
                vec![tool_result(11, "call-1", "read", "done")],
            ),
        ]);
        let after_items = items(&after);
        assert_eq!(after_items.len(), 1, "the result must not add a row");
        assert_eq!(
            after_items[0].key(),
            before_key,
            "the row must keep its key when the result lands: {after_items:?}"
        );
        let StreamItem::ToolRun { result, .. } = &after_items[0] else {
            panic!("the row must still be a ToolRun: {after_items:?}");
        };
        assert_eq!(
            result.expect("the result is now present").output,
            "done",
            "the same row must resolve in place"
        );
    }

    #[test]
    fn empty_text_and_blank_reasoning_emit_nothing() {
        let state = state(vec![message(
            1,
            MessageRole::Assistant,
            vec![
                Part::Text {
                    id: part(10),
                    text: String::new(),
                },
                Part::Reasoning {
                    id: part(11),
                    text: "   \n\t".into(),
                },
            ],
        )]);
        assert!(
            items(&state).is_empty(),
            "an empty text part and blank reasoning must paint nothing"
        );
    }

    #[test]
    fn todo_tools_emit_no_row_and_their_result_is_not_an_orphan() {
        let state = state(vec![
            message(
                1,
                MessageRole::Assistant,
                vec![
                    tool_call(10, "call-write", "todowrite"),
                    tool_call(11, "call-read", "todoread"),
                ],
            ),
            message(
                2,
                MessageRole::Tool,
                vec![
                    tool_result(12, "call-write", "todowrite", "ok"),
                    tool_result(13, "call-read", "todoread", "[ ] (high) 1: read"),
                ],
            ),
        ]);
        assert!(
            items(&state).is_empty(),
            "the todo list is chrome (D-41), so neither call nor result paints"
        );
    }

    #[test]
    fn every_part_variant_reaches_an_item() {
        let state = state(vec![message(
            1,
            MessageRole::Assistant,
            vec![
                text(10, "prose"),
                Part::Reasoning {
                    id: part(11),
                    text: "thinking".into(),
                },
                tool_call(12, "call-1", "read"),
                tool_result(13, "orphan-call", "read", "orphan output"),
                Part::FileDiff {
                    id: part(14),
                    path: "src/lib.rs".into(),
                    patch: "@@ -1 +1 @@\n-a\n+b\n".into(),
                    additions: 1,
                    deletions: 1,
                },
            ],
        )]);
        let items = items(&state);
        let sequence: Vec<&'static str> = items
            .iter()
            .map(|item| match item {
                StreamItem::Prose { .. } => "prose",
                StreamItem::Thinking { .. } => "thinking",
                StreamItem::ToolRun { .. } => "tool-run",
                StreamItem::OrphanResult { .. } => "orphan",
                StreamItem::FileDiff { .. } => "file-diff",
                StreamItem::CompactionMarker { .. } => "compaction",
                StreamItem::Permission { .. } => "permission",
            })
            .collect();
        assert_eq!(
            sequence,
            vec!["prose", "thinking", "tool-run", "orphan", "file-diff"],
            "items must be total over Part, one row per part: {items:?}"
        );
        let StreamItem::FileDiff {
            additions,
            deletions,
            ..
        } = &items[4]
        else {
            panic!("the last row must be the FileDiff: {items:?}");
        };
        assert_eq!((*additions, *deletions), (1, 1));
    }

    /// A delta and the `MessageUpdated` that commits it are one item with one
    /// key (D-39). The committed list may append items — the tool call never
    /// streamed — so the proof is a prefix, not equality; and the streamed
    /// part's kind legitimately flips from `Prose` to `Thinking` while its key
    /// stays byte-identical. This fails the moment anyone re-keys by kind, by
    /// index, or by text.
    #[test]
    fn a_streamed_part_and_its_commit_share_an_item_key() {
        let mut state = SessionState::new(session());
        let message_id = MessageId::from_uuid(Uuid::from_u128(20));
        let reasoning = part(21);
        let call = part(22);

        state.apply(EventPayload::PartDelta {
            message_id,
            part_id: reasoning,
            delta: "The retry needs backoff.".into(),
        });

        let streamed = items(&state);
        let streamed_keys: Vec<ItemKey> = streamed.iter().map(StreamItem::key).collect();
        assert_eq!(
            streamed_keys,
            vec![ItemKey::Part(reasoning)],
            "the delta must paint as one item keyed by its part id: {streamed:?}"
        );
        let streamed_key = streamed[0].key();
        assert!(
            matches!(streamed[0], StreamItem::Prose { .. }),
            "a delta carries no kind, so it paints as prose until the commit: {streamed:?}"
        );

        state.apply(EventPayload::MessageUpdated {
            message: Message {
                id: message_id,
                session_id: SessionId::from_uuid(Uuid::from_u128(1)),
                role: MessageRole::Assistant,
                parts: vec![
                    Part::Reasoning {
                        id: reasoning,
                        text: "The retry needs backoff.".into(),
                    },
                    Part::ToolCall {
                        id: call,
                        call_id: "call-1".into(),
                        tool: "read".into(),
                        input: json!({ "path": "src/lib.rs" }),
                    },
                ],
                author: None,
                created_at: ts(),
            },
        });

        let committed = items(&state);
        let committed_keys: Vec<ItemKey> = committed.iter().map(StreamItem::key).collect();
        assert!(
            committed_keys.starts_with(&streamed_keys),
            "the committed list must start with the streamed list — the commit may append items, \
             never reorder them: {committed:?}"
        );
        let recommitted = committed
            .iter()
            .find(|item| item.key() == streamed_key)
            .expect("the streamed part must survive the commit with its key");
        assert_eq!(
            recommitted.key(),
            streamed_key,
            "the key must be byte-identical across the commit: {committed:?}"
        );
        assert!(
            matches!(recommitted, StreamItem::Thinking { .. }),
            "the same item must have flipped from Prose to Thinking: {committed:?}"
        );
    }

    /// A marker is emitted immediately before the message it preceded — by
    /// index and variant, because presence alone cannot fail a reordering
    /// (T-03-12).
    #[test]
    fn a_compaction_marker_lands_immediately_before_its_message() {
        let mut state = state(vec![
            message(1, MessageRole::User, vec![text(10, "before")]),
            message(2, MessageRole::Assistant, vec![text(11, "after")]),
        ]);
        state.compacted = vec![compaction("Earlier: twelve messages.", 12, Some(2))];

        let items = items(&state);
        assert_eq!(
            items.len(),
            3,
            "the marker must be a row of its own: {items:?}"
        );
        assert!(
            matches!(items[1], StreamItem::CompactionMarker { .. }),
            "the marker must sit between the two messages: {items:?}"
        );
        assert_eq!(
            items[1].key(),
            ItemKey::Compaction(0),
            "the marker is keyed by its index in `compacted`: {items:?}"
        );
        assert_eq!(
            items[2].key(),
            ItemKey::Part(part(11)),
            "the message it preceded must come immediately after it: {items:?}"
        );
    }

    /// A marker with nothing after it belongs at the end: "compacted, then
    /// nothing happened" is a fact about the log, not a reason to hide it.
    #[test]
    fn a_marker_with_nothing_after_it_lands_at_the_end() {
        let mut state = state(vec![message(
            1,
            MessageRole::User,
            vec![text(10, "before")],
        )]);
        state.compacted = vec![compaction("Earlier: nothing followed.", 3, None)];

        let items = items(&state);
        assert_eq!(items.len(), 2, "the marker must still paint: {items:?}");
        assert!(
            matches!(items[1], StreamItem::CompactionMarker { .. }),
            "an unanchored marker must land last: {items:?}"
        );
    }

    /// Two markers anchored to one message keep their arrival order, which is
    /// what the `Vec` in the anchor table exists for.
    #[test]
    fn two_markers_on_one_message_keep_their_arrival_order() {
        let mut state = state(vec![
            message(1, MessageRole::User, vec![text(10, "before")]),
            message(2, MessageRole::Assistant, vec![text(11, "after")]),
        ]);
        state.compacted = vec![
            compaction("first compaction", 2, Some(2)),
            compaction("second compaction", 5, Some(2)),
        ];

        let items = items(&state);
        assert_eq!(items.len(), 4, "both markers must paint: {items:?}");
        assert_eq!(items[1].key(), ItemKey::Compaction(0));
        assert_eq!(items[2].key(), ItemKey::Compaction(1));
        let StreamItem::CompactionMarker { summary, .. } = &items[1] else {
            panic!("the first row must be a marker: {items:?}");
        };
        assert_eq!(*summary, "first compaction");
    }

    /// A marker belongs to no message, which is what stops the painter drawing
    /// a message header above it.
    #[test]
    fn a_compaction_marker_has_no_message() {
        let mut state = state(vec![message(
            1,
            MessageRole::User,
            vec![text(10, "before")],
        )]);
        state.compacted = vec![compaction("Earlier: twelve messages.", 12, Some(1))];

        let items = items(&state);
        assert!(
            matches!(items[0], StreamItem::CompactionMarker { .. }),
            "the marker precedes the message it is anchored to: {items:?}"
        );
        assert!(
            items[0].message().is_none(),
            "a marker sits between messages and carries none: {items:?}"
        );
        assert!(
            items[1].message().is_some(),
            "the message after it still carries its own header facts: {items:?}"
        );
    }

    /// One state at `status`, so a table row can vary exactly one fact.
    fn state_with_status(status: SessionStatus, messages: Vec<Message>) -> SessionState {
        let mut state = state(messages);
        if let Some(session) = state.session.as_mut() {
            session.status = status;
        }
        state
    }

    /// D-56: the line names a call only while that call is the newest thing
    /// that happened, on an active session, with nothing answering it.
    ///
    /// One row per way the answer can be "no", because each is a different
    /// clause: a later result, prose after the call (the stale call that
    /// outlives its turn), reasoning after it, an idle session, a permission
    /// wait, prose with no call at all, and a todo call. The `Text`-after and
    /// `Reasoning`-after rows are both kept even though they look redundant:
    /// they are the two prose kinds the reducer produces and the clause matches
    /// both.
    #[test]
    fn in_flight_is_only_a_call_no_result_answers_on_an_active_session() {
        let call = || {
            message(
                1,
                MessageRole::Assistant,
                vec![tool_call(10, "call-1", "read")],
            )
        };

        let running = state_with_status(SessionStatus::Active, vec![call()]);
        let found =
            in_flight(&running).expect("an unanswered call on an active session is in flight");
        assert_eq!(found.tool, "read");
        assert_eq!(
            found.input.get("path").and_then(serde_json::Value::as_str),
            Some("src/lib.rs"),
            "the line's subject must be the call's own input"
        );

        // Prose *before* the call does not silence it: the question is about
        // what happened after the call. `mid_stream` is this shape.
        let prose_before = state_with_status(
            SessionStatus::Active,
            vec![message(
                1,
                MessageRole::Assistant,
                vec![text(20, "let me look"), tool_call(10, "call-1", "read")],
            )],
        );
        assert!(
            in_flight(&prose_before).is_some(),
            "prose that arrives before the call must not silence it"
        );

        let answered = state_with_status(
            SessionStatus::Active,
            vec![
                call(),
                message(
                    2,
                    MessageRole::Tool,
                    vec![tool_result(11, "call-1", "read", "contents")],
                ),
            ],
        );
        assert!(
            in_flight(&answered).is_none(),
            "a result answering the call ends the activity"
        );

        let text_after = state_with_status(
            SessionStatus::Active,
            vec![
                call(),
                message(
                    2,
                    MessageRole::Assistant,
                    vec![text(21, "and then the retry lands")],
                ),
            ],
        );
        assert!(
            in_flight(&text_after).is_none(),
            "a call left unanswered by a finished turn must not claim the next turn's prose"
        );

        let reasoning_after = state_with_status(
            SessionStatus::Active,
            vec![
                call(),
                message(
                    2,
                    MessageRole::Assistant,
                    vec![Part::Reasoning {
                        id: part(22),
                        text: "the retry needs backoff".into(),
                    }],
                ),
            ],
        );
        assert!(
            in_flight(&reasoning_after).is_none(),
            "reasoning after the call means its moment has passed"
        );

        let idle = state_with_status(SessionStatus::Idle, vec![call()]);
        assert!(
            in_flight(&idle).is_none(),
            "a call with no result on an idle session is a lost result, not activity"
        );

        let waiting = state_with_status(SessionStatus::WaitingForPermission, vec![call()]);
        assert!(
            in_flight(&waiting).is_none(),
            "waiting for a person is not the agent working"
        );

        let prose_only = state_with_status(
            SessionStatus::Active,
            vec![message(
                1,
                MessageRole::Assistant,
                vec![text(23, "still writing")],
            )],
        );
        assert!(
            in_flight(&prose_only).is_none(),
            "streamed prose with no call claims nothing"
        );

        let todo = state_with_status(
            SessionStatus::Active,
            vec![message(
                1,
                MessageRole::Assistant,
                vec![tool_call(12, "call-todo", "todowrite")],
            )],
        );
        assert!(
            in_flight(&todo).is_none(),
            "the todo list is chrome and is never named"
        );
    }

    /// An anchored prompt is emitted immediately after the part it interrupted,
    /// so a later message's rows stay below it — the screenshot's failure was a
    /// card painted after every stream item.
    #[test]
    fn an_anchored_prompt_paints_right_after_its_part() {
        let mut state = state(vec![
            message(
                1,
                MessageRole::Assistant,
                vec![tool_call(10, "call-1", "read")],
            ),
            message(2, MessageRole::Assistant, vec![text(11, "after the ask")]),
        ]);
        state.permissions.push(PermissionPrompt {
            request_id: "req-1".into(),
            tool: "read".into(),
            description: "read the file".into(),
            choices: vec![PermissionDecision::AllowOnce],
            any_editor: true,
        });
        state.permission_anchors.insert(
            "req-1".into(),
            Some(PermissionAnchor {
                message: MessageId::from_uuid(Uuid::from_u128(1)),
                part: part(10),
                seq: 0,
            }),
        );

        let items = items(&state);
        let keys: Vec<ItemKey> = items.iter().map(StreamItem::key).collect();
        assert_eq!(
            keys,
            vec![
                ItemKey::Part(part(10)),
                permission_key("req-1"),
                ItemKey::Part(part(11)),
            ],
            "the ask must sit between the part it interrupted and what streamed after it: {items:?}"
        );
        let StreamItem::Permission { answer, .. } = &items[1] else {
            panic!("the middle row must be the prompt: {items:?}");
        };
        assert!(answer.is_none(), "the prompt is still open: {items:?}");
    }

    /// An anchored ask whose part is gone still paints, at the end.
    ///
    /// What this catches: compaction (or a trimmed replay) removing the part
    /// the ask was anchored to. Dropping the row would leave an open prompt
    /// with no card on screen — unanswerable — so leftovers fall back to the
    /// transcript's end in ask order.
    #[test]
    fn an_anchored_prompt_whose_part_is_gone_still_paints() {
        let mut state = state(vec![message(
            1,
            MessageRole::Assistant,
            vec![text(11, "the summary survived")],
        )]);
        state.permissions.push(PermissionPrompt {
            request_id: "req-gone".into(),
            tool: "bash".into(),
            description: "run the tests".into(),
            choices: vec![PermissionDecision::AllowOnce],
            any_editor: true,
        });
        state.permission_anchors.insert(
            "req-gone".into(),
            Some(PermissionAnchor {
                message: MessageId::from_uuid(Uuid::from_u128(9)),
                part: part(99),
                seq: 0,
            }),
        );

        let items = items(&state);
        assert_eq!(
            items.last().map(StreamItem::key),
            Some(permission_key("req-gone")),
            "the orphaned anchor must fall back to the end, not vanish: {items:?}"
        );
    }

    /// A settled card keeps its anchor and carries the answer; two asks on one
    /// part keep their ask order.
    #[test]
    fn settled_prompts_on_one_part_keep_their_ask_order() {
        let mut state = state(vec![message(
            1,
            MessageRole::Assistant,
            vec![tool_call(10, "call-1", "read")],
        )]);
        for (index, request_id) in ["req-1", "req-2"].into_iter().enumerate() {
            state.resolved.push(crate::reducer::ResolvedPermission {
                prompt: PermissionPrompt {
                    request_id: request_id.into(),
                    tool: "read".into(),
                    description: format!("ask {index}"),
                    choices: vec![PermissionDecision::AllowOnce],
                    any_editor: true,
                },
                decision: PermissionDecision::AllowOnce,
                decided_by: None,
                anchor: Some(PermissionAnchor {
                    message: MessageId::from_uuid(Uuid::from_u128(1)),
                    part: part(10),
                    seq: index as u64,
                }),
            });
        }

        let items = items(&state);
        let order: Vec<String> = items
            .iter()
            .filter_map(|item| match item {
                StreamItem::Permission { prompt, answer, .. } => {
                    assert!(answer.is_some(), "a settled card carries its answer");
                    Some(prompt.request_id.clone())
                }
                _ => None,
            })
            .collect();
        assert_eq!(order, vec!["req-1", "req-2"]);
        assert_eq!(
            items[1].key(),
            permission_key("req-1"),
            "the first asked card paints first: {items:?}"
        );
    }

    #[test]
    fn presentation_resolves_by_tool_and_result() {
        for (tool, resolved, expected) in [
            ("bash", false, Presentation::Line),
            ("bash", true, Presentation::Shell),
            ("edit", true, Presentation::Card),
            ("write", true, Presentation::Card),
            ("multiedit", true, Presentation::Card),
            ("patch", true, Presentation::Card),
            ("task", true, Presentation::Card),
            ("read", false, Presentation::Line),
            ("read", true, Presentation::Line),
            ("grep", true, Presentation::Line),
        ] {
            assert_eq!(
                presentation(tool, resolved),
                expected,
                "{tool} resolved={resolved} must paint as {expected:?}"
            );
        }
    }
}
