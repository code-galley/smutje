// SPDX-License-Identifier: AGPL-3.0-or-later
//! Application shell: state, lifecycle, polling, persistence, and shortcuts.

use std::collections::HashMap;

use eframe::CreationContext;
use egui::{Context, Key, KeyboardShortcut, Modifiers};
use poll_promise::Promise;
use smutje_protocol::{
    HealthResponse, MeResponse, Message, PermissionDecision, PostMessageResponse,
    ProviderCredentialStatus, Session, SessionId,
};

use crate::{
    api::{Api, ApiError, ApiResult, is_valid_base, normalize_base},
    live::Live,
    platform,
    router::Router,
    state::{
        ConnectionState, ContextTab, Dialog, FilesState, LoginState, MobileTab, NewProjectForm,
        NewSessionForm, PaletteState, Persisted, STORAGE_KEY, SettingsState, SyncState, Toast,
        ToastKind,
    },
    task, theme,
};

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
    /// Live event socket.
    pub live: Live,
    /// Message history request in flight.
    pub messages_pending: Option<Promise<(SessionId, ApiResult<Vec<Message>>)>>,
    /// Message send request in flight.
    pub send_pending: Option<Promise<(SessionId, ApiResult<PostMessageResponse>)>>,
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
    /// Editable file tabs and language-service state.
    pub editor: crate::state::EditorState,
    /// Terminal panel state.
    pub terminal: crate::state::TerminalState,
    /// Request keyboard focus for the composer next frame.
    pub focus_composer: bool,
    /// Set by the send shortcut.
    pub send_requested: bool,
    /// Text currently in flight, restored if sending fails.
    pub pending_send_text: Option<String>,
    /// Per-session view state kept while switching sessions in a project.
    pub session_cache: HashMap<SessionId, crate::reducer::SessionState>,
    /// Last checkpoint change id reflected in the jj panel.
    pub seen_checkpoint: Option<String>,

    /// File tree state.
    pub files: FilesState,
    /// jj state.
    pub sync: SyncState,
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
            connection: ConnectionState::Unknown,
            health_pending: None,
            me: None,
            me_pending: None,
            login: LoginState::default(),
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
            live: Live::default(),
            messages_pending: None,
            send_pending: None,
            permission_pending: HashMap::new(),
            permission_answers: HashMap::new(),
            composer: String::new(),
            editor: crate::state::EditorState::new(),
            terminal: crate::state::TerminalState::new(),
            focus_composer: false,
            send_requested: false,
            pending_send_text: None,
            seen_checkpoint: None,
            session_cache: HashMap::new(),
            files: FilesState::default(),
            sync: SyncState::default(),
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
        self.live.close();
        self.seen_checkpoint = None;
        self.session = crate::reducer::SessionState::default();
        self.selected_session = None;
        self.messages_pending = None;
        self.send_pending = None;
        self.pending_send_text = None;
        self.permission_pending.clear();
        self.permission_answers.clear();
        self.composer.clear();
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
        self.editor.reset();
        self.terminal.reset();
        self.sessions.clear();
        self.load_sessions(project);
        self.load_tree_root(ctx, project);
        self.load_terminals(project);
    }

    /// Selects a session and opens its event stream.
    pub fn select_session(&mut self, ctx: &Context, session_id: SessionId) {
        if self.selected_session == Some(session_id) {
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

    /// Starts a message send for the open session.
    pub fn send_current_message(&mut self) {
        let Some(session_id) = self.selected_session else {
            return;
        };
        let text = self.composer.trim().to_owned();
        if text.is_empty() || self.send_pending.is_some() {
            return;
        }
        let api = self.api.clone();
        let sent = text.clone();
        let promise = task::spawn(async move {
            let result = api.post_message(session_id, &text).await;
            (session_id, result)
        });
        if promise.is_some() {
            self.pending_send_text = Some(sent);
            self.composer.clear();
            self.focus_composer = true;
        }
        self.send_pending = promise;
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

    /// Whether the Escape keystroke belongs to the shell rather than to whatever
    /// holds focus.
    ///
    /// `true` only when there is a modal to dismiss. Consuming Escape with no
    /// modal open would eat the editor's own Escape (vim insert→normal, the
    /// finder, the completion and hover popups) — someone else's keystroke.
    fn owns_escape(&self) -> bool {
        self.palette.open || self.dialog != Dialog::None
    }

    /// Handles global keyboard shortcuts.
    pub(crate) fn handle_shortcuts(&mut self, ctx: &Context) {
        if !self.is_authed() {
            return;
        }

        let palette = !self.editor_text_focused(ctx)
            && ctx.input_mut(|input| {
                input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::K))
            });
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
        // first. The key is consumed only when there is something to dismiss:
        // consuming it unconditionally would eat the editor's Escape (vim
        // insert→normal, the finder, the popups), which is a different owner's
        // keystroke.
        let escape = self.owns_escape()
            && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        if escape {
            if self.palette.open {
                self.palette.open = false;
            } else if self.dialog != Dialog::None {
                if self.dialog == Dialog::ConfirmUndo {
                    self.sync.confirm_undo = false;
                }
                self.dialog = Dialog::None;
            }
        }

        let send = ctx.input_mut(|input| {
            input.consume_key(Modifiers::COMMAND, Key::Enter)
                || input.consume_key(Modifiers::CTRL, Key::Enter)
        });
        if send && self.selected_session.is_some() && !self.composer.trim().is_empty() {
            self.send_requested = true;
        }
    }

    /// Polls every outstanding promise and the live socket.
    fn poll_all(&mut self, ctx: &Context) {
        self.toasts.retain(|toast| toast.expires > self.now);
        self.poll_login(ctx);
        self.poll_projects(ctx);
        self.poll_session(ctx);
        self.poll_context(ctx);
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
        {
            *existing = updated;
        }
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
            || self.settings_data.providers_pending.is_some()
            || self.settings_data.models_pending.is_some()
            || self.settings_data.devices_pending.is_some()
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

    /// Returns a credential status for the toast path.
    #[must_use]
    pub fn credential_status_label(status: &ProviderCredentialStatus) -> String {
        if status.has_api_key {
            "API key saved".to_owned()
        } else {
            "Base URL saved".to_owned()
        }
    }

    /// Returns whether the persisted server URL is usable.
    #[must_use]
    pub fn server_input_valid(&self) -> bool {
        is_valid_base(&self.login.server_input)
    }
}

#[cfg(test)]
mod tests {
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
}
