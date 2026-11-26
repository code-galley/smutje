// SPDX-License-Identifier: AGPL-3.0-or-later
//! Session event reducer.
//!
//! The server streams typed [`EventPayload`] values over the session WebSocket.
//! This module folds those events into the view state the UI renders. It is
//! deliberately free of networking and egui types so it can be unit tested
//! without a server or a window.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use serde_json::Value;
use smutje_protocol::{
    Author, EventId, EventPayload, ExecutorStatus, Message, MessageId, MessageRole, Part, PartId,
    PermissionDecision, PermissionPrompt, Session, SessionStatus, SyncCheckpointResponse,
    TokenUsage,
};

/// One item of the agent's todo list, as rendered in the session sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodoItem {
    /// Identifier chosen by the model.
    pub id: String,
    /// Human readable task.
    pub content: String,
    /// `pending`, `in_progress`, `completed`, or `cancelled`.
    pub status: String,
    /// `low`, `medium`, or `high`.
    pub priority: String,
}

/// A file diff streamed live during an agent turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveDiff {
    /// Project-relative path.
    pub path: String,
    /// Unified diff text.
    pub patch: String,
    /// Added lines.
    pub additions: u32,
    /// Removed lines.
    pub deletions: u32,
}

/// Marker inserted when older conversation history was compacted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactionMarker {
    /// Summary that replaced the removed messages.
    pub summary: String,
    /// Number of messages folded into the summary.
    pub removed_messages: u32,
    /// The first message created after this marker; `None` while nothing followed.
    ///
    /// The event carries no position (D-41), so the reducer infers one: the
    /// agent compacts immediately before creating the step's assistant message
    /// (`crates/agent/src/run.rs:180-198`, then `append_message` at `:216-223`),
    /// so the `MessageCreated` that follows a compaction is the position this
    /// marker is ordered by — live and on a cold open alike.
    pub before: Option<MessageId>,
}

/// Where in the transcript a permission ask interrupted the stream.
///
/// The protocol's ask carries no position, so the reducer records it when the
/// event arrives: the last part of the last message in [`SessionState`] at that
/// moment is where the model stopped to ask. `seq` is the turn's ask counter,
/// so several prompts anchored to the same part still paint in ask order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionAnchor {
    /// The message owning the part the ask followed.
    pub message: MessageId,
    /// The part the ask interrupted.
    pub part: PartId,
    /// Ask order within the turn; lower was asked earlier.
    pub seq: u64,
}

/// A permission prompt that was answered during the current turn.
///
/// The prompt is kept on purpose: the settled card still needs its title, tool
/// and reason (SESSION-04), so a bare decision would satisfy the letter of the
/// requirement and lose the screen. The list is bounded by the turn — see the
/// `SyncCheckpoint` arm — so a replayed long session cannot pin every settled
/// card above the composer.
#[derive(Debug, Clone)]
pub struct ResolvedPermission {
    /// The prompt that was answered, moved out of [`SessionState::permissions`].
    pub prompt: PermissionPrompt,
    /// The decision that won.
    pub decision: PermissionDecision,
    /// Who answered, when the event named them.
    ///
    /// Today the server always sends `None` (its route drops the `AuthContext`
    /// before calling `broker.resolve`), so the settled card reports an honest
    /// absence rather than fabricating a name. A server that fills it needs no
    /// client change.
    pub decided_by: Option<Author>,
    /// The transcript position the ask interrupted, copied from
    /// [`SessionState::permission_anchors`] when the prompt settles.
    pub anchor: Option<PermissionAnchor>,
}

/// How many settled permission cards may stack above the composer when no
/// checkpoint ever clears them (a non-jj project emits none).
pub const MAX_SETTLED_PERMISSIONS: usize = 8;

/// View state for one open session.
#[derive(Debug, Clone, Default)]
pub struct SessionState {
    /// Session metadata, when known.
    pub session: Option<Session>,
    /// Conversation in ascending creation order.
    pub messages: Vec<Message>,
    /// Permission prompts that are still unanswered.
    pub permissions: Vec<PermissionPrompt>,
    /// Where each open prompt was asked, keyed by request id.
    ///
    /// The protocol carries no position, so `PermissionAsked` stamps one from
    /// the transcript as it stood at that moment. `None` means the ask arrived
    /// before any part existed (or the transcript was empty); such a prompt
    /// appends at the end, as it did before anchoring. Dropped when the prompt
    /// settles (its anchor moves to [`ResolvedPermission::anchor`]) and when a
    /// turn boundary clears the settled cards.
    pub permission_anchors: HashMap<String, Option<PermissionAnchor>>,
    /// The turn's next ask sequence, monotonic within the state.
    pub permission_seq: u64,
    /// Prompts answered during the current turn, in arrival order.
    ///
    /// Populated only by `PermissionResolved`, and only for a prompt that was
    /// open. Bounded by the turn: cleared in the `SyncCheckpoint` arm and by
    /// an `Idle` `SessionUpdated` (the checkpoint is not universal).
    pub resolved: Vec<ResolvedPermission>,
    /// Accumulated usage for this session: every `Usage` event **added**.
    ///
    /// This is the money accumulator. The focus sidebar's context figure does
    /// **not** read it: after a mid-session model switch it is a sum over two
    /// models, and dividing it by one model's window is the fabrication D-45
    /// bans. `spent $…` and the status bar's token meter are what it is for.
    pub usage: TokenUsage,
    /// Tokens of the **most recent** `Usage` event, assigned not accumulated.
    ///
    /// The context figure's numerator: the context in use is the context the
    /// last call sent, so the percentage and the `X of Y tokens` row read this
    /// while the money rows read [`usage`](Self::usage). The two accumulators
    /// are deliberately separate — a session's spend is a session fact, a
    /// call's context is a call fact.
    pub last_usage: TokenUsage,
    /// Last event id folded into this state, for resuming the stream.
    pub last_event_id: Option<EventId>,
    /// Executor status last reported for this session.
    pub executor: Option<ExecutorStatus>,
    /// Progress of a handoff in flight, cleared once it settles.
    pub handoff: Option<smutje_protocol::HandoffProgress>,
    /// Compaction markers in arrival order.
    pub compacted: Vec<CompactionMarker>,
    /// Todo list derived from the latest todo tool calls/results.
    pub todos: Vec<TodoItem>,
    /// Live file diffs keyed by path.
    pub live_diffs: BTreeMap<String, LiveDiff>,
    /// Last checkpoint reported by the executor.
    pub last_checkpoint: Option<SyncCheckpointResponse>,
    /// Completed agent turns, i.e. checkpoints applied. The header's `turn N`.
    pub checkpoints: u32,
    /// Whether the server is mid-message, set by a part delta and cleared when
    /// the message is committed or the turn ends.
    pub streaming: bool,
    /// Qualified model id from the most recent usage event.
    pub last_model: Option<String>,
    /// Number of events applied.
    pub event_count: u64,
}

impl SessionState {
    /// Creates a state for an already known session.
    #[must_use]
    pub fn new(session: Session) -> Self {
        Self {
            session: Some(session),
            ..Self::default()
        }
    }

    /// Folds one typed event into the state.
    pub fn apply(&mut self, payload: EventPayload) {
        self.event_count = self.event_count.saturating_add(1);
        match payload {
            EventPayload::MessageCreated { message } => {
                // D-41: a compaction has no position on the wire, so the first
                // message created after it supplies one. The `is_none()` guard
                // is load-bearing — the loop reads like it stamps every marker,
                // but a marker already anchored by an earlier message must not
                // be re-anchored by a later one.
                let created = message.id;
                for marker in &mut self.compacted {
                    if marker.before.is_none() {
                        marker.before = Some(created);
                    }
                }
                self.upsert(message, true);
                self.rebuild_todos();
            }
            EventPayload::MessageUpdated { message } => {
                // The commit replaces the parts, which is the authoritative end
                // of the stream.
                self.streaming = false;
                self.upsert(message, false);
                self.rebuild_todos();
            }
            EventPayload::PartDelta {
                message_id,
                part_id,
                delta,
            } => {
                // Set before `apply_delta`: a delta that cannot be placed (no
                // session id yet) still means the server is mid-message, and
                // silently claiming idleness would be the inversion this
                // predicate was rebuilt to remove.
                self.streaming = true;
                self.apply_delta(message_id, part_id, &delta);
            }
            EventPayload::SessionUpdated { session } => {
                // The turn boundary that exists on every project. The
                // `SyncCheckpoint` arm is *not* universal — the server emits it
                // only when the session is synced and the project is a jj repo
                // — so on a plain project the settled cards would otherwise
                // outlive every turn and pile up at the transcript's end. An
                // idle session cannot be showing "what you just answered": an
                // answer belongs to the turn that asked it.
                let idle = session.status == SessionStatus::Idle;
                self.session = Some(session);
                if idle && !self.resolved.is_empty() {
                    self.resolved.clear();
                    self.permission_anchors.clear();
                }
            }
            EventPayload::PermissionAsked { prompt } => {
                // The ask has no position on the wire (like a compaction
                // marker), so stamp it from the transcript at the moment it
                // arrived: the last part of the last message is the row the
                // model stopped at. Applying events in order makes this
                // deterministic under replay.
                let anchor = self.messages.last().and_then(|message| {
                    message.parts.last().map(|part| PermissionAnchor {
                        message: message.id,
                        part: part.id(),
                        seq: self.permission_seq,
                    })
                });
                self.permission_seq = self.permission_seq.saturating_add(1);
                self.permission_anchors
                    .insert(prompt.request_id.clone(), anchor);
                self.permissions
                    .retain(|p| p.request_id != prompt.request_id);
                self.permissions.push(prompt);
            }
            EventPayload::PermissionResolved {
                request_id,
                decision,
                decided_by,
            } => {
                // Move the prompt rather than merely forgetting it: SESSION-04
                // says the *resolved prompt* shows the decision, so the settled
                // card still needs its title, tool and reason. A client that
                // joined after the answer replays the resolution without ever
                // seeing the ask; there is no prompt to title a card with, and
                // inventing one would be a fabricated card. `PermissionAsked`
                // already dedupes by id, so no `retain` is needed here.
                if let Some(index) = self
                    .permissions
                    .iter()
                    .position(|prompt| prompt.request_id == request_id)
                {
                    let prompt = self.permissions.remove(index);
                    // The anchor was stamped at ask time; it travels with the
                    // settled card so the row stays where it was asked.
                    let anchor = self.permission_anchors.remove(&request_id).flatten();
                    self.resolved.push(ResolvedPermission {
                        prompt,
                        decision,
                        decided_by,
                        anchor,
                    });
                    // The `SyncCheckpoint` arm is the turn boundary, but the
                    // server only emits that event when the session is synced
                    // and the project is a jj repo — while permissions work over
                    // the broker regardless. On a non-jj project nothing else
                    // would ever clear this list, and the slot above the composer
                    // does not scroll, so cap it: the newest answers are the ones
                    // a reader can still act on.
                    if self.resolved.len() > MAX_SETTLED_PERMISSIONS {
                        let excess = self.resolved.len() - MAX_SETTLED_PERMISSIONS;
                        self.resolved.drain(..excess);
                    }
                }
            }
            EventPayload::ExecutorStatusChanged { status } => {
                self.executor = Some(status);
            }
            EventPayload::HandoffProgress { progress } => {
                // A finished handoff keeps its card on screen only while it
                // carries a warning the user has to read.
                let settled = !matches!(
                    progress.state,
                    smutje_protocol::HandoffState::Running { .. }
                );
                self.handoff = if settled && progress.warning.is_none() {
                    None
                } else {
                    Some(progress)
                };
            }
            EventPayload::Usage { model, usage } => {
                // Two accumulators, one event: `usage` adds (the session's
                // spend), `last_usage` replaces (the context in use). Keeping
                // only the sum is what let `usage(A) / window(B)` print as a
                // percentage after a model switch (05-07).
                self.usage = self.usage.saturating_add(usage);
                self.last_usage = usage;
                self.last_model = Some(model);
            }
            EventPayload::SessionCompacted {
                summary,
                removed_messages,
            } => {
                self.compacted.push(CompactionMarker {
                    summary,
                    removed_messages,
                    before: None,
                });
            }
            EventPayload::FileDiff {
                path,
                patch,
                additions,
                deletions,
            } => {
                self.live_diffs.insert(
                    path.clone(),
                    LiveDiff {
                        path,
                        patch,
                        additions,
                        deletions,
                    },
                );
            }
            EventPayload::SyncCheckpoint {
                change,
                conflicts,
                pushed,
            } => {
                self.checkpoints = self.checkpoints.saturating_add(1);
                // The turn is over; whatever the last message looked like, it
                // is no longer being written.
                self.streaming = false;
                // Pitfall 5: the settled prompt list is bounded by the turn. A
                // replayed long session would otherwise pin every prompt ever
                // asked above the composer and push the input off the screen.
                // The replay order is `… Asked, Resolved, …, SyncCheckpoint`,
                // so at most the current turn's answers survive. Nothing here is
                // persisted: another editor may have answered first
                // (`any_editor: true`), so a local record is not an authority.
                self.resolved.clear();
                self.permission_anchors.clear();
                self.last_checkpoint = Some(SyncCheckpointResponse {
                    change,
                    conflicts,
                    pushed,
                });
            }
        }
    }

    /// Applies a JSON payload, ignoring types this client does not know.
    ///
    /// Unknown event types are expected when a newer server talks to an older
    /// client; the stream cursor still advances, only the view is unchanged.
    pub fn apply_payload_json(&mut self, value: &Value) {
        if let Ok(payload) = serde_json::from_value::<EventPayload>(value.clone()) {
            self.apply(payload);
        }
    }

    /// Merges messages loaded over REST into the live state.
    pub fn apply_history(&mut self, messages: Vec<Message>) {
        for message in messages {
            self.upsert(message, true);
        }
        self.rebuild_todos();
    }

    /// Returns the session status, defaulting to active when unknown.
    #[must_use]
    pub fn status(&self) -> SessionStatus {
        self.session
            .as_ref()
            .map_or(SessionStatus::Active, |session| session.status)
    }

    /// Total billed tokens for the session meter.
    #[must_use]
    pub fn total_tokens(&self) -> u64 {
        self.usage.total_tokens()
    }

    /// Whether the server is mid-message on an active session.
    ///
    /// True while the server is mid-message on an active session. The previous
    /// body required every part to be empty, which made it true before the
    /// first token and false for the entire time text was arriving (Pitfall 1);
    /// it is not a "typing indicator" and must not be painted as one.
    #[must_use]
    pub fn is_streaming(&self) -> bool {
        self.streaming && self.status() == SessionStatus::Active
    }

    fn apply_delta(
        &mut self,
        message_id: smutje_protocol::MessageId,
        part_id: PartId,
        delta: &str,
    ) {
        let Some(session_id) = self.session.as_ref().map(|session| session.id) else {
            return;
        };
        let created_at = self
            .session
            .as_ref()
            .map_or_else(DateTime::default, |session| session.updated_at);

        let position = match self.messages.iter().position(|m| m.id == message_id) {
            Some(position) => position,
            None => {
                // A delta can overtake the `message_created` event after a
                // reconnect. Keep the text in a placeholder so nothing is lost;
                // the real message merges these parts when it arrives.
                self.messages.push(Message {
                    id: message_id,
                    session_id,
                    role: MessageRole::Assistant,
                    parts: Vec::new(),
                    author: None,
                    created_at,
                });
                self.messages.len() - 1
            }
        };

        let Some(message) = self.messages.get_mut(position) else {
            return;
        };
        if let Some(part) = message.parts.iter_mut().find(|part| part.id() == part_id) {
            match part {
                Part::Text { text, .. } | Part::Reasoning { text, .. } => text.push_str(delta),
                _ => {
                    // Only text-like parts stream incrementally.
                }
            }
            return;
        }

        // The delta stream does not say whether a new part is text or
        // reasoning. Text is the safer default; `message_updated` replaces the
        // parts with the authoritative typed version once streaming ends.
        message.parts.push(Part::Text {
            id: part_id,
            text: delta.to_owned(),
        });
    }

    fn upsert(&mut self, message: Message, merge_parts: bool) {
        if let Some(existing) = self.messages.iter_mut().find(|m| m.id == message.id) {
            if merge_parts {
                let mut parts = message.parts;
                let known: Vec<PartId> = parts.iter().map(Part::id).collect();
                for part in &existing.parts {
                    if !known.contains(&part.id()) {
                        parts.push(part.clone());
                    }
                }
                existing.parts = parts;
                existing.role = message.role;
                existing.author = message.author;
            } else {
                // D-39: the commit rebuilds the parts in the agent's canonical
                // order (`[Reasoning, Text, ToolCall…]`,
                // `crates/agent/src/run.rs:262-282`) while the client's parts
                // are in first-delta order. Replacing the vector wholesale
                // reorders what the reader is already watching and re-keys the
                // rows, so merge by id instead: the client's order survives,
                // the server's content wins for each id, ids the commit no
                // longer carries are dropped, and the server's new parts
                // (the tool call, which never streamed) append in server order.
                //
                // A part's *kind* may still flip at the commit — a `PartDelta`
                // carries no kind (`reducer.rs:294-296`) — and that flip is
                // accepted and tested; identity and position are what must not
                // move.
                let mut merged: Vec<Part> = Vec::with_capacity(message.parts.len());
                for part in &existing.parts {
                    if let Some(committed) = message
                        .parts
                        .iter()
                        .find(|candidate| candidate.id() == part.id())
                    {
                        merged.push(committed.clone());
                    }
                }
                for part in &message.parts {
                    if !merged.iter().any(|kept| kept.id() == part.id()) {
                        merged.push(part.clone());
                    }
                }
                existing.parts = merged;
                existing.role = message.role;
                existing.author = message.author;
                existing.created_at = message.created_at;
            }
        } else {
            self.messages.push(message);
        }
        self.messages.sort_by_key(|message| message.created_at);
    }

    fn rebuild_todos(&mut self) {
        let mut todos = Vec::new();
        for message in &self.messages {
            for part in &message.parts {
                match part {
                    Part::ToolCall { tool, input, .. } if tool == "todowrite" => {
                        if let Some(items) = todos_from_write(input) {
                            todos = items;
                        }
                    }
                    Part::ToolResult {
                        tool,
                        output,
                        is_error: false,
                        ..
                    } if tool == "todoread" => {
                        if let Some(items) = todos_from_read(output) {
                            todos = items;
                        }
                    }
                    _ => {}
                }
            }
        }
        self.todos = todos;
    }
}

/// Parses the `todowrite` tool input into renderable todos.
#[must_use]
pub fn todos_from_write(input: &Value) -> Option<Vec<TodoItem>> {
    let array = input.get("todos")?.as_array()?;
    Some(
        array
            .iter()
            .filter_map(|item| {
                Some(TodoItem {
                    id: item.get("id")?.as_str()?.to_owned(),
                    content: item.get("content")?.as_str()?.to_owned(),
                    status: item
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("pending")
                        .to_owned(),
                    priority: item
                        .get("priority")
                        .and_then(Value::as_str)
                        .unwrap_or("medium")
                        .to_owned(),
                })
            })
            .collect(),
    )
}

/// Parses the text produced by the `todoread` tool.
#[must_use]
pub fn todos_from_read(output: &str) -> Option<Vec<TodoItem>> {
    let trimmed = output.trim();
    if trimmed.is_empty() || trimmed == "No todos." {
        return Some(Vec::new());
    }

    let mut items = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix('[') else {
            continue;
        };
        let Some((status, rest)) = rest.split_once("] (") else {
            continue;
        };
        let Some((priority, rest)) = rest.split_once(") ") else {
            continue;
        };
        let Some((id, content)) = rest.split_once(": ") else {
            continue;
        };
        items.push(TodoItem {
            id: id.trim().to_owned(),
            content: content.trim().to_owned(),
            status: status.trim().to_owned(),
            priority: priority.trim().to_owned(),
        });
    }

    if items.is_empty() { None } else { Some(items) }
}

/// Formats a timestamp for the dense session list.
#[must_use]
pub fn short_time(timestamp: DateTime<Utc>) -> String {
    timestamp.format("%m-%d %H:%M").to_string()
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use serde_json::json;
    use smutje_protocol::{
        ModelInfo, PermissionDecision, ProjectId, SessionId, SyncChange, SyncConflict, TokenUsage,
    };
    use uuid::Uuid;

    use super::*;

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

    fn state() -> SessionState {
        SessionState::new(session())
    }

    fn text_message(id: u128, text: &str) -> Message {
        Message {
            id: smutje_protocol::MessageId::from_uuid(Uuid::from_u128(id)),
            session_id: SessionId::from_uuid(Uuid::from_u128(1)),
            role: MessageRole::User,
            parts: vec![Part::Text {
                id: PartId::from_uuid(Uuid::from_u128(id + 100)),
                text: text.into(),
            }],
            author: None,
            created_at: ts(),
        }
    }

    #[test]
    fn message_created_and_updated_are_applied() {
        let mut state = state();
        let message = text_message(10, "hello");
        state.apply(EventPayload::MessageCreated {
            message: message.clone(),
        });
        assert_eq!(state.messages.len(), 1);
        assert_eq!(state.messages[0].text(), "hello");

        let mut updated = message;
        updated.parts = vec![Part::Text {
            id: PartId::from_uuid(Uuid::from_u128(110)),
            text: "hello world".into(),
        }];
        state.apply(EventPayload::MessageUpdated { message: updated });
        assert_eq!(state.messages.len(), 1);
        assert_eq!(state.messages[0].text(), "hello world");
    }

    #[test]
    fn out_of_order_part_deltas_are_kept() {
        let mut state = state();
        let message_id = smutje_protocol::MessageId::from_uuid(Uuid::from_u128(20));
        let part_id = PartId::from_uuid(Uuid::from_u128(21));
        state.apply(EventPayload::PartDelta {
            message_id,
            part_id,
            delta: "hel".into(),
        });
        state.apply(EventPayload::PartDelta {
            message_id,
            part_id,
            delta: "lo".into(),
        });
        assert_eq!(state.messages.len(), 1);
        assert_eq!(state.messages[0].text(), "hello");

        // The create arrives late and does not clobber the streamed text.
        state.apply(EventPayload::MessageCreated {
            message: Message {
                id: message_id,
                session_id: SessionId::from_uuid(Uuid::from_u128(1)),
                role: MessageRole::Assistant,
                parts: Vec::new(),
                author: None,
                created_at: ts(),
            },
        });
        assert_eq!(state.messages.len(), 1);
        assert_eq!(state.messages[0].text(), "hello");

        // A later authoritative update replaces the placeholder.
        state.apply(EventPayload::MessageUpdated {
            message: Message {
                id: message_id,
                session_id: SessionId::from_uuid(Uuid::from_u128(1)),
                role: MessageRole::Assistant,
                parts: vec![Part::Text {
                    id: part_id,
                    text: "hello!".into(),
                }],
                author: None,
                created_at: ts(),
            },
        });
        assert_eq!(state.messages[0].text(), "hello!");
    }

    fn msg_id(n: u128) -> smutje_protocol::MessageId {
        smutje_protocol::MessageId::from_uuid(Uuid::from_u128(n))
    }

    fn part_id(n: u128) -> PartId {
        PartId::from_uuid(Uuid::from_u128(n))
    }

    fn compaction() -> EventPayload {
        EventPayload::SessionCompacted {
            summary: "Earlier: twelve messages settling the retry design.".into(),
            removed_messages: 12,
        }
    }

    /// A state whose session reports `Active`: the only status in which a turn
    /// can be live, because the flag alone would let an archived session claim
    /// activity.
    fn active_state() -> SessionState {
        let mut state = state();
        if let Some(session) = state.session.as_mut() {
            session.status = SessionStatus::Active;
        }
        state
    }

    /// A checkpoint event carrying exactly the change id under test.
    fn checkpoint(change_id: &str) -> EventPayload {
        EventPayload::SyncCheckpoint {
            change: SyncChange {
                change_id: change_id.into(),
                commit_id: "def456".into(),
                description: "Agent turn".into(),
                author_name: "agent".into(),
                author_email: "agent@example.com".into(),
                timestamp: ts(),
                bookmarks: Vec::new(),
                conflicted: false,
            },
            conflicts: Vec::new(),
            pushed: true,
        }
    }

    #[test]
    fn a_compaction_is_anchored_to_the_next_message() {
        let mut state = state();
        state.apply(compaction());
        assert_eq!(state.compacted.len(), 1);
        assert_eq!(
            state.compacted[0].before, None,
            "nothing has followed the marker yet"
        );

        state.apply(EventPayload::MessageCreated {
            message: text_message(42, "after the compaction"),
        });
        assert_eq!(
            state.compacted[0].before,
            Some(msg_id(42)),
            "the marker must take the id of the first message created after it"
        );
    }

    #[test]
    fn a_compaction_with_nothing_after_it_has_no_anchor() {
        let mut state = state();
        state.apply(compaction());
        assert_eq!(
            state.compacted[0].before, None,
            "a marker with no following message has no position to order by"
        );
    }

    #[test]
    fn the_anchor_survives_a_replayed_message_created() {
        let mut state = state();
        let replayed = text_message(42, "already loaded from history");
        state.apply_history(vec![replayed.clone()]);
        assert_eq!(state.messages.len(), 1);

        state.apply(compaction());
        state.apply(EventPayload::MessageCreated { message: replayed });

        assert_eq!(
            state.compacted[0].before,
            Some(msg_id(42)),
            "a cold open replays the create after history: the anchor must still be stamped"
        );
        assert_eq!(
            state.messages.len(),
            1,
            "the replayed create must merge into the history message, not duplicate it"
        );
    }

    #[test]
    fn a_message_update_does_not_anchor() {
        let mut state = state();
        state.apply(compaction());
        state.apply(EventPayload::MessageUpdated {
            message: text_message(42, "an update, not a creation"),
        });
        assert_eq!(
            state.compacted[0].before, None,
            "only the first MessageCreated after the marker may anchor it"
        );
    }

    #[test]
    fn a_commit_preserves_the_client_order_and_keeps_every_id() {
        let mut state = state();
        let message_id = msg_id(50);
        let reasoning = part_id(51);
        let text = part_id(52);
        let call = part_id(53);

        // A reasoning delta, which the client can only guess as text, and a
        // text delta — the order the deltas arrived is the client's order.
        state.apply(EventPayload::PartDelta {
            message_id,
            part_id: reasoning,
            delta: "The retry needs backoff.".into(),
        });
        state.apply(EventPayload::PartDelta {
            message_id,
            part_id: text,
            delta: "I'll wrap push() in a retry.".into(),
        });
        assert_eq!(
            state.messages[0]
                .parts
                .iter()
                .map(Part::id)
                .collect::<Vec<_>>(),
            vec![reasoning, text]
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
                    Part::Text {
                        id: text,
                        text: "I'll wrap push() in a retry.".into(),
                    },
                    Part::ToolCall {
                        id: call,
                        call_id: "call-1".into(),
                        tool: "read".into(),
                        input: json!({ "path": "crates/sync/src/push.rs" }),
                    },
                ],
                author: None,
                created_at: ts(),
            },
        });

        let ids: Vec<PartId> = state.messages[0].parts.iter().map(Part::id).collect();
        assert_eq!(
            ids,
            vec![reasoning, text, call],
            "the client's order must survive the commit and the new call must append"
        );
        assert!(
            matches!(state.messages[0].parts[0], Part::Reasoning { .. }),
            "the streamed text part flips to reasoning at the commit — accepted; \
             its identity and position are what must not move"
        );
        assert_eq!(
            state.messages[0].text(),
            "I'll wrap push() in a retry.",
            "the committed text must appear once, not once per merge"
        );
    }

    #[test]
    fn a_commit_drops_a_part_it_no_longer_carries() {
        let mut state = state();
        let message_id = msg_id(60);
        let placeholder = part_id(61);
        let kept = part_id(62);

        state.apply(EventPayload::PartDelta {
            message_id,
            part_id: placeholder,
            delta: "draft".into(),
        });
        state.apply(EventPayload::PartDelta {
            message_id,
            part_id: kept,
            delta: "final".into(),
        });

        state.apply(EventPayload::MessageUpdated {
            message: Message {
                id: message_id,
                session_id: SessionId::from_uuid(Uuid::from_u128(1)),
                role: MessageRole::Assistant,
                parts: vec![Part::Text {
                    id: kept,
                    text: "final".into(),
                }],
                author: None,
                created_at: ts(),
            },
        });

        assert_eq!(
            state.messages[0]
                .parts
                .iter()
                .map(Part::id)
                .collect::<Vec<_>>(),
            vec![kept],
            "a part the commit no longer carries must not survive"
        );
    }

    /// A non-jj project never emits `SyncCheckpoint`, so the checkpoint clear
    /// never runs there; the list must still stay bounded.
    #[test]
    fn the_settled_list_stays_bounded_without_a_checkpoint() {
        let mut state = SessionState::default();
        for index in 0..(MAX_SETTLED_PERMISSIONS + 5) {
            state.permissions.push(PermissionPrompt {
                request_id: format!("req-{index}"),
                tool: "bash".into(),
                description: "run tests".into(),
                choices: vec![PermissionDecision::AllowOnce],
                any_editor: true,
            });
        }
        for index in 0..(MAX_SETTLED_PERMISSIONS + 5) {
            state.apply(EventPayload::PermissionResolved {
                request_id: format!("req-{index}"),
                decision: PermissionDecision::AllowOnce,
                decided_by: None,
            });
        }
        assert_eq!(
            state.resolved.len(),
            MAX_SETTLED_PERMISSIONS,
            "the settled cards must not grow past the cap"
        );
    }

    #[test]
    fn a_resolved_prompt_moves_from_open_to_settled() {
        let mut state = state();
        let prompt = PermissionPrompt {
            request_id: "req-1".into(),
            tool: "bash".into(),
            description: "run tests".into(),
            choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
            any_editor: true,
        };
        state.apply(EventPayload::PermissionAsked {
            prompt: prompt.clone(),
        });
        state.apply(EventPayload::PermissionAsked { prompt });
        assert_eq!(state.permissions.len(), 1);

        state.apply(EventPayload::PermissionResolved {
            request_id: "req-1".into(),
            decision: PermissionDecision::AllowOnce,
            decided_by: None,
        });
        assert!(state.permissions.is_empty());
        assert_eq!(
            state.resolved.len(),
            1,
            "an answered prompt must settle rather than vanish"
        );
        assert_eq!(
            state.resolved[0].prompt.request_id, "req-1",
            "the settled record keeps the prompt it answered"
        );
        assert_eq!(state.resolved[0].decision, PermissionDecision::AllowOnce);
        assert!(state.resolved[0].decided_by.is_none());
    }

    #[test]
    fn a_settled_prompt_is_forgotten_when_the_turn_ends() {
        let mut state = state();
        state.apply(EventPayload::PermissionAsked {
            prompt: PermissionPrompt {
                request_id: "req-1".into(),
                tool: "bash".into(),
                description: "run tests".into(),
                choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
                any_editor: true,
            },
        });
        state.apply(EventPayload::PermissionResolved {
            request_id: "req-1".into(),
            decision: PermissionDecision::AllowOnce,
            decided_by: None,
        });
        assert_eq!(state.resolved.len(), 1);

        state.apply(EventPayload::SyncCheckpoint {
            change: SyncChange {
                change_id: "abc123".into(),
                commit_id: "def456".into(),
                description: "Agent turn".into(),
                author_name: "agent".into(),
                author_email: "agent@example.com".into(),
                timestamp: ts(),
                bookmarks: vec!["main".into()],
                conflicted: false,
            },
            conflicts: Vec::new(),
            pushed: false,
        });
        assert!(
            state.permissions.is_empty(),
            "the turn ending must not resurrect an open prompt"
        );
        assert!(
            state.resolved.is_empty(),
            "a settled card outliving the turn would pin the composer"
        );
    }

    /// The ask records where it interrupted the stream, and the settled card
    /// carries that anchor: the row stays where the user answered it instead of
    /// floating to the transcript's end.
    #[test]
    fn a_settled_card_keeps_the_anchor_it_was_asked_at() {
        let mut state = state();
        let message_id = msg_id(80);
        let call = part_id(81);
        state.apply(EventPayload::MessageCreated {
            message: Message {
                id: message_id,
                session_id: SessionId::from_uuid(Uuid::from_u128(1)),
                role: MessageRole::Assistant,
                parts: vec![Part::ToolCall {
                    id: call,
                    call_id: "call-1".into(),
                    tool: "bash".into(),
                    input: json!({ "command": "ls -la" }),
                }],
                author: None,
                created_at: ts(),
            },
        });
        state.apply(EventPayload::PermissionAsked {
            prompt: PermissionPrompt {
                request_id: "req-1".into(),
                tool: "bash".into(),
                description: "run `ls -la`".into(),
                choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
                any_editor: true,
            },
        });
        let anchor = PermissionAnchor {
            message: message_id,
            part: call,
            seq: 0,
        };
        assert_eq!(
            state.permission_anchors.get("req-1").copied().flatten(),
            Some(anchor),
            "the ask must be stamped with the last part of the last message"
        );

        state.apply(EventPayload::PermissionResolved {
            request_id: "req-1".into(),
            decision: PermissionDecision::AllowOnce,
            decided_by: None,
        });
        assert_eq!(
            state.resolved[0].anchor,
            Some(anchor),
            "the settled card must carry the ask's anchor"
        );
        assert!(
            !state.permission_anchors.contains_key("req-1"),
            "the map entry is dropped once the anchor moves to the settled card"
        );
    }

    /// A settled card belongs to its turn on every project: `Active` and
    /// `WaitingForPermission` keep it, and an `Idle` `SessionUpdated` — the
    /// turn boundary the server does emit without jj — clears the pile. This is
    /// the screenshot: an idle session still showing three answered cards.
    #[test]
    fn settled_cards_survive_a_live_turn_but_not_an_idle_session() {
        let mut state = state();
        for index in 0..3 {
            let request_id = format!("req-{index}");
            state.apply(EventPayload::PermissionAsked {
                prompt: PermissionPrompt {
                    request_id: request_id.clone(),
                    tool: "bash".into(),
                    description: "run a tool".into(),
                    choices: vec![PermissionDecision::AllowOnce],
                    any_editor: true,
                },
            });
            state.apply(EventPayload::PermissionResolved {
                request_id,
                decision: PermissionDecision::AllowOnce,
                decided_by: None,
            });
        }
        assert_eq!(state.resolved.len(), 3);

        for status in [SessionStatus::Active, SessionStatus::WaitingForPermission] {
            let mut updated = state.session.clone().expect("the state knows its session");
            updated.status = status;
            state.apply(EventPayload::SessionUpdated { session: updated });
            assert_eq!(
                state.resolved.len(),
                3,
                "a {status:?} session is mid-turn and keeps its settled cards"
            );
        }

        let mut idle = state.session.clone().expect("the state knows its session");
        idle.status = SessionStatus::Idle;
        state.apply(EventPayload::SessionUpdated { session: idle });
        assert!(
            state.resolved.is_empty(),
            "an idle session cannot be showing what the user just answered: {:?}",
            state.resolved
        );
        assert!(
            state.permission_anchors.is_empty(),
            "the anchors go with the cleared cards"
        );
    }

    #[test]
    fn a_resolution_without_an_ask_settles_nothing() {
        let mut state = state();
        state.apply(EventPayload::PermissionResolved {
            request_id: "never-asked".into(),
            decision: PermissionDecision::DenyOnce,
            decided_by: None,
        });
        assert!(
            state.permissions.is_empty(),
            "a resolution for an unknown id must not open a prompt"
        );
        assert!(
            state.resolved.is_empty(),
            "a client that joined after the ask has no prompt to title a card with"
        );
    }

    #[test]
    fn a_named_decider_is_kept() {
        let mut state = state();
        state.apply(EventPayload::PermissionAsked {
            prompt: PermissionPrompt {
                request_id: "req-1".into(),
                tool: "bash".into(),
                description: "run tests".into(),
                choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
                any_editor: true,
            },
        });
        state.apply(EventPayload::PermissionResolved {
            request_id: "req-1".into(),
            decision: PermissionDecision::AllowSession,
            decided_by: Some(Author {
                user_id: Some(smutje_protocol::UserId::from_uuid(Uuid::from_u128(7))),
                device_id: None,
                display_name: Some("Ana".into()),
            }),
        });
        assert_eq!(
            state.resolved[0]
                .decided_by
                .as_ref()
                .and_then(|author| author.display_name.as_deref()),
            Some("Ana"),
            "a decider the event carries must survive the fold"
        );
    }

    #[test]
    fn usage_accumulates() {
        let mut state = state();
        state.apply(EventPayload::Usage {
            model: "test/model".into(),
            usage: TokenUsage {
                input_tokens: 10,
                output_tokens: 5,
                cost_usd: Some(0.01),
            },
        });
        state.apply(EventPayload::Usage {
            model: "test/model".into(),
            usage: TokenUsage {
                input_tokens: 3,
                output_tokens: 2,
                cost_usd: Some(0.02),
            },
        });
        assert_eq!(state.usage.input_tokens, 13);
        assert_eq!(state.usage.output_tokens, 7);
        assert_eq!(state.usage.cost_usd, Some(0.03));
        assert_eq!(state.total_tokens(), 20);
        assert_eq!(state.last_model.as_deref(), Some("test/model"));
    }

    /// 05-07: the two accumulators diverge after a model switch, on purpose.
    ///
    /// What this catches: a reducer that keeps only the sum (the 05-07 defect),
    /// and one that assigns `usage` instead of adding — the money would then be
    /// the last call's. A's 84 000 then B's 5 000 must leave `last_usage` at
    /// B's, `usage` at 89 000, and the percentage against B's window at B's.
    #[test]
    fn a_model_switch_does_not_measure_the_new_window_against_old_tokens() {
        let mut state = state();
        let a = TokenUsage {
            input_tokens: 70_000,
            output_tokens: 14_000,
            cost_usd: Some(0.21),
        };
        let b = TokenUsage {
            input_tokens: 4_000,
            output_tokens: 1_000,
            cost_usd: Some(0.50),
        };
        state.apply(EventPayload::Usage {
            model: "anthropic/claude-sonnet-4".into(),
            usage: a,
        });
        state.apply(EventPayload::Usage {
            model: "openai/gpt-5".into(),
            usage: b,
        });

        assert_eq!(
            state.last_usage, b,
            "the last call's usage is assigned, not added to"
        );
        assert_eq!(
            state.usage.total_tokens(),
            89_000,
            "the session sum: {:?}",
            state.usage
        );
        assert_eq!(state.usage.input_tokens, 74_000);
        assert_eq!(state.usage.output_tokens, 15_000);
        assert!(
            state
                .usage
                .cost_usd
                .is_some_and(|cost| (cost - 0.71).abs() < 1e-9),
            "the money is cumulative: {:?}",
            state.usage.cost_usd
        );
        assert_eq!(state.last_model.as_deref(), Some("openai/gpt-5"));

        let models = [
            ModelInfo {
                provider: "anthropic".into(),
                id: "claude-sonnet-4".into(),
                name: "Sonnet 4".into(),
                context_window: 200_000,
                max_output_tokens: 8_192,
                supports_tools: true,
                supports_reasoning: true,
                cost: None,
            },
            ModelInfo {
                provider: "openai".into(),
                id: "gpt-5".into(),
                name: "GPT-5".into(),
                context_window: 100_000,
                max_output_tokens: 8_192,
                supports_tools: true,
                supports_reasoning: true,
                cost: None,
            },
        ];
        let window = crate::ui::chat_sidebar::model_window(
            Some(&models),
            &state.last_usage,
            Some("anthropic/claude-sonnet-4"),
            state.last_model.as_deref(),
        );
        assert_eq!(
            window,
            Some(100_000),
            "the window follows the last call's model, not the session row"
        );
        assert_eq!(
            crate::ui::chat_sidebar::context_percent(state.last_usage.total_tokens(), 100_000),
            Some(5),
            "B's 5 000 over B's 100 000"
        );
        assert_eq!(
            crate::ui::chat_sidebar::context_percent(state.usage.total_tokens(), 100_000),
            Some(89),
            "the cumulative divide this test exists to forbid: 89 %"
        );
    }

    #[test]
    fn checkpoint_updates_are_applied() {
        let mut state = state();
        let change = SyncChange {
            change_id: "abc123".into(),
            commit_id: "def456".into(),
            description: "Agent turn".into(),
            author_name: "agent".into(),
            author_email: "agent@example.com".into(),
            timestamp: ts(),
            bookmarks: vec!["main".into()],
            conflicted: true,
        };
        state.apply(EventPayload::SyncCheckpoint {
            change: change.clone(),
            conflicts: vec![SyncConflict {
                path: "src/lib.rs".into(),
                detail: "2-sided conflict".into(),
            }],
            pushed: true,
        });

        let checkpoint = state.last_checkpoint.as_ref().expect("checkpoint");
        assert!(checkpoint.pushed);
        assert_eq!(checkpoint.change.change_id, "abc123");
        assert_eq!(checkpoint.conflicts.len(), 1);
    }

    #[test]
    fn a_part_delta_marks_the_session_streaming() {
        let mut state = active_state();
        state.apply(EventPayload::PartDelta {
            message_id: msg_id(70),
            part_id: part_id(71),
            delta: "streaming".into(),
        });
        assert!(
            state.streaming,
            "a part delta means the server is mid-message: status={:?} flag={}",
            state.status(),
            state.streaming
        );
        assert!(
            state.is_streaming(),
            "an active session receiving a delta must read as streaming"
        );
    }

    #[test]
    fn a_committed_message_clears_streaming() {
        let mut state = active_state();
        let message_id = msg_id(72);
        state.apply(EventPayload::PartDelta {
            message_id,
            part_id: part_id(73),
            delta: "draft".into(),
        });
        state.apply(EventPayload::MessageUpdated {
            message: Message {
                id: message_id,
                session_id: SessionId::from_uuid(Uuid::from_u128(1)),
                role: MessageRole::Assistant,
                parts: vec![Part::Text {
                    id: part_id(73),
                    text: "final".into(),
                }],
                author: None,
                created_at: ts(),
            },
        });
        assert!(
            !state.streaming,
            "the commit replaces the parts, which is the authoritative end of the stream"
        );
        assert!(!state.is_streaming());
    }

    #[test]
    fn a_checkpoint_ends_the_stream() {
        let mut state = active_state();
        state.apply(EventPayload::PartDelta {
            message_id: msg_id(74),
            part_id: part_id(75),
            delta: "answer".into(),
        });
        state.apply(checkpoint("kxqzvmplwxyz"));
        assert!(
            !state.streaming,
            "the turn is over, so the activity flag must be clear"
        );
        assert_eq!(state.checkpoints, 1, "one checkpoint is one completed turn");
    }

    #[test]
    fn an_idle_finished_turn_is_not_streaming() {
        let mut state = state();
        let message_id = msg_id(76);
        state.apply(EventPayload::MessageUpdated {
            message: Message {
                id: message_id,
                session_id: SessionId::from_uuid(Uuid::from_u128(1)),
                role: MessageRole::Assistant,
                parts: vec![Part::Text {
                    id: part_id(77),
                    text: "The turn is over.".into(),
                }],
                author: None,
                created_at: ts(),
            },
        });
        assert!(
            !state.is_streaming(),
            "a finished turn on an idle session must not read as streaming: \
             status={:?} flag={}",
            state.status(),
            state.streaming,
        );

        // A delta is what marks a turn live, but only while the session is
        // active: the flag and the status are two facts, and neither alone
        // describes "the server is mid-message".
        let mut active = state.clone();
        if let Some(session) = active.session.as_mut() {
            session.status = SessionStatus::Active;
        }
        active.apply(EventPayload::PartDelta {
            message_id,
            part_id: part_id(77),
            delta: " and more".into(),
        });
        assert!(
            active.is_streaming(),
            "a delta on an active session is the definition of streaming: \
             status={:?} flag={}",
            active.status(),
            active.streaming,
        );
    }

    #[test]
    fn checkpoints_count_every_checkpoint() {
        let mut state = state();
        state.apply(checkpoint("kxqzvmplwxyz"));
        state.apply(checkpoint("rtwvmkpqzzzz"));
        assert_eq!(
            state.checkpoints, 2,
            "the log delivered two checkpoints, so two turns ran"
        );
        assert_eq!(
            state
                .last_checkpoint
                .as_ref()
                .map(|checkpoint| checkpoint.change.change_id.as_str()),
            Some("rtwvmkpqzzzz"),
            "the last checkpoint must be the second one's change"
        );
    }

    #[test]
    fn unknown_events_are_ignored() {
        let mut state = state();
        state.apply_payload_json(&json!({ "type": "a_future_event", "value": 1 }));
        assert!(state.messages.is_empty());
        assert_eq!(state.event_count, 0);

        state.apply_payload_json(&json!({
            "type": "usage",
            "model": "test/model",
            "usage": { "input_tokens": 1, "output_tokens": 2 }
        }));
        assert_eq!(state.total_tokens(), 3);
    }

    #[test]
    fn todos_are_derived_from_tool_parts() {
        let mut state = state();
        let input = json!({
            "todos": [
                { "id": "1", "content": "read code", "status": "completed", "priority": "high" },
                { "id": "2", "content": "write code", "status": "in_progress", "priority": "medium" }
            ]
        });
        state.apply(EventPayload::MessageCreated {
            message: Message {
                id: smutje_protocol::MessageId::from_uuid(Uuid::from_u128(30)),
                session_id: SessionId::from_uuid(Uuid::from_u128(1)),
                role: MessageRole::Assistant,
                parts: vec![Part::ToolCall {
                    id: PartId::from_uuid(Uuid::from_u128(31)),
                    call_id: "call-1".into(),
                    tool: "todowrite".into(),
                    input,
                }],
                author: None,
                created_at: ts(),
            },
        });
        assert_eq!(state.todos.len(), 2);
        // The reducer owns the status strings; the glyph and the done/abandoned
        // predicate live beside the component that paints them
        // (`ui::todo_list::TodoItem`). Asserting the data here is what keeps
        // this test about derivation rather than presentation.
        assert_eq!(state.todos[0].status, "completed");
        assert_eq!(state.todos[1].status, "in_progress");
    }
}
