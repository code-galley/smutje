// SPDX-License-Identifier: AGPL-3.0-or-later
//! Login screen and authentication actions.

use egui::{RichText, TextEdit, TextStyle, Ui};
use smutje_protocol::{
    AtProtoLoginStartRequest, AuthSessionResponse, DeviceCapabilities, DeviceInfo, MeResponse,
    OidcLoginStartRequest,
};

use crate::{
    app::ClientApp,
    platform,
    state::{ConnectionState, Dialog, SettingsState},
    task, theme,
    theme::space,
    ui::primitives::{self, error_banner, hint, notice_banner, primary_button, secondary_button},
};

impl ClientApp {
    /// Fetches the configured login providers from the public endpoint.
    pub fn load_login_providers(&mut self) {
        let api = crate::api::Api::new(&self.login.server_input, &self.api.token);
        self.login.providers_pending = task::spawn(async move { api.login_providers().await });
    }

    /// Probes `/healthz` and updates the connection indicator.
    pub fn check_health(&mut self) {
        if self.health_pending.is_some() {
            return;
        }
        self.connection = ConnectionState::Checking;
        // Probe the address currently typed in the form, not the last saved one.
        let api = crate::api::Api::new(&self.login.server_input, "");
        self.health_pending = task::spawn(async move { api.health().await });
    }

    /// Verifies the persisted token by loading `/auth/me`.
    pub fn try_restore_session(&mut self) {
        if self.persisted.token.is_empty() {
            return;
        }
        self.login.busy = true;
        self.connection = ConnectionState::Checking;
        let api = self.api.clone();
        self.me_pending = task::spawn(async move { api.me().await });
    }

    /// Validates the token field and starts an account lookup.
    pub fn submit_token(&mut self) {
        if !self.server_input_valid() {
            self.login.error = Some("Enter an http:// or https:// server address".to_owned());
            return;
        }
        let token = self.login.token_input.trim().to_owned();
        if token.is_empty() {
            self.login.error = Some("Paste an access token or sign in below".to_owned());
            return;
        }

        let previous_base = self.api.base.clone();
        self.set_credentials(&self.login.server_input.clone(), &token);
        if previous_base != self.api.base {
            self.projects.clear();
            self.sessions.clear();
            self.selected_project = None;
            self.persisted.selected_project = None;
            self.persisted.selected_session = None;
            self.close_session();
            self.files.reset();
            self.sync.reset();
            self.editor.reset();
            self.terminal.reset();
        }

        self.login.error = None;
        self.login.notice = None;
        self.login.busy = true;
        self.connection = ConnectionState::Checking;
        let api = self.api.clone();
        self.me_pending = task::spawn(async move { api.me().await });
        self.load_login_providers();
    }

    /// Starts an OIDC login for a provider id.
    pub fn start_oidc(&mut self, provider: String) {
        let Some(app_redirect) = self.begin_login_redirect() else {
            return;
        };
        let request = OidcLoginStartRequest {
            device: Some(self.device_info()),
            app_redirect,
        };
        let api = self.api.clone();
        self.login.error = None;
        self.login.notice = None;
        self.login.busy = true;
        self.login.start_pending =
            task::spawn(async move { api.oidc_start(&provider, &request).await });
    }

    /// Starts an AT Protocol login with the typed handle.
    pub fn start_atproto(&mut self) {
        // The handle as a Matrix/Bluesky client shows it may start with `@`; the
        // protocol's handles never do, and the resolver rejects that form. The
        // field is rewritten so the user sees what was actually sent.
        let handle = self
            .login
            .at_handle
            .trim()
            .trim_start_matches('@')
            .to_owned();
        if handle.is_empty() {
            self.login.error = Some("Enter your AT Protocol handle first".to_owned());
            return;
        }
        self.login.at_handle = handle.clone();
        let Some(app_redirect) = self.begin_login_redirect() else {
            return;
        };
        let request = AtProtoLoginStartRequest {
            handle,
            device: Some(self.device_info()),
            app_redirect,
        };
        let api = self.api.clone();
        self.login.error = None;
        self.login.notice = None;
        self.login.busy = true;
        self.login.start_pending = task::spawn(async move { api.atproto_start(&request).await });
    }

    /// Prepares the URL the provider should return to.
    ///
    /// On the web that is the page itself. On native there is no page, so a
    /// loopback listener is bound and its URL handed to the server; the callback
    /// then arrives here and [`ClientApp::poll_login_callback`] exchanges it —
    /// no token to copy out of a browser page.
    fn begin_login_redirect(&mut self) -> Option<Option<String>> {
        #[cfg(target_arch = "wasm32")]
        {
            Some(platform::app_redirect())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            match crate::login_listener::LoginListener::start() {
                Ok(listener) => {
                    let redirect = listener.redirect();
                    self.login_listener = Some(listener);
                    Some(Some(redirect))
                }
                Err(error) => {
                    self.login.error =
                        Some(format!("Could not open a local sign-in listener: {error}"));
                    None
                }
            }
        }
    }

    /// Exchanges a code the loopback listener received.
    pub fn poll_login_callback(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(result) = self
                .login_listener
                .as_ref()
                .and_then(|listener| listener.poll())
            else {
                return;
            };
            self.login_listener = None;
            match result {
                Ok(code) => self.exchange_code(code),
                Err(error) => {
                    self.login.busy = false;
                    self.login.error = Some(error);
                }
            }
        }
    }

    /// Exchanges a one-time login code from the browser redirect.
    pub fn exchange_code(&mut self, code: String) {
        self.login.busy = true;
        self.me_pending = None;
        self.connection = ConnectionState::Checking;
        // The callback always returns to the page origin, so exchange against
        // that origin even if an older server URL is still persisted.
        #[cfg(target_arch = "wasm32")]
        if let Some(origin) = platform::current_origin() {
            self.persisted.server_url = origin;
            self.login.server_input = self.persisted.server_url.clone();
        }
        let api = crate::api::Api::new(&self.persisted.server_url, "");
        self.login.exchange_pending = task::spawn(async move { api.exchange(&code).await });
    }

    /// Stores a completed authentication session.
    pub fn apply_auth(&mut self, session: AuthSessionResponse) {
        self.me_pending = None;
        let display_name = session.user.display_name.clone();
        let device = session.device.clone();
        self.persisted.token = session.access_token;
        self.persisted.refresh_token = session.refresh_token;
        self.persisted.device_name = device.name.clone();
        self.rebuild_api();

        self.projects_pending = None;
        self.sessions_pending = None;
        self.messages_pending = None;
        self.send_pending = None;
        self.permission_pending.clear();
        self.new_project = crate::state::NewProjectForm::default();
        self.new_session = crate::state::NewSessionForm::default();
        self.settings_data = SettingsState::default();
        self.projects.clear();
        self.sessions.clear();
        self.session_cache.clear();
        self.selected_project = None;
        self.persisted.selected_project = None;
        self.persisted.selected_session = None;
        self.close_session();
        self.files.reset();
        self.sync.reset();
        self.editor.reset();
        self.terminal.reset();

        self.me = Some(MeResponse {
            user: session.user,
            identities: session.identities,
            devices: vec![device],
        });
        self.connection = ConnectionState::Online;
        self.login.busy = false;
        self.login.error = None;
        self.login.notice = Some(format!("Signed in as {display_name}"));
        self.login.token_input = self.persisted.token.clone();
        self.pending_restore_session = None;
        self.dirty_persist = true;

        self.load_projects();
        self.load_login_providers();
        self.load_devices();
        self.toast_success(format!("Signed in as {display_name}"));
    }

    /// Signs out locally and revokes the current access token server-side.
    pub fn logout(&mut self) {
        let api = self.api.clone();
        if !api.token.is_empty() {
            let _ = task::spawn(async move { api.logout().await });
        }

        self.persisted.token.clear();
        self.persisted.refresh_token.clear();
        self.rebuild_api();
        self.me = None;
        self.projects_pending = None;
        self.sessions_pending = None;
        self.messages_pending = None;
        self.send_pending = None;
        self.permission_pending.clear();
        self.new_project = crate::state::NewProjectForm::default();
        self.new_session = crate::state::NewSessionForm::default();
        self.projects.clear();
        self.sessions.clear();
        self.selected_project = None;
        self.persisted.selected_project = None;
        self.persisted.selected_session = None;
        self.pending_restore_session = None;
        self.session_cache.clear();
        self.close_session();
        self.files.reset();
        self.sync.reset();
        self.editor.reset();
        self.terminal.reset();
        self.settings_data = SettingsState::default();
        self.dialog = Dialog::None;
        self.login.token_input.clear();
        self.login.error = None;
        self.login.notice = Some("Signed out".to_owned());
        self.login.busy = false;
        self.dirty_persist = true;
        self.toast_info("Signed out");
        self.check_health();
    }

    /// Polls login-related promises.
    pub fn poll_login(&mut self, _ctx: &egui::Context) {
        if let Some(result) = task::take_ready(&mut self.login.providers_pending) {
            match result {
                Ok(providers) => {
                    self.login.providers = providers;
                    self.login.providers_error = None;
                }
                Err(error) => {
                    self.login.providers_error = Some(error.to_string());
                }
            }
        }

        if let Some(result) = task::take_ready(&mut self.health_pending) {
            match result {
                Ok(_) => self.connection = ConnectionState::Online,
                Err(error) => self.note_error(&error),
            }
        }

        if let Some(result) = task::take_ready(&mut self.me_pending) {
            self.login.busy = false;
            match result {
                Ok(me) => {
                    let first = self.me.is_none();
                    self.me = Some(me);
                    self.connection = ConnectionState::Online;
                    self.login.error = None;
                    self.login.token_input = self.persisted.token.clone();
                    if first || self.projects.is_empty() {
                        self.load_projects();
                    }
                }
                Err(error) => {
                    self.note_error(&error);
                    self.me = None;
                    if error.is_unauthorized() {
                        self.login.error = Some(
                            "The server rejected this token. Paste a device token or sign in again."
                                .to_owned(),
                        );
                        self.persisted.token.clear();
                        self.dirty_persist = true;
                        self.api = crate::api::Api::new(&self.persisted.server_url, "");
                    } else {
                        self.login.error = Some(error.to_string());
                    }
                }
            }
        }

        if let Some(result) = task::take_ready(&mut self.login.exchange_pending) {
            self.login.busy = false;
            match result {
                Ok(session) => self.apply_auth(session),
                Err(error) => {
                    self.note_error(&error);
                    self.login.error = Some(format!("Could not complete sign-in: {error}"));
                }
            }
        }

        self.poll_login_callback();

        if let Some(result) = task::take_ready(&mut self.login.start_pending) {
            self.login.busy = false;
            match result {
                Ok(start) => {
                    self.login.notice = Some(
                        "Continue in your browser, then return here when the callback finishes."
                            .to_owned(),
                    );
                    if let Err(error) = platform::open_auth(&start.authorization_url) {
                        self.login.error = Some(error);
                    }
                }
                Err(error) => {
                    self.note_error(&error);
                    self.login.error = Some(error.to_string());
                    // The browser was never opened; stop waiting on the socket.
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        self.login_listener = None;
                    }
                }
            }
        }
    }

    fn device_info(&self) -> DeviceInfo {
        let name = if self.login.device_name.trim().is_empty() {
            platform::default_device_name()
        } else {
            self.login.device_name.trim().to_owned()
        };
        DeviceInfo {
            name,
            platform: platform::platform(),
            capabilities: DeviceCapabilities::controller_only(),
        }
    }

    /// Draws the full-screen login view.
    pub fn login_ui(&mut self, ui: &mut Ui) {
        let colors = theme::colors(ui.ctx());
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, colors.bg_app);

        // A single phosphor rule down the left edge; restrained atmosphere.
        let x = (rect.left() + 40.0).min(rect.right() - 20.0);
        ui.painter().line_segment(
            [egui::pos2(x, rect.top()), egui::pos2(x, rect.bottom())],
            egui::Stroke::new(1.0, colors.border),
        );

        // The login body owns the whole window, so the window class is the
        // correct source here: 620 px is retired in favour of D-28's 600/900
        // (the body is never drawn inside the shell's panels).
        let narrow = crate::router::LayoutClass::from_width(rect.width())
            != crate::router::LayoutClass::Desktop;
        let (top, bottom) = if narrow {
            (space::P24, space::P16)
        } else {
            (space::P24 * 2.0, space::P24 + space::P16)
        };
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(top);
                ui.vertical_centered(|ui| {
                    ui.set_max_width(560.0);

                    primitives::emblem(
                        ui,
                        if narrow {
                            space::P24 * 4.0
                        } else {
                            space::P24 * 6.0
                        },
                    );
                    ui.add_space(space::P12);
                    ui.label(
                        RichText::new("Smutje")
                            .size(30.0)
                            .strong()
                            .monospace()
                            .color(colors.text),
                    );
                    ui.add_space(space::P2);
                    ui.label(
                        RichText::new("the ship's cook")
                            .small()
                            .color(colors.text_muted),
                    );
                    ui.add_space(space::P16);

                    egui::Frame::new()
                        .fill(colors.bg_panel)
                        .stroke(egui::Stroke::new(1.0, colors.border))
                        .corner_radius(4)
                        .inner_margin(theme::margin(if narrow { space::P12 } else { space::P16 }))
                        .show(ui, |ui| {
                            ui.set_width(if narrow { 248.0 } else { 504.0 });
                            self.login_form(ui, narrow);
                        });

                    ui.add_space(space::P12);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "smutje-client {} · protocol v{} · controller only · {}",
                                env!("CARGO_PKG_VERSION"),
                                smutje_protocol::PROTOCOL_VERSION,
                                platform::platform_label()
                            ))
                            .small()
                            .color(colors.text_muted),
                        );
                    });
                    ui.add_space(space::P4);
                    ui.horizontal(|ui| {
                        ui.hyperlink_to(
                            RichText::new("source (AGPL-3.0-or-later)").small(),
                            "https://github.com/smutje-dev/smutje",
                        );
                    });
                    ui.add_space(bottom);
                });
            });
    }

    fn login_form(&mut self, ui: &mut Ui, narrow: bool) {
        let colors = theme::colors(ui.ctx());
        primitives::section_label(ui, "Server", &colors);
        ui.add(
            TextEdit::singleline(&mut self.login.server_input)
                .desired_width(f32::INFINITY)
                .font(TextStyle::Monospace)
                .hint_text(crate::api::DEFAULT_SERVER),
        );
        ui.horizontal(|ui| {
            let (color, label) = match &self.connection {
                ConnectionState::Online => (colors.accent, "online"),
                ConnectionState::Checking => (colors.warning, "checking"),
                ConnectionState::Offline(_) => (colors.danger, "offline"),
                ConnectionState::Unknown => (colors.text_muted, "not checked"),
            };
            primitives::dot(ui, color, label, &colors);
            if !self.server_input_valid() {
                ui.label(
                    RichText::new("address must start with http:// or https://")
                        .small()
                        .color(colors.danger),
                );
            }
        });
        if let ConnectionState::Offline(message) = &self.connection {
            error_banner(ui, &colors, message);
        }

        // Errors and notices from any sign-in method are shown above the actions,
        // so they are visible whether or not the token section is expanded.
        if let Some(error) = &self.login.error {
            ui.add_space(space::P8);
            error_banner(ui, &colors, error);
        }
        if let Some(notice) = &self.login.notice {
            ui.add_space(space::P8);
            notice_banner(ui, &colors, notice);
        }

        ui.add_space(space::P12);

        // Sign in. AT Protocol is the standard path; OIDC providers are the other
        // interactive options and the access token is a collapsed fallback.
        let providers = self.login.providers.clone();
        let mut atproto = false;
        for provider in &providers {
            if provider.kind == "atproto" {
                atproto = true;
            }
        }

        if atproto {
            primitives::section_label(ui, "Sign in", &colors);
            let mut submit = false;
            if narrow {
                let handle = ui.add(
                    TextEdit::singleline(&mut self.login.at_handle)
                        .desired_width(f32::INFINITY)
                        .font(TextStyle::Monospace)
                        .hint_text("handle.bsky.social"),
                );
                // Enter in the handle field signs in, exactly like the button.
                if handle.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    submit = true;
                }
                if ui
                    .add_sized(
                        [ui.available_width(), 30.0],
                        primary_button("Sign in with AT Protocol", &colors),
                    )
                    .clicked()
                {
                    submit = true;
                }
            } else {
                ui.horizontal(|ui| {
                    let handle = ui.add_sized(
                        [(ui.available_width() - 210.0).max(120.0), 28.0],
                        TextEdit::singleline(&mut self.login.at_handle)
                            .font(TextStyle::Monospace)
                            .hint_text("handle.bsky.social"),
                    );
                    if handle.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        submit = true;
                    }
                    if ui
                        .add(primary_button("Sign in with AT Protocol", &colors))
                        .clicked()
                    {
                        submit = true;
                    }
                });
            }
            if submit {
                self.start_atproto();
            }
        }

        if providers.is_empty() {
            if let Some(error) = &self.login.providers_error {
                hint(
                    ui,
                    &format!("Could not load login providers: {error}"),
                    &colors,
                );
            } else {
                hint(
                    ui,
                    "No login providers are configured on this server. Use an access token below.",
                    &colors,
                );
            }
        }

        // Other OIDC providers.
        let oidc_providers: Vec<(String, String)> = providers
            .iter()
            .filter(|provider| provider.kind != "atproto")
            .map(|provider| (provider.id.clone(), provider.name.clone()))
            .collect();
        if !oidc_providers.is_empty() {
            if atproto {
                ui.add_space(space::P8);
                primitives::section_label(ui, "Or sign in with", &colors);
            }
            let mut chosen: Option<String> = None;
            for (id, name) in oidc_providers {
                if ui
                    .add_sized(
                        [ui.available_width(), 30.0],
                        secondary_button(format!("Sign in with {name}")),
                    )
                    .clicked()
                {
                    chosen = Some(id);
                }
            }
            if let Some(provider) = chosen {
                self.start_oidc(provider);
            }
        }

        if self.login.busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Signing in…");
            });
        }

        // Access token: collapsed by default, for device/development tokens.
        ui.add_space(space::P12);
        egui::CollapsingHeader::new(RichText::new("Use an access token").color(colors.text_muted))
            .default_open(false)
            .show(ui, |ui| {
                ui.add(
                    TextEdit::singleline(&mut self.login.token_input)
                        .desired_width(f32::INFINITY)
                        .font(TextStyle::Monospace)
                        .password(!self.login.show_token)
                        .hint_text("paste a device or development token"),
                );
                ui.checkbox(&mut self.login.show_token, "Show token");
                hint(
                    ui,
                    "The token is stored only in this device's local storage.",
                    &colors,
                );
                ui.add_space(space::P8);
                ui.horizontal(|ui| {
                    let can_connect = !self.login.token_input.trim().is_empty() && !self.login.busy;
                    if ui
                        .add_enabled(can_connect, primary_button("Connect", &colors))
                        .clicked()
                    {
                        self.submit_token();
                    }
                    if ui.button("Test connection").clicked() {
                        self.check_health();
                    }
                });
            });

        ui.add_space(space::P8);
        #[cfg(target_arch = "wasm32")]
        hint(
            ui,
            "Sign-in redirects this tab to the provider and back; the one-time code is exchanged automatically.",
            &colors,
        );
        #[cfg(not(target_arch = "wasm32"))]
        hint(
            ui,
            "Desktop sign-in opens your browser and continues here automatically when you approve it.",
            &colors,
        );
    }
}
