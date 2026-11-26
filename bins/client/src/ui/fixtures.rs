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
    Author, Device, DeviceCapabilities, DeviceId, EventPayload, ExecutorState, ExecutorStatus,
    MeResponse, Message, MessageId, MessageRole, ModelInfo, Part, PartId, PermissionDecision,
    PermissionPrompt, Platform, Project, ProjectId, ProviderApi, ProviderSource, ProviderSummary,
    Session, SessionId, SessionStatus, SyncChange, SyncChangeStatus, SyncCheckpointResponse,
    SyncDiffResponse, SyncFileDiff, SyncStatus, TokenUsage, User, UserId,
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
    reducer::{CompactionMarker, LiveDiff, PermissionAnchor, ResolvedPermission},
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

/// Settings open on Providers, with one row from each source.
///
/// The three rows are the three words the list must say: the user's own
/// provider (editable), one from the server's config, and one from the server's
/// environment. The config row carries a listing error and no models, so a
/// frame that prints "0 models" over a failure is visible in the same capture.
pub fn provider_settings() -> Fixture {
    Fixture {
        name: "provider_settings",
        seed: seed_provider_settings,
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

/// [`mid_stream`] with every fact the focus sidebar can report (CHAT-05).
///
/// One state, three answerable sections: a `200k` model window with an `84k`
/// `Usage` event behind it (42 %), a named `online` device as the executor, and
/// the one live diff [`seed_live_diff`] seeds. The transcript also carries a
/// call nothing has answered, so §4.2's live status line is part of this frame —
/// see [`seed_focus_populated`] for why that is deliberate rather than incidental.
pub fn focus_populated() -> Fixture {
    Fixture {
        name: "focus_populated",
        seed: seed_focus_populated,
    }
}

/// [`mid_stream`] with nothing the focus sidebar can report (CHAT-05).
///
/// No models, no usage, no devices, no executor, no live diffs: every section
/// that depends on a source is `not reported`. Its counterpart
/// [`focus_populated`] answers all three, so the pair is what makes "populated
/// and sparse" two states rather than two spellings of one frame.
pub fn focus_sparse() -> Fixture {
    Fixture {
        name: "focus_sparse",
        seed: seed_focus_sparse,
    }
}

/// [`focus_populated`] after a **mid-session model switch** (05-07).
///
/// Two `Usage` events and two models: A (`anthropic/claude-sonnet-4`, 200k) sent
/// 84 000 tokens, then B (`openai/gpt-5`, 100k) sent 5 000. The session's
/// `model` row still names A, because a switch mid-flight does not rewrite the
/// session's default — `last_model` is what the last call spent its tokens on,
/// so B's window is the only honest denominator.
///
/// The two accumulators therefore disagree, which is the point:
///
/// - `usage` = 89 000 tokens, `$0.71` — the session's spend;
/// - `last_usage` = 5 000 tokens — the live context.
///
/// The figure that must paint is `5% · $0.710`. Reading the session sum instead
/// would print `89% · $0.710` over B's window, and the verifier's own probe
/// (`51% · $0.710` for A 84k then B 120k) is the same defect at another scale.
pub fn focus_after_model_switch() -> Fixture {
    Fixture {
        name: "focus_after_model_switch",
        seed: seed_focus_after_model_switch,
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

/// One model a provider advertises, for a row that listed successfully.
fn provider_model(provider: &str, id: &str, name: &str) -> ModelInfo {
    ModelInfo {
        provider: provider.to_owned(),
        id: id.to_owned(),
        name: name.to_owned(),
        context_window: 128_000,
        max_output_tokens: 8_192,
        supports_tools: true,
        supports_reasoning: false,
        cost: None,
    }
}

/// Seeds [`seed_settings`] on Providers with one row per source.
fn seed_provider_settings(app: &mut ClientApp) {
    seed_settings(app);
    app.settings_data.category = SettingsCategory::Providers;
    app.settings_data.providers = Some(vec![
        // The user's own row: a local endpoint with no key. `configured` is
        // true because the base URL is the configuration, and the row is the
        // only one with edit and delete.
        ProviderSummary {
            id: "local-llama".to_owned(),
            name: "Local llama".to_owned(),
            configured: true,
            source: ProviderSource::User,
            api: Some(ProviderApi::Openai),
            base_url: Some("http://127.0.0.1:11434/v1".to_owned()),
            models: vec![provider_model("local-llama", "qwen-coder", "Qwen Coder")],
            error: None,
        },
        // From the server's OpenCode config, and its key was rejected.
        ProviderSummary {
            id: "anthropic".to_owned(),
            name: "Anthropic".to_owned(),
            configured: true,
            source: ProviderSource::Config,
            api: Some(ProviderApi::Anthropic),
            base_url: None,
            models: Vec::new(),
            error: Some("401 Unauthorized: invalid x-api-key".to_owned()),
        },
        // From the server's environment.
        ProviderSummary {
            id: "openai".to_owned(),
            name: "OpenAI".to_owned(),
            configured: true,
            source: ProviderSource::Environment,
            api: Some(ProviderApi::Openai),
            base_url: None,
            models: vec![provider_model("openai", "gpt-5", "GPT-5")],
            error: None,
        },
    ]);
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
            anchor: Some(PermissionAnchor {
                message: MessageId::from_uuid(uuid::Uuid::from_u128(12)),
                part: PartId::from_uuid(uuid::Uuid::from_u128(4)),
                seq: 0,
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
            anchor: Some(PermissionAnchor {
                message: MessageId::from_uuid(uuid::Uuid::from_u128(12)),
                part: PartId::from_uuid(uuid::Uuid::from_u128(4)),
                seq: 1,
            }),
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

/// Seeds [`seed_mid_stream`] with every fact the focus sidebar can answer.
///
/// Three sources, one each: the model list plus a folded `Usage` event for the
/// Context section, a named device plus its `ExecutorStatus` for Running on, and
/// the shared live diff for Modified files. The usage is **folded** through
/// [`SessionState::apply`](crate::reducer::SessionState::apply) rather than
/// written into `usage`/`last_model` directly, so the figure the frame test
/// reads is the figure the reducer produces.
///
/// **The trailing call is load-bearing.** `seed_live_diff` is not inert: it
/// appends `edit call-3` **and** a `ToolResult` answering it, so the moment it
/// runs the newest call is answered and `chat_stream::in_flight` is `None`. The
/// `Reading crates/sync/src/push.rs…` line would then be absent from every frame
/// built on this fixture. So one more message is appended **after** it, whose
/// only part is an unanswered `read call-4` with no prose after it:
///
/// - the line belongs to §4.2's column and this matrix is the only place it
///   draws at both widths, so the fixture must carry it;
/// - it is a fact about *activity*, not about the sidebar, which is why
///   [`seed_focus_sparse`] carries it too — `mid_stream` leaves `read call-1`
///   unanswered (the `FileDiff` that follows is not prose). It is therefore not
///   what distinguishes the two states.
///
/// Do not resolve it to make the fixture "clean": that removes the line from
/// both states and the populated case's signature becomes unsatisfiable.
fn seed_focus_populated(app: &mut ClientApp) {
    seed_mid_stream(app);
    let session_id = SessionId::from_uuid(uuid::Uuid::from_u128(3));

    if let Some(session) = app.session.session.as_mut() {
        session.model = Some("anthropic/claude-sonnet-4".to_owned());
    }
    app.settings_data.models = Some(vec![ModelInfo {
        provider: "anthropic".to_owned(),
        id: "claude-sonnet-4".to_owned(),
        name: "Sonnet 4".to_owned(),
        context_window: 200_000,
        max_output_tokens: 8_192,
        supports_tools: true,
        supports_reasoning: true,
        cost: None,
    }]);
    // 84 000 of 200 000 is 42 %: the design's own worked example, and the
    // figure the header test in 05-02 asserts.
    app.session.apply(EventPayload::Usage {
        model: "anthropic/claude-sonnet-4".to_owned(),
        usage: TokenUsage {
            input_tokens: 70_000,
            output_tokens: 14_000,
            cost_usd: Some(0.21),
        },
    });

    let device_id = DeviceId::from_uuid(uuid::Uuid::from_u128(7_000_001));
    app.settings_data.devices = Some(vec![Device {
        id: device_id,
        user_id: UserId::from_uuid(uuid::Uuid::from_u128(1)),
        name: "desktop-jonas".to_owned(),
        platform: Platform::Linux,
        capabilities: DeviceCapabilities::desktop_executor(),
        last_seen_at: Some(Utc::now()),
        created_at: Utc::now(),
    }]);
    if let Some(session) = app.session.session.as_mut() {
        session.executor_device_id = Some(device_id);
    }
    app.session.executor = Some(ExecutorStatus {
        device_id: Some(device_id),
        state: ExecutorState::Online,
        load: None,
        last_seen_at: None,
    });

    // The one shared live diff, so the sidebar's Modified-files row and the Diff
    // tab cannot disagree about one file.
    seed_live_diff(app);

    // D-56: appended last, as the only part of its own message, with no prose
    // after it — see this function's doc comment for why it cannot be earlier.
    let part = |n: u128| PartId::from_uuid(uuid::Uuid::from_u128(n));
    let at = app
        .session
        .messages
        .last()
        .map_or_else(Utc::now, |m| m.created_at)
        + Duration::seconds(1);
    app.session.messages.push(Message {
        id: MessageId::from_uuid(uuid::Uuid::from_u128(16)),
        session_id,
        role: MessageRole::Assistant,
        parts: vec![Part::ToolCall {
            id: part(12),
            call_id: "call-4".to_owned(),
            tool: "read".to_owned(),
            input: serde_json::json!({ "path": "crates/sync/src/push.rs" }),
        }],
        author: None,
        created_at: at,
    });
}

/// Seeds [`seed_mid_stream`] and nothing else: no source the sidebar reads.
///
/// The transcript still carries its `Part::FileDiff` row, on purpose. That
/// contrast is the point: history is not the Modified-files section's source —
/// D-51 names the session's **live diffs** — so this frame says `not reported`
/// while a diff row is visibly on screen. It is not a bug for the two to
/// disagree; it is the difference between what happened and what this client is
/// currently being told.
///
/// It inherits `read call-1` unanswered from `seed_mid_stream` (the `FileDiff`
/// after it is not prose), so the live status line paints here too. That line is
/// a fact about activity, not about the sidebar, and is therefore not what
/// separates this state from [`focus_populated`].
fn seed_focus_sparse(app: &mut ClientApp) {
    seed_mid_stream(app);
}

/// Seeds [`seed_focus_populated`] plus a second model call on a second model.
///
/// 05-07's end-to-end state: A's 84 000 tokens are already folded, then B's
/// 5 000 arrive. The model list gains B at a 100k window, so the two
/// accumulators yield different figures — 5 % (last call) against 89 % (session
/// sum) — and no frame built on this fixture can satisfy both.
fn seed_focus_after_model_switch(app: &mut ClientApp) {
    seed_focus_populated(app);
    let models = app
        .settings_data
        .models
        .as_mut()
        .expect("seed_focus_populated seeds the model list");
    models.push(ModelInfo {
        provider: "openai".to_owned(),
        id: "gpt-5".to_owned(),
        name: "GPT-5".to_owned(),
        context_window: 100_000,
        max_output_tokens: 8_192,
        supports_tools: true,
        supports_reasoning: true,
        cost: None,
    });
    // The session's `model` row deliberately stays A: this is a switch, not a
    // re-selection, and `last_model` is what the figure must follow.
    app.session.apply(EventPayload::Usage {
        model: "openai/gpt-5".to_owned(),
        usage: TokenUsage {
            input_tokens: 4_000,
            output_tokens: 1_000,
            cost_usd: Some(0.50),
        },
    });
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
        checkpointed, compacted, diff_card, empty, focus_after_model_switch, focus_populated,
        focus_sparse, idle_finished, long_transcript, mid_stream, orphan_result,
        permission_pending, permission_resolved, populate_phone_session, projects,
        provider_settings, queued_message, settings, two_session_apps,
    };

    /// Every fixture builds a shell the app believes is signed in, so no screen
    /// test can pass against the login form by accident.
    #[test]
    fn every_fixture_is_authed() {
        for fixture in [
            empty(),
            settings(),
            provider_settings(),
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
            focus_populated(),
            focus_sparse(),
            focus_after_model_switch(),
        ] {
            assert!(
                fixture.app().is_authed(),
                "fixture {} must build an authed shell",
                fixture.name
            );
        }
    }

    /// The sparse focus fixture must have nothing for the sidebar to answer.
    ///
    /// What this catches: a "sparse" fixture that quietly keeps one source, so
    /// the `not reported` signatures could be satisfied by a section falling
    /// back rather than by the frame exercising an absence. Each of the three
    /// answerable sections names its own source, and all three are checked.
    #[test]
    fn the_sparse_focus_fixture_has_nothing_to_report() {
        let app = focus_sparse().app();
        assert!(
            app.settings_data.models.is_none(),
            "a sparse sidebar has no model list to resolve a window from"
        );
        assert!(
            app.settings_data.devices.is_none(),
            "a sparse sidebar has no device list to name an executor from"
        );
        assert_eq!(
            app.session.usage.total_tokens(),
            0,
            "a sparse sidebar has spent nothing: {:?}",
            app.session.usage
        );
        assert!(
            app.session.executor.is_none(),
            "a sparse sidebar has no executor state, or Running on is not sparse: {:?}",
            app.session.executor
        );
        assert!(
            app.session.live_diffs.is_empty(),
            "a sparse sidebar has no live diffs, or Modified files is not sparse: {:?}",
            app.session.live_diffs.keys().collect::<Vec<_>>()
        );
        assert!(
            app.session
                .session
                .as_ref()
                .is_some_and(|session| session.model.is_none()),
            "a sparse sidebar names no model selection"
        );
    }

    /// The populated focus fixture must answer **all three** sections.
    ///
    /// Without this guard the frame test could pass because two sections
    /// answered and the third fell back to `not reported` — and `not reported`
    /// is one of the populated case's own signatures, so the fallback would be
    /// invisible there. Each figure is read through the production resolver the
    /// route itself calls, never through a hand-computed expectation.
    #[test]
    fn the_populated_focus_fixture_can_answer_all_three_sections() {
        let app = focus_populated().app();

        // Context: the window must resolve through `model_window`, which is the
        // route's own call, and the usage must be the folded one.
        let window = crate::ui::chat_sidebar::model_window(
            app.models(),
            &app.session.last_usage,
            app.session
                .session
                .as_ref()
                .and_then(|session| session.model.as_deref()),
            app.session.last_model.as_deref(),
        );
        assert_eq!(
            window,
            Some(200_000),
            "the populated fixture must resolve a 200k window, or the header \
             prints `context not reported` (models {:?}, last_model {:?})",
            app.settings_data.models,
            app.session.last_model
        );
        assert_eq!(
            app.session.usage.total_tokens(),
            84_000,
            "the fixture must fold 70k+14k through the reducer: {:?}",
            app.session.usage
        );
        assert_eq!(
            app.session.usage.cost_usd,
            Some(0.21),
            "the folded usage must keep the event's cost"
        );

        // Running on: the device id on the executor must name a device the
        // fixture carries, or the label degrades to the short id.
        let device_id = app
            .session
            .executor
            .as_ref()
            .and_then(|status| status.device_id)
            .expect("the populated fixture must report an executor device");
        assert!(
            app.settings_data
                .devices
                .as_ref()
                .is_some_and(|devices| devices
                    .iter()
                    .any(|device| device.id == device_id && device.name == "desktop-jonas")),
            "the executor's device id must resolve to a named device"
        );

        // Modified files: exactly the one shared live diff.
        assert_eq!(
            app.session.live_diffs.len(),
            1,
            "the populated fixture carries one live diff: {:?}",
            app.session.live_diffs.keys().collect::<Vec<_>>()
        );
    }

    /// 05-07: the switch fixture carries two `Usage` events, and the two
    /// accumulators disagree by design.
    ///
    /// What this catches: a fixture that folds one event and calls itself a
    /// switch, and a drift where `usage` stops being the session sum or
    /// `last_usage` stops being the last call. The frame test beside it asserts
    /// `5% · $0.710`; the `89` here is the figure a cumulative divide would
    /// print over the same window, so the frame assertion cannot be satisfied by
    /// both readings.
    #[test]
    fn the_switched_focus_fixture_keeps_the_call_and_the_session_apart() {
        let app = focus_after_model_switch().app();

        assert_eq!(
            app.session.usage.total_tokens(),
            89_000,
            "the session sum is A's 84k plus B's 5k: {:?}",
            app.session.usage
        );
        assert_eq!(
            app.session
                .usage
                .cost_usd
                .map(|cost| (cost * 100.0).round()),
            Some(71.0),
            "the session's spend accumulates both calls: {:?}",
            app.session.usage.cost_usd
        );
        assert_eq!(
            app.session.last_usage.total_tokens(),
            5_000,
            "the last call is B's, not the sum: {:?}",
            app.session.last_usage
        );
        assert_eq!(
            app.session.last_model.as_deref(),
            Some("openai/gpt-5"),
            "the last call's model is B"
        );

        let window = crate::ui::chat_sidebar::model_window(
            app.models(),
            &app.session.last_usage,
            app.session
                .session
                .as_ref()
                .and_then(|session| session.model.as_deref()),
            app.session.last_model.as_deref(),
        );
        assert_eq!(
            window,
            Some(100_000),
            "the window is B's, resolved through the last call and `last_model` \
             — not the session row, which still names A"
        );

        assert_eq!(
            crate::ui::chat_sidebar::context_percent(
                app.session.last_usage.total_tokens(),
                100_000
            ),
            Some(5),
            "the figure to paint: B's 5k over B's 100k"
        );
        assert_eq!(
            crate::ui::chat_sidebar::context_percent(app.session.usage.total_tokens(), 100_000),
            Some(89),
            "the session sum over the same window — the number that must not paint"
        );
    }

    /// The populated focus fixture must end on a call nothing answered.
    ///
    /// Two assertions, because either alone passes for the wrong reason:
    ///
    /// - **structurally**, the last message is one part and it is the `read
    ///   call-4` for the path. This is the half `seed_live_diff` broke: it ends
    ///   by answering its own `edit call-3`, and `in_flight` looks only at the
    ///   newest call — so a fixture that stopped appending `call-4` would fail
    ///   in the frame test with a message about a missing sentence rather than
    ///   about the fixture;
    /// - **behaviourally**, [`crate::chat_stream::in_flight`] returns it. A
    ///   future change to the resolver's status or prose clause would otherwise
    ///   drop the line silently while the structural half still passed.
    ///
    /// Both `call-1` and `call-4` are reads of the same path, so `in_flight`'s
    /// return value alone cannot say *which* call produced the line.
    #[test]
    fn the_populated_focus_fixture_ends_with_an_unanswered_call() {
        let app = focus_populated().app();

        let last = app
            .session
            .messages
            .last()
            .expect("the populated fixture must carry messages");
        assert_eq!(
            last.parts.len(),
            1,
            "the trailing message must be the call alone, with no prose after it \
             (in_flight is silenced by a Text/Reasoning part): {:?}",
            last.parts
        );
        match &last.parts[0] {
            Part::ToolCall {
                call_id,
                tool,
                input,
                ..
            } => {
                assert_eq!(
                    call_id, "call-4",
                    "the trailing call must be the seeded one"
                );
                assert_eq!(
                    tool, "read",
                    "the trailing call must be the read of the path"
                );
                assert_eq!(
                    input.get("path").and_then(|path| path.as_str()),
                    Some("crates/sync/src/push.rs"),
                    "the trailing call must name the path the line prints: {input:?}"
                );
            }
            other => panic!("the trailing part must be an unanswered ToolCall, got {other:?}"),
        }

        let in_flight = crate::chat_stream::in_flight(&app.session).expect(
            "the populated fixture ends on an unanswered call on an Active session, so the \
             live status line must be painted",
        );
        assert_eq!(in_flight.tool, "read");
        assert_eq!(
            in_flight.input.get("path").and_then(|path| path.as_str()),
            Some("crates/sync/src/push.rs"),
            "the call in flight must carry the path the line prints: {:?}",
            in_flight.input
        );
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
