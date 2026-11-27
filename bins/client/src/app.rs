// SPDX-License-Identifier: AGPL-3.0-or-later
//! Application shell: state, lifecycle, polling, persistence, and shortcuts.

use std::collections::{HashMap, HashSet};

use eframe::CreationContext;
use egui::{Context, Key, Modifiers};
use poll_promise::Promise;
use smutje_protocol::{
    HealthResponse, MeResponse, Message, PermissionDecision, PostMessageResponse, Session,
    SessionId, SessionStatus, UpdateSessionRequest,
};

use crate::{
    api::{Api, ApiError, ApiResult, CancelOutcome, is_valid_base, normalize_base},
    live::Live,
    platform,
    router::{Router, Screen},
    state::{
        BottomTab, ConnectionState, ContextTab, Dialog, FilesState, LoginState, McpState,
        MobileTab, NewProjectForm, NewSessionForm, PaletteState, Persisted, QueuedMessage,
        STORAGE_KEY, SessionComposer, SettingsState, SyncState, Toast, ToastKind,
    },
    task, theme,
};

/// How long after a flush the queue refuses to try again, in seconds.
///
/// It is a **liveness bound, not a timing assumption about the model**: the
/// post may take a moment to start its turn, so the fallback waits this long
/// before it may fire into an idle session. Once it has passed, a message that
/// started no turn (a project with no model configured still accepts the POST)
/// becomes eligible again instead of being queued for the life of the session.
pub const TURN_START_GRACE_SECS: f64 = 5.0;

/// The widget a screen is asking to take keyboard focus.
///
/// A target, not a bool: a bool cannot say *which* mounted view it means, so
/// with two session screens the last writer wins and both composers may take
/// focus in the same frame (T-04-15). Each mounted view consumes only its own
/// request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusTarget {
    /// The open session's message composer.
    SessionComposer,
    /// The mention field, for an insert that must hand focus back.
    ///
    /// No screen produces it yet — the completion popup keeps its own focus —
    /// but it names the second target this enum exists to distinguish, so a
    /// consumer matches a list rather than a single-purpose flag.
    #[allow(
        dead_code,
        reason = "named now so a mention insert and Phase 5's chat composer have a target to ask for"
    )]
    SessionMention,
}

/// One pending request for keyboard focus.
///
/// One-shot by construction: [`ClientApp::take_focus`] clears the slot when the
/// matching target consumes it, so a screen that forgets cannot make it fire
/// twice. `token` distinguishes successive requests for the same target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusRequest {
    /// The widget being asked for.
    pub target: FocusTarget,
    /// The value of [`ClientApp::focus_token`] when this request was issued.
    pub token: u64,
}

/// What a submit does with the text in the composer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendPlan {
    /// Post it now; the server decides what it will accept.
    Send,
    /// Hold it in this client's queue until the running turn is over.
    Queue,
    /// Nothing to do — the text is empty.
    Ignore,
}

/// Decides send versus queue for one submit.
///
/// `known` is `session.session.is_some()`, deliberately **not** a status read:
/// [`crate::reducer::SessionState::status`] defaults to `Active` when the
/// metadata has not arrived, and reading that as "busy" would queue a message
/// that nothing would ever flush.
///
/// `streaming` is accepted so a caller passes everything the decision could
/// need, but it is deliberately not read: `Active` alone is the verdict, and
/// `streaming` is `false` for the whole pre-first-token window and for every
/// inter-step gap (a running tool, a provider call). Gating the queue on it was
/// the bug this function exists to prevent — a message posted in one of those
/// gaps is stored, published, and never answered.
///
/// `Active` is trustworthy because the server creates sessions `Idle` and
/// writes `Active` only when a turn is accepted
/// (`bins/server/tests/api.rs::project_session_message_flow`,
/// `an_accepted_turn_is_marked_active_before_it_runs`). Do not narrow this
/// gate to `streaming`: it is false pre-first-token and in every tool or
/// provider gap, and narrowing it was the bug T-04-31 exists to prevent.
#[must_use]
pub fn send_plan(
    known: bool,
    status: SessionStatus,
    streaming: bool,
    send_pending: bool,
    text: &str,
) -> SendPlan {
    let _ = streaming;
    if text.trim().is_empty() {
        return SendPlan::Ignore;
    }
    if !known {
        // The metadata has not arrived; the server is the only authority on
        // whether it will take the message. Sending is recoverable, queueing
        // forever is not.
        return SendPlan::Send;
    }
    if status == SessionStatus::Active || status == SessionStatus::WaitingForPermission {
        // T-04-31: the turn is alive, even when nothing is streaming. A POST
        // here is stranded by `maybe_start` (`bins/server/src/turn.rs:37-46`)
        // because `run_turn`'s message snapshot was taken once.
        return SendPlan::Queue;
    }
    if send_pending {
        // A post is in flight; a second would race it.
        return SendPlan::Queue;
    }
    SendPlan::Send
}

/// Everything the flush decision reads, gathered so the call site cannot swap
/// two positional booleans.
#[derive(Debug, Clone, Copy)]
pub struct FlushState {
    /// Whether the session's metadata has arrived.
    pub known: bool,
    /// The server-reported session status.
    pub status: SessionStatus,
    /// Whether a delta is arriving (only meaningful on `Active`).
    pub streaming: bool,
    /// Whether a post is in flight.
    pub send_pending: bool,
    /// How many messages this session is holding.
    pub queued: usize,
    /// The session's folded checkpoint count.
    pub checkpoints: u32,
    /// The checkpoint count observed when the queue was armed.
    pub armed_at: u32,
    /// Whether a just-posted message may still be starting its turn.
    pub awaiting_turn: bool,
}

/// Whether the queue may post one message this frame (T-04-11).
///
/// Never into a live or permission-waiting turn — that is the post
/// `maybe_start` strands — and never on the frame right after a flush, which is
/// what `awaiting_turn` names. A completed turn leaves a checkpoint, so a
/// bumped count is the primary trigger; the idle fallback exists for a turn
/// that failed and never left one.
#[must_use]
pub fn flush_ready(state: &FlushState) -> bool {
    if !state.known || state.send_pending || state.queued == 0 {
        return false;
    }
    if state.streaming || state.status != SessionStatus::Idle {
        return false;
    }
    if state.checkpoints > state.armed_at {
        return true;
    }
    // T-04-12: the fallback must not fire into the turn the last flush started.
    // `awaiting_turn` is derived from a deadline in `flush_queue`, so it cannot
    // stick when no turn ever arrives.
    !state.awaiting_turn
}

/// The whole client application.
pub struct ClientApp {
    /// Persisted preferences.
    pub persisted: Persisted,
    /// Runtime startup error, if any.
    pub runtime_error: Option<String>,
    /// HTTP client for the configured server and token.
    pub api: Api,
    /// Theme/font-size/accent/phone-width tuple currently applied.
    applied_theme: Option<(theme::ThemeChoice, u32, theme::AccentSwatch, bool)>,
    /// Whether the first-frame glyph probe has run (D-21).
    probed: bool,
    /// Current egui time, used for toasts and retry timers.
    pub now: f64,
    /// Whether the persisted blob needs writing.
    pub dirty_persist: bool,
    /// Whether the first frame has seeded the resizable panels (SESSION-08).
    ///
    /// One pass evicts the stale `PanelState`s and takes the open flags from
    /// `Persisted`; after that the egui memory entry is the per-run cache and a
    /// mid-run class change must not overwrite the user's current choice.
    pub panels_seeded: bool,

    /// Reachability of the server.
    pub connection: ConnectionState,
    /// Health request in flight.
    pub health_pending: Option<Promise<ApiResult<HealthResponse>>>,
    /// Current account.
    pub me: Option<MeResponse>,
    /// Account request in flight.
    pub me_pending: Option<Promise<ApiResult<MeResponse>>>,
    /// Login screen state.
    pub login: LoginState,
    /// Loopback socket waiting for the native sign-in callback.
    #[cfg(not(target_arch = "wasm32"))]
    pub login_listener: Option<crate::login_listener::LoginListener>,

    /// Projects visible to the account.
    pub projects: Vec<smutje_protocol::Project>,
    /// Project list request in flight.
    pub projects_pending: Option<Promise<ApiResult<Vec<smutje_protocol::Project>>>>,
    /// Selected project.
    pub selected_project: Option<smutje_protocol::ProjectId>,
    /// Create-project form.
    pub new_project: NewProjectForm,

    /// Sessions for the selected project.
    pub sessions: Vec<Session>,
    /// Session list request in flight.
    pub sessions_pending: Option<Promise<(smutje_protocol::ProjectId, ApiResult<Vec<Session>>)>>,
    /// Selected session.
    pub selected_session: Option<SessionId>,
    /// Session id to restore once the list arrives.
    pub pending_restore_session: Option<SessionId>,
    /// Create-session form.
    pub new_session: NewSessionForm,

    /// State of the open session.
    pub session: crate::reducer::SessionState,
    /// Transcript scroll view state for the open session.
    ///
    /// Not persisted: a scroll position belongs to the mounted view, and
    /// `Persisted` is the device's preferences (D-34's precedent).
    pub transcript: crate::ui_session::TranscriptView,
    /// Open permission prompts the transcript has already revealed once, with
    /// the session they belong to.
    ///
    /// The one arrival allowed to move the view (2026-11-26): when a request
    /// id not seen in this session's transcript paints as a row, the pass arms
    /// a reveal that brings the transcript's end — the ask at its bottom —
    /// into view, even for a scrolled-up reader. Every other arrival keeps
    /// SESSION-07's contract, and an ask is armed once per id: a reader
    /// scrolling away afterwards is not dragged back. Switching sessions
    /// clears the bookkeeping, so returning to a session with a pending ask
    /// reveals it once more. Volatile; never persisted.
    pub transcript_prompts_seen: Option<(SessionId, HashSet<String>)>,
    /// Whether a prompt reveal is still in flight.
    ///
    /// Set by [`ClientApp::reveal_arm`] and cleared the frame the
    /// transcript reports itself at the bottom — or the frame the user scrolls
    /// themselves, which is the escape hatch. It re-targets every frame it is
    /// alive because the arm frame's viewport can shrink on the next one (a
    /// panel's persisted height materializes then) and streamed rows extend
    /// the end under a stale target; an instant target recomputed with the
    /// live viewport is the only thing a streaming turn cannot outrun.
    pub transcript_reveal_pending: bool,
    /// The request id whose row a pending reveal is riding to.
    ///
    /// The row is not the transcript's end any more: an anchored ask sits where
    /// it interrupted the stream, so the reveal targets that card's own rect.
    /// Cleared with the pending flag and on a session switch.
    pub transcript_reveal_target: Option<String>,
    /// Live event socket.
    pub live: Live,
    /// Message history request in flight.
    pub messages_pending: Option<Promise<(SessionId, ApiResult<Vec<Message>>)>>,
    /// Message send request in flight.
    pub send_pending: Option<Promise<(SessionId, ApiResult<PostMessageResponse>)>>,
    /// Session cancel request in flight.
    pub cancel_pending: Option<Promise<(SessionId, ApiResult<CancelOutcome>)>>,
    /// A session model change in flight (04-15).
    ///
    /// The reply is the updated [`Session`], not an event: the caller applies
    /// the returned row, so the labels can never show a model the server did
    /// not store.
    pub model_pending: Option<Promise<(SessionId, ApiResult<Session>)>>,
    /// The body of the last model change this client issued.
    ///
    /// Kept so a frame test can read what the server would receive, the same
    /// way `permission_answers` proves a decision before its promise resolves.
    /// It is volatile and never persisted.
    pub last_model_request: Option<(SessionId, UpdateSessionRequest)>,
    /// Permission answers in flight, keyed by request id.
    pub permission_pending: HashMap<String, Promise<(String, ApiResult<()>)>>,
    /// The decision this client picked for a prompt, keyed by request id.
    ///
    /// **Volatile, in-memory only.** It is the optimistic answer shown between
    /// the click and the `PermissionResolved` event, so a slow round trip does
    /// not look like an ignored click. It is never persisted — another editor
    /// may have answered first (`any_editor: true`) — and it is dropped as soon
    /// as the prompt leaves [`crate::reducer::SessionState::permissions`]. The
    /// event always wins: once it lands, the settled card reads the event.
    pub permission_answers: HashMap<String, PermissionDecision>,
    /// Composer contents.
    pub composer: String,
    /// Per-session drafts and queues, keyed by session (SESSION-05).
    pub composers: HashMap<SessionId, SessionComposer>,
    /// Editable file tabs and language-service state.
    pub editor: crate::state::EditorState,
    /// Terminal panel state.
    pub terminal: crate::state::TerminalState,
    /// The one-shot request asking a screen to take keyboard focus.
    ///
    /// `None` unless some control asked for it; [`ClientApp::take_focus`] is
    /// the only reader, and it clears what it consumes.
    pub focus: Option<FocusRequest>,
    /// The token the next [`FocusRequest`] carries; bumped per request.
    pub focus_token: u64,
    /// Text currently in flight, restored if sending fails.
    pub pending_send_text: Option<String>,
    /// Whether the text in flight came from the queue rather than the draft.
    ///
    /// The only thing that tells a failed queued send (push it back to the
    /// front of the queue) from a failed draft send (restore the buffer). It is
    /// cleared on both arms of the send promise.
    pub pending_send_from_queue: bool,
    /// Per-session view state kept while switching sessions in a project.
    pub session_cache: HashMap<SessionId, crate::reducer::SessionState>,
    /// Last checkpoint change id reflected in the jj panel.
    pub seen_checkpoint: Option<String>,

    /// File tree state.
    pub files: FilesState,
    /// jj state.
    pub sync: SyncState,
    /// MCP server status for the selected project.
    pub mcp: McpState,
    /// Settings state.
    pub settings_data: SettingsState,

    /// Open dialog.
    pub dialog: Dialog,
    /// The destination currently drawn (D-26).
    pub router: Router,
    /// Command palette.
    pub palette: PaletteState,
    /// Component gallery state; only touched while the gallery is open.
    pub gallery: crate::ui::Gallery,
    /// Executor switcher state.
    pub executors: crate::state::ExecutorsState,
    /// The executor role on this device, when it is switched on.
    #[cfg(not(target_arch = "wasm32"))]
    pub executor: Option<crate::executor::ExecutorHandle>,
    /// Right panel tab.
    pub right_tab: ContextTab,
    /// Bottom tab on narrow screens.
    pub mobile_tab: MobileTab,
    /// Which view the bottom panel shows (SESSION-08).
    ///
    /// Volatile view state, like `right_tab`: the panel remembers whether it is
    /// open per class, not which tab was selected, and `select_project` does not
    /// reset `right_tab` either.
    pub bottom_tab: BottomTab,
    /// Whether the left panel is expanded (desktop).
    pub left_open: bool,
    /// Whether the right panel is expanded (desktop).
    pub right_open: bool,
    /// Whether the compact context overlay is open (D-29, D-31).
    ///
    /// Separate from [`ClientApp::right_open`] on purpose: `right_open`
    /// defaults to `true`, so reusing it at Compact would float the overlay
    /// over the main column on the very first compact frame. The strip is
    /// always mounted and this starts closed, so returning to Desktop still
    /// restores the user's own panel choice.
    pub context_overlay_open: bool,
    /// Active toasts.
    pub toasts: Vec<Toast>,
}

impl ClientApp {
    /// Builds the app, restores persisted state, and starts the first checks.
    pub fn new(cc: &CreationContext<'_>) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        theme::install_fonts(&cc.egui_ctx);

        let mut persisted = cc
            .storage
            .and_then(|storage| storage.get_string(STORAGE_KEY))
            .and_then(|json| serde_json::from_str::<Persisted>(&json).ok())
            .unwrap_or_default();
        if persisted.server_url.trim().is_empty() {
            persisted.server_url = platform::default_server_url();
        }
        if persisted.device_name.trim().is_empty() {
            persisted.device_name = platform::default_device_name();
        }
        persisted.font_size = persisted.font_size.clamp(11.0, 16.0);

        let mut app = Self::from_persisted(persisted);
        // One runtime start for the whole process: `from_persisted` cannot do
        // it (the fixture constructor must not spawn), so the single call lives
        // here and its error is reported instead of being taken twice.
        app.runtime_error = task::init().err();

        app.selected_project = app.persisted.selected_project;
        app.selected_session = app.persisted.selected_session;
        app.pending_restore_session = app.persisted.selected_session;
        app.login.server_input = app.persisted.server_url.clone();
        app.login.token_input = app.persisted.token.clone();
        app.login.device_name = app.persisted.device_name.clone();
        app.apply_theme(&cc.egui_ctx, true);

        app.load_login_providers();
        app.check_health();
        if !app.persisted.token.is_empty() {
            app.try_restore_session();
        }
        if let Some(code) = platform::take_login_code() {
            app.exchange_code(code);
        }
        app
    }

    /// Builds the app from a persisted blob alone.
    ///
    /// This is the only constructor of the struct literal: [`ClientApp::new`]
    /// adds the window-bound setup (fonts, image loaders, the async runtime,
    /// the first requests) on top, and the frame-test fixtures build a whole
    /// shell from plain data through this one (D-36).
    pub(crate) fn from_persisted(persisted: Persisted) -> Self {
        let api = Api::new(&persisted.server_url, &persisted.token);
        Self {
            persisted,
            runtime_error: None,
            api,
            applied_theme: None,
            probed: false,
            now: 0.0,
            dirty_persist: false,
            panels_seeded: false,
            connection: ConnectionState::Unknown,
            health_pending: None,
            me: None,
            me_pending: None,
            login: LoginState::default(),
            #[cfg(not(target_arch = "wasm32"))]
            login_listener: None,
            projects: Vec::new(),
            projects_pending: None,
            selected_project: None,
            new_project: NewProjectForm::default(),
            sessions: Vec::new(),
            sessions_pending: None,
            selected_session: None,
            pending_restore_session: None,
            new_session: NewSessionForm::default(),
            session: crate::reducer::SessionState::default(),
            transcript: crate::ui_session::TranscriptView::default(),
            transcript_prompts_seen: None,
            transcript_reveal_pending: false,
            transcript_reveal_target: None,
            live: Live::default(),
            messages_pending: None,
            send_pending: None,
            cancel_pending: None,
            model_pending: None,
            last_model_request: None,
            permission_pending: HashMap::new(),
            permission_answers: HashMap::new(),
            composer: String::new(),
            composers: HashMap::new(),
            editor: crate::state::EditorState::new(),
            terminal: crate::state::TerminalState::new(),
            focus: None,
            focus_token: 0,
            pending_send_text: None,
            pending_send_from_queue: false,
            seen_checkpoint: None,
            session_cache: HashMap::new(),
            files: FilesState::default(),
            sync: SyncState::default(),
            mcp: McpState::default(),
            settings_data: SettingsState::default(),
            dialog: Dialog::None,
            router: Router::default(),
            palette: PaletteState::default(),
            gallery: crate::ui::Gallery::default(),
            executors: crate::state::ExecutorsState::default(),
            #[cfg(not(target_arch = "wasm32"))]
            executor: None,
            right_tab: ContextTab::Files,
            mobile_tab: MobileTab::Chat,
            bottom_tab: BottomTab::Terminal,
            left_open: true,
            right_open: true,
            context_overlay_open: false,
            toasts: Vec::new(),
        }
    }

    /// Whether an account is loaded.
    #[must_use]
    pub fn is_authed(&self) -> bool {
        self.me.is_some()
    }

    /// Rebuilds the API client after a server/token change.
    pub fn rebuild_api(&mut self) {
        self.persisted.server_url = normalize_base(&self.persisted.server_url);
        self.api = Api::new(&self.persisted.server_url, &self.persisted.token);
        self.login.server_input = self.persisted.server_url.clone();
    }

    /// Applies the theme, accent and font size if they changed.
    ///
    /// The key carries the phone step too, so crossing 600 px re-applies in
    /// the same frame rather than waiting for a preference change (D-07).
    pub fn apply_theme(&mut self, ctx: &Context, force: bool) {
        let key = (
            self.persisted.theme,
            (self.persisted.font_size.clamp(11.0, 16.0) * 10.0).round() as u32,
            self.persisted.accent,
            theme::is_phone_width(ctx),
        );
        if force || self.applied_theme != Some(key) {
            theme::apply(
                ctx,
                self.persisted.theme,
                self.persisted.font_size,
                self.persisted.accent,
            );
            self.applied_theme = Some(key);
        }
    }

    /// Updates the server/token pair and marks the blob dirty.
    pub fn set_credentials(&mut self, server_url: &str, token: &str) {
        self.persisted.server_url = normalize_base(server_url);
        self.persisted.token = token.trim().to_owned();
        self.rebuild_api();
        self.dirty_persist = true;
    }

    /// Adds a transient message.
    pub fn toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        let lifetime = match kind {
            ToastKind::Error => 8.0,
            ToastKind::Info | ToastKind::Success => 4.0,
        };
        self.toasts.push(Toast {
            text: text.into(),
            kind,
            expires: self.now + lifetime,
        });
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    /// Adds an error toast.
    pub fn toast_error(&mut self, text: impl Into<String>) {
        self.toast(text, ToastKind::Error);
    }

    /// Adds a success toast.
    pub fn toast_success(&mut self, text: impl Into<String>) {
        self.toast(text, ToastKind::Success);
    }

    /// Adds an info toast.
    pub fn toast_info(&mut self, text: impl Into<String>) {
        self.toast(text, ToastKind::Info);
    }

    /// Converts a failed request into a connection state.
    pub fn note_error(&mut self, error: &ApiError) {
        if error.status.is_none() {
            self.connection = ConnectionState::Offline(error.message.clone());
        } else if !error.is_unauthorized() {
            self.connection = ConnectionState::Online;
        }
    }

    /// Clears the open session view and socket.
    pub fn close_session(&mut self) {
        // Save before clearing: this is the single exit for the active buffer,
        // so it is also the single save site for the draft (SESSION-05).
        self.save_composer();
        self.live.close();
        self.seen_checkpoint = None;
        self.session = crate::reducer::SessionState::default();
        self.selected_session = None;
        self.messages_pending = None;
        self.send_pending = None;
        self.pending_send_text = None;
        self.pending_send_from_queue = false;
        self.permission_pending.clear();
        self.permission_answers.clear();
        self.transcript_prompts_seen = None;
        self.transcript_reveal_pending = false;
        self.transcript_reveal_target = None;
        self.composer.clear();
    }

    /// Stores the active buffer as the open session's draft.
    ///
    /// An emptied, already-known draft is saved as empty rather than
    /// resurrected: `contains_key` is what lets a user clear a draft on purpose.
    pub fn save_composer(&mut self) {
        let Some(session_id) = self.selected_session else {
            return;
        };
        if self.composer.is_empty() && !self.composers.contains_key(&session_id) {
            return;
        }
        let draft = self.composer.clone();
        self.composers.entry(session_id).or_default().draft = draft;
    }

    /// Restores the open session's draft, or a clean buffer when it has none.
    pub fn load_composer(&mut self) {
        let Some(session_id) = self.selected_session else {
            self.composer.clear();
            return;
        };
        self.composer = self
            .composers
            .get(&session_id)
            .map_or_else(String::new, |composer| composer.draft.clone());
    }

    /// Selects a project, clearing per-project view state.
    pub fn select_project(&mut self, ctx: &Context, project: smutje_protocol::ProjectId) {
        if self.selected_project == Some(project) {
            return;
        }
        self.selected_project = Some(project);
        self.persisted.selected_project = Some(project);
        self.persisted.selected_session = None;
        self.pending_restore_session = None;
        self.dirty_persist = true;
        self.session_cache.clear();
        self.close_session();
        self.files.reset();
        self.sync.reset();
        self.mcp.reset();
        self.editor.reset();
        self.terminal.reset();
        self.sessions.clear();
        self.load_sessions(project);
        self.load_tree_root(ctx, project);
        self.load_terminals(project);
    }

    /// Selects a session, opens its event stream, and shows the session screen.
    ///
    /// The route is written **before** the already-selected guard: the project
    /// screen's Open button, the palette and the startup restore all call this
    /// for a session that may already be selected (the breadcrumb keeps
    /// `selected_session`, D-24), and a route call after the guard left that
    /// click with no field changed and no screen drawn (UAT test 12).
    /// `Router::go` is idempotent, so the sidebar arm's own call beside this one
    /// is harmless.
    pub fn select_session(&mut self, ctx: &Context, session_id: SessionId) {
        self.router.go(Screen::Session);
        if self.selected_session == Some(session_id) {
            // `new()` restores `persisted.selected_session` before the sessions
            // arrive, so the restore path reaches this guard with the session
            // already selected — and the early return used to skip both the
            // history load and the event stream. The chat then stayed empty and
            // no live event was folded until "Reload messages": the frame tests
            // never covered the restored selection. Open whatever the session
            // is missing, and a re-click of the current row heals a dead socket
            // the same way.
            self.open_session_stream(ctx, session_id);
            return;
        }
        if let Some(previous) = self.selected_session {
            self.session_cache.insert(previous, self.session.clone());
        }
        self.close_session();
        self.selected_session = Some(session_id);
        self.persisted.selected_session = Some(session_id);
        self.mobile_tab = MobileTab::Chat;
        self.dirty_persist = true;

        let known = self
            .sessions
            .iter()
            .find(|session| session.id == session_id)
            .cloned();
        let cached = self.session_cache.remove(&session_id);
        let mut state = match cached {
            Some(state) => state,
            None => known.clone().map_or_else(
                crate::reducer::SessionState::default,
                crate::reducer::SessionState::new,
            ),
        };
        if state.session.is_none() {
            state.session = known;
        }
        let after = state.last_event_id;
        self.session = state;
        self.load_composer();
        if after.is_none() {
            self.load_messages(session_id);
        }
        self.live.connect(
            ctx,
            &self.api.base,
            &self.api.token,
            session_id,
            after,
            self.now,
        );
    }

    /// Opens the history and the event stream for a session that is already
    /// selected.
    ///
    /// The restore path and a re-click of the current row both arrive here with
    /// `selected_session` already set. A socket that is open, handshaking or
    /// retrying for this session is left alone; a missing or failed one is
    /// (re)connected, and the history is fetched only when this state has none.
    fn open_session_stream(&mut self, ctx: &Context, session_id: SessionId) {
        let healthy = self.live.session_id == Some(session_id)
            && self.live.state != crate::live::LinkState::Failed;
        if healthy {
            return;
        }
        // The restore path skipped the whole body above, so the metadata and the
        // per-session draft have to be filled here too; a re-click of a live row
        // keeps whatever it already has.
        if self.session.session.is_none() {
            self.session.session = self
                .sessions
                .iter()
                .find(|session| session.id == session_id)
                .cloned();
            self.load_composer();
        }
        let after = self.session.last_event_id;
        if self.session.messages.is_empty() {
            self.load_messages(session_id);
        }
        self.live.connect(
            ctx,
            &self.api.base,
            &self.api.token,
            session_id,
            after,
            self.now,
        );
    }

    /// Asks `target` to take keyboard focus on the frame it next draws.
    ///
    /// The request is stored, not acted on: the screen that owns the widget
    /// consumes it with [`ClientApp::take_focus`], so a control on one screen
    /// cannot move the caret on another.
    pub fn request_focus(&mut self, target: FocusTarget) {
        self.focus_token = self.focus_token.wrapping_add(1);
        self.focus = Some(FocusRequest {
            target,
            token: self.focus_token,
        });
    }

    /// Consumes a pending request for `target`, reporting whether one was here.
    ///
    /// One-shot: consuming clears the slot, so a screen that draws twice cannot
    /// pull the same request twice.
    pub fn take_focus(&mut self, target: FocusTarget) -> bool {
        let Some(request) = self.focus else {
            return false;
        };
        if request.target != target {
            return false;
        }
        // The token is what tells one request from the next: it is issued by
        // `request_focus` and can never exceed the counter that issued it, so a
        // consumer that somehow reads a stale request still cannot act on a
        // newer one.
        debug_assert!(request.token <= self.focus_token);
        self.focus = None;
        true
    }

    /// The one place that decides send versus queue for the active composer.
    ///
    /// Every keyboard and button path funnels here, so the decision exists once
    /// and the queue can never be bypassed.
    pub fn submit_composer(&mut self) {
        let Some(session_id) = self.selected_session else {
            return;
        };
        let text = self.composer.trim().to_owned();
        let plan = send_plan(
            self.session.session.is_some(),
            self.session.status(),
            self.session.is_streaming(),
            self.send_pending.is_some(),
            &text,
        );
        match plan {
            SendPlan::Ignore => {}
            SendPlan::Send => self.post_message(text, false),
            SendPlan::Queue => {
                let message = self.queued_message(text);
                let checkpoints = self.session.checkpoints;
                let now = self.now;
                let entry = self.composers.entry(session_id).or_default();
                // Only the first enqueue arms the queue: a later message must
                // not move the baseline the flush is measured from.
                if entry.queue.is_empty() {
                    entry.armed_at = checkpoints;
                    // The message is not posted yet, but the post it queues
                    // behind may resolve before `live.poll` sees the new turn
                    // (CR-03). Mark that a turn is expected, or the idle
                    // fallback posts this message into the turn the earlier one
                    // just started. `observe_session` clears it once the turn is
                    // live or the deadline is spent, and the failure arm clears
                    // it because a failed post starts no turn.
                    entry.awaiting_turn_until = Some(now + TURN_START_GRACE_SECS);
                }
                entry.queue.push(message);
                self.composer.clear();
            }
        }
    }

    /// Signals the running turn for the open session to stop.
    ///
    /// A session this device is executing lives in the local `ExecutorHandle`
    /// and never reaches the server's `active_turns`, so it must be cancelled
    /// in-process first: the server route only knows server-executed turns and
    /// would answer `409` while the local turn kept running. Only when this
    /// device has no token do we fall back to the HTTP route, whose outcome
    /// (`Stopped` vs `AlreadyEnded`) decides the toast.
    ///
    /// The status is not flipped locally: the turn's own `SessionUpdated`
    /// (`Idle`) is the authority, and a second Stop click while the request is
    /// in flight would only race it.
    pub fn cancel_turn(&mut self) {
        let Some(session_id) = self.selected_session else {
            return;
        };
        if self.cancel_pending.is_some() {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self
            .executor
            .as_ref()
            .is_some_and(|handle| handle.cancel(session_id))
        {
            // The token is local and was signalled: the turn writes `Idle` and
            // no server request is needed (or would help).
            self.toast_info("Stopping…");
            return;
        }
        let api = self.api.clone();
        self.cancel_pending = task::spawn(async move {
            let result = api.cancel_session(session_id).await;
            (session_id, result)
        });
    }

    /// Adopts the session row when it is newer than the state the transcript
    /// replayed.
    ///
    /// Status changes can reach the row without an event in the log — a
    /// device-executed turn's status write before the executor route announced
    /// events, or a boot heal — so a replay can end at a dead turn's `active`
    /// status. The row carries `updated_at`, the replayed session does too; the
    /// newer one is the truth. Events still win whenever they are newer, which
    /// is the common case.
    pub(crate) fn reconcile_open_session_status(&mut self) {
        let Some(session_id) = self.selected_session else {
            return;
        };
        let Some(row) = self.sessions.iter().find(|row| row.id == session_id) else {
            return;
        };
        match &self.session.session {
            Some(current) if current.updated_at >= row.updated_at => {}
            _ => self.session.session = Some(row.clone()),
        }
    }

    /// A queued message authored by this client.
    ///
    /// The two author facts the client owns are the signed-in display name and
    /// the device name it persisted; it cannot tell "mine" from another
    /// editor's on the wire, so it claims only these.
    pub(crate) fn queued_message(&self, text: String) -> QueuedMessage {
        let author = self
            .me
            .as_ref()
            .map_or_else(|| "you".to_owned(), |me| me.user.display_name.clone());
        let device =
            Some(self.persisted.device_name.clone()).filter(|device| !device.trim().is_empty());
        QueuedMessage {
            text,
            author,
            device,
        }
    }

    /// Posts `text` for the open session.
    ///
    /// `from_queue` decides two things: the draft keeps its buffer (the text
    /// came from somewhere else) and the error arm knows where to put the text
    /// back (T-04-13).
    fn post_message(&mut self, text: String, from_queue: bool) {
        let Some(session_id) = self.selected_session else {
            return;
        };
        if self.send_pending.is_some() {
            return;
        }
        let api = self.api.clone();
        let sent = text.clone();
        let promise = task::spawn(async move {
            let result = api.post_message(session_id, &text).await;
            (session_id, result)
        });
        // A draft send that leaves a queue behind is the case the deadline
        // exists for: the POST resolves before `live.poll` sees the new turn, so
        // without this the idle fallback would post the queued message into the
        // turn this one just started. Armed before the spawn, so it holds even
        // when the send itself fails — the failure arm resets it.
        if let Some(entry) = self
            .composers
            .get_mut(&session_id)
            .filter(|entry| !from_queue && !entry.queue.is_empty())
        {
            entry.awaiting_turn_until = Some(self.now + TURN_START_GRACE_SECS);
        }
        if promise.is_some() {
            self.pending_send_text = Some(sent);
            self.pending_send_from_queue = from_queue;
            if !from_queue {
                self.composer.clear();
                // A queued send has nothing to refocus — the buffer is already
                // empty and the user is looking at the queue — so only a draft
                // send asks for the caret back.
                self.request_focus(FocusTarget::SessionComposer);
            }
        }
        self.send_pending = promise;
    }

    /// Clears the awaiting-turn deadline once it is spent or the turn is live.
    ///
    /// Called from the polling path so the queue's tests can drive it without a
    /// `Context`. Both clear-conditions live here rather than in
    /// [`flush_ready`], so the flag is always derived from fresh state.
    pub fn observe_session(&mut self) {
        let Some(session_id) = self.selected_session else {
            return;
        };
        let live = self.session.status() == SessionStatus::Active || self.session.is_streaming();
        let now = self.now;
        let Some(entry) = self.composers.get_mut(&session_id) else {
            return;
        };
        if let Some(deadline) = entry.awaiting_turn_until
            && (live || now >= deadline)
        {
            entry.awaiting_turn_until = None;
        }
    }

    /// Posts at most one queued message, and only when [`flush_ready`] says so.
    ///
    /// The re-arm in the same step is what makes the flush advance one message
    /// per completed turn instead of draining the whole queue into the turn the
    /// first message started (T-04-11).
    pub fn flush_queue(&mut self) {
        let Some(session_id) = self.selected_session else {
            return;
        };
        let now = self.now;
        let checkpoints = self.session.checkpoints;
        let Some(entry) = self.composers.get(&session_id) else {
            return;
        };
        let state = FlushState {
            known: self.session.session.is_some(),
            status: self.session.status(),
            streaming: self.session.is_streaming(),
            send_pending: self.send_pending.is_some(),
            queued: entry.queue.len(),
            checkpoints,
            armed_at: entry.armed_at,
            awaiting_turn: entry
                .awaiting_turn_until
                .is_some_and(|deadline| now < deadline),
        };
        if !flush_ready(&state) {
            return;
        }
        let Some(entry) = self.composers.get_mut(&session_id) else {
            return;
        };
        let Some(message) = entry.queue.first().cloned() else {
            return;
        };
        entry.queue.remove(0);
        entry.armed_at = checkpoints;
        entry.awaiting_turn_until = Some(now + TURN_START_GRACE_SECS);
        self.post_message(message.text, true);
    }

    /// Answers a permission prompt.
    pub fn answer_permission(
        &mut self,
        session_id: SessionId,
        request_id: &str,
        decision: smutje_protocol::PermissionDecision,
    ) {
        let api = self.api.clone();
        let request = request_id.to_owned();
        let pending_request = request.clone();
        self.permission_answers.insert(request.clone(), decision);
        self.permission_pending.insert(
            request,
            task::spawn(async move {
                let result = api
                    .respond_permission(session_id, &pending_request, decision)
                    .await;
                (pending_request, result)
            })
            .unwrap_or_else(unreachable_promise),
        );
    }

    /// Issues one `PATCH /api/v1/sessions/{id}` setting the session's model.
    ///
    /// `None` clears it back to the server default; `Some(id)` sets it. There
    /// is no optimistic write: the reply is the updated row and
    /// [`ClientApp::apply_session_row`] is what changes any label, so a failed
    /// PATCH leaves the selection exactly as it was (04-15).
    pub fn set_session_model(&mut self, session_id: SessionId, model: Option<String>) {
        let request = UpdateSessionRequest { model: Some(model) };
        self.last_model_request = Some((session_id, request.clone()));
        let api = self.api.clone();
        self.model_pending = Some(
            task::spawn(async move {
                let result = api.patch_session(session_id, &request).await;
                (session_id, result)
            })
            .unwrap_or_else(|| {
                Promise::from_ready((
                    session_id,
                    Err(ApiError::network("async runtime unavailable")),
                ))
            }),
        );
    }

    /// Folds a server-returned session into the open view and the session list.
    ///
    /// The one place a PATCH reply becomes the selection: the header, the
    /// composer and the status bar all read these two fields, so they cannot
    /// disagree about what is set. A live `SessionUpdated` reaches the same
    /// fields through the reducer and the list sync in `poll_all`.
    pub fn apply_session_row(&mut self, session: Session) {
        if self.selected_session == Some(session.id) {
            self.session.session = Some(session.clone());
        }
        if let Some(existing) = self
            .sessions
            .iter_mut()
            .find(|existing| existing.id == session.id)
        {
            *existing = session;
        }
    }

    /// Whether the Escape keystroke belongs to the shell rather than to whatever
    /// holds focus.
    ///
    /// `true` only when there is a modal to dismiss. Consuming Escape with no
    /// modal open would eat the editor's own Escape (vim insert→normal, the
    /// finder, the completion and hover popups) — someone else's keystroke.
    fn owns_escape(&self) -> bool {
        self.palette.open || self.dialog != Dialog::None
    }

    /// Whether the open session has a turn in flight.
    ///
    /// `Active` alone is the verdict (it is written when the turn is accepted
    /// and cleared when it ends); `streaming` is included because the design
    /// names it, though today it implies `Active`. `WaitingForPermission` is
    /// deliberately not a `Stop` state: the composer's control follows the
    /// status chip, and the cancel route remains available for that turn.
    fn turn_running(&self) -> bool {
        self.selected_session.is_some()
            && self.session.session.is_some()
            && (self.session.status() == SessionStatus::Active || self.session.is_streaming())
    }

    /// Whether a free Escape should cancel the running turn.
    ///
    /// A modal (`Dialog`, the palette), the focused editor (vim insert→normal,
    /// popups) and the composer's own mention/slash popup each own Escape;
    /// taking it from any of them would be a real keystroke stolen. Only when
    /// none of those would consume it does the shell treat Esc as "stop".
    fn escape_cancels_turn(&self, ctx: &Context) -> bool {
        if !self.turn_running() || self.owns_escape() {
            return false;
        }
        if self.editor_text_focused(ctx) {
            return false;
        }
        if self
            .selected_session
            .is_some_and(|session| crate::ui::composer::popup_open(ctx, Some(session)))
        {
            return false;
        }
        true
    }

    /// Handles global keyboard shortcuts.
    pub(crate) fn handle_shortcuts(&mut self, ctx: &Context) {
        if !self.is_authed() {
            return;
        }

        let palette = !self.editor_text_focused(ctx)
            && ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::K));
        if palette {
            if self.palette.open {
                self.palette.open = false;
            } else {
                self.palette.open_fresh();
            }
        }

        // D-27: Escape has one job — dismiss the topmost modal — and never
        // navigates. The client has a single `Dialog` slot, so the open dialog
        // *is* the topmost modal; the palette is an overlay above it and closes
        // first. A turn is the one other owner: with no modal, no focused editor
        // and no composer popup, Esc stops the running turn (the v1.x interrupt
        // delivered early). The key is consumed only when one of those owners
        // exists: consuming it unconditionally would eat the editor's Escape,
        // which is a different owner's keystroke.
        let dismiss = self.owns_escape();
        let cancels = self.escape_cancels_turn(ctx);
        let escape = (dismiss || cancels)
            && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        if escape {
            if self.palette.open {
                self.palette.open = false;
            } else if self.dialog != Dialog::None {
                if self.dialog == Dialog::ConfirmUndo {
                    self.sync.confirm_undo = false;
                }
                self.dialog = Dialog::None;
            } else if cancels {
                self.cancel_turn();
            }
        }

        // The submit shortcut is composer-scoped: `ui::composer::classify` owns
        // Enter and runs only while the composer draws. A global consume here
        // would also send while the user is typing in the editor.
    }

    /// Polls every outstanding promise and the live socket.
    fn poll_all(&mut self, ctx: &Context) {
        self.toasts.retain(|toast| toast.expires > self.now);
        self.poll_login(ctx);
        self.poll_projects(ctx);
        self.poll_session(ctx);
        self.poll_context(ctx);
        self.poll_mcp(ctx);
        self.poll_settings(ctx);
        self.poll_executors(ctx);
        #[cfg(not(target_arch = "wasm32"))]
        self.sync_executor_role();
        self.poll_editor(ctx);
        self.poll_terminal(ctx);

        let outcome = self.live.poll(
            ctx,
            &self.api.base,
            &self.api.token,
            &mut self.session,
            self.now,
        );
        if outcome.compacted {
            self.toast_info("Context compacted - older messages were summarised.");
        }
        if let Some(error) = outcome.error {
            self.toast_error(error);
        }
        if let Some(updated) = self.session.session.clone()
            && let Some(existing) = self
                .sessions
                .iter_mut()
                .find(|session| session.id == updated.id)
            && updated.updated_at >= existing.updated_at
        {
            *existing = updated;
        }
        // The row fetched with the session list can be newer than the state a
        // replay left behind (a device-executed turn's status write, a boot
        // heal); adopt it here so a dead turn's `active` cannot keep queueing.
        self.reconcile_open_session_status();
        if let Some(checkpoint) = &self.session.last_checkpoint
            && self.seen_checkpoint.as_deref() != Some(checkpoint.change.change_id.as_str())
        {
            self.seen_checkpoint = Some(checkpoint.change.change_id.clone());
            if (matches!(self.right_tab, ContextTab::Sync)
                || matches!(self.mobile_tab, MobileTab::Sync))
                && let Some(project) = self.selected_project
            {
                self.load_sync(project);
                self.load_sync_diff(project);
            }
        }
        self.note_live_diffs();

        if self.has_pending() {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }

    fn has_pending(&self) -> bool {
        self.health_pending.is_some()
            || self.me_pending.is_some()
            || self.projects_pending.is_some()
            || self.sessions_pending.is_some()
            || self.messages_pending.is_some()
            || self.send_pending.is_some()
            || self.model_pending.is_some()
            || self.new_project.pending.is_some()
            || self.new_session.pending.is_some()
            || !self.editor.pending_read.is_empty()
            || !self.editor.disk_pending.is_empty()
            || self.editor.pending_save.is_some()
            || !self.editor.pending_diagnostics.is_empty()
            || self.editor.pending_completion.is_some()
            || self.editor.pending_hover.is_some()
            || self.editor.pending_locations.is_some()
            || self.editor.pending_rename.is_some()
            || self.editor.pending_format.is_some()
            || self.terminal.list_pending.is_some()
            || self.terminal.create_pending.is_some()
            || !self.terminal.delete_pending.is_empty()
            || self.terminal.tabs.values().any(|tab| {
                matches!(
                    tab.link,
                    crate::state::TerminalLinkState::Connecting
                        | crate::state::TerminalLinkState::Retrying
                )
            })
            || self.files.root_pending.is_some()
            || !self.files.dir_pending.is_empty()
            || self.sync.status_pending.is_some()
            || self.sync.diff_pending.is_some()
            || self.sync.action.is_some()
            || self.mcp.pending.is_some()
            || self.settings_data.providers_pending.is_some()
            || self.settings_data.models_pending.is_some()
            || self.settings_data.devices_pending.is_some()
            || self.settings_data.create_pending.is_some()
            || !self.settings_data.update_pending.is_empty()
            || !self.settings_data.delete_pending.is_empty()
            || !self.settings_data.test_pending.is_empty()
            || !self.settings_data.credential_pending.is_empty()
            || !self.settings_data.credential_delete_pending.is_empty()
            || self.login.providers_pending.is_some()
            || self.login.start_pending.is_some()
            || self.login.exchange_pending.is_some()
            || !self.permission_pending.is_empty()
            || matches!(
                self.live.state,
                crate::live::LinkState::Connecting
                    | crate::live::LinkState::Handshake
                    | crate::live::LinkState::Retrying
            )
    }

    fn persist_if_dirty(&mut self, frame: &mut eframe::Frame) {
        if !self.dirty_persist {
            return;
        }
        self.persisted.selected_project = self.selected_project;
        self.persisted.selected_session = self.selected_session;
        if let Ok(json) = serde_json::to_string(&self.persisted)
            && let Some(storage) = frame.storage_mut()
        {
            storage.set_string(STORAGE_KEY, json);
            storage.flush();
        }
        self.dirty_persist = false;
    }

    /// Runs the first-frame glyph probe, once (D-21).
    ///
    /// `fonts_mut` panics before the first `Context::run`, so this cannot live
    /// in [`ClientApp::new`]; the gallery header reads the same line back out
    /// of the context.
    pub(crate) fn probe_glyphs(&mut self, ctx: &Context) {
        if self.probed {
            return;
        }
        self.probed = true;
        let line = ctx.fonts_mut(|fonts| {
            let id = egui::FontId::new(13.0, egui::FontFamily::Proportional);
            theme::probe_line(|sample| fonts.has_glyphs(&id, sample))
        });
        theme::log_probe_line(&line);
        ctx.data_mut(|data| data.insert_temp(theme::probe_id(), line));
    }

    /// Draws one visible frame: the shell, any dialogs, the palette, toasts.
    ///
    /// `eframe::App::ui` and the frame-test harness both call this, so a screen
    /// test exercises the shipped shell instead of a re-implementation of it
    /// (D-35).
    pub(crate) fn frame_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        if self.is_authed() {
            self.main_ui(ui);
            self.dialogs_ui(&ctx);
            self.palette_ui(&ctx);
        } else {
            self.login_ui(ui);
        }
        let now = self.now;
        self.toasts_ui(&ctx, now);
    }

    fn fatal_ui(&self, ui: &mut egui::Ui, message: &str) {
        let colors = theme::colors(ui.ctx());
        ui.vertical_centered(|ui| {
            ui.add_space(80.0);
            ui.label(
                egui::RichText::new("SMUTJE")
                    .heading()
                    .strong()
                    .color(colors.accent),
            );
            ui.add_space(theme::space::P12);
            crate::ui::primitives::error_banner(ui, &colors, message);
            ui.add_space(theme::space::P8);
            crate::ui::primitives::hint(
                ui,
                "The client cannot run without its async runtime. Restart the application.",
                &colors,
            );
        });
    }

    fn toasts_ui(&self, ctx: &Context, now: f64) {
        let colors = theme::colors(ctx);
        let visible: Vec<&Toast> = self
            .toasts
            .iter()
            .filter(|toast| toast.expires > now)
            .collect();
        if visible.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::unique("smutje-toasts"))
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-14.0, 44.0))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_max_width((ctx.viewport_rect().width() - 28.0).clamp(200.0, 360.0));
                for toast in visible {
                    let (accent, glyph) = match toast.kind {
                        ToastKind::Info => (colors.info, "i"),
                        ToastKind::Success => (colors.accent, "+"),
                        ToastKind::Error => (colors.danger, "!"),
                    };
                    egui::Frame::new()
                        .fill(colors.bg_panel)
                        .stroke(egui::Stroke::new(1.0, accent))
                        .corner_radius(4)
                        .inner_margin(theme::margin(theme::space::P12))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(egui::RichText::new(glyph).strong().color(accent));
                                ui.label(
                                    egui::RichText::new(&toast.text).small().color(colors.text),
                                );
                            });
                        });
                    ui.add_space(theme::space::P8);
                }
            });
    }
}

impl eframe::App for ClientApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.now = ui.input(|input| input.time);
        self.probe_glyphs(&ctx);

        let runtime_error = self.runtime_error.clone();
        if let Some(error) = runtime_error {
            self.fatal_ui(ui, &error);
            return;
        }

        self.poll_all(&ctx);
        self.handle_shortcuts(&ctx);
        self.apply_theme(&ctx, false);
        self.persist_if_dirty(frame);

        self.frame_ui(ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.persisted.selected_project = self.selected_project;
        self.persisted.selected_session = self.selected_session;
        if let Ok(json) = serde_json::to_string(&self.persisted) {
            storage.set_string(STORAGE_KEY, json);
            storage.flush();
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

/// Returns a promise that will never be observed.
///
/// `task::spawn` only returns `None` when the native runtime failed to start,
/// which the app reports before any UI is drawn. This keeps the permission
/// bookkeeping infallible without `unwrap` in UI code.
fn unreachable_promise() -> Promise<(String, ApiResult<()>)> {
    Promise::from_ready((
        String::new(),
        Err(ApiError::network("async runtime unavailable")),
    ))
}

/// Convenience constructors used by the tests and UI helpers.
impl ClientApp {
    /// Returns the selected project metadata, if any.
    #[must_use]
    pub fn selected_project_meta(&self) -> Option<&smutje_protocol::Project> {
        let selected = self.selected_project?;
        self.projects.iter().find(|project| project.id == selected)
    }

    /// Returns the selected session metadata, if any.
    #[must_use]
    pub fn selected_session_meta(&self) -> Option<&Session> {
        let selected = self.selected_session?;
        self.sessions.iter().find(|session| session.id == selected)
    }

    /// Returns model metadata for settings and new-session forms.
    #[must_use]
    pub fn models(&self) -> Option<&[smutje_protocol::ModelInfo]> {
        self.settings_data.models.as_deref()
    }

    /// Returns whether the persisted server URL is usable.
    #[must_use]
    pub fn server_input_valid(&self) -> bool {
        is_valid_base(&self.login.server_input)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use smutje_protocol::{Event, EventId, EventPayload};

    use super::*;
    use crate::{
        router::Screen,
        ui::{fixtures, test_harness::Harness},
    };

    #[test]
    fn unreachable_promise_is_an_error() {
        let mut slot = Some(unreachable_promise());
        let value = task::take_ready(&mut slot).expect("ready");
        assert!(value.1.is_err());
    }

    /// One Escape press with a dialog open clears it and moves nothing else
    /// (D-27): not the destination, not the composer draft, not the session.
    #[test]
    fn escape_dismisses_the_open_dialog_and_does_not_navigate() {
        let mut app = fixtures::empty().app();
        app.router.go(Screen::Settings);
        app.dialog = Dialog::CreateProject;
        app.composer = "draft".to_owned();

        let mut harness = Harness::new(egui::vec2(1440.0, 900.0), theme::ThemeChoice::Dark);
        harness.press(egui::Key::Escape, |ui| {
            app.handle_shortcuts(ui.ctx());
            app.frame_ui(ui);
        });

        assert_eq!(app.dialog, Dialog::None, "Escape must dismiss the dialog");
        assert_eq!(
            app.router.screen(),
            Screen::Settings,
            "Escape must not navigate"
        );
        assert_eq!(app.composer, "draft", "Escape must not clear the draft");
    }

    /// D-27's scope is exactly "dismiss the topmost modal": with nothing open the
    /// shell must leave Escape alone, because the focused widget owns it (the
    /// editor's vim insert→normal, its finder, its popups). Consuming it
    /// unconditionally is what made those dead while signed in.
    /// CR-03: a draft send that leaves a queue behind must arm the grace
    /// deadline, or the idle fallback posts the queued message into the turn
    /// the draft send just started.
    #[test]
    fn a_draft_send_with_a_queue_arms_the_grace_deadline() {
        let mut app = fixtures::mid_stream().app();
        let session_id = app.selected_session.expect("mid_stream selects a session");
        app.composers
            .entry(session_id)
            .or_default()
            .queue
            .push(crate::state::QueuedMessage {
                text: "and then?".to_owned(),
                author: "You".to_owned(),
                device: None,
            });
        app.now = 100.0;

        app.post_message("ship it".to_owned(), false);

        assert!(
            app.composers[&session_id].awaiting_turn_until.is_some(),
            "the queued message must wait out the grace window"
        );
    }

    /// CR-03: the Queue branch itself must arm the grace deadline.
    ///
    /// The repro is a double Enter inside one round trip: the first POST is in
    /// flight (idle status, no event yet), the second Enter is queued by the
    /// send-pending branch, and the POST resolves before `live.poll` sees the
    /// turn. `poll_session` then reaches `flush_queue` with `Idle`, no new
    /// checkpoint, and — before this fix — no `awaiting_turn`, so the idle
    /// fallback posts the queued message into the turn the first one started.
    #[test]
    fn a_message_queued_behind_a_post_waits_for_the_turn() {
        let mut app = offline_app(fixtures::mid_stream());
        set_status(&mut app, SessionStatus::Idle);
        app.session.streaming = false;
        app.now = 100.0;
        let session_id = app.selected_session.expect("a session is open");
        let session = app
            .session
            .session
            .clone()
            .expect("mid_stream carries session metadata");
        let message = app.session.messages[0].clone();

        // The first message's POST is in flight and ready to resolve.
        app.send_pending = Some(Promise::from_ready((
            session_id,
            Ok(PostMessageResponse {
                message: message.clone(),
                event: Event {
                    id: EventId::new(1),
                    session_id,
                    created_at: message.created_at,
                    payload: EventPayload::SessionUpdated { session },
                },
            }),
        )));

        // The second Enter while that POST is outstanding takes the Queue
        // branch. The assertion on the deadline is the fix itself.
        app.composer = "second".to_owned();
        app.submit_composer();
        assert_eq!(
            app.composers[&session_id].queue.len(),
            1,
            "the second message must be queued behind the in-flight post"
        );
        assert!(
            app.composers[&session_id].awaiting_turn_until.is_some(),
            "the Queue branch must arm the grace, or the idle fallback fires into the turn"
        );

        // The POST resolves before any turn event: `poll_session` runs before
        // `live.poll`, so status is still Idle here.
        app.poll_session(&egui::Context::default());
        assert!(app.send_pending.is_none(), "the ready post was consumed");
        assert_eq!(
            app.session.status(),
            SessionStatus::Idle,
            "no turn event has been folded yet"
        );

        // The following Idle frame: nothing may be posted.
        app.flush_queue();
        assert_eq!(
            app.composers[&session_id].queue.len(),
            1,
            "the queued message must not flush into the turn the post just started"
        );
        assert!(
            app.send_pending.is_none(),
            "flush_queue posted nothing (a post would have taken the queue)"
        );
    }

    #[test]
    fn escape_belongs_to_the_focused_widget_when_nothing_is_open() {
        let mut app = fixtures::empty().app();
        app.router.go(Screen::Session);
        assert!(
            !app.owns_escape(),
            "nothing is open, so the shell must not take Escape"
        );

        app.dialog = Dialog::CreateProject;
        assert!(app.owns_escape(), "an open dialog owns Escape");

        app.dialog = Dialog::None;
        app.palette.open = true;
        assert!(app.owns_escape(), "the palette owns Escape");
    }

    /// The palette is an overlay above the single `Dialog` slot, so it closes
    /// first and the dialog waits for a second press.
    #[test]
    fn escape_closes_the_palette_before_the_dialog() {
        let mut app = fixtures::empty().app();
        app.palette.open = true;
        app.dialog = Dialog::NewSession;

        let mut harness = Harness::new(egui::vec2(1440.0, 900.0), theme::ThemeChoice::Dark);
        harness.press(egui::Key::Escape, |ui| {
            app.handle_shortcuts(ui.ctx());
            app.frame_ui(ui);
        });
        assert!(!app.palette.open, "the palette closes on the first press");
        assert_eq!(
            app.dialog,
            Dialog::NewSession,
            "the dialog must survive the press that closed the palette"
        );

        harness.press(egui::Key::Escape, |ui| {
            app.handle_shortcuts(ui.ctx());
            app.frame_ui(ui);
        });
        assert_eq!(
            app.dialog,
            Dialog::None,
            "the second press clears the dialog"
        );
    }

    /// The guard against a future Esc handler that "goes home".
    #[test]
    fn a_session_id_is_untouched_by_escape() {
        let mut app = fixtures::empty().app();
        let session = SessionId::from_uuid(uuid::Uuid::from_u128(3));
        app.selected_session = Some(session);

        let mut harness = Harness::new(egui::vec2(1440.0, 900.0), theme::ThemeChoice::Dark);
        harness.press(egui::Key::Escape, |ui| {
            app.handle_shortcuts(ui.ctx());
            app.frame_ui(ui);
        });

        assert_eq!(
            app.selected_session,
            Some(session),
            "Escape must never deselect the open session"
        );
    }

    /// Esc stops a running turn when no modal, popup, or focused editor owns
    /// the key.
    /// A newer session row beats a status a replay left behind.
    ///
    /// What this catches: the reported "already ended but still queues" state.
    /// A device-executed turn's status write reached the row without an event
    /// in the log, so the replayed state said `active` while the server knew
    /// `idle`; without this reconcile the composer queues forever.
    #[test]
    fn a_newer_session_row_beats_a_stale_replayed_status() {
        let mut app = offline_app(fixtures::mid_stream());
        let session_id = app.selected_session.expect("mid_stream selects a session");
        let mut row = app
            .session
            .session
            .clone()
            .expect("mid_stream carries session metadata");
        assert_eq!(row.status, SessionStatus::Active);
        row.status = SessionStatus::Idle;
        row.updated_at += chrono::Duration::seconds(5);
        app.sessions = vec![row];

        app.reconcile_open_session_status();

        assert_eq!(app.selected_session, Some(session_id));
        assert_eq!(
            app.session.status(),
            SessionStatus::Idle,
            "the fresher row must win over the replayed active status"
        );
    }

    /// An older row never overwrites a newer turn.
    #[test]
    fn an_older_row_never_overwrites_a_newer_turn() {
        let mut app = offline_app(fixtures::mid_stream());
        let mut row = app
            .session
            .session
            .clone()
            .expect("mid_stream carries session metadata");
        row.status = SessionStatus::Idle;
        row.updated_at -= chrono::Duration::seconds(5);
        app.sessions = vec![row];

        app.reconcile_open_session_status();

        assert_eq!(
            app.session.status(),
            SessionStatus::Active,
            "a stale list row must not stop a live turn's status"
        );
    }

    #[test]
    fn escape_cancels_a_running_turn_when_nothing_else_is_open() {
        let _ = crate::task::init();
        let mut app = offline_app(fixtures::mid_stream());
        app.router.go(Screen::Session);
        assert!(app.turn_running(), "mid_stream seeds an active turn");
        assert!(
            app.escape_cancels_turn(&egui::Context::default()),
            "with nothing else open the running turn owns Esc"
        );

        let mut harness = Harness::new(egui::vec2(1440.0, 900.0), theme::ThemeChoice::Dark);
        harness.press(egui::Key::Escape, |ui| {
            app.handle_shortcuts(ui.ctx());
        });

        assert!(
            app.cancel_pending.is_some(),
            "Esc must issue the cancel request for the running turn"
        );
    }

    #[test]
    fn escape_is_not_taken_from_an_open_dialog() {
        let _ = crate::task::init();
        let mut app = offline_app(fixtures::mid_stream());
        app.router.go(Screen::Session);
        app.dialog = Dialog::CreateProject;

        let mut harness = Harness::new(egui::vec2(1440.0, 900.0), theme::ThemeChoice::Dark);
        harness.press(egui::Key::Escape, |ui| {
            app.handle_shortcuts(ui.ctx());
        });

        assert_eq!(app.dialog, Dialog::None, "the dialog still owns Esc");
        assert!(
            app.cancel_pending.is_none(),
            "the running turn must not also be stopped by the dialog's Esc"
        );
    }

    #[test]
    fn escape_is_not_taken_from_the_composer_popup() {
        let _ = crate::task::init();
        let mut app = offline_app(fixtures::mid_stream());
        app.router.go(Screen::Session);
        let session = app.selected_session.expect("mid_stream selects a session");

        let mut harness = Harness::new(egui::vec2(1440.0, 900.0), theme::ThemeChoice::Dark);
        harness.press(egui::Key::Escape, |ui| {
            // The popup owns Esc while it is open; this is the state
            // `classify` reads from the composer's temp memory.
            let id = crate::ui::composer::composer_id(Some(session));
            ui.ctx()
                .data_mut(|data| data.insert_temp(id.with("mention_open"), true));
            app.handle_shortcuts(ui.ctx());
        });

        assert!(
            app.cancel_pending.is_none(),
            "an open mention/slash popup must keep its Esc"
        );
    }

    #[test]
    fn escape_does_not_cancel_an_idle_session() {
        let _ = crate::task::init();
        let mut app = offline_app(fixtures::mid_stream());
        app.router.go(Screen::Session);
        if let Some(session) = app.session.session.as_mut() {
            session.status = SessionStatus::Idle;
        }
        app.session.streaming = false;

        let mut harness = Harness::new(egui::vec2(1440.0, 900.0), theme::ThemeChoice::Dark);
        harness.press(egui::Key::Escape, |ui| {
            app.handle_shortcuts(ui.ctx());
        });

        assert!(
            app.cancel_pending.is_none(),
            "an idle session has no turn to stop"
        );
    }

    /// Clicking Stop on the session screen posts the cancel route.
    #[test]
    fn the_stop_control_posts_the_cancel_route() {
        let _ = crate::task::init();
        let mut app = offline_app(fixtures::mid_stream());
        app.router.go(Screen::Session);

        let mut harness = Harness::new(egui::vec2(1440.0, 900.0), theme::ThemeChoice::Dark);
        let capture = harness.settle(|ui| app.frame_ui(ui));
        let stop = capture
            .label_center("Stop")
            .expect("a running session must show Stop above the composer");

        harness.click(stop, |ui| app.frame_ui(ui));

        assert!(
            app.cancel_pending.is_some(),
            "Stop must post the cancel route for the open session"
        );
    }

    /// A successful cancel confirms with an info toast and does not guess the
    /// new status: the server's `SessionUpdated(Idle)` is the authority.
    #[test]
    fn a_cancel_success_toasts_and_leaves_the_status_to_the_server() {
        let mut app = offline_app(fixtures::mid_stream());
        let session_id = app.selected_session.expect("a session is open");
        app.cancel_pending = Some(Promise::from_ready((
            session_id,
            Ok(CancelOutcome::Stopped),
        )));
        app.now = 0.0;

        app.poll_session(&egui::Context::default());

        assert!(
            app.toasts.iter().any(|toast| toast.text == "Stopping…"),
            "a completed cancel must show the brief info toast: {:?}",
            app.toasts
        );
        assert_eq!(
            app.session.status(),
            SessionStatus::Active,
            "the client must not flip the status itself; the server's event does"
        );
    }

    /// A 409 means nothing was signalled; the toast must not claim a stop.
    #[test]
    fn a_cancel_that_found_no_turn_says_it_had_already_ended() {
        let mut app = offline_app(fixtures::mid_stream());
        let session_id = app.selected_session.expect("a session is open");
        app.cancel_pending = Some(Promise::from_ready((
            session_id,
            Ok(CancelOutcome::AlreadyEnded),
        )));
        app.now = 0.0;

        app.poll_session(&egui::Context::default());

        assert!(
            app.toasts
                .iter()
                .any(|toast| toast.text == "That turn had already ended."),
            "a 409 must say the turn was already over: {:?}",
            app.toasts
        );
        assert!(
            !app.toasts.iter().any(|toast| toast.text == "Stopping…"),
            "a 409 must not claim something was stopped"
        );
    }

    /// A device-executed turn is stopped in-process: the token is signalled and
    /// no server POST is made (the server would answer 409 for it).
    #[test]
    fn cancel_turn_signals_the_local_executor_without_posting() {
        let _ = crate::task::init();
        let mut app = offline_app(fixtures::mid_stream());
        let session_id = app.selected_session.expect("a session is open");
        let registry = crate::executor::runtime::CancellationRegistry::default();
        let token = Arc::new(smutje_agent::Cancellation::new());
        registry
            .lock()
            .expect("a fresh registry is not poisoned")
            .insert(session_id, Arc::clone(&token));
        app.executor = Some(crate::executor::ExecutorHandle::for_test(registry));

        app.cancel_turn();

        assert!(token.is_cancelled(), "the local turn must be signalled");
        assert!(
            app.cancel_pending.is_none(),
            "a local token must not post the server cancel route"
        );
        assert!(
            app.toasts.iter().any(|toast| toast.text == "Stopping…"),
            "the local stop still confirms"
        );
    }

    /// A shell whose event socket cannot start: an unparseable base URL makes
    /// `Live::connect` fail immediately, so a session switch performs no I/O.
    fn offline_app(fixture: fixtures::Fixture) -> ClientApp {
        let mut app = fixture.app();
        app.api = Api::new(":::", "");
        app
    }

    /// A second session in the same project, so a switch has two drafts.
    fn second_session(app: &mut ClientApp) -> SessionId {
        let project_id = app
            .session
            .session
            .as_ref()
            .expect("the fixture carries session metadata")
            .project_id;
        let id = SessionId::from_uuid(uuid::Uuid::from_u128(77));
        app.sessions.push(Session {
            id,
            project_id,
            title: "Second session".to_owned(),
            status: SessionStatus::Idle,
            executor_device_id: None,
            agent: None,
            model: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        });
        id
    }

    /// SESSION-05: a draft typed on one session comes back after a switch away
    /// and back, and the other session never sees it.
    #[test]
    fn a_draft_survives_a_session_round_trip() {
        let ctx = Context::default();
        let mut app = offline_app(fixtures::mid_stream());
        let session_a = app
            .selected_session
            .expect("mid_stream selects its session");
        let session_b = second_session(&mut app);

        app.composer = "half a thought".to_owned();
        app.select_session(&ctx, session_b);
        assert_eq!(app.composer, "", "B must open with its own empty draft");

        app.composer = "B's draft".to_owned();
        app.select_session(&ctx, session_a);
        assert_eq!(
            app.composer, "half a thought",
            "A's draft must come back after the round trip"
        );

        app.select_session(&ctx, session_b);
        assert_eq!(
            app.composer, "B's draft",
            "A's text must never appear in B's draft"
        );
    }

    /// Regression: the startup restore selects `persisted.selected_session`
    /// before the sessions load, so `reconcile_session` calls `select_session`
    /// with the row already selected. The early return used to skip both the
    /// history fetch and the event stream, which left the chat empty and never
    /// folding live events until "Reload messages" was clicked.
    #[test]
    fn a_restored_selection_opens_its_event_stream() {
        let ctx = Context::default();
        let mut app = offline_app(fixtures::permission_pending());
        let session_id = app
            .selected_session
            .expect("the fixture selects its session");
        // What `ClientApp::new` leaves behind: the row is selected, no socket.
        app.live.close();
        assert_eq!(app.live.state, crate::live::LinkState::Idle);
        assert_eq!(app.live.session_id, None);

        app.select_session(&ctx, session_id);

        assert_eq!(
            app.live.session_id,
            Some(session_id),
            "an already-selected session must still open its event stream"
        );
        assert_ne!(
            app.live.state,
            crate::live::LinkState::Idle,
            "the restore path must leave the link connecting (or failed), never idle"
        );
    }

    /// Clearing a draft on purpose is saved as empty rather than resurrected.
    #[test]
    fn a_cleared_draft_stays_empty() {
        let ctx = Context::default();
        let mut app = offline_app(fixtures::mid_stream());
        let session_a = app
            .selected_session
            .expect("mid_stream selects its session");
        let session_b = second_session(&mut app);

        app.composer = "typed then deleted".to_owned();
        app.select_session(&ctx, session_b);
        app.select_session(&ctx, session_a);
        assert_eq!(app.composer, "typed then deleted");

        app.composer.clear();
        app.select_session(&ctx, session_b);
        app.select_session(&ctx, session_a);
        assert_eq!(
            app.composer, "",
            "a cleared, already-known draft must not be resurrected"
        );
    }

    /// The state that used to send and strand: a running session with nothing
    /// streaming (pre-first-token, or an inter-step gap). It must queue.
    #[test]
    fn an_active_session_queues_between_steps() {
        assert_eq!(
            send_plan(true, SessionStatus::Active, false, false, "hi"),
            SendPlan::Queue,
            "a turn is running even though nothing is streaming; a POST here is never answered"
        );
    }

    /// An unknown session must never queue forever: `status()` answers `Active`
    /// when the metadata has not arrived, so `known` has to be consulted first.
    #[test]
    fn an_unknown_session_sends() {
        assert_eq!(
            send_plan(false, SessionStatus::Active, false, false, "hi"),
            SendPlan::Send
        );
    }

    /// The remaining branches, one test each.
    #[test]
    fn the_send_decision_covers_every_branch() {
        assert_eq!(
            send_plan(true, SessionStatus::Active, true, false, "hi"),
            SendPlan::Queue,
            "a streaming turn queues"
        );
        assert_eq!(
            send_plan(
                true,
                SessionStatus::WaitingForPermission,
                false,
                false,
                "hi"
            ),
            SendPlan::Queue,
            "a permission-waiting turn is alive too"
        );
        assert_eq!(
            send_plan(true, SessionStatus::Idle, false, false, "hi"),
            SendPlan::Send
        );
        assert_eq!(
            send_plan(true, SessionStatus::Idle, false, true, "hi"),
            SendPlan::Queue,
            "a post already in flight must not be raced"
        );
        assert_eq!(
            send_plan(true, SessionStatus::Idle, false, false, "  \n "),
            SendPlan::Ignore
        );
    }

    /// Builds the flush state for the branch tests.
    fn flush_state(status: SessionStatus, streaming: bool) -> FlushState {
        FlushState {
            known: true,
            status,
            streaming,
            send_pending: false,
            queued: 1,
            checkpoints: 4,
            armed_at: 4,
            awaiting_turn: false,
        }
    }

    /// T-04-11/T-04-12: the flush's whole decision, one branch per assertion.
    #[test]
    fn the_flush_never_fires_into_a_live_turn_or_a_just_flushed_frame() {
        assert!(
            !flush_ready(&FlushState {
                checkpoints: 9,
                ..flush_state(SessionStatus::Active, false)
            }),
            "an active session must never flush, even with a bumped checkpoint"
        );
        assert!(
            !flush_ready(&FlushState {
                checkpoints: 9,
                ..flush_state(SessionStatus::Idle, true)
            }),
            "a streaming session must never flush"
        );
        assert!(
            flush_ready(&FlushState {
                checkpoints: 5,
                ..flush_state(SessionStatus::Idle, false)
            }),
            "a bumped checkpoint on an idle session is the primary trigger"
        );
        assert!(
            flush_ready(&flush_state(SessionStatus::Idle, false)),
            "the idle fallback drains a turn that failed and left no checkpoint"
        );
        assert!(
            !flush_ready(&FlushState {
                awaiting_turn: true,
                ..flush_state(SessionStatus::Idle, false)
            }),
            "the frame right after a flush must not post again"
        );
        assert!(
            !flush_ready(&FlushState {
                send_pending: true,
                ..flush_state(SessionStatus::Idle, false)
            }),
            "a post in flight blocks the flush"
        );
        assert!(
            !flush_ready(&FlushState {
                known: false,
                ..flush_state(SessionStatus::Idle, false)
            }),
            "an unknown session cannot flush"
        );
        assert!(
            !flush_ready(&FlushState {
                queued: 0,
                ..flush_state(SessionStatus::Idle, false)
            }),
            "an empty queue has nothing to flush"
        );
        assert!(
            !flush_ready(&flush_state(SessionStatus::Migrating, false)),
            "a migrating session is not a place to post"
        );
    }

    /// Drives the open session's server-reported status without a frame.
    fn set_status(app: &mut ClientApp, status: SessionStatus) {
        if let Some(session) = app.session.session.as_mut() {
            session.status = status;
        }
    }

    /// Queues `texts` on the open session, oldest first, with `armed_at`.
    fn queue(app: &mut ClientApp, armed_at: u32, texts: &[&str]) {
        let session_id = app.selected_session.expect("a session is open");
        let entry = app.composers.entry(session_id).or_default();
        entry.armed_at = armed_at;
        entry.queue = texts
            .iter()
            .map(|text| app_queued(text))
            .collect::<Vec<_>>();
    }

    /// A queued message whose author and device do not matter to the queue's
    /// bookkeeping tests.
    fn app_queued(text: &str) -> QueuedMessage {
        QueuedMessage {
            text: text.to_owned(),
            author: "you".to_owned(),
            device: None,
        }
    }

    /// SESSION-05: a message written while the turn runs is held, not posted.
    ///
    /// All three assertions are observable without an async runtime, which is
    /// the point: `task::spawn` returns `None` when no runtime is installed, so
    /// anything that waited for a spawned post could not be asserted here.
    #[test]
    fn a_queued_message_is_not_posted() {
        let mut app = offline_app(fixtures::mid_stream());
        app.session.streaming = true;
        app.composer = "hold this".to_owned();
        app.submit_composer();
        let session_id = app.selected_session.expect("a session is open");

        assert!(
            app.send_pending.is_none(),
            "nothing may be posted into a running turn"
        );
        assert_eq!(
            app.composers[&session_id].queue.len(),
            1,
            "the message must be queued"
        );
        assert!(app.composer.is_empty(), "the buffer moves into the queue");
    }

    /// The other side of the same decision: an idle session takes the send path.
    #[test]
    fn an_idle_session_does_not_queue() {
        let mut app = offline_app(fixtures::mid_stream());
        set_status(&mut app, SessionStatus::Idle);
        app.session.streaming = false;
        app.composer = "send this".to_owned();
        app.submit_composer();
        let session_id = app.selected_session.expect("a session is open");

        // The decision itself is `send_plan`'s test; the post needs a runtime,
        // so this test's job is only "Idle does not take the queue path".
        assert!(
            app.composers
                .get(&session_id)
                .is_none_or(|composer| composer.queue.is_empty()),
            "an idle session must not queue"
        );
    }

    /// One flushed message per completed turn, and the front goes first.
    #[test]
    fn the_front_of_the_queue_flushes_first() {
        let mut app = offline_app(fixtures::mid_stream());
        set_status(&mut app, SessionStatus::Idle);
        app.session.streaming = false;
        app.session.checkpoints = 2;
        queue(&mut app, 1, &["first", "second"]);
        let session_id = app.selected_session.expect("a session is open");

        app.flush_queue();

        let entry = &app.composers[&session_id];
        assert_eq!(entry.queue.len(), 1, "only one message may flush per turn");
        assert_eq!(entry.queue[0].text, "second", "the queue is a FIFO");
    }

    /// T-04-11: the regression test for the stranding defect.
    ///
    /// The frame right after a flush is still `Idle`: the server's
    /// `SessionUpdated{Active}` or the first delta has not arrived yet. Without
    /// the re-arm the second message would be posted into the turn the first one
    /// just started — stored, shown, and never answered.
    #[test]
    fn a_second_message_waits_for_the_next_turn() {
        let mut app = offline_app(fixtures::mid_stream());
        app.session.streaming = false;
        app.session.checkpoints = 3;
        queue(&mut app, 3, &["first", "second"]);
        let session_id = app.selected_session.expect("a session is open");

        // The turn completes: one checkpoint, idle, nothing streaming.
        set_status(&mut app, SessionStatus::Idle);
        app.session.checkpoints = 4;
        app.flush_queue();
        assert_eq!(
            app.composers[&session_id].queue.len(),
            1,
            "one message per completed turn"
        );
        assert_eq!(app.composers[&session_id].armed_at, 4);
        assert!(
            app.composers[&session_id].awaiting_turn_until.is_some(),
            "the flush must arm its grace"
        );

        // The very next frame, before the server reports the new turn.
        app.flush_queue();
        assert_eq!(
            app.composers[&session_id].queue.len(),
            1,
            "the second message must wait for the next turn"
        );
        assert_eq!(
            app.session.checkpoints, 4,
            "the second post never happened while checkpoints stayed at 4"
        );

        // The new turn starts (clearing the deadline) and then finishes.
        set_status(&mut app, SessionStatus::Active);
        app.observe_session();
        assert!(app.composers[&session_id].awaiting_turn_until.is_none());
        set_status(&mut app, SessionStatus::Idle);
        app.session.checkpoints = 5;
        app.flush_queue();
        assert!(
            app.composers[&session_id].queue.is_empty(),
            "the second message flushes on the next checkpoint"
        );
    }

    /// CR-03: a queue filled by the `Queue` branch is arm-and-hold.
    ///
    /// The repro: an idle session takes the first Enter as a send, the POST is
    /// still on the wire when the second Enter arrives, so `send_plan` queues
    /// it through its `send_pending` arm. The post then resolves while the
    /// session still reads `Idle` and no checkpoint has arrived — the frame the
    /// idle fallback used to post into the turn that post had just started.
    #[test]
    fn a_queue_filled_by_the_queue_branch_does_not_flush_into_the_started_turn() {
        let mut app = offline_app(fixtures::mid_stream());
        set_status(&mut app, SessionStatus::Idle);
        app.session.streaming = false;
        app.session.checkpoints = 4;
        app.now = 100.0;
        let session_id = app.selected_session.expect("a session is open");

        // The first Enter posted "ship it"; its response is already ready but
        // has not been polled yet.
        let stored = app.session.messages[0].clone();
        app.send_pending = Some(Promise::from_ready((
            session_id,
            Ok(PostMessageResponse {
                message: stored.clone(),
                event: smutje_protocol::Event {
                    id: smutje_protocol::EventId::new(9),
                    session_id,
                    created_at: stored.created_at,
                    payload: smutje_protocol::EventPayload::MessageCreated { message: stored },
                },
            }),
        )));
        app.pending_send_text = Some("ship it".to_owned());

        // The second Enter, before that response is polled: a queue, through
        // the `send_pending` arm rather than `Active`.
        app.composer = "and then?".to_owned();
        app.submit_composer();
        assert_eq!(
            send_plan(true, SessionStatus::Idle, false, true, "and then?"),
            SendPlan::Queue,
            "this is the send_pending queue path the repro uses"
        );
        assert_eq!(app.composers[&session_id].queue.len(), 1);
        assert!(
            app.composers[&session_id].awaiting_turn_until.is_some(),
            "the Queue branch must arm the deadline a draft send arms"
        );

        // First half: the following frame is still `Idle` with the checkpoint
        // count unchanged, exactly as the repro reaches it. Nothing may post.
        app.poll_session(&Context::default());
        assert!(app.send_pending.is_none(), "the ready post was folded");
        assert_eq!(
            app.session.checkpoints, 4,
            "the resolved post left no checkpoint"
        );
        assert_eq!(
            app.composers[&session_id].queue.len(),
            1,
            "the queued message must not be posted into the turn the resolved post started"
        );
        assert_eq!(app.composers[&session_id].armed_at, 4);

        // Second half: the guard is a deadline, not a permanent block. The
        // turn the resolved post started leaves a checkpoint and the message
        // flushes on it.
        app.session.checkpoints = 5;
        app.poll_session(&Context::default());
        assert!(
            app.composers[&session_id].queue.is_empty(),
            "the queue must still flush once the turn completes"
        );
    }

    /// T-04-12's liveness half: a POST that starts no turn must not wedge the
    /// queue forever.
    ///
    /// `maybe_start` returns without starting anything when the project has no
    /// model configured, while the POST still succeeds. The deadline is what
    /// lets the fallback fire again instead of leaving the message queued for the
    /// life of the session.
    #[test]
    fn a_post_that_starts_no_turn_does_not_wedge_the_queue() {
        let mut app = offline_app(fixtures::mid_stream());
        set_status(&mut app, SessionStatus::Idle);
        app.session.streaming = false;
        app.session.checkpoints = 1;
        queue(&mut app, 1, &["first", "second"]);
        let session_id = app.selected_session.expect("a session is open");

        app.flush_queue();
        let deadline = app.composers[&session_id]
            .awaiting_turn_until
            .expect("the flush arms its grace");
        assert_eq!(app.composers[&session_id].queue.len(), 1);

        // No turn ever reports `Active`. The harness leaves `RawInput.time` at
        // `None`, so `app.now` advances only hundredths of a second per pass —
        // far below `TURN_START_GRACE_SECS` — and the deadline is crossed here
        // directly rather than by waiting.
        app.now = deadline + 0.001;
        app.observe_session();
        assert!(app.composers[&session_id].awaiting_turn_until.is_none());
        app.flush_queue();
        assert!(
            app.composers[&session_id].queue.is_empty(),
            "the queue drains once the grace expires"
        );
    }

    /// T-04-13: a queued send that fails returns to the front of the queue, not
    /// into the draft the user may already be typing in.
    #[test]
    fn a_failed_queued_send_returns_to_the_front() {
        let mut app = offline_app(fixtures::mid_stream());
        let session_id = app.selected_session.expect("a session is open");
        queue(&mut app, 0, &["second"]);
        app.composers
            .get_mut(&session_id)
            .expect("the queue exists")
            .awaiting_turn_until = Some(9.0);
        app.send_pending = Some(Promise::from_ready((
            session_id,
            Err(ApiError::network("async runtime unavailable")),
        )));
        app.pending_send_text = Some("first".to_owned());
        app.pending_send_from_queue = true;

        app.poll_session(&Context::default());

        let entry = &app.composers[&session_id];
        assert_eq!(entry.queue.len(), 2);
        assert_eq!(
            entry.queue[0].text, "first",
            "the failure goes to the front"
        );
        assert!(
            entry.awaiting_turn_until.is_none(),
            "no turn can start from a post that never left"
        );
        assert!(
            app.composer.is_empty(),
            "a queued failure must not overwrite the draft"
        );
        assert!(!app.pending_send_from_queue);
    }
}
