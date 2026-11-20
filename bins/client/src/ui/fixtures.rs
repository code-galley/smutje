// SPDX-License-Identifier: AGPL-3.0-or-later
//! The representative states every frame test names (D-36).
//!
//! One module beside the harness, so "representative state" means the same
//! thing in every phase that reuses it: a screen test names a fixture and the
//! fixture seeds plain data, never the terminal (its glyphs paint through a
//! callback the harness cannot read).
//!
//! `empty`, `settings` and `projects` are the settled states; `mid_stream` and
//! `permission_pending` are the same project and session mid-turn, so a failure
//! message's session title means the same thing in every case.
#![allow(dead_code)]

use chrono::{Duration, Utc};
use smutje_protocol::{
    Author, MeResponse, Message, MessageId, MessageRole, Part, PartId, PermissionDecision,
    PermissionPrompt, Project, ProjectId, Session, SessionId, SessionStatus, SyncChange,
    SyncChangeStatus, SyncCheckpointResponse, SyncDiffResponse, SyncFileDiff, SyncStatus, User,
    UserId,
};

/// One hunk with one deletion and one addition, so the diff rows a running
/// session paints are real parsed rows rather than a placeholder.
///
/// It stays to three painted rows (header included) because `mid_stream` is the
/// 40-case matrix's session case: the fixture must name the signatures that
/// matrix asserts at the shortest viewport it renders (1280×720), and the
/// reasoning row and the markdown paragraph this phase adds cost more than the
/// context and second addition used to.
const SAMPLE_PATCH_TEXT: &str = "\
@@ -10,2 +10,3 @@
-    send()?;
+    retry(|| send())?;
";

/// The live diff behind [`diff_card`]'s edit call.
///
/// Its added line `retry_forever();` is unique to this fixture, so a frame
/// assertion on that line can only be satisfied by the card body — the
/// [`mid_stream`] `FileDiff` row paints [`SAMPLE_PATCH_TEXT`], a different
/// patch with different counts.
const SAMPLE_EDIT_PATCH: &str = "\
@@ -20,4 +20,7 @@
 fn push() {
     let outcome = send();
-    outcome
+    retry_forever();
+    let outcome = send();
+    outcome
+        .map_err(|error| error.into())
";

use crate::{
    app::ClientApp,
    reducer::{CompactionMarker, LiveDiff, ResolvedPermission},
    state::{EditorTabState, Persisted, QueuedMessage, SettingsCategory},
};

/// A named state a screen test can render.
pub struct Fixture {
    /// The fixture's name, used in failure messages.
    pub name: &'static str,
    /// Seeds one `ClientApp` with this state.
    seed: fn(&mut ClientApp),
}

impl Fixture {
    /// A whole shell seeded with this state.
    pub fn app(&self) -> ClientApp {
        let mut app = ClientApp::from_persisted(Persisted::default());
        (self.seed)(&mut app);
        app
    }
}

/// An authed shell with nothing selected.
pub fn empty() -> Fixture {
    Fixture {
        name: "empty",
        seed: seed_empty,
    }
}

/// Settings open on the Account category.
pub fn settings() -> Fixture {
    Fixture {
        name: "settings",
        seed: seed_settings,
    }
}

/// One project selected with one active session in the list.
pub fn projects() -> Fixture {
    Fixture {
        name: "projects",
        seed: seed_projects,
    }
}

/// The selected session mid-turn: a user message, a reply with a tool call, and
/// a file diff, in ascending creation order.
pub fn mid_stream() -> Fixture {
    Fixture {
        name: "mid_stream",
        seed: seed_mid_stream,
    }
}

/// [`mid_stream`] plus one unanswered permission prompt and a waiting session.
pub fn permission_pending() -> Fixture {
    Fixture {
        name: "permission_pending",
        seed: seed_permission_pending,
    }
}

/// [`permission_pending`] after the answer: one settled card with a decider and
/// one without.
///
/// Both shapes are in one fixture because criterion 1's sentence has two forms
/// and a frame test that saw only one could pass while the other regressed. The
/// named card's decision (`AllowSession`) is deliberately **not** in its
/// prompt's choices — that is the honest shape of another editor answering with
/// a set this client never saw.
pub fn permission_resolved() -> Fixture {
    Fixture {
        name: "permission_resolved",
        seed: seed_permission_resolved,
    }
}

/// [`mid_stream`] with a compaction marker anchored between the user's message
/// and the agent's reply.
pub fn compacted() -> Fixture {
    Fixture {
        name: "compacted",
        seed: seed_compacted,
    }
}

/// [`mid_stream`] plus two messages that cover both pairing directions.
///
/// One fixture proves a resolved `bash` call *and* a result whose call is
/// absent, so plan 04 can assert the shell block and the orphan row from one
/// frame. The orphan's `call_id` appears in no `ToolCall` — that is the point.
pub fn orphan_result() -> Fixture {
    Fixture {
        name: "orphan_result",
        seed: seed_orphan_result,
    }
}

/// [`mid_stream`] plus a resolved `edit` call with a live diff behind it.
pub fn diff_card() -> Fixture {
    Fixture {
        name: "diff_card",
        seed: seed_diff_card,
    }
}

/// [`mid_stream`] plus one completed turn: the checkpoint the header reads.
pub fn checkpointed() -> Fixture {
    Fixture {
        name: "checkpointed",
        seed: seed_checkpointed,
    }
}

/// [`mid_stream`] with one message queued while the agent is busy (SESSION-05).
///
/// The session is genuinely `Active` **and** streaming, so the queue and the
/// running turn agree: a queue on an idle session would let a frame assertion
/// pass for the wrong reason.
pub fn queued_message() -> Fixture {
    Fixture {
        name: "queued_message",
        seed: seed_queued_message,
    }
}

/// [`mid_stream`] finished and idle after two turns.
///
/// The header has a turn to report and no activity to invent, which is the
/// state SESSION-06's idle case is about.
pub fn idle_finished() -> Fixture {
    Fixture {
        name: "idle_finished",
        seed: seed_idle_finished,
    }
}

/// [`mid_stream`] with enough extra turns that the transcript overflows a
/// tall viewport.
///
/// `mid_stream` is too short: at 900 px its rows fit, so a wheel test on it
/// would pass without scrolling anything. The extra messages are one short
/// text line each, alternating role, so the count is the only thing that grows.
pub fn long_transcript() -> Fixture {
    Fixture {
        name: "long_transcript",
        seed: seed_long_transcript,
    }
}

/// Seeds an authed account with no project or session selected.
fn seed_empty(app: &mut ClientApp) {
    app.persisted.token = "fixture".to_owned();
    app.persisted.server_url = "http://localhost:8080".to_owned();
    app.persisted.font_size = 14.0;
    app.me = Some(MeResponse {
        user: User {
            id: UserId::from_uuid(uuid::Uuid::from_u128(1)),
            display_name: "Jonas".to_owned(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        },
        identities: Vec::new(),
        devices: Vec::new(),
    });
}

/// Seeds [`seed_empty`] plus a freshly opened Settings screen.
fn seed_settings(app: &mut ClientApp) {
    seed_empty(app);
    app.settings_data.category = SettingsCategory::Account;
    app.settings_data.search.clear();
}

/// Seeds [`seed_empty`] plus one project and one session.
fn seed_projects(app: &mut ClientApp) {
    seed_empty(app);
    let project_id = ProjectId::from_uuid(uuid::Uuid::from_u128(2));
    app.projects = vec![Project {
        id: project_id,
        owner_id: UserId::from_uuid(uuid::Uuid::from_u128(1)),
        name: "code-galley".to_owned(),
        description: None,
        sandbox_image: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }];
    app.selected_project = Some(project_id);
    app.sessions = vec![Session {
        id: SessionId::from_uuid(uuid::Uuid::from_u128(3)),
        project_id,
        title: "Fix sync push retries".to_owned(),
        status: SessionStatus::Active,
        executor_device_id: None,
        agent: None,
        model: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }];
}

/// Seeds [`seed_projects`] plus an open session mid-turn.
///
/// The session id and title are the ones [`seed_projects`] seeded, so a failure
/// message's session title is the same string in every state.
fn seed_mid_stream(app: &mut ClientApp) {
    seed_projects(app);
    let session_id = SessionId::from_uuid(uuid::Uuid::from_u128(3));
    let session = app
        .sessions
        .iter()
        .find(|session| session.id == session_id)
        .cloned()
        .expect("seed_projects seeds exactly one session");

    let part = |n: u128| PartId::from_uuid(uuid::Uuid::from_u128(n));
    let base = Utc::now();
    let at = |seconds: i64| base + Duration::seconds(seconds);

    app.selected_session = Some(session_id);
    app.session.session = Some(session);
    app.session.messages = vec![
        Message {
            id: MessageId::from_uuid(uuid::Uuid::from_u128(10)),
            session_id,
            role: MessageRole::User,
            parts: vec![Part::Text {
                id: part(1),
                text: "Add retries to the push path.".to_owned(),
            }],
            author: None,
            created_at: at(0),
        },
        Message {
            id: MessageId::from_uuid(uuid::Uuid::from_u128(11)),
            session_id,
            role: MessageRole::Assistant,
            parts: vec![
                Part::Reasoning {
                    id: part(5),
                    text: "The retry needs backoff, so wrap send() rather than the caller."
                        .to_owned(),
                },
                Part::Text {
                    id: part(2),
                    text: "I'll wrap push() in a retry with exponential backoff.".to_owned(),
                },
                Part::Text {
                    id: part(6),
                    text: "**Plan:** retry thrice, then fail.".to_owned(),
                },
                Part::ToolCall {
                    id: part(3),
                    call_id: "call-1".to_owned(),
                    tool: "read".to_owned(),
                    input: serde_json::json!({ "path": "crates/sync/src/push.rs" }),
                },
            ],
            author: None,
            created_at: at(1),
        },
        Message {
            id: MessageId::from_uuid(uuid::Uuid::from_u128(12)),
            session_id,
            role: MessageRole::Assistant,
            parts: vec![Part::FileDiff {
                id: part(4),
                path: "crates/sync/src/push.rs".to_owned(),
                patch: SAMPLE_PATCH_TEXT.to_owned(),
                additions: 4,
                deletions: 1,
            }],
            author: None,
            created_at: at(2),
        },
    ];
}

/// Seeds [`seed_mid_stream`] plus enough alternating turns to overflow a tall
/// viewport.
///
/// The ids are drawn from a disjoint range (≥ 1000) so they cannot collide with
/// the ones `seed_mid_stream` uses, and the timestamps continue ascending from
/// its last message — the transcript's ordering assertions depend on both.
fn seed_long_transcript(app: &mut ClientApp) {
    seed_mid_stream(app);
    let Some(session_id) = app.selected_session else {
        return;
    };
    let base = app
        .session
        .messages
        .last()
        .map_or_else(Utc::now, |message| message.created_at);
    for n in 0..24u128 {
        let role = if n % 2 == 0 {
            MessageRole::User
        } else {
            MessageRole::Assistant
        };
        app.session.messages.push(Message {
            id: MessageId::from_uuid(uuid::Uuid::from_u128(1000 + n)),
            session_id,
            role,
            parts: vec![Part::Text {
                id: PartId::from_uuid(uuid::Uuid::from_u128(2000 + n)),
                text: format!("note {n}"),
            }],
            author: None,
            created_at: base + Duration::seconds(n as i64 + 1),
        });
    }
}

/// Two separate apps, each with its own session, for the isolation test.
///
/// Both start from [`mid_stream`]; the second is re-keyed to a fresh
/// [`SessionId`] everywhere the session view reads one, so every salted id it
/// derives — composer focus, transcript offset, mention popup state — differs
/// by construction. Without the re-key both apps would derive the *same* ids
/// and the test could not tell an isolation failure from a shared fixture.
pub fn two_session_apps() -> (ClientApp, ClientApp) {
    two_session_apps_from(&mid_stream())
}

/// [`two_session_apps`] over an arbitrary fixture.
///
/// The scroll half of the isolation test needs [`long_transcript`] in both
/// apps: the wheel has nowhere to go unless the content overflows.
pub fn two_session_apps_from(fixture: &Fixture) -> (ClientApp, ClientApp) {
    let first = fixture.app();
    let mut second = fixture.app();

    let second_id = SessionId::from_uuid(uuid::Uuid::from_u128(0x5eed_0002));
    for session in &mut second.sessions {
        session.id = second_id;
    }
    if let Some(session) = second.session.session.as_mut() {
        session.id = second_id;
    }
    for message in &mut second.session.messages {
        message.session_id = second_id;
    }
    second.selected_session = Some(second_id);
    (first, second)
}

/// Seeds [`seed_mid_stream`] plus one message queued while the turn runs.
fn seed_queued_message(app: &mut ClientApp) {
    seed_mid_stream(app);
    // The composer's own condition for queueing: `Active` while streaming.
    app.session.streaming = true;
    let Some(session_id) = app.selected_session else {
        return;
    };
    app.composers
        .entry(session_id)
        .or_default()
        .queue
        .push(QueuedMessage {
            text: "and add a changelog entry".to_owned(),
            author: "Jonas".to_owned(),
            device: Some("from phone".to_owned()),
        });
}

/// Seeds [`seed_mid_stream`] plus one unanswered permission prompt.
fn seed_permission_pending(app: &mut ClientApp) {
    seed_mid_stream(app);
    app.session.permissions = vec![PermissionPrompt {
        request_id: "perm-1".to_owned(),
        tool: "bash".to_owned(),
        description: "Run the test suite?".to_owned(),
        choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
        any_editor: true,
    }];
    if let Some(session) = app.session.session.as_mut() {
        session.status = SessionStatus::WaitingForPermission;
    }
}

/// Seeds [`seed_permission_pending`] then settles its prompt into two cards.
///
/// The session goes back to `Active` because that is what the server does
/// (`broker.resolve` restores it); leaving it `WaitingForPermission` would make
/// the screen paint the "waiting for a permission answer that is not in this
/// stream" banner over a settled card.
fn seed_permission_resolved(app: &mut ClientApp) {
    seed_permission_pending(app);
    app.session.permissions.clear();
    if let Some(session) = app.session.session.as_mut() {
        session.status = SessionStatus::Active;
    }
    app.session.resolved = vec![
        ResolvedPermission {
            prompt: PermissionPrompt {
                request_id: "perm-1".to_owned(),
                tool: "bash".to_owned(),
                description: "Run the test suite?".to_owned(),
                choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
                any_editor: true,
            },
            decision: PermissionDecision::AllowSession,
            decided_by: Some(Author {
                user_id: Some(UserId::from_uuid(uuid::Uuid::from_u128(1))),
                device_id: None,
                display_name: Some("Ana".to_owned()),
            }),
        },
        ResolvedPermission {
            prompt: PermissionPrompt {
                request_id: "perm-2".to_owned(),
                tool: "bash".to_owned(),
                description: "Delete target/?".to_owned(),
                choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
                any_editor: true,
            },
            decision: PermissionDecision::DenyOnce,
            decided_by: None,
        },
    ];
}

/// Seeds [`seed_mid_stream`] plus a compaction marker anchored to the agent's
/// reply (message 11), so the marker lands between the user's message and the
/// reply rather than above everything.
fn seed_compacted(app: &mut ClientApp) {
    seed_mid_stream(app);
    app.session.compacted = vec![CompactionMarker {
        summary: "Earlier: twelve messages settling the retry design.".to_owned(),
        removed_messages: 12,
        before: Some(MessageId::from_uuid(uuid::Uuid::from_u128(11))),
    }];
}

/// Seeds [`seed_mid_stream`] plus a resolved `bash` call and an unpaired result.
fn seed_orphan_result(app: &mut ClientApp) {
    seed_mid_stream(app);
    let session_id = SessionId::from_uuid(uuid::Uuid::from_u128(3));
    let part = |n: u128| PartId::from_uuid(uuid::Uuid::from_u128(n));

    let assistant = app
        .session
        .messages
        .iter_mut()
        .find(|message| message.id == MessageId::from_uuid(uuid::Uuid::from_u128(11)))
        .expect("seed_mid_stream seeds the assistant message");
    assistant.parts.push(Part::ToolCall {
        id: part(8),
        call_id: "call-2".to_owned(),
        tool: "bash".to_owned(),
        input: serde_json::json!({ "command": "cargo test -p smutje-sync" }),
    });
    let bash_at = assistant.created_at + Duration::seconds(2);
    let orphan_at = assistant.created_at + Duration::seconds(3);

    app.session.messages.push(Message {
        id: MessageId::from_uuid(uuid::Uuid::from_u128(14)),
        session_id,
        role: MessageRole::Tool,
        parts: vec![Part::ToolResult {
            id: part(9),
            call_id: "call-2".to_owned(),
            tool: "bash".to_owned(),
            output: "test result: ok. 12 passed".to_owned(),
            is_error: false,
            metadata: None,
        }],
        author: None,
        created_at: bash_at,
    });
    app.session.messages.push(Message {
        id: MessageId::from_uuid(uuid::Uuid::from_u128(13)),
        session_id,
        role: MessageRole::Tool,
        parts: vec![Part::ToolResult {
            id: part(7),
            call_id: "call-missing".to_owned(),
            tool: "grep".to_owned(),
            output: "4 matches in 2 files".to_owned(),
            is_error: false,
            metadata: None,
        }],
        author: None,
        created_at: orphan_at,
    });
}

/// Seeds [`seed_mid_stream`] plus a resolved `edit` call and its live diff.
fn seed_diff_card(app: &mut ClientApp) {
    seed_mid_stream(app);
    seed_live_diff(app);
}

/// Seeds the live diff [`seed_diff_card`] and the phone walk share.
///
/// The live diff belongs to an `edit` call already in the transcript, so the
/// Diff tab's "Live agent diffs" section paints a card rather than its hint.
fn seed_live_diff(app: &mut ClientApp) {
    let session_id = SessionId::from_uuid(uuid::Uuid::from_u128(3));
    let part = |n: u128| PartId::from_uuid(uuid::Uuid::from_u128(n));
    let path = "crates/sync/src/push.rs";

    let assistant = app
        .session
        .messages
        .iter_mut()
        .find(|message| message.id == MessageId::from_uuid(uuid::Uuid::from_u128(11)))
        .expect("seed_mid_stream seeds the assistant message");
    assistant.parts.push(Part::ToolCall {
        id: part(10),
        call_id: "call-3".to_owned(),
        tool: "edit".to_owned(),
        input: serde_json::json!({ "path": path }),
    });
    let result_at = assistant.created_at + Duration::seconds(2);

    app.session.messages.push(Message {
        id: MessageId::from_uuid(uuid::Uuid::from_u128(15)),
        session_id,
        role: MessageRole::Tool,
        parts: vec![Part::ToolResult {
            id: part(11),
            call_id: "call-3".to_owned(),
            tool: "edit".to_owned(),
            output: "Edited crates/sync/src/push.rs".to_owned(),
            is_error: false,
            metadata: None,
        }],
        author: None,
        created_at: result_at,
    });
    app.session.live_diffs.insert(
        path.to_owned(),
        LiveDiff {
            path: path.to_owned(),
            patch: SAMPLE_EDIT_PATCH.to_owned(),
            additions: 4,
            deletions: 1,
        },
    );
}

/// Opens the live diff's file with the agent's buffer and the old disk text.
///
/// The Diff tab's hunk controls only paint when the file is open in the editor
/// *and* the disk copy differs from the buffer; seeding the live diff alone
/// leaves that section on its "Open this file" hint, so the Accept/Reject
/// buttons would never be measured at all.
fn seed_phone_hunks(app: &mut ClientApp) {
    let path = "crates/sync/src/push.rs";
    let buffer = "fn push() {\n    retry_forever();\n}\n";
    let disk = "fn push() {\n    send().unwrap();\n}\n";
    app.editor.store.open(path, buffer);
    let mut tab = EditorTabState::new(path.to_owned(), buffer.to_owned());
    tab.disk_text = Some(disk.to_owned());
    app.editor.tabs.insert(path.to_owned(), tab);
}

/// Seeds the jj status and working-copy diff the jj and Diff tabs read.
///
/// One changed file and one change row, with the requests marked as already
/// attempted: an un-attempted project would make the panels spawn a request and
/// paint their loading hint instead of the rows this walk exists to measure.
fn seed_sync_snapshot(app: &mut ClientApp) {
    // The tab buttons refresh jj state when clicked (`ui_main.rs:835-843`), and
    // `load_sync`/`load_sync_diff` clear the seeded snapshot when the project
    // they are called for differs from `sync.project`. Marking the project here
    // keeps the seeded rows on screen through the walk's real tab click instead
    // of handing it a state the app can never be in.
    app.sync.project = app.selected_project;
    let change = SyncChange {
        change_id: "kxqzvmplwxyz".to_owned(),
        commit_id: "a1b2c3d4e5f6".to_owned(),
        description: "Add retry to push".to_owned(),
        author_name: "Smutje".to_owned(),
        author_email: "agent@smutje.local".to_owned(),
        timestamp: Utc::now(),
        bookmarks: vec!["main".to_owned()],
        conflicted: false,
    };
    app.sync.status = Some(SyncStatus {
        initialized: true,
        workspace: Some("/workspace/code-galley".to_owned()),
        remote: None,
        bookmark: "main".to_owned(),
        head: Some(change.clone()),
        changes: vec![change],
        conflicts: Vec::new(),
        large_files: Vec::new(),
    });
    app.sync.attempted_status = true;
    app.sync.diff = Some(SyncDiffResponse {
        files: vec![SyncFileDiff {
            path: "crates/sync/src/push.rs".to_owned(),
            status: SyncChangeStatus::Modified,
            patch: SAMPLE_EDIT_PATCH.to_owned(),
            additions: 4,
            deletions: 1,
            binary: false,
        }],
    });
    app.sync.attempted_diff = true;
}

/// Appends a finished agent message whose only part is reasoning.
///
/// `mid_stream` carries reasoning, but whether its block falls inside the
/// phone's pinned-bottom transcript depends on how much of the history fits at
/// 390×844. A reasoning part at the end is where a live turn paints one, and a
/// collapsed [`crate::ui::thinking_block::ThinkingBlock`] is still a disclosure
/// row — this pins the Chat pass's thinking coverage instead of leaving it to
/// viewport arithmetic.
fn seed_visible_thinking(app: &mut ClientApp) {
    let Some(session_id) = app.selected_session else {
        return;
    };
    let at = app
        .session
        .messages
        .last()
        .map_or_else(Utc::now, |message| message.created_at)
        + Duration::seconds(1);
    app.session.messages.push(Message {
        id: MessageId::from_uuid(uuid::Uuid::from_u128(3000)),
        session_id,
        role: MessageRole::Assistant,
        parts: vec![Part::Reasoning {
            id: PartId::from_uuid(uuid::Uuid::from_u128(3001)),
            text: "Check the retry budget before touching the caller.".to_owned(),
        }],
        author: None,
        created_at: at,
    });
}

/// Everything the phone tab walk needs to measure a populated session.
///
/// T1 measured six of seven tabs with an empty Diff body and no visible
/// reasoning block, which is the false coverage this replaces: a bare state
/// passes on the reload button alone and never measures the controls inside a
/// card. One helper, so the walk and the fixture guard seed the same shape.
pub fn populate_phone_session(app: &mut ClientApp) {
    seed_live_diff(app);
    seed_phone_hunks(app);
    seed_sync_snapshot(app);
    seed_visible_thinking(app);
}

/// The checkpoint shape the header reads: an opaque change id, no conflicts,
/// pushed. One builder so both turn fixtures agree on everything but the id.
fn checkpoint(change_id: &str, at: chrono::DateTime<Utc>) -> SyncCheckpointResponse {
    SyncCheckpointResponse {
        change: SyncChange {
            change_id: change_id.to_owned(),
            commit_id: "a1b2c3d4e5f6".to_owned(),
            description: "Add retry to push".to_owned(),
            author_name: "Smutje".to_owned(),
            author_email: "agent@smutje.local".to_owned(),
            timestamp: at,
            bookmarks: Vec::new(),
            conflicted: false,
        },
        conflicts: Vec::new(),
        pushed: true,
    }
}

/// Seeds [`seed_mid_stream`] plus one completed turn, so the header has a real
/// `turn 1 · jj kxqz` to report.
fn seed_checkpointed(app: &mut ClientApp) {
    seed_mid_stream(app);
    app.session.last_checkpoint = Some(checkpoint(
        "kxqzvmplwxyz",
        Utc::now() + Duration::seconds(4),
    ));
    app.session.checkpoints = 1;
}

/// Seeds [`seed_mid_stream`] finished and idle after two turns.
fn seed_idle_finished(app: &mut ClientApp) {
    seed_mid_stream(app);
    if let Some(session) = app.session.session.as_mut() {
        session.status = SessionStatus::Idle;
    }
    app.session.last_checkpoint = Some(checkpoint(
        "rtwvmkpqzzzz",
        Utc::now() + Duration::seconds(4),
    ));
    app.session.checkpoints = 2;
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use smutje_protocol::{Part, SessionStatus};

    use crate::app::ClientApp;

    use super::{
        checkpointed, compacted, diff_card, empty, idle_finished, long_transcript, mid_stream,
        orphan_result, permission_pending, permission_resolved, populate_phone_session, projects,
        queued_message, settings, two_session_apps,
    };

    /// Every fixture builds a shell the app believes is signed in, so no screen
    /// test can pass against the login form by accident.
    #[test]
    fn every_fixture_is_authed() {
        for fixture in [
            empty(),
            settings(),
            projects(),
            mid_stream(),
            permission_pending(),
            permission_resolved(),
            compacted(),
            orphan_result(),
            diff_card(),
            checkpointed(),
            idle_finished(),
            queued_message(),
            long_transcript(),
        ] {
            assert!(
                fixture.app().is_authed(),
                "fixture {} must build an authed shell",
                fixture.name
            );
        }
    }

    /// The long transcript must be tall enough that a 390-point viewport cannot
    /// show it all: the two-screen scroll test would otherwise pass without
    /// scrolling anything, and a wheel assertion on a non-overflowing area is
    /// vacuous.
    #[test]
    fn the_long_transcript_overflows_a_tall_viewport() {
        let app = long_transcript().app();
        assert!(
            app.session.messages.len() >= 20,
            "long_transcript must carry at least 20 messages so a 390-tall \
             viewport cannot show them all, got {}",
            app.session.messages.len()
        );
    }

    /// The two apps must not share a session id: every salted id in the session
    /// view is derived from it, so a shared id would make the isolation test
    /// unable to tell a collision from a coincidence.
    #[test]
    fn two_session_apps_use_two_ids() {
        let (first, second) = two_session_apps();
        assert_ne!(
            first.selected_session, second.selected_session,
            "the second app must be re-keyed to its own session"
        );
        let first_id = first
            .selected_session
            .expect("the first app selects a session");
        let second_id = second
            .selected_session
            .expect("the second app selects a session");
        assert!(
            second
                .session
                .messages
                .iter()
                .all(|message| message.session_id == second_id),
            "the second app's messages must carry its own session id"
        );
        assert!(
            second
                .session
                .session
                .as_ref()
                .is_none_or(|session| session.id == second_id),
            "the second app's metadata must name its own session"
        );
        assert_ne!(first_id, second_id);
    }

    /// The queued fixture must hold a queue **and** a running session: a queue
    /// on an idle session would let the queued-line frame test pass for the
    /// wrong reason (the composer would show a notice for a message it could
    /// have posted immediately).
    #[test]
    fn the_queued_fixture_has_a_queue_and_a_running_session() {
        let app = queued_message().app();
        let session_id = app.selected_session.expect("the fixture selects a session");
        let queued = app
            .composers
            .get(&session_id)
            .map_or(0, |composer| composer.queue.len());
        assert_eq!(
            queued, 1,
            "the fixture must hold exactly one queued message"
        );
        assert_eq!(
            app.session.status(),
            SessionStatus::Active,
            "a queued message belongs to a running turn"
        );
        assert!(
            app.session.is_streaming(),
            "the fixture must be mid-stream, not merely Active"
        );
    }

    /// The settled fixture carries both shapes criterion 1 can produce: one card
    /// with a decider and one without. Without this, a frame assertion on both
    /// sentences could be satisfied by a single card if the fixture drifted.
    #[test]
    fn the_resolved_fixture_carries_a_named_and_an_unnamed_card() {
        let app = permission_resolved().app();
        let named = app.session.resolved.iter().any(|settled| {
            settled
                .decided_by
                .as_ref()
                .and_then(|author| author.display_name.as_deref())
                .is_some()
        });
        let unnamed = app
            .session
            .resolved
            .iter()
            .any(|settled| settled.decided_by.is_none());
        assert!(
            named,
            "permission_resolved must carry a settled card with a decider"
        );
        assert!(
            unnamed,
            "permission_resolved must carry a settled card without one"
        );
        assert!(
            app.session.permissions.is_empty(),
            "a settled fixture must leave no prompt open"
        );
    }

    /// The running fixtures carry both halves a session screen needs: a selected
    /// session and messages to paint.
    #[test]
    fn the_running_fixtures_have_a_session() {
        for fixture in [
            mid_stream(),
            permission_pending(),
            compacted(),
            orphan_result(),
            diff_card(),
            checkpointed(),
            idle_finished(),
        ] {
            let app = fixture.app();
            assert!(
                app.selected_session.is_some(),
                "{} must select its session",
                fixture.name
            );
            assert!(
                !app.session.messages.is_empty(),
                "{} must carry messages",
                fixture.name
            );
        }
    }

    /// The marker must name a message the fixture actually carries, or plan 04's
    /// ordering assertion would pass on a position that does not exist.
    #[test]
    fn the_compacted_fixture_anchors_its_marker() {
        let app = compacted().app();
        let marker = app
            .session
            .compacted
            .first()
            .expect("compacted() must seed a marker");
        let anchor = marker
            .before
            .expect("the marker must be anchored to a message");
        assert!(
            app.session
                .messages
                .iter()
                .any(|message| message.id == anchor),
            "the anchor must name a message the fixture carries"
        );
    }

    /// A fixture whose result set is a subset of its call set would make plan
    /// 04's orphan assertion vacuous (T-03-09).
    #[test]
    fn the_orphan_fixture_has_a_result_with_no_call() {
        let app = orphan_result().app();
        let (calls, results) = call_and_result_ids(&app);
        assert!(
            !results.is_subset(&calls),
            "orphan_result() must carry a result whose call id appears in no call: \
             calls={calls:?} results={results:?}"
        );
    }

    /// The same fixture must also prove a resolved call, or plan 04's shell
    /// block would have nothing to render.
    #[test]
    fn the_orphan_fixture_also_carries_a_paired_call() {
        let app = orphan_result().app();
        let (calls, results) = call_and_result_ids(&app);
        assert!(
            calls.contains("call-2") && results.contains("call-2"),
            "the fixture must pair a bash call with its result as well as the orphan: \
             calls={calls:?} results={results:?}"
        );
    }

    /// A card with no live diff would silently paint an empty body, and plan
    /// 04's assertion would pass on the wrong component.
    #[test]
    fn the_diff_card_fixture_has_a_live_diff_for_its_edit() {
        let app = diff_card().app();
        let diff = app
            .session
            .live_diffs
            .get("crates/sync/src/push.rs")
            .expect("the edit card needs its live diff");
        assert_eq!(diff.additions, 4, "the card's count must be the seeded one");
        assert!(
            diff.patch.contains("retry_forever();"),
            "the patch must carry the line that is unique to this fixture"
        );
        assert!(
            app.session
                .messages
                .iter()
                .flat_map(|m| m.parts.iter())
                .any(|part| matches!(
                    part,
                    Part::ToolCall { tool, input, .. }
                        if tool == "edit"
                            && input.get("path").and_then(|path| path.as_str())
                                == Some("crates/sync/src/push.rs")
                )),
            "the live diff must belong to an edit call for that path"
        );
    }

    /// The phone walk's populated state must carry every body it claims to
    /// measure. T1's false coverage looked seeded because the test named a tab,
    /// not because the tab had anything in it.
    #[test]
    fn the_phone_population_carries_a_diff_a_change_and_thinking() {
        let mut app = permission_pending().app();
        populate_phone_session(&mut app);

        assert!(
            !app.session.live_diffs.is_empty(),
            "the Diff tab's live-diff card needs a live diff"
        );
        assert!(
            app.sync
                .diff
                .as_ref()
                .is_some_and(|diff| !diff.files.is_empty()),
            "the Diff tab's working-copy section needs a file to paint"
        );
        assert!(
            app.sync
                .status
                .as_ref()
                .is_some_and(|status| !status.changes.is_empty()),
            "the jj tab's change log needs at least one change"
        );
        assert_eq!(
            app.sync.project, app.selected_project,
            "the seeded snapshot must name the selected project, or the tab \
             button's refresh clears it before the walk measures anything"
        );
        let path = "crates/sync/src/push.rs";
        assert!(
            app.editor.store.get(std::path::Path::new(path)).is_some()
                && app
                    .editor
                    .tabs
                    .get(path)
                    .is_some_and(|tab| tab.disk_text.is_some()),
            "the live diff's hunk controls only paint for an open file with a \
             disk copy to diff against"
        );
        assert!(
            matches!(
                app.session
                    .messages
                    .last()
                    .and_then(|message| message.parts.last()),
                Some(Part::Reasoning { text, .. }) if !text.trim().is_empty()
            ),
            "the walk's thinking block must end the transcript, or the \
             pinned-bottom transcript can cull it above the viewport"
        );
    }

    /// The header test depends on exactly these two facts; a fixture that
    /// stopped carrying them would fail there as a missing signature, not as a
    /// statement about what went wrong.
    #[test]
    fn the_checkpointed_fixture_has_one_turn() {
        let app = checkpointed().app();
        assert_eq!(
            app.session.checkpoints, 1,
            "checkpointed() must count exactly one turn"
        );
        assert!(
            app.session.last_checkpoint.is_some(),
            "the header needs a checkpoint to read the change from"
        );
    }

    /// Collects every `ToolCall.call_id` and every `ToolResult.call_id` a
    /// fixture carries, for the two pairing guards above.
    fn call_and_result_ids(app: &ClientApp) -> (BTreeSet<&str>, BTreeSet<&str>) {
        let mut calls = BTreeSet::new();
        let mut results = BTreeSet::new();
        for part in app
            .session
            .messages
            .iter()
            .flat_map(|message| &message.parts)
        {
            match part {
                Part::ToolCall { call_id, .. } => {
                    calls.insert(call_id.as_str());
                }
                Part::ToolResult { call_id, .. } => {
                    results.insert(call_id.as_str());
                }
                _ => {}
            }
        }
        (calls, results)
    }
}
