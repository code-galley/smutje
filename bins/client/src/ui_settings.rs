// SPDX-License-Identifier: AGPL-3.0-or-later
//! Settings dialog: account, providers, appearance, and connection.

use egui::{ComboBox, Frame, Label, RichText, ScrollArea, Slider, TextEdit, TextStyle, Ui};
use smutje_protocol::{DeviceId, ModelInfo, ProviderSummary, UpdateProviderCredentialRequest};

use crate::{
    app::ClientApp,
    components,
    reducer::short_time,
    router::Screen,
    state::{CredentialForm, SettingsCategory},
    task, theme,
    theme::{Colors, ThemeChoice, space},
    ui::{primitives, text},
};

/// Every settings category, in nav order.
const SETTINGS_CATEGORIES: [SettingsCategory; 5] = [
    SettingsCategory::Account,
    SettingsCategory::Providers,
    SettingsCategory::Executor,
    SettingsCategory::Appearance,
    SettingsCategory::Connection,
];

impl ClientApp {
    /// Opens settings and refreshes its data.
    pub fn open_settings(&mut self) {
        self.router.go(Screen::Settings);
        self.settings_data.category = SettingsCategory::Account;
        self.login.server_input = self.persisted.server_url.clone();
        self.login.token_input = self.persisted.token.clone();
        self.login.device_name = self.persisted.device_name.clone();
        self.load_devices();
        self.load_providers();
        self.load_models();
    }

    /// Fetches the device registry.
    pub fn load_devices(&mut self) {
        let api = self.api.clone();
        self.settings_data.devices_pending = task::spawn(async move { api.devices().await });
    }

    /// Fetches provider summaries.
    pub fn load_providers(&mut self) {
        let api = self.api.clone();
        self.settings_data.providers_pending = task::spawn(async move { api.providers().await });
    }

    /// Fetches model metadata.
    pub fn load_models(&mut self) {
        let api = self.api.clone();
        self.settings_data.models_pending = task::spawn(async move { api.models().await });
    }

    /// Polls settings-related promises.
    pub fn poll_settings(&mut self, _ctx: &egui::Context) {
        if let Some(result) = task::take_ready(&mut self.settings_data.devices_pending) {
            match result {
                Ok(devices) => self.settings_data.devices = Some(devices),
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not load devices: {error}"));
                }
            }
        }

        if let Some(result) = task::take_ready(&mut self.settings_data.providers_pending) {
            match result {
                Ok(providers) => self.settings_data.providers = Some(providers),
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not load providers: {error}"));
                }
            }
        }

        if let Some(result) = task::take_ready(&mut self.settings_data.models_pending) {
            match result {
                Ok(models) => self.settings_data.models = Some(models),
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not load models: {error}"));
                }
            }
        }

        let ready: Vec<DeviceId> = self
            .settings_data
            .revoke_pending
            .iter()
            .filter(|(_, promise)| promise.poll().is_ready())
            .map(|(device, _)| *device)
            .collect();
        for device in ready {
            let Some(promise) = self.settings_data.revoke_pending.remove(&device) else {
                continue;
            };
            match promise.try_take() {
                Ok(Ok(())) => {
                    self.toast_success("Device revoked");
                    self.load_devices();
                }
                Ok(Err(error)) => {
                    self.toast_error(format!("Could not revoke device: {error}"));
                }
                Err(promise) => {
                    self.settings_data.revoke_pending.insert(device, promise);
                }
            }
        }

        let ready: Vec<String> = self
            .settings_data
            .credential_pending
            .iter()
            .filter(|(_, promise)| promise.poll().is_ready())
            .map(|(provider, _)| provider.clone())
            .collect();
        for provider in ready {
            let Some(promise) = self.settings_data.credential_pending.remove(&provider) else {
                continue;
            };
            match promise.try_take() {
                Ok(Ok(status)) => {
                    if let Some(form) = self.settings_data.credential.get_mut(&provider) {
                        form.api_key.clear();
                    }
                    self.toast_success(Self::credential_status_label(&status));
                    self.load_providers();
                    self.load_models();
                }
                Ok(Err(error)) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not save credentials: {error}"));
                }
                Err(promise) => {
                    self.settings_data
                        .credential_pending
                        .insert(provider, promise);
                }
            }
        }

        let ready: Vec<String> = self
            .settings_data
            .delete_pending
            .iter()
            .filter(|(_, promise)| promise.poll().is_ready())
            .map(|(provider, _)| provider.clone())
            .collect();
        for provider in ready {
            let Some(promise) = self.settings_data.delete_pending.remove(&provider) else {
                continue;
            };
            match promise.try_take() {
                Ok(Ok(())) => {
                    self.settings_data.credential.remove(&provider);
                    self.toast_success("Provider credentials deleted");
                    self.load_providers();
                    self.load_models();
                }
                Ok(Err(error)) => {
                    self.toast_error(format!("Could not delete credentials: {error}"));
                }
                Err(promise) => {
                    self.settings_data.delete_pending.insert(provider, promise);
                }
            }
        }
    }

    /// Draws the settings route.
    ///
    /// A screen body, not a window: D-26 moved this content out of
    /// `Dialog::Settings`, so the shell's own chrome is the only chrome around
    /// it. The body keeps today's shape — a combo box below 640 px, otherwise
    /// the category nav as a panel — and the route scrolls as a screen instead
    /// of clipping inside a removed window.
    pub fn settings_route(&mut self, ui: &mut Ui) {
        let colors = theme::colors(ui.ctx());
        // The route draws inside the shell's central panel, so its width is the
        // column it has, not the viewport: reading `viewport_rect()` here would
        // pick the wide layout in a narrow column (D-28, D-30). 640 stays a
        // content breakpoint for the category nav, not a panel breakpoint.
        let narrow = ui.available_width() < 640.0;

        ScrollArea::vertical()
            .id_salt("settings-route")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if narrow {
                    ui.horizontal(|ui| {
                        ComboBox::from_id_salt("settings-category")
                            .selected_text(
                                RichText::new(self.settings_data.category.label()).small(),
                            )
                            .width((ui.available_width() - 70.0).max(120.0))
                            .show_ui(ui, |ui| {
                                for category in SETTINGS_CATEGORIES {
                                    ui.selectable_value(
                                        &mut self.settings_data.category,
                                        category,
                                        category.label(),
                                    );
                                }
                            });
                    });
                    ui.separator();
                } else {
                    egui::Panel::left("settings-categories")
                        .default_size(172.0)
                        .resizable(false)
                        .frame(Frame::new().inner_margin(theme::margin(space::P8)))
                        .show(ui, |ui| {
                            primitives::section_label(ui, "Settings", &colors);
                            ui.add(
                                TextEdit::singleline(&mut self.settings_data.search)
                                    .desired_width(f32::INFINITY)
                                    .hint_text("filter"),
                            );
                            ui.add_space(space::P8);
                            for category in SETTINGS_CATEGORIES {
                                if !category_matches(category.label(), &self.settings_data.search) {
                                    continue;
                                }
                                let active = self.settings_data.category == category;
                                let button = egui::Button::new(
                                    RichText::new(category.label()).small().color(if active {
                                        colors.accent
                                    } else {
                                        colors.text
                                    }),
                                )
                                .fill(if active {
                                    colors.accent_tint
                                } else {
                                    egui::Color32::TRANSPARENT
                                })
                                .frame(active)
                                .min_size(egui::vec2(ui.available_width(), 28.0));
                                if ui.add(button).clicked() {
                                    self.settings_data.category = category;
                                }
                            }
                            components::hint(ui, "Preferences are stored on this device.", &colors);
                        });
                }

                match self.settings_data.category {
                    SettingsCategory::Account => self.settings_account_ui(ui, &colors),
                    SettingsCategory::Providers => self.settings_providers_ui(ui, &colors),
                    SettingsCategory::Executor => self.settings_executor_ui(ui, &colors),
                    SettingsCategory::Appearance => self.settings_appearance_ui(ui, &colors),
                    SettingsCategory::Connection => self.settings_connection_ui(ui, &colors),
                }
            });
    }

    fn settings_account_ui(&mut self, ui: &mut Ui, colors: &Colors) {
        primitives::section_label(ui, "Account", colors);
        if let Some(me) = &self.me {
            ui.label(
                RichText::new(&me.user.display_name)
                    .monospace()
                    .strong()
                    .color(colors.text),
            );
            ui.label(
                RichText::new(format!("user {}", me.user.id))
                    .small()
                    .color(colors.text_muted),
            );
            ui.add_space(space::P8);
            primitives::section_label(ui, "Identities", colors);
            if me.identities.is_empty() {
                components::hint(ui, "No linked identities.", colors);
            }
            for identity in &me.identities {
                ui.label(
                    RichText::new(format!(
                        "{} · {}",
                        identity.provider,
                        identity
                            .handle
                            .clone()
                            .or_else(|| identity.email.clone())
                            .unwrap_or_else(|| identity.subject.clone())
                    ))
                    .small()
                    .color(colors.text),
                );
            }
        } else {
            components::hint(ui, "No account loaded.", colors);
        }

        ui.add_space(space::P12);
        ui.separator();
        ui.add_space(space::P4);
        ui.horizontal(|ui| {
            primitives::section_label(ui, "Devices", colors);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("↻").clicked() {
                    self.load_devices();
                }
            });
        });

        let devices = self.settings_data.devices.clone();
        let Some(devices) = devices else {
            ui.horizontal(|ui| {
                ui.spinner();
                components::hint(ui, "Loading devices", colors);
            });
            return;
        };
        if devices.is_empty() {
            components::hint(ui, "No registered devices.", colors);
            return;
        }

        let mut revoke: Option<DeviceId> = None;
        for device in devices {
            Frame::new()
                .fill(colors.bg_panel)
                .stroke(egui::Stroke::new(1.0, colors.border))
                .corner_radius(4)
                .inner_margin(theme::margin(space::P8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&device.name).monospace().color(colors.text));
                            ui.label(
                                RichText::new(format!(
                                    "{} · {} · last seen {}",
                                    text::platform_name(device.platform),
                                    if device.capabilities.can_execute {
                                        "can execute"
                                    } else {
                                        "controller"
                                    },
                                    device
                                        .last_seen_at
                                        .map(short_time)
                                        .unwrap_or_else(|| "never".to_owned())
                                ))
                                .small()
                                .color(colors.text_muted),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.settings_data.revoke_confirm == Some(device.id) {
                                if ui
                                    .add(components::danger_button("Confirm revoke", colors))
                                    .clicked()
                                {
                                    revoke = Some(device.id);
                                }
                                if ui.button("Cancel").clicked() {
                                    self.settings_data.revoke_confirm = None;
                                }
                            } else if ui
                                .add(components::danger_button("Revoke", colors))
                                .clicked()
                            {
                                self.settings_data.revoke_confirm = Some(device.id);
                            }
                            if self.settings_data.revoke_pending.contains_key(&device.id) {
                                ui.spinner();
                            }
                        });
                    });
                });
            ui.add_space(space::P8);
        }

        if let Some(device) = revoke {
            self.settings_data.revoke_confirm = None;
            let api = self.api.clone();
            if let Some(promise) = task::spawn(async move { api.revoke_device(device).await }) {
                self.settings_data.revoke_pending.insert(device, promise);
            } else {
                self.toast_error("Async runtime unavailable");
            }
        }
    }

    fn settings_providers_ui(&mut self, ui: &mut Ui, colors: &Colors) {
        primitives::section_label(ui, "Providers", colors);
        let providers = self.settings_data.providers.clone();

        let mut save: Option<(String, CredentialForm)> = None;
        let mut delete: Option<String> = None;
        match providers {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    components::hint(ui, "Loading providers", colors);
                });
            }
            Some(providers) => {
                if providers.is_empty() {
                    components::hint(ui, "No providers configured on the server.", colors);
                }
                for provider in &providers {
                    self.provider_card(ui, provider, colors, &mut save, &mut delete);
                }
            }
        }

        ui.add_space(space::P12);
        ui.separator();
        ui.add_space(space::P4);
        primitives::section_label(ui, "Models", colors);
        let models = self.models().map(<[ModelInfo]>::to_vec);
        match models {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    components::hint(ui, "Loading models", colors);
                });
            }
            Some(models) if models.is_empty() => {
                components::hint(
                    ui,
                    "No models reported. Add a provider key or base URL above.",
                    colors,
                );
            }
            Some(models) => {
                for model in models {
                    if !category_matches(
                        &format!("{} {} {}", model.provider, model.name, model.id),
                        &self.settings_data.search,
                    ) {
                        continue;
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(model.qualified_id())
                                .small()
                                .monospace()
                                .color(colors.accent),
                        );
                        ui.label(RichText::new(&model.name).small().color(colors.text));
                        ui.label(
                            RichText::new(format!(
                                "{} ctx · {} out",
                                text::format_tokens(model.context_window),
                                text::format_tokens(model.max_output_tokens)
                            ))
                            .small()
                            .color(colors.text_muted),
                        );
                        if let Some(cost) = model.cost {
                            ui.label(
                                RichText::new(format!(
                                    "${:.2}/${:.2} per M",
                                    cost.input_per_million, cost.output_per_million
                                ))
                                .small()
                                .color(colors.text_muted),
                            );
                        }
                        if model.supports_reasoning {
                            primitives::chip(ui, "REASONING", colors.info, colors.bg_raised);
                        }
                    });
                    ui.add_space(space::P2);
                }
            }
        }

        if let Some((provider, form)) = save {
            self.save_credentials(&provider, &form);
        }
        if let Some(provider) = delete {
            let api = self.api.clone();
            let id = provider.clone();
            if let Some(promise) = task::spawn(async move { api.delete_credentials(&id).await }) {
                self.settings_data.delete_pending.insert(provider, promise);
            } else {
                self.toast_error("Async runtime unavailable");
            }
        }
    }

    fn provider_card(
        &mut self,
        ui: &mut Ui,
        provider: &ProviderSummary,
        colors: &Colors,
        save: &mut Option<(String, CredentialForm)>,
        delete: &mut Option<String>,
    ) {
        let mut form = self
            .settings_data
            .credential
            .get(&provider.id)
            .cloned()
            .unwrap_or_default();
        let mut request_save = false;
        let mut request_delete = false;
        let pending = self
            .settings_data
            .credential_pending
            .contains_key(&provider.id)
            || self.settings_data.delete_pending.contains_key(&provider.id);

        Frame::new()
            .fill(colors.bg_panel)
            .stroke(egui::Stroke::new(1.0, colors.border))
            .corner_radius(4)
            .inner_margin(theme::margin(space::P12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&provider.name)
                            .monospace()
                            .strong()
                            .color(colors.text),
                    );
                    ui.label(
                        RichText::new(&provider.id).small().color(colors.text_muted),
                    );
                    if provider.configured {
                        primitives::chip(ui, "CONFIGURED", colors.accent, colors.bg_raised);
                    } else {
                        primitives::chip(ui, "NO KEY", colors.warning, colors.bg_raised);
                    }
                    ui.label(
                        RichText::new(format!("{} models", provider.models.len()))
                            .small()
                            .color(if provider.error.is_some() {
                                colors.danger
                            } else {
                                colors.text_muted
                            }),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if pending {
                            ui.spinner();
                        }
                    });
                });
                // An empty list with no explanation reads as "this provider
                // has no models"; nearly always it is a wrong base URL or a
                // rejected key, so say which.
                if let Some(error) = &provider.error {
                    ui.add_space(space::P4);
                    components::error_banner(
                        ui,
                        colors,
                        &format!("Could not list models: {}", text::shorten(error, 160)),
                    );
                    if provider.id == "ollama" && error.contains("404") {
                        components::hint(
                            ui,
                            "Ollama's OpenAI-compatible API lives under /v1 — set \
                             SMUTJE_OLLAMA_BASE_URL to http://127.0.0.1:11434/v1.",
                            colors,
                        );
                    }
                }
                egui::CollapsingHeader::new(
                    RichText::new("credentials").small().color(colors.text_muted),
                )
                .id_salt(("provider", &provider.id))
                .default_open(false)
                .show(ui, |ui| {
                    ui.add_space(space::P4);
                    Frame::new()
                        .fill(colors.bg_muted)
                        .corner_radius(theme::radius::CONTROL)
                        .inner_margin(theme::margin(space::P8))
                        .show(ui, |ui| {
                    primitives::section_label(ui, "API key (optional)", colors);
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [(ui.available_width() - 100.0).max(120.0), 26.0],
                            TextEdit::singleline(&mut form.api_key)
                                .password(!form.show_key)
                                .font(TextStyle::Monospace)
                                .hint_text("optional for local / no-auth providers"),
                        );
                        ui.checkbox(&mut form.show_key, "Show");
                    });
                    primitives::section_label(ui, "Base URL", colors);
                    ui.add(
                        TextEdit::singleline(&mut form.base_url)
                            .desired_width(f32::INFINITY)
                            .font(TextStyle::Monospace)
                            .hint_text("optional override, e.g. http://localhost:11434/v1"),
                    );
                    components::hint(
                        ui,
                        "Keys are never shown again. An empty key with a base URL stores no secret; saving an empty key keeps an existing key.",
                        colors,
                    );
                    ui.add_space(space::P4);
                    ui.horizontal(|ui| {
                        let can_save = !pending;
                        if ui
                            .add_enabled(
                                can_save,
                                components::primary_button("Save credentials", colors),
                            )
                            .clicked()
                        {
                            request_save = true;
                        }
                        if self.settings_data.delete_confirm.as_deref() == Some(provider.id.as_str()) {
                            if ui
                                .add(components::danger_button("Confirm delete", colors))
                                .clicked()
                            {
                                request_delete = true;
                            }
                            if ui.button("Cancel").clicked() {
                                self.settings_data.delete_confirm = None;
                            }
                        } else {
                            if ui
                                .add_enabled(
                                    provider.configured && !pending,
                                    components::danger_button("Delete key", colors),
                                )
                                .clicked()
                            {
                                self.settings_data.delete_confirm = Some(provider.id.clone());
                            }
                        }
                    });
                        });
                });
            });
        ui.add_space(space::P8);

        self.settings_data
            .credential
            .insert(provider.id.clone(), form.clone());
        if request_save {
            *save = Some((provider.id.clone(), form));
        }
        if request_delete {
            self.settings_data.delete_confirm = None;
            *delete = Some(provider.id.clone());
        }
    }

    fn save_credentials(&mut self, provider: &str, form: &CredentialForm) {
        let api_key = nonempty(&form.api_key);
        let base_url = nonempty(&form.base_url);
        if api_key.is_none() && base_url.is_none() {
            self.toast_error("Provide an API key or a base URL");
            return;
        }
        let request = UpdateProviderCredentialRequest { api_key, base_url };
        let api = self.api.clone();
        let id = provider.to_owned();
        if let Some(promise) = task::spawn(async move { api.put_credentials(&id, &request).await })
        {
            self.settings_data
                .credential_pending
                .insert(provider.to_owned(), promise);
        } else {
            self.toast_error("Async runtime unavailable");
        }
    }

    /// This device's executor role.
    ///
    /// Only the desktop build can run the agent loop, so the web build says so
    /// instead of offering a switch that could not work.
    fn settings_executor_ui(&mut self, ui: &mut Ui, colors: &Colors) {
        primitives::section_label(ui, "Run sessions on this device", colors);

        #[cfg(target_arch = "wasm32")]
        {
            components::hint(
                ui,
                "The browser client is a controller: it cannot run the agent loop, \
                 which needs a filesystem, processes, and a sandbox. Use the desktop \
                 client or the server as the executor.",
                colors,
            );
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut enabled = self.persisted.act_as_executor;
            if ui
                .checkbox(&mut enabled, "Offer this device as an executor")
                .changed()
            {
                self.persisted.act_as_executor = enabled;
                self.dirty_persist = true;
            }
            components::hint(
                ui,
                "The server assigns sessions; this device never claims them itself. \
                 Provider keys are fetched per turn and kept in memory only.",
                colors,
            );

            ui.add_space(space::P8);
            match self.executor.as_ref().map(|handle| handle.snapshot()) {
                Some(snapshot) if snapshot.registered => {
                    components::dot(
                        ui,
                        colors.success,
                        &format!("registered · {} running", snapshot.running.len()),
                        colors,
                    );
                }
                Some(snapshot) => {
                    let reason = snapshot.error.unwrap_or_else(|| "registering…".to_owned());
                    components::dot(ui, colors.warning, &reason, colors);
                }
                None => components::dot(ui, colors.text_faint, "off", colors),
            }

            ui.add_space(space::P8);
            primitives::section_label(ui, "Detected runtime", colors);
            components::hint(
                ui,
                &crate::executor::control::probe_runtime().join(", "),
                colors,
            );

            if self.api.token.is_empty() {
                ui.add_space(space::P8);
                components::error_banner(
                    ui,
                    colors,
                    "Sign in before offering this device: an executor authenticates as a \
                     registered device, and the development token is not one.",
                );
            }
        }
    }

    fn settings_appearance_ui(&mut self, ui: &mut Ui, colors: &Colors) {
        primitives::section_label(ui, "Theme", colors);
        ui.horizontal_wrapped(|ui| {
            for choice in [ThemeChoice::Dark, ThemeChoice::Light, ThemeChoice::System] {
                let active = self.persisted.theme == choice;
                let button =
                    egui::Button::new(RichText::new(choice.label()).small().color(if active {
                        colors.accent_on
                    } else {
                        colors.text
                    }))
                    .fill(if active {
                        colors.accent
                    } else {
                        colors.bg_raised
                    })
                    .stroke(egui::Stroke::new(1.0, colors.border))
                    .corner_radius(3)
                    .min_size(egui::vec2(90.0, 28.0));
                if ui.add(button).clicked() {
                    self.persisted.theme = choice;
                    self.dirty_persist = true;
                }
            }
        });
        components::hint(ui, self.persisted.theme.palette_name(), colors);

        ui.add_space(space::P12);
        ui.separator();
        ui.add_space(space::P4);
        primitives::section_label(ui, "Type", colors);
        let response = ui.add(
            Slider::new(&mut self.persisted.font_size, 11.0..=16.0)
                .step_by(0.5)
                .text("body size (px)"),
        );
        if response.changed() {
            self.dirty_persist = true;
        }
        components::hint(
            ui,
            "JetBrains Mono NL, three weights. The size scales the whole ramp: labels, \
             code, body, titles.",
            colors,
        );
        // The terminal's font size is not part of the prose ramp: it sizes a
        // character grid, keeps its own 9–20 range and is deliberately not
        // clamped by the type scale (D-11). Do not unify the two numbers.

        ui.add_space(space::P12);
        ui.separator();
        ui.add_space(space::P4);
        primitives::section_label(ui, "Editor", colors);
        if ui
            .checkbox(&mut self.persisted.vim_mode, "Vim mode")
            .changed()
        {
            self.dirty_persist = true;
        }
        if ui
            .checkbox(&mut self.persisted.format_on_save, "Format on save")
            .changed()
        {
            self.dirty_persist = true;
        }
        if ui
            .checkbox(
                &mut self.persisted.diagnostics_enabled,
                "Request diagnostics",
            )
            .changed()
        {
            self.dirty_persist = true;
        }
        if ui
            .checkbox(&mut self.persisted.completion_enabled, "Completion")
            .changed()
        {
            self.dirty_persist = true;
        }
        if ui
            .add(
                Slider::new(&mut self.persisted.terminal_font_size, 9.0..=20.0)
                    .step_by(0.5)
                    .text("terminal font size (px)"),
            )
            .changed()
        {
            self.dirty_persist = true;
        }

        ui.add_space(space::P12);
        ui.separator();
        ui.add_space(space::P4);
        primitives::section_label(ui, "Conversation", colors);
        if ui
            .checkbox(&mut self.persisted.show_reasoning, "Show reasoning parts")
            .changed()
        {
            self.dirty_persist = true;
        }
        if ui
            .checkbox(
                &mut self.persisted.compact_diffs,
                "Collapse unchanged diff context",
            )
            .changed()
        {
            self.dirty_persist = true;
        }

        ui.add_space(space::P12);
        ui.separator();
        ui.add_space(space::P4);
        primitives::section_label(ui, "Preview", colors);
        Frame::new()
            .fill(colors.bg_panel)
            .stroke(egui::Stroke::new(1.0, colors.border))
            .corner_radius(4)
            .inner_margin(theme::margin(space::P12))
            .show(ui, |ui| {
                ui.label(RichText::new("AGENT").small().strong().color(colors.accent));
                ui.add_space(space::P4);
                ui.add(
                    Label::new(
                        RichText::new("The quick brown fox jumps over the lazy diff.")
                            .monospace()
                            .color(colors.text),
                    )
                    .wrap(),
                );
                ui.add_space(space::P4);
                crate::ui::diff::show_patch(
                    ui,
                    "@@ -1 +1 @@\n-old line\n+new line\n context",
                    self.persisted.compact_diffs,
                    colors,
                );
            });

        ui.add_space(space::P12);
        components::notice_banner(
            ui,
            colors,
            "OpenCode config note: project appearance, agents, MCP, and LSP are edited server-side in the OpenCode-compatible config. This phase keeps client-side theme and type overrides local to the device.",
        );

        ui.add_space(space::P12);
        ui.separator();
        ui.add_space(space::P4);
        components::brand_strip(ui, colors);
        ui.add_space(space::P4);
        ui.label(
            RichText::new("Artwork: Smutje, the ship's cook")
                .small()
                .color(colors.text_muted),
        );
    }

    fn settings_connection_ui(&mut self, ui: &mut Ui, colors: &Colors) {
        primitives::section_label(ui, "Server", colors);
        ui.add(
            TextEdit::singleline(&mut self.login.server_input)
                .desired_width(f32::INFINITY)
                .font(TextStyle::Monospace)
                .hint_text(crate::api::DEFAULT_SERVER),
        );
        if !self.server_input_valid() {
            ui.label(
                RichText::new("address must start with http:// or https://")
                    .small()
                    .color(colors.danger),
            );
        }
        ui.add_space(space::P8);
        primitives::section_label(ui, "Access token", colors);
        ui.add(
            TextEdit::singleline(&mut self.login.token_input)
                .desired_width(f32::INFINITY)
                .password(!self.login.show_token)
                .font(TextStyle::Monospace)
                .hint_text("paste a device token"),
        );
        ui.checkbox(&mut self.login.show_token, "Show token");

        ui.add_space(space::P8);
        primitives::section_label(ui, "Device name", colors);
        ui.add(
            TextEdit::singleline(&mut self.persisted.device_name)
                .desired_width(f32::INFINITY)
                .hint_text("shown in the device registry"),
        );

        ui.add_space(space::P12);
        ui.horizontal(|ui| {
            if ui
                .add(components::primary_button("Save & reconnect", colors))
                .clicked()
            {
                if self.persisted.device_name.trim().is_empty() {
                    self.persisted.device_name = crate::platform::default_device_name();
                }
                self.login.device_name = self.persisted.device_name.clone();
                self.submit_token();
            }
            if ui.button("Test connection").clicked() {
                self.check_health();
            }
            if ui
                .add(components::danger_button("Sign out", colors))
                .clicked()
            {
                self.logout();
            }
        });
        if let Some(error) = &self.login.error {
            ui.add_space(space::P8);
            components::error_banner(ui, colors, error);
        }

        ui.add_space(space::P12);
        ui.separator();
        ui.add_space(space::P4);
        primitives::section_label(ui, "Storage", colors);
        components::hint(
            ui,
            "Server URL, token, theme, and the last selection are stored as a small JSON blob in this device's local storage. Tokens are never written to logs.",
            colors,
        );
        ui.add_space(space::P8);
        ui.hyperlink_to(
            RichText::new("Smutje source (AGPL-3.0-or-later)").small(),
            "https://github.com/smutje-dev/smutje",
        );
    }
}

fn category_matches(label: &str, search: &str) -> bool {
    let search = search.trim().to_lowercase();
    search.is_empty() || label.to_lowercase().contains(&search)
}

fn nonempty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        state::Dialog,
        ui::{fixtures, test_harness::Harness},
    };

    /// D-26's gate: the Settings destination draws through the real shell in a
    /// headless pass, and draws as a route rather than as a floating window.
    #[test]
    fn the_settings_screen_draws_inside_the_frame() {
        let capture = Harness::render(
            &fixtures::settings(),
            Screen::Settings,
            egui::vec2(1440.0, 900.0),
            ThemeChoice::Dark,
        );

        // The floor is the measured count for this surface, rounded down: the
        // route at 1440×900 dark draws 48 distinct texts (shell chrome, the
        // category nav and the Account form). Re-measure when the route gains
        // or loses a section.
        capture.assert_drew(
            "settings 1440×900 dark",
            45,
            &["SETTINGS", "Account & devices"],
        );

        let tree = capture.tree.as_ref().expect("accesskit tree");
        let root = egui::accesskit_root_id().accesskit_id();
        for (id, node) in &tree.nodes {
            if id == &root {
                // egui's own root node is built as `Role::Window`; skipping it
                // is required, not cosmetic.
                continue;
            }
            assert!(
                !matches!(node.role(), egui::Role::Window | egui::Role::Dialog),
                "the settings route drew a floating {} node ({id:?})",
                if node.role() == egui::Role::Window {
                    "Window"
                } else {
                    "Dialog"
                }
            );
        }
    }

    /// Opening settings is a navigation, not a modal: the destination moves and
    /// no dialog opens behind it (D-26).
    #[test]
    fn the_settings_route_is_reachable_from_the_top_bar() {
        let mut app = fixtures::settings().app();
        app.open_settings();

        assert_eq!(app.router.screen(), Screen::Settings);
        assert_eq!(app.dialog, Dialog::None);
    }
}
