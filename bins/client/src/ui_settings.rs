// SPDX-License-Identifier: AGPL-3.0-or-later
//! Settings dialog: account, providers, appearance, and connection.

use egui::{ComboBox, Frame, Label, RichText, ScrollArea, Slider, TextEdit, TextStyle, Ui};
use smutje_protocol::{
    DeviceId, ModelInfo, ProviderApi, ProviderSource, ProviderSummary, UpdateProviderRequest,
};

use crate::{
    app::ClientApp,
    reducer::short_time,
    router::Screen,
    state::{
        AddProviderForm, CredentialForm, EditProviderForm, ProviderTest, ProviderUpdate,
        SettingsCategory, api_name,
    },
    task, theme,
    theme::{Colors, ThemeChoice, space},
    ui::{
        primitives::{
            self, danger_button, error_banner, hint, notice_banner, primary_button,
            secondary_button,
        },
        text,
    },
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

        if let Some(result) = task::take_ready(&mut self.settings_data.create_pending) {
            match result {
                Ok(provider) => {
                    self.toast_success(format!("Added provider {}", provider.name));
                    self.settings_data.add = AddProviderForm::default();
                    self.load_providers();
                    self.load_models();
                }
                Err(error) => {
                    self.note_error(&error);
                    // The form stays open with every value as typed, so the one
                    // the server refused can be fixed rather than retyped.
                    self.settings_data.add.error = Some(error.message);
                }
            }
        }

        let ready: Vec<String> = self
            .settings_data
            .update_pending
            .iter()
            .filter(|(_, (_, promise))| promise.poll().is_ready())
            .map(|(provider, _)| provider.clone())
            .collect();
        for provider in ready {
            let Some((kind, promise)) = self.settings_data.update_pending.remove(&provider) else {
                continue;
            };
            match promise.try_take() {
                Ok(Ok(_)) => {
                    match kind {
                        ProviderUpdate::Edit => {
                            self.toast_success("Provider updated");
                            self.settings_data.edit.remove(&provider);
                        }
                        ProviderUpdate::ClearKey => {
                            self.toast_success("Provider key cleared");
                            if let Some(form) = self.settings_data.edit.get_mut(&provider) {
                                form.api_key.clear();
                                form.error = None;
                            }
                        }
                    }
                    // The last test was about the old settings; keeping it on
                    // screen would claim a result the new values never earned.
                    self.settings_data.test_results.remove(&provider);
                    self.load_providers();
                    self.load_models();
                }
                Ok(Err(error)) => {
                    self.note_error(&error);
                    match self.settings_data.edit.get_mut(&provider) {
                        // Verbatim, beside the field that caused it.
                        Some(form) => form.error = Some(error.message),
                        None => self.toast_error(format!("Could not update provider: {error}")),
                    }
                }
                Err(promise) => {
                    self.settings_data
                        .update_pending
                        .insert(provider, (kind, promise));
                }
            }
        }

        let ready: Vec<String> = self
            .settings_data
            .test_pending
            .iter()
            .filter(|(_, promise)| promise.poll().is_ready())
            .map(|(provider, _)| provider.clone())
            .collect();
        for provider in ready {
            let Some(promise) = self.settings_data.test_pending.remove(&provider) else {
                continue;
            };
            match promise.try_take() {
                Ok(Ok(response)) => {
                    // A failed test is an error, never "0 models": `ok` decides
                    // which of the two shapes is stored, and the failure keeps
                    // the server's sentence.
                    let outcome = if response.ok {
                        ProviderTest::Ok {
                            models: response.models,
                        }
                    } else {
                        ProviderTest::Failed {
                            error: response.error.unwrap_or_else(|| {
                                "the endpoint did not answer the model list".to_owned()
                            }),
                        }
                    };
                    self.settings_data.test_results.insert(provider, outcome);
                }
                Ok(Err(error)) => {
                    self.note_error(&error);
                    self.settings_data.test_results.insert(
                        provider,
                        ProviderTest::Failed {
                            error: error.message,
                        },
                    );
                }
                Err(promise) => {
                    self.settings_data.test_pending.insert(provider, promise);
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
                Ok(Ok(_status)) => {
                    self.toast_success(format!("Key saved for {}", self.provider_name(&provider)));
                    self.settings_data.credential.remove(&provider);
                    self.settings_data.clear_credential_confirm = None;
                    // The last test ran against the old key or address.
                    self.settings_data.test_results.remove(&provider);
                    self.load_providers();
                    self.load_models();
                }
                Ok(Err(error)) => {
                    self.note_error(&error);
                    match self.settings_data.credential.get_mut(&provider) {
                        Some(form) => form.error = Some(error.message),
                        None => self.toast_error(format!("Could not save the key: {error}")),
                    }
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
            .credential_delete_pending
            .iter()
            .filter(|(_, promise)| promise.poll().is_ready())
            .map(|(provider, _)| provider.clone())
            .collect();
        for provider in ready {
            let Some(promise) = self
                .settings_data
                .credential_delete_pending
                .remove(&provider)
            else {
                continue;
            };
            match promise.try_take() {
                Ok(Ok(())) => {
                    self.toast_success("Stored key cleared");
                    self.settings_data.credential.remove(&provider);
                    self.settings_data.test_results.remove(&provider);
                    self.load_providers();
                    self.load_models();
                }
                // Nothing was stored: the end state is what was asked for, so
                // this is a fact, not a failure to retry.
                Ok(Err(error)) if error.is_not_found() => {
                    self.toast_info("There is no stored key to clear for this provider.");
                    self.settings_data.credential.remove(&provider);
                    self.load_providers();
                    self.load_models();
                }
                Ok(Err(error)) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not clear the stored key: {error}"));
                }
                Err(promise) => {
                    self.settings_data
                        .credential_delete_pending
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
                    self.settings_data.edit.remove(&provider);
                    self.settings_data.test_results.remove(&provider);
                    self.toast_success("Provider deleted");
                    // Reload rather than remove locally: a preset with the same
                    // id is still there, now as a server-managed row.
                    self.load_providers();
                    self.load_models();
                }
                Ok(Err(error)) => {
                    self.toast_error(format!("Could not delete provider: {error}"));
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
                            hint(ui, "Preferences are stored on this device.", &colors);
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
                hint(ui, "No linked identities.", colors);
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
            hint(ui, "No account loaded.", colors);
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
                hint(ui, "Loading devices", colors);
            });
            return;
        };
        if devices.is_empty() {
            hint(ui, "No registered devices.", colors);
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
                                if ui.add(danger_button("Confirm revoke", colors)).clicked() {
                                    revoke = Some(device.id);
                                }
                                if ui.button("Cancel").clicked() {
                                    self.settings_data.revoke_confirm = None;
                                }
                            } else if ui.add(danger_button("Revoke", colors)).clicked() {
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
        let mut action: Option<ProviderAction> = None;

        ui.horizontal(|ui| {
            primitives::section_label(ui, "Providers", colors);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if self.settings_data.add.open {
                    "Close form"
                } else {
                    "+ Add provider"
                };
                let button = secondary_button(label).min_size(primitives::touch_min_size(ui));
                if ui.add(button).clicked() {
                    action = Some(ProviderAction::ToggleAdd);
                }
            });
        });
        hint(
            ui,
            "Providers you add belong to your account and work on every device. Rows \
             managed by the server are read-only here.",
            colors,
        );

        if self.settings_data.add.open {
            ui.add_space(space::P8);
            let pending = self.settings_data.create_pending.is_some();
            if add_provider_form(ui, &mut self.settings_data.add, colors, pending) {
                action = Some(ProviderAction::SubmitAdd);
            }
            ui.add_space(space::P8);
        }

        let providers = self.settings_data.providers.clone();
        match providers {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    hint(ui, "Loading providers", colors);
                });
            }
            Some(providers) if providers.is_empty() => {
                hint(
                    ui,
                    "No providers yet. Use \"+ Add provider\" to set one up.",
                    colors,
                );
            }
            Some(providers) => {
                for provider in &providers {
                    self.provider_card(ui, provider, colors, &mut action);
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
                    hint(ui, "Loading models", colors);
                });
            }
            Some(models) if models.is_empty() => {
                hint(
                    ui,
                    "No models reported yet. Add a provider with a key, or check the \
                     errors above.",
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

        if let Some(action) = action {
            self.apply_provider_action(action);
        }
    }

    /// Applies the one click this frame produced.
    ///
    /// A frame can click one control, so every card reports into one slot and
    /// the state change happens after the pass, never inside a closure that is
    /// already borrowing the row data.
    fn apply_provider_action(&mut self, action: ProviderAction) {
        match action {
            ProviderAction::ToggleAdd => {
                self.settings_data.add.open = !self.settings_data.add.open;
                if !self.settings_data.add.open {
                    self.settings_data.add.error = None;
                }
            }
            ProviderAction::SubmitAdd => self.submit_add_provider(),
            ProviderAction::ToggleEdit(id) => {
                if self.settings_data.edit.remove(&id).is_some() {
                    return;
                }
                let summary = self
                    .settings_data
                    .providers
                    .as_ref()
                    .and_then(|list| list.iter().find(|provider| provider.id == id))
                    .cloned();
                if let Some(summary) = summary {
                    self.settings_data.edit.insert(
                        id,
                        EditProviderForm {
                            name: summary.name,
                            base_url: summary.base_url.unwrap_or_default(),
                            api_key: String::new(),
                            error: None,
                        },
                    );
                }
            }
            ProviderAction::SaveEdit(id) => {
                let Some(form) = self.settings_data.edit.get(&id).cloned() else {
                    return;
                };
                if let Some(problem) = edit_form_problem(&form) {
                    if let Some(form) = self.settings_data.edit.get_mut(&id) {
                        form.error = Some(problem);
                    }
                    return;
                }
                let request = form.update_request();
                self.patch_provider(id, ProviderUpdate::Edit, request);
            }
            ProviderAction::ClearKey(id) => {
                self.patch_provider(
                    id,
                    ProviderUpdate::ClearKey,
                    EditProviderForm::clear_key_request(),
                );
            }
            ProviderAction::ToggleCredential(id) => {
                self.settings_data.clear_credential_confirm = None;
                if self.settings_data.credential.remove(&id).is_some() {
                    return;
                }
                self.settings_data
                    .credential
                    .insert(id, CredentialForm::default());
            }
            ProviderAction::SaveCredential(id) => {
                let Some(form) = self.settings_data.credential.get(&id).cloned() else {
                    return;
                };
                if form.api_key.trim().is_empty() && form.base_url.trim().is_empty() {
                    if let Some(form) = self.settings_data.credential.get_mut(&id) {
                        form.error = Some(
                            "Paste a key or a base URL override first. A blank key keeps the \
                             stored one."
                                .to_owned(),
                        );
                    }
                    return;
                }
                let request = form.request();
                let api = self.api.clone();
                let target = id.clone();
                if let Some(promise) =
                    task::spawn(
                        async move { api.put_provider_credentials(&target, &request).await },
                    )
                {
                    self.settings_data.credential_pending.insert(id, promise);
                } else {
                    self.toast_error("Async runtime unavailable");
                }
            }
            ProviderAction::ArmClearCredential(id) => {
                self.settings_data.clear_credential_confirm = Some(id);
            }
            ProviderAction::CancelClearCredential => {
                self.settings_data.clear_credential_confirm = None;
            }
            ProviderAction::ClearCredential(id) => {
                self.settings_data.clear_credential_confirm = None;
                let api = self.api.clone();
                let target = id.clone();
                if let Some(promise) =
                    task::spawn(async move { api.delete_provider_credentials(&target).await })
                {
                    self.settings_data
                        .credential_delete_pending
                        .insert(id, promise);
                } else {
                    self.toast_error("Async runtime unavailable");
                }
            }
            ProviderAction::Test(id) => {
                let api = self.api.clone();
                let target = id.clone();
                if let Some(promise) = task::spawn(async move { api.test_provider(&target).await })
                {
                    self.settings_data.test_results.remove(&id);
                    self.settings_data.test_pending.insert(id, promise);
                } else {
                    self.toast_error("Async runtime unavailable");
                }
            }
            ProviderAction::ArmDelete(id) => self.settings_data.delete_confirm = Some(id),
            ProviderAction::CancelDelete => self.settings_data.delete_confirm = None,
            ProviderAction::Delete(id) => {
                self.settings_data.delete_confirm = None;
                let api = self.api.clone();
                let target = id.clone();
                if let Some(promise) =
                    task::spawn(async move { api.delete_provider(&target).await })
                {
                    self.settings_data.delete_pending.insert(id, promise);
                } else {
                    self.toast_error("Async runtime unavailable");
                }
            }
        }
    }

    /// The display name for an id, for a toast that names what changed.
    fn provider_name(&self, id: &str) -> String {
        self.settings_data
            .providers
            .as_ref()
            .and_then(|list| list.iter().find(|provider| provider.id == id))
            .map_or_else(|| id.to_owned(), |provider| provider.name.clone())
    }

    /// Sends one `PATCH` for a save or an explicit key clear.
    fn patch_provider(&mut self, id: String, kind: ProviderUpdate, request: UpdateProviderRequest) {
        let api = self.api.clone();
        let target = id.clone();
        if let Some(promise) =
            task::spawn(async move { api.update_provider(&target, &request).await })
        {
            self.settings_data
                .update_pending
                .insert(id, (kind, promise));
        } else {
            self.toast_error("Async runtime unavailable");
        }
    }

    /// Validates the add form locally, then posts it.
    fn submit_add_provider(&mut self) {
        if let Some(problem) = add_form_problem(&self.settings_data.add) {
            self.settings_data.add.error = Some(problem);
            return;
        }
        self.settings_data.add.error = None;
        let request = self.settings_data.add.request();
        let api = self.api.clone();
        if let Some(promise) = task::spawn(async move { api.create_provider(&request).await }) {
            self.settings_data.create_pending = Some(promise);
        } else {
            self.toast_error("Async runtime unavailable");
        }
    }

    fn provider_card(
        &mut self,
        ui: &mut Ui,
        provider: &ProviderSummary,
        colors: &Colors,
        action: &mut Option<ProviderAction>,
    ) {
        let id = provider.id.as_str();
        let editable = provider.source == ProviderSource::User;
        let test_pending = self.settings_data.test_pending.contains_key(id);
        let update_pending = self.settings_data.update_pending.contains_key(id);
        let delete_pending = self.settings_data.delete_pending.contains_key(id);
        let credential_pending = self.settings_data.credential_pending.contains_key(id);
        let credential_delete_pending = self
            .settings_data
            .credential_delete_pending
            .contains_key(id);
        let credential_armed = self.settings_data.clear_credential_confirm.as_deref() == Some(id);
        let mut form = self.settings_data.edit.get(id).cloned();
        let mut credential = self.settings_data.credential.get(id).cloned();

        Frame::new()
            .fill(colors.bg_panel)
            .stroke(egui::Stroke::new(1.0, colors.border))
            .corner_radius(4)
            .inner_margin(theme::margin(space::P12))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(&provider.name)
                            .monospace()
                            .strong()
                            .color(colors.text),
                    );
                    ui.label(
                        RichText::new(&provider.id)
                            .small()
                            .monospace()
                            .color(colors.text_muted),
                    );
                    primitives::chip(ui, api_word(provider.api), colors.text, colors.bg_raised);
                    source_chip(ui, provider.source, colors);
                    if provider.configured {
                        primitives::chip(ui, "CONFIGURED", colors.accent, colors.bg_raised);
                    } else {
                        primitives::chip(ui, "NOT CONFIGURED", colors.warning, colors.bg_raised);
                    }
                });
                match &provider.base_url {
                    Some(url) => {
                        ui.label(
                            RichText::new(format!("base URL {url}"))
                                .small()
                                .monospace()
                                .color(colors.text_muted),
                        );
                    }
                    // A user row is required to have a base URL at create time;
                    // if one is missing, say so rather than borrowing the
                    // preset's default, which a user row does not have.
                    None if editable => hint(ui, "no base URL set", colors),
                    None => hint(ui, "uses the preset's default base URL", colors),
                }

                // An empty list with no explanation reads as "this provider
                // has no models"; nearly always it is a wrong base URL or a
                // rejected key, so the error is shown instead of a count. A
                // failed listing is never "0 models".
                match &provider.error {
                    Some(error) => {
                        ui.add_space(space::P4);
                        error_banner(ui, colors, &format!("Could not list models: {error}"));
                    }
                    None => {
                        ui.label(
                            RichText::new(format!("{} models", provider.models.len()))
                                .small()
                                .color(colors.text_muted),
                        );
                    }
                }

                match provider.source {
                    ProviderSource::User => {}
                    ProviderSource::Config => hint(
                        ui,
                        "This row comes from the server's OpenCode config. You cannot rename or \
                         delete it here, but its key is yours to set.",
                        colors,
                    ),
                    ProviderSource::Environment => hint(
                        ui,
                        "This row comes from the server's environment. You cannot rename or \
                         delete it here, but its key is yours to set.",
                        colors,
                    ),
                }

                if let Some(result) = self.settings_data.test_results.get(id) {
                    ui.add_space(space::P4);
                    match result {
                        ProviderTest::Ok { models } => primitives::dot(
                            ui,
                            colors.success,
                            &format!("test ok · {models} models"),
                            colors,
                        ),
                        ProviderTest::Failed { error } => {
                            error_banner(ui, colors, &format!("Test failed: {error}"));
                        }
                    }
                }

                if self.settings_data.delete_confirm.as_deref() == Some(id) {
                    hint(
                        ui,
                        "Delete this provider and the key stored with it? A server-managed \
                         provider with the same id stays.",
                        colors,
                    );
                }

                ui.add_space(space::P8);
                ui.horizontal_wrapped(|ui| {
                    let floor = primitives::touch_min_size(ui);
                    let test_label = if test_pending {
                        "Testing…"
                    } else {
                        "Test connection"
                    };
                    if ui
                        .add(secondary_button(test_label).min_size(floor))
                        .clicked()
                        && !test_pending
                    {
                        *action = Some(ProviderAction::Test(provider.id.clone()));
                    }

                    if editable {
                        if form.is_none()
                            && ui.add(secondary_button("Edit").min_size(floor)).clicked()
                        {
                            *action = Some(ProviderAction::ToggleEdit(provider.id.clone()));
                        }
                        if self.settings_data.delete_confirm.as_deref() == Some(id) {
                            if ui
                                .add(danger_button("Confirm delete", colors).min_size(floor))
                                .clicked()
                            {
                                *action = Some(ProviderAction::Delete(provider.id.clone()));
                            }
                            if ui.add(secondary_button("Cancel").min_size(floor)).clicked() {
                                *action = Some(ProviderAction::CancelDelete);
                            }
                        } else if ui
                            .add(danger_button("Delete", colors).min_size(floor))
                            .clicked()
                        {
                            *action = Some(ProviderAction::ArmDelete(provider.id.clone()));
                        }
                    } else {
                        let label = if credential.is_some() {
                            "Close"
                        } else {
                            "Set key"
                        };
                        if ui.add(secondary_button(label).min_size(floor)).clicked() {
                            *action = Some(ProviderAction::ToggleCredential(provider.id.clone()));
                        }
                    }
                    if test_pending
                        || update_pending
                        || delete_pending
                        || credential_pending
                        || credential_delete_pending
                    {
                        ui.spinner();
                    }
                });

                if let Some(edit) = form.as_mut() {
                    ui.add_space(space::P8);
                    match edit_provider_form(ui, edit, colors, update_pending) {
                        Some(EditFormAction::Save) => {
                            *action = Some(ProviderAction::SaveEdit(provider.id.clone()));
                        }
                        Some(EditFormAction::Cancel) => {
                            *action = Some(ProviderAction::ToggleEdit(provider.id.clone()));
                        }
                        Some(EditFormAction::ClearKey) => {
                            *action = Some(ProviderAction::ClearKey(provider.id.clone()));
                        }
                        None => {}
                    }
                }

                if let Some(credential) = credential.as_mut() {
                    ui.add_space(space::P8);
                    let pending = credential_pending || credential_delete_pending;
                    match credential_form_ui(ui, credential, colors, pending, credential_armed) {
                        Some(CredentialFormAction::Save) => {
                            *action = Some(ProviderAction::SaveCredential(provider.id.clone()));
                        }
                        Some(CredentialFormAction::Cancel) => {
                            *action = Some(ProviderAction::ToggleCredential(provider.id.clone()));
                        }
                        Some(CredentialFormAction::ArmClear) => {
                            *action = Some(ProviderAction::ArmClearCredential(provider.id.clone()));
                        }
                        Some(CredentialFormAction::CancelClear) => {
                            *action = Some(ProviderAction::CancelClearCredential);
                        }
                        Some(CredentialFormAction::Clear) => {
                            *action = Some(ProviderAction::ClearCredential(provider.id.clone()));
                        }
                        None => {}
                    }
                }
            });
        ui.add_space(space::P8);

        if let Some(form) = form {
            self.settings_data.edit.insert(provider.id.clone(), form);
        }
        if let Some(credential) = credential {
            self.settings_data
                .credential
                .insert(provider.id.clone(), credential);
        }
    }
}

/// What one Providers frame asked for.
///
/// One slot per frame: only one control can be clicked in a pass, so the card
/// reports a single intent and [`ClientApp::apply_provider_action`] applies it
/// after the draw, when no row data is borrowed.
#[derive(Debug, Clone)]
enum ProviderAction {
    /// Open or close the add form.
    ToggleAdd,
    /// Validate and post the add form.
    SubmitAdd,
    /// Open or close one row's edit form.
    ToggleEdit(String),
    /// Save one row's edit form.
    SaveEdit(String),
    /// Clear one row's stored key now.
    ClearKey(String),
    /// Open or close one server-managed row's "Set key" form.
    ToggleCredential(String),
    /// Save one server-managed row's key or base-URL override.
    SaveCredential(String),
    /// Ask before clearing one server-managed row's stored key.
    ArmClearCredential(String),
    /// Withdraw the clear confirmation.
    CancelClearCredential,
    /// Clear one server-managed row's stored key and override.
    ClearCredential(String),
    /// Test one row's endpoint.
    Test(String),
    /// Ask before deleting one row.
    ArmDelete(String),
    /// Withdraw the delete confirmation.
    CancelDelete,
    /// Delete one row and its key.
    Delete(String),
}

/// Which button of the edit form was pressed.
enum EditFormAction {
    /// Apply the field values.
    Save,
    /// Close without saving.
    Cancel,
    /// Remove the stored key now.
    ClearKey,
}

/// Which button of a server row's "Set key" form was pressed.
enum CredentialFormAction {
    /// Send the key and/or base-URL override.
    Save,
    /// Close without saving.
    Cancel,
    /// Ask before removing the stored key.
    ArmClear,
    /// Withdraw the clear confirmation.
    CancelClear,
    /// Remove the stored key and override now.
    Clear,
}

/// The add-provider form. Returns whether "Add provider" was pressed.
fn add_provider_form(
    ui: &mut Ui,
    form: &mut AddProviderForm,
    colors: &Colors,
    pending: bool,
) -> bool {
    let mut submit = false;
    Frame::new()
        .fill(colors.bg_panel)
        .stroke(egui::Stroke::new(1.0, colors.border))
        .corner_radius(4)
        .inner_margin(theme::margin(space::P12))
        .show(ui, |ui| {
            primitives::section_label(ui, "Add provider", colors);
            field_label(ui, "Provider id", colors);
            ui.add(text_field(ui, &mut form.id, "local-llama"));
            hint(
                ui,
                "Lower-case letters, digits, dots, dashes and underscores; up to 48 \
                 characters. This is the id sessions refer to.",
                colors,
            );

            ui.add_space(space::P4);
            field_label(ui, "Display name", colors);
            ui.add(text_field(ui, &mut form.name, "Local llama"));

            ui.add_space(space::P4);
            field_label(ui, "Protocol", colors);
            ui.horizontal(|ui| protocol_choice(ui, &mut form.api, colors));
            hint(
                ui,
                "openai covers OpenAI, OpenRouter, Groq, DeepSeek, Ollama, LM Studio and \
                 vLLM.",
                colors,
            );

            ui.add_space(space::P4);
            field_label(ui, "Base URL", colors);
            ui.add(text_field(
                ui,
                &mut form.base_url,
                "http://127.0.0.1:11434/v1",
            ));
            hint(
                ui,
                "For example http://127.0.0.1:11434/v1 (Ollama), \
                 http://127.0.0.1:1234/v1 (LM Studio) or http://localhost:8000/v1 (vLLM).",
                colors,
            );

            ui.add_space(space::P4);
            field_label(ui, "API key (optional)", colors);
            ui.add(
                text_field(ui, &mut form.api_key, "not needed for local endpoints").password(true),
            );
            hint(
                ui,
                "Stored encrypted on the server and never shown again. Local endpoints \
                 such as Ollama need no key.",
                colors,
            );

            if let Some(error) = &form.error {
                ui.add_space(space::P4);
                error_banner(ui, colors, error);
            }

            ui.add_space(space::P8);
            ui.horizontal(|ui| {
                let floor = primitives::touch_min_size(ui);
                if ui
                    .add_enabled(
                        !pending,
                        primary_button("Add provider", colors).min_size(floor),
                    )
                    .clicked()
                {
                    submit = true;
                }
                if pending {
                    ui.spinner();
                    hint(ui, "Adding…", colors);
                }
            });
        });
    submit
}

/// The edit form for one user provider. Returns the pressed button, if any.
fn edit_provider_form(
    ui: &mut Ui,
    form: &mut EditProviderForm,
    colors: &Colors,
    pending: bool,
) -> Option<EditFormAction> {
    let mut action = None;
    Frame::new()
        .fill(colors.bg_muted)
        .corner_radius(theme::radius::CONTROL)
        .inner_margin(theme::margin(space::P8))
        .show(ui, |ui| {
            primitives::section_label(ui, "Edit provider", colors);

            field_label(ui, "Display name", colors);
            ui.add(text_field(ui, &mut form.name, "Display name"));

            ui.add_space(space::P4);
            field_label(ui, "Base URL", colors);
            ui.add(text_field(
                ui,
                &mut form.base_url,
                "http://127.0.0.1:11434/v1",
            ));

            ui.add_space(space::P4);
            field_label(ui, "API key", colors);
            ui.add(
                text_field(ui, &mut form.api_key, "leave blank to keep the stored key")
                    .password(true),
            );
            hint(
                ui,
                if form.api_key.trim().is_empty() {
                    "Leave blank to keep the stored key. The stored key is never shown."
                } else {
                    "Saving replaces the stored key with this one."
                },
                colors,
            );

            if let Some(error) = &form.error {
                ui.add_space(space::P4);
                error_banner(ui, colors, error);
            }

            ui.add_space(space::P8);
            ui.horizontal_wrapped(|ui| {
                let floor = primitives::touch_min_size(ui);
                if ui
                    .add_enabled(!pending, primary_button("Save", colors).min_size(floor))
                    .clicked()
                {
                    action = Some(EditFormAction::Save);
                }
                if ui.add(secondary_button("Cancel").min_size(floor)).clicked() {
                    action = Some(EditFormAction::Cancel);
                }
                if ui
                    .add_enabled(!pending, danger_button("Clear key", colors).min_size(floor))
                    .clicked()
                {
                    action = Some(EditFormAction::ClearKey);
                }
                if pending {
                    ui.spinner();
                }
            });
            hint(
                ui,
                "Clear key removes the stored key right away; the provider stays.",
                colors,
            );
        });
    action
}

/// The inline "Set key" form for a server-managed row.
///
/// The key and the base-URL override are per user; the row's name and existence
/// are the server's. A blank key keeps the stored one — only the explicit clear
/// action removes it, and it says so both before and after the confirmation.
fn credential_form_ui(
    ui: &mut Ui,
    form: &mut CredentialForm,
    colors: &Colors,
    pending: bool,
    armed: bool,
) -> Option<CredentialFormAction> {
    let mut action = None;
    Frame::new()
        .fill(colors.bg_muted)
        .corner_radius(theme::radius::CONTROL)
        .inner_margin(theme::margin(space::P8))
        .show(ui, |ui| {
            primitives::section_label(ui, "Your key for this provider", colors);

            field_label(ui, "API key", colors);
            ui.add(
                text_field(ui, &mut form.api_key, "paste the key for this provider").password(true),
            );
            hint(
                ui,
                "Stored encrypted for your account and never shown again. A blank key keeps \
                 the stored one; only Clear stored key removes it.",
                colors,
            );

            ui.add_space(space::P4);
            field_label(ui, "Base URL override", colors);
            ui.add(text_field(
                ui,
                &mut form.base_url,
                "optional, e.g. http://gpu-box:11434/v1",
            ));
            hint(
                ui,
                "Optional. Used instead of the address the server would otherwise use for you.",
                colors,
            );

            if let Some(error) = &form.error {
                ui.add_space(space::P4);
                error_banner(ui, colors, error);
            }

            if armed {
                ui.add_space(space::P4);
                hint(
                    ui,
                    "Clear the key stored for your account and any base URL override? A key the \
                     server's own environment provides stays.",
                    colors,
                );
            }

            ui.add_space(space::P8);
            ui.horizontal_wrapped(|ui| {
                let floor = primitives::touch_min_size(ui);
                if ui
                    .add_enabled(!pending, primary_button("Save key", colors).min_size(floor))
                    .clicked()
                {
                    action = Some(CredentialFormAction::Save);
                }
                if ui.add(secondary_button("Cancel").min_size(floor)).clicked() {
                    action = Some(CredentialFormAction::Cancel);
                }
                if armed {
                    if ui
                        .add(danger_button("Confirm clear", colors).min_size(floor))
                        .clicked()
                    {
                        action = Some(CredentialFormAction::Clear);
                    }
                    if ui
                        .add(secondary_button("Keep key").min_size(floor))
                        .clicked()
                    {
                        action = Some(CredentialFormAction::CancelClear);
                    }
                } else if ui
                    .add_enabled(
                        !pending,
                        danger_button("Clear stored key", colors).min_size(floor),
                    )
                    .clicked()
                {
                    action = Some(CredentialFormAction::ArmClear);
                }
                if pending {
                    ui.spinner();
                }
            });
        });
    action
}

/// A two-choice wire-protocol control.
fn protocol_choice(ui: &mut Ui, api: &mut ProviderApi, colors: &Colors) {
    for candidate in [ProviderApi::Openai, ProviderApi::Anthropic] {
        let selected = *api == candidate;
        let button = egui::Button::new(
            RichText::new(api_name(candidate))
                .monospace()
                .color(if selected {
                    colors.accent_on
                } else {
                    colors.text
                }),
        )
        .fill(if selected {
            colors.accent
        } else {
            colors.bg_raised
        })
        .stroke(egui::Stroke::new(1.0, colors.border))
        .corner_radius(3)
        // Width only: the class's `interact_size` keeps the 44 px phone floor.
        .min_size(egui::vec2(132.0, 0.0));
        if ui.add(button).clicked() {
            *api = candidate;
        }
    }
}

/// A monospace text field that meets the phone floor at phone width.
fn text_field<'a>(ui: &Ui, value: &'a mut String, hint: &str) -> TextEdit<'a> {
    TextEdit::singleline(value)
        .desired_width(f32::INFINITY)
        .font(TextStyle::Monospace)
        .hint_text(hint)
        .min_size(primitives::touch_min_size(ui))
}

/// A small sentence-case label above a field.
fn field_label(ui: &mut Ui, text: &str, colors: &Colors) {
    ui.label(RichText::new(text).small().color(colors.text_muted));
}

/// The wire protocol, or an honest admission that the server did not say.
fn api_word(api: Option<ProviderApi>) -> &'static str {
    match api {
        Some(api) => api_name(api),
        None => "protocol not reported",
    }
}

/// Where a row came from, in the words the user reads.
fn source_word(source: ProviderSource) -> &'static str {
    match source {
        ProviderSource::User => "your provider",
        ProviderSource::Config => "server config",
        ProviderSource::Environment => "environment",
    }
}

/// The source chip: accent for the user's own row, muted for server-managed.
fn source_chip(ui: &mut Ui, source: ProviderSource, colors: &Colors) {
    match source {
        ProviderSource::User => {
            primitives::chip(ui, source_word(source), colors.accent, colors.accent_tint);
        }
        ProviderSource::Config | ProviderSource::Environment => {
            primitives::chip(ui, source_word(source), colors.text_muted, colors.bg_raised);
        }
    }
}

/// Whether `id` matches the server's provider-id rule.
///
/// `^[a-z0-9][a-z0-9._-]{0,47}$`. Checked here so the obvious mistake never
/// leaves the client; the server stays the authority and its refusal is shown
/// verbatim.
fn provider_id_valid(id: &str) -> bool {
    let mut chars = id.chars();
    match chars.next() {
        Some(first) if first.is_ascii_lowercase() || first.is_ascii_digit() => {}
        _ => return false,
    }
    id.chars().count() <= 48
        && chars.all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || matches!(character, '.' | '_' | '-')
        })
}

/// The first local problem with the add form, in reading order.
fn add_form_problem(form: &AddProviderForm) -> Option<String> {
    if !provider_id_valid(form.id.trim()) {
        return Some(
            "Provider id must start with a lower-case letter or digit and use only \
             lower-case letters, digits, dots, underscores or dashes (48 characters at \
             most)."
                .to_owned(),
        );
    }
    if form.name.trim().is_empty() {
        return Some("Give the provider a display name.".to_owned());
    }
    if form.base_url.trim().is_empty() {
        return Some("Enter the base URL, for example http://127.0.0.1:11434/v1.".to_owned());
    }
    None
}

/// The first local problem with an edit form.
fn edit_form_problem(form: &EditProviderForm) -> Option<String> {
    if form.name.trim().is_empty() {
        return Some("Give the provider a display name.".to_owned());
    }
    if form.base_url.trim().is_empty() {
        return Some("Enter the base URL, for example http://127.0.0.1:11434/v1.".to_owned());
    }
    None
}

impl ClientApp {
    /// This device's executor role.
    ///
    /// Only the desktop build can run the agent loop, so the web build says so
    /// instead of offering a switch that could not work.
    fn settings_executor_ui(&mut self, ui: &mut Ui, colors: &Colors) {
        primitives::section_label(ui, "Run sessions on this device", colors);

        #[cfg(target_arch = "wasm32")]
        {
            hint(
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
            hint(
                ui,
                "The server assigns sessions; this device never claims them itself. \
                 Provider keys are fetched per turn and kept in memory only.",
                colors,
            );

            ui.add_space(space::P8);
            match self.executor.as_ref().map(|handle| handle.snapshot()) {
                Some(snapshot) if snapshot.registered => {
                    primitives::dot(
                        ui,
                        colors.success,
                        &format!("registered · {} running", snapshot.running.len()),
                        colors,
                    );
                }
                Some(snapshot) => {
                    let reason = snapshot.error.unwrap_or_else(|| "registering…".to_owned());
                    primitives::dot(ui, colors.warning, &reason, colors);
                }
                None => primitives::dot(ui, colors.text_faint, "off", colors),
            }

            ui.add_space(space::P8);
            primitives::section_label(ui, "Detected runtime", colors);
            hint(
                ui,
                &crate::executor::control::probe_runtime().join(", "),
                colors,
            );

            if self.api.token.is_empty() {
                ui.add_space(space::P8);
                error_banner(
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
        hint(ui, self.persisted.theme.palette_name(), colors);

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
        hint(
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
        notice_banner(
            ui,
            colors,
            "OpenCode config note: project appearance, agents, MCP, and LSP are edited server-side in the OpenCode-compatible config. This phase keeps client-side theme and type overrides local to the device.",
        );

        ui.add_space(space::P12);
        ui.separator();
        ui.add_space(space::P4);
        primitives::brand_strip(ui, colors);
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
            if ui.add(primary_button("Save & reconnect", colors)).clicked() {
                if self.persisted.device_name.trim().is_empty() {
                    self.persisted.device_name = crate::platform::default_device_name();
                }
                self.login.device_name = self.persisted.device_name.clone();
                self.submit_token();
            }
            if ui.button("Test connection").clicked() {
                self.check_health();
            }
            if ui.add(danger_button("Sign out", colors)).clicked() {
                self.logout();
            }
        });
        if let Some(error) = &self.login.error {
            ui.add_space(space::P8);
            error_banner(ui, colors, error);
        }

        ui.add_space(space::P12);
        ui.separator();
        ui.add_space(space::P4);
        primitives::section_label(ui, "Storage", colors);
        hint(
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

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use poll_promise::Promise;

    use super::*;
    use crate::{
        api::Api,
        state::Dialog,
        test_server::{Received, Reply, TestServer},
        ui::{
            fixtures,
            test_harness::{Capture, Harness},
        },
    };

    /// A provider summary as the server would send it for the fixture's user row.
    const USER_ROW: &str = r#"{"id":"local-llama","name":"Local llama","configured":true,"source":"user","api":"openai","base_url":"http://127.0.0.1:11434/v1","models":[]}"#;

    /// The fixture's app pointed at `server`, so its provider calls reach it.
    fn provider_app(server: &TestServer) -> ClientApp {
        let mut app = fixtures::provider_settings().app();
        app.api = Api::new(server.base(), "test-token");
        app
    }

    /// Answers every request the provider screens make, with `reply` deciding.
    fn serve(reply: impl Fn(&Received) -> Reply + Send + 'static) -> TestServer {
        TestServer::start(reply)
    }

    /// Waits until `ready` is true, or fails after five seconds.
    fn spin_until(case: &str, mut ready: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !ready() {
            assert!(
                Instant::now() < deadline,
                "{case}: the request did not settle"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Waits for a promise slot to settle.
    ///
    /// It does not take the value: the effect has to run through
    /// `poll_settings`, which is the production seam that turns a finished
    /// request into state and starts the reload.
    fn wait_ready<T: Send + 'static>(case: &str, slot: &Option<Promise<T>>) {
        spin_until(case, || {
            slot.as_ref()
                .is_some_and(|promise| promise.poll().is_ready())
        });
    }

    /// Applies one settled promise pass and waits for the reload it asked for.
    ///
    /// `poll_settings` is the production seam that turns a finished request
    /// into state, and it is also what starts `load_providers`; driving it here
    /// rather than hand-writing the effects keeps the test on the shipped path.
    fn poll_and_reload(app: &mut ClientApp, case: &str) {
        let ctx = egui::Context::default();
        app.poll_settings(&ctx);
        assert!(
            app.settings_data.providers_pending.is_some(),
            "{case}: the list must reload after a successful write"
        );
        wait_ready(case, &app.settings_data.providers_pending);
        app.poll_settings(&ctx);
        assert!(
            app.settings_data.providers_pending.is_none(),
            "{case}: the reloaded list must land in state"
        );
    }

    /// Renders Settings on Providers at `size`.
    fn render_settings(app: &mut ClientApp, size: egui::Vec2, theme: ThemeChoice) -> Capture {
        app.router.go(Screen::Settings);
        if app.settings_data.models.is_none() {
            app.settings_data.models = Some(Vec::new());
        }
        Harness::new(size, theme).settle(|ui| app.frame_ui(ui))
    }

    /// How many nodes in the frame carry exactly `label`.
    fn nodes_named(capture: &Capture, label: &str) -> usize {
        capture.tree.as_ref().map_or(0, |tree| {
            tree.nodes
                .iter()
                .filter(|(_, node)| node.label() == Some(label))
                .count()
        })
    }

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

    /// The list says where each row came from, and how its model listing went.
    ///
    /// The config row's listing failed, so its error is what the frame paints;
    /// "0 models" over that failure would be the dishonest reading the source
    /// field exists to prevent.
    #[test]
    fn the_provider_list_names_all_three_sources() {
        let mut app = fixtures::provider_settings().app();
        let capture = render_settings(&mut app, egui::vec2(1440.0, 900.0), ThemeChoice::Dark);

        capture.assert_drew(
            "provider list",
            20,
            &[
                "Local llama",
                "local-llama",
                "your provider",
                "server config",
                "environment",
                "openai",
                "anthropic",
                "base URL http://127.0.0.1:11434/v1",
                "1 models",
                "401 Unauthorized: invalid x-api-key",
                "CONFIGURED",
                "OpenCode config",
                "server's environment",
                "+ Add provider",
            ],
        );
        assert!(
            !capture.texts.iter().any(|text| text.contains("0 models")),
            "a failed listing must never read as 0 models: {:?}",
            capture.texts
        );
        // Only the user's row is editable or deletable. Server-managed rows say
        // why in words; they get no button that could not work.
        assert_eq!(nodes_named(&capture, "Edit"), 1, "one Edit button");
        assert_eq!(nodes_named(&capture, "Delete"), 1, "one Delete button");
        assert_eq!(
            nodes_named(&capture, "Set key"),
            2,
            "both server-managed rows offer their per-user key"
        );
        assert_eq!(
            nodes_named(&capture, "Test connection"),
            3,
            "testing is a read-only action and is offered on every row"
        );
    }

    /// The panel draws at both sizes in both themes, and nothing below the
    /// fold changes its story.
    #[test]
    fn the_providers_panel_draws_at_phone_and_desktop_in_both_themes() {
        for (width, height) in [(1440.0, 900.0), (390.0, 844.0)] {
            for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
                let mut app = fixtures::provider_settings().app();
                let capture = render_settings(&mut app, egui::vec2(width, height), theme);
                let case = format!("providers {width}×{height} {theme:?}");

                // Both rows that fit above the phone fold paint their source;
                // the desktop frame is tall enough for the whole list.
                capture.assert_drew(
                    &case,
                    10,
                    &["your provider", "server config", "+ Add provider"],
                );
                if width > 640.0 {
                    capture.assert_drew(
                        &case,
                        10,
                        &[
                            "environment",
                            "401 Unauthorized: invalid x-api-key",
                            "server's environment",
                        ],
                    );
                } else {
                    // The config row is partly visible at 390 px: its header
                    // and source chip are on screen even though its error and
                    // the third row are not.
                    assert!(
                        capture.texts.iter().any(|text| text == "server config"),
                        "{case}: the second row's source must be painted: {:?}",
                        capture.texts
                    );
                }
                assert!(
                    !capture.texts.iter().any(|text| text.contains("0 models")),
                    "{case}: a failed listing must never read as 0 models: {:?}",
                    capture.texts
                );
            }
        }
    }

    /// Adding posts the exact body once and then reloads the list.
    #[test]
    fn adding_a_provider_posts_the_exact_body_once_and_reloads() {
        let _ = crate::task::init();
        let server = serve(
            |request| match (request.method.as_str(), request.path.as_str()) {
                ("POST", "/api/v1/providers") => Reply::json(201, USER_ROW),
                ("GET", "/api/v1/providers") => Reply::json(200, r#"{"items":[]}"#),
                ("GET", "/api/v1/models") => Reply::json(200, r#"{"items":[]}"#),
                _ => Reply::json(404, r#"{"code":"not_found","message":"unexpected"}"#),
            },
        );
        let mut app = provider_app(&server);
        app.settings_data.providers = Some(Vec::new());
        app.settings_data.add.open = true;
        app.settings_data.add.id = "local-llama".to_owned();
        app.settings_data.add.name = "Local llama".to_owned();
        app.settings_data.add.api = ProviderApi::Openai;
        app.settings_data.add.base_url = "http://127.0.0.1:11434/v1".to_owned();
        app.settings_data.add.api_key = "sk-local".to_owned();

        app.submit_add_provider();
        wait_ready("create", &app.settings_data.create_pending);
        poll_and_reload(&mut app, "create");

        let requests = server.received();
        let posts: Vec<&Received> = requests
            .iter()
            .filter(|request| request.method == "POST")
            .collect();
        assert_eq!(posts.len(), 1, "one POST, not a retry: {requests:#?}");
        assert_eq!(posts[0].path, "/api/v1/providers");
        assert_eq!(
            posts[0].json(),
            serde_json::json!({
                "id": "local-llama",
                "name": "Local llama",
                "api": "openai",
                "base_url": "http://127.0.0.1:11434/v1",
                "api_key": "sk-local",
            }),
            "the create body is the contract's field set, exactly once"
        );
        assert_eq!(
            server.count("GET", "/api/v1/providers"),
            1,
            "a successful add reloads the list: {requests:#?}"
        );
        assert!(
            !app.settings_data.add.open,
            "a successful add closes the form"
        );
        assert!(
            app.settings_data.add.id.is_empty(),
            "a successful add clears the form"
        );
        assert_eq!(
            app.settings_data.providers.as_deref(),
            Some(&[][..]),
            "the list is the one the reload returned"
        );
    }

    /// A local endpoint (Ollama) sends no key field at all, and is still
    /// `configured` when the server says so: the base URL is the configuration.
    #[test]
    fn a_keyless_form_sends_no_api_key_field_and_is_configured() {
        let form = AddProviderForm {
            id: "ollama".to_owned(),
            name: "Ollama".to_owned(),
            base_url: "http://127.0.0.1:11434/v1".to_owned(),
            ..Default::default()
        };
        let json = serde_json::to_value(form.request()).expect("the request serialises");
        assert!(
            json.get("api_key").is_none(),
            "a keyless create must omit the field, not send null: {json}"
        );

        // The row the server returns is configured because of the base URL.
        let summary: ProviderSummary = serde_json::from_str(USER_ROW).expect("a summary");
        assert!(
            summary.configured,
            "a keyless provider with a base URL is configured"
        );
    }

    /// The server's id rule is enforced before a request leaves the client.
    #[test]
    fn an_invalid_id_is_refused_locally_and_sends_nothing() {
        let _ = crate::task::init();
        let server = serve(|_| Reply::json(200, "{}"));
        let mut app = provider_app(&server);
        app.settings_data.providers = Some(Vec::new());
        app.settings_data.add.open = true;
        app.settings_data.add.name = "Local llama".to_owned();
        app.settings_data.add.base_url = "http://127.0.0.1:11434/v1".to_owned();

        for (index, id) in ["Local Llama", "local llama", "-local"].iter().enumerate() {
            app.settings_data.add.id = (*id).to_owned();
            app.submit_add_provider();
            let error = app
                .settings_data
                .add
                .error
                .as_deref()
                .unwrap_or_else(|| panic!("{id:?} must be refused with a reason"));
            assert!(
                error.starts_with("Provider id must"),
                "{id:?}: the reason names the id rule: {error:?}"
            );
            assert!(
                app.settings_data.create_pending.is_none(),
                "{id:?}: a local refusal must not start a request"
            );
            assert!(
                server.received().is_empty(),
                "{index}: a local refusal must send nothing"
            );
        }

        // A missing name and a missing base URL are caught the same way.
        for (id, name, base_url) in [("local", "", "http://x"), ("local", "Local", "  ")] {
            app.settings_data.add.id = id.to_owned();
            app.settings_data.add.name = name.to_owned();
            app.settings_data.add.base_url = base_url.to_owned();
            app.submit_add_provider();
            assert!(
                app.settings_data.add.error.is_some(),
                "{id:?}/{name:?}/{base_url:?} must be refused"
            );
            assert!(server.received().is_empty(), "still nothing on the wire");
        }
    }

    /// The id pattern is the contract's `^[a-z0-9][a-z0-9._-]{0,47}$`.
    #[test]
    fn the_provider_id_pattern_matches_the_contract() {
        for valid in ["a", "0", "ollama", "local.llama_2", "a-b.c_d"] {
            assert!(provider_id_valid(valid), "{valid:?} must be accepted");
        }
        let too_long = "a".repeat(49);
        for invalid in [
            "", "A", "-a", ".a", "_a", "a b", "a/b", "ollama!", &too_long,
        ] {
            assert!(!provider_id_valid(invalid), "{invalid:?} must be refused");
        }
    }

    /// The server's own 400/409 sentence is shown verbatim and the form stays.
    #[test]
    fn a_rejected_provider_shows_the_servers_message_verbatim() {
        let _ = crate::task::init();
        let message = "a provider with id `local-llama` already exists";
        let server = serve(move |request| match request.path.as_str() {
            "/api/v1/providers" => Reply::json(
                409,
                format!(r#"{{"code":"conflict","message":"{message}"}}"#),
            ),
            _ => Reply::json(404, r#"{"code":"not_found","message":"unexpected"}"#),
        });
        let mut app = provider_app(&server);
        app.settings_data.providers = Some(Vec::new());
        app.settings_data.add.open = true;
        app.settings_data.add.id = "local-llama".to_owned();
        app.settings_data.add.name = "Local llama".to_owned();
        app.settings_data.add.base_url = "http://127.0.0.1:11434/v1".to_owned();

        app.submit_add_provider();
        wait_ready("rejected create", &app.settings_data.create_pending);
        let ctx = egui::Context::default();
        app.poll_settings(&ctx);

        assert_eq!(
            app.settings_data.add.error.as_deref(),
            Some(message),
            "the server's message is shown as sent"
        );
        assert!(app.settings_data.add.open, "a refusal leaves the form open");
        assert_eq!(
            app.settings_data.add.id, "local-llama",
            "the typed id survives the refusal"
        );
        assert_eq!(
            server.count("POST", "/api/v1/providers"),
            1,
            "a refusal is not retried"
        );
        assert_eq!(
            server.count("GET", "/api/v1/providers"),
            0,
            "a refused create does not reload"
        );
    }

    /// An untouched key is absent from the PATCH, so the server keeps it.
    #[test]
    fn an_untouched_key_is_omitted_from_the_update_body() {
        let _ = crate::task::init();
        let server = serve(|request| match request.path.as_str() {
            "/api/v1/providers/local-llama" => Reply::json(200, USER_ROW),
            "/api/v1/providers" => Reply::json(200, r#"{"items":[]}"#),
            "/api/v1/models" => Reply::json(200, r#"{"items":[]}"#),
            _ => Reply::json(404, r#"{"code":"not_found","message":"unexpected"}"#),
        });
        let mut app = provider_app(&server);
        app.settings_data.edit.insert(
            "local-llama".to_owned(),
            EditProviderForm {
                name: "Local llama".to_owned(),
                base_url: "http://127.0.0.1:4096/v1".to_owned(),
                // Whitespace only: the field was never really touched.
                api_key: "   ".to_owned(),
                error: None,
            },
        );

        app.apply_provider_action(ProviderAction::SaveEdit("local-llama".to_owned()));
        spin_until("save", || {
            app.settings_data
                .update_pending
                .get("local-llama")
                .is_some_and(|(_, promise)| promise.poll().is_ready())
        });

        // The wire first: the body is what the server would act on.
        let patch = server
            .received()
            .into_iter()
            .find(|request| request.method == "PATCH")
            .expect("one PATCH");
        assert_eq!(patch.path, "/api/v1/providers/local-llama");
        let body = patch.json();
        assert!(
            body.get("api_key").is_none(),
            "an untouched key must not be sent at all, or the server would \
             overwrite the stored one: {body}"
        );
        assert_eq!(body["name"], "Local llama");
        assert_eq!(body["base_url"], "http://127.0.0.1:4096/v1");

        poll_and_reload(&mut app, "save");
        assert!(
            !app.settings_data.edit.contains_key("local-llama"),
            "a saved form closes"
        );
    }

    /// The explicit "Clear key" action sends `api_key: ""` and nothing else.
    #[test]
    fn clearing_a_key_patches_an_empty_api_key() {
        let _ = crate::task::init();
        let server = serve(|request| match request.path.as_str() {
            "/api/v1/providers/local-llama" => Reply::json(200, USER_ROW),
            "/api/v1/providers" => Reply::json(200, r#"{"items":[]}"#),
            "/api/v1/models" => Reply::json(200, r#"{"items":[]}"#),
            _ => Reply::json(404, r#"{"code":"not_found","message":"unexpected"}"#),
        });
        let mut app = provider_app(&server);
        app.settings_data.edit.insert(
            "local-llama".to_owned(),
            EditProviderForm {
                name: "Local llama".to_owned(),
                base_url: "http://127.0.0.1:11434/v1".to_owned(),
                api_key: "sk-typed".to_owned(),
                error: None,
            },
        );

        app.apply_provider_action(ProviderAction::ClearKey("local-llama".to_owned()));
        spin_until("clear key", || {
            app.settings_data
                .update_pending
                .get("local-llama")
                .is_some_and(|(_, promise)| promise.poll().is_ready())
        });
        poll_and_reload(&mut app, "clear key");

        let patch = server
            .received()
            .into_iter()
            .find(|request| request.method == "PATCH")
            .expect("one PATCH");
        assert_eq!(
            patch.json(),
            serde_json::json!({ "api_key": "" }),
            "clearing is an empty string, not a name/base rewrite and not a null"
        );
        assert!(
            app.settings_data
                .edit
                .get("local-llama")
                .is_some_and(|form| form.api_key.is_empty()),
            "the typed key is forgotten once it is cleared"
        );
    }

    /// A server-managed row saves its per-user key through the credentials
    /// route, with the exact body, and then reloads the list.
    #[test]
    fn a_server_row_saves_a_key_through_put_and_reloads() {
        let _ = crate::task::init();
        let server = serve(
            |request| match (request.method.as_str(), request.path.as_str()) {
                ("PUT", "/api/v1/providers/anthropic/credentials") => {
                    Reply::json(200, r#"{"provider_id":"anthropic","has_api_key":true}"#)
                }
                ("GET", "/api/v1/providers") => Reply::json(200, r#"{"items":[]}"#),
                ("GET", "/api/v1/models") => Reply::json(200, r#"{"items":[]}"#),
                _ => Reply::json(404, r#"{"code":"not_found","message":"unexpected"}"#),
            },
        );
        let mut app = provider_app(&server);
        let size = egui::vec2(1440.0, 900.0);
        let mut harness = Harness::new(size, ThemeChoice::Dark);
        app.router.go(Screen::Settings);
        app.settings_data.models = Some(Vec::new());

        // The row's own button opens the form: the topmost "Set key" is the
        // config row's, because the user row has none.
        let capture = harness.settle(|ui| app.frame_ui(ui));
        let set_key = capture
            .label_center("Set key")
            .unwrap_or_else(|| panic!("Set key button: {:?}", capture.texts));
        let capture = harness.click(set_key, |ui| app.frame_ui(ui));
        assert!(
            app.settings_data.credential.contains_key("anthropic"),
            "Set key opens the config row's form"
        );
        capture.assert_drew(
            "set key form",
            1,
            &["YOUR KEY FOR THIS PROVIDER", "Save key", "Clear stored key"],
        );

        // Both fields blank is refused locally rather than sent as `{}`.
        app.apply_provider_action(ProviderAction::SaveCredential("anthropic".to_owned()));
        assert!(
            app.settings_data.credential_pending.is_empty(),
            "an empty form starts no request"
        );
        assert!(
            app.settings_data.credential["anthropic"].error.is_some(),
            "an empty form says what is missing"
        );

        let form = app
            .settings_data
            .credential
            .get_mut("anthropic")
            .expect("the open form");
        form.api_key = "sk-ant-123".to_owned();
        form.base_url = "http://gpu-box:11434/v1".to_owned();

        app.apply_provider_action(ProviderAction::SaveCredential("anthropic".to_owned()));
        spin_until("set key", || {
            app.settings_data
                .credential_pending
                .get("anthropic")
                .is_some_and(|promise| promise.poll().is_ready())
        });

        // The wire first: the per-user credentials route and nothing else.
        let requests = server.received();
        let put: Vec<&Received> = requests
            .iter()
            .filter(|request| request.method == "PUT")
            .collect();
        assert_eq!(put.len(), 1, "one PUT, not a retry: {requests:#?}");
        assert_eq!(put[0].path, "/api/v1/providers/anthropic/credentials");
        assert_eq!(
            put[0].json(),
            serde_json::json!({
                "api_key": "sk-ant-123",
                "base_url": "http://gpu-box:11434/v1",
            }),
            "a server row saves its key on the credentials route"
        );
        assert!(
            !requests.iter().any(|request| request.method == "PATCH"),
            "a server-managed row must never use the row route: {requests:#?}"
        );

        poll_and_reload(&mut app, "set key");
        assert!(
            !app.settings_data.credential.contains_key("anthropic"),
            "a saved key closes the form"
        );
    }

    /// A blank key on a server row is omitted, so the stored key survives.
    ///
    /// The copy promises this in words; this is the body that makes it true.
    #[test]
    fn a_blank_key_is_omitted_from_the_credential_body() {
        let form = CredentialForm {
            api_key: "   ".to_owned(),
            base_url: "http://gpu-box:11434/v1".to_owned(),
            error: None,
        };
        let json = serde_json::to_value(form.request()).expect("the request serialises");
        assert!(
            json.get("api_key").is_none(),
            "a blank key must not be sent, or the server would replace \
             the stored one: {json}"
        );
        assert_eq!(json["base_url"], "http://gpu-box:11434/v1");
    }

    /// `Clear stored key` asks, then DELETEs this user's credential row.
    #[test]
    fn clearing_a_stored_key_asks_first_then_deletes() {
        let _ = crate::task::init();
        let server = serve(
            |request| match (request.method.as_str(), request.path.as_str()) {
                ("DELETE", "/api/v1/providers/anthropic/credentials") => Reply::json(204, ""),
                ("GET", "/api/v1/providers") => Reply::json(200, r#"{"items":[]}"#),
                ("GET", "/api/v1/models") => Reply::json(200, r#"{"items":[]}"#),
                _ => Reply::json(404, r#"{"code":"not_found","message":"unexpected"}"#),
            },
        );
        let mut app = provider_app(&server);
        let size = egui::vec2(1440.0, 900.0);
        let mut harness = Harness::new(size, ThemeChoice::Dark);
        app.router.go(Screen::Settings);
        app.settings_data.models = Some(Vec::new());

        let capture = harness.settle(|ui| app.frame_ui(ui));
        let set_key = capture
            .label_center("Set key")
            .expect("the config row's Set key button");
        let capture = harness.click(set_key, |ui| app.frame_ui(ui));

        let clear = capture
            .label_center("Clear stored key")
            .unwrap_or_else(|| panic!("Clear stored key is not in the frame: {:?}", capture.texts));
        let capture = harness.click(clear, |ui| app.frame_ui(ui));
        assert_eq!(
            app.settings_data.clear_credential_confirm.as_deref(),
            Some("anthropic"),
            "the first click only asks"
        );
        assert!(
            capture
                .texts
                .iter()
                .any(|text| text.contains("Clear the key stored for your account")),
            "the confirmation explains both removals: {:?}",
            capture.texts
        );
        assert_eq!(
            server.count("DELETE", "/api/v1/providers/anthropic/credentials"),
            0,
            "asking must not delete anything"
        );

        let confirm = capture
            .label_center("Confirm clear")
            .expect("the confirmation's own button");
        harness.click(confirm, |ui| app.frame_ui(ui));
        assert!(
            app.settings_data
                .credential_delete_pending
                .contains_key("anthropic"),
            "the confirmation starts the DELETE"
        );
        spin_until("clear key", || {
            app.settings_data
                .credential_delete_pending
                .get("anthropic")
                .is_some_and(|promise| promise.poll().is_ready())
        });
        poll_and_reload(&mut app, "clear key");

        assert_eq!(
            server.count("DELETE", "/api/v1/providers/anthropic/credentials"),
            1,
            "exactly one DELETE"
        );
        assert!(
            !app.settings_data.credential.contains_key("anthropic"),
            "a cleared key closes the form"
        );
    }

    /// Clearing a key that was not stored says so and reloads, rather than
    /// reporting a failure the user cannot act on.
    #[test]
    fn clearing_a_key_that_is_not_stored_reports_it_and_reloads() {
        let _ = crate::task::init();
        let server = serve(
            |request| match (request.method.as_str(), request.path.as_str()) {
                ("DELETE", "/api/v1/providers/anthropic/credentials") => Reply::json(
                    404,
                    r#"{"code":"not_found","message":"not found: provider credential"}"#,
                ),
                ("GET", "/api/v1/providers") => Reply::json(200, r#"{"items":[]}"#),
                ("GET", "/api/v1/models") => Reply::json(200, r#"{"items":[]}"#),
                _ => Reply::json(404, r#"{"code":"not_found","message":"unexpected"}"#),
            },
        );
        let mut app = provider_app(&server);
        app.settings_data
            .credential
            .insert("anthropic".to_owned(), CredentialForm::default());

        app.apply_provider_action(ProviderAction::ClearCredential("anthropic".to_owned()));
        spin_until("clear key 404", || {
            app.settings_data
                .credential_delete_pending
                .get("anthropic")
                .is_some_and(|promise| promise.poll().is_ready())
        });
        poll_and_reload(&mut app, "clear key 404");

        assert!(
            app.toasts.iter().any(|toast| {
                toast.kind == crate::state::ToastKind::Info && toast.text.contains("no stored key")
            }),
            "nothing stored is a fact, not an error: {:?}",
            app.toasts
                .iter()
                .map(|toast| &toast.text)
                .collect::<Vec<_>>()
        );
        assert!(
            !app.settings_data.credential.contains_key("anthropic"),
            "the form closes on the settled outcome"
        );
    }

    /// A user row still saves through PATCH and never touches the credentials
    /// routes; those exist for rows the server defines.
    #[test]
    fn a_user_row_never_calls_the_credentials_endpoints() {
        let _ = crate::task::init();
        let server = serve(
            |request| match (request.method.as_str(), request.path.as_str()) {
                ("PATCH", "/api/v1/providers/local-llama") => Reply::json(200, USER_ROW),
                ("GET", "/api/v1/providers") => Reply::json(200, r#"{"items":[]}"#),
                ("GET", "/api/v1/models") => Reply::json(200, r#"{"items":[]}"#),
                _ => Reply::json(404, r#"{"code":"not_found","message":"unexpected"}"#),
            },
        );
        let mut app = provider_app(&server);
        app.settings_data.edit.insert(
            "local-llama".to_owned(),
            EditProviderForm {
                name: "Local llama".to_owned(),
                base_url: "http://127.0.0.1:11434/v1".to_owned(),
                api_key: "sk-user".to_owned(),
                error: None,
            },
        );

        app.apply_provider_action(ProviderAction::SaveEdit("local-llama".to_owned()));
        spin_until("user save", || {
            app.settings_data
                .update_pending
                .get("local-llama")
                .is_some_and(|(_, promise)| promise.poll().is_ready())
        });
        poll_and_reload(&mut app, "user save");

        let requests = server.received();
        assert_eq!(
            requests
                .iter()
                .filter(|request| request.method == "PATCH")
                .count(),
            1,
            "a user row saves through PATCH: {requests:#?}"
        );
        assert!(
            requests
                .iter()
                .all(|request| !request.path.contains("/credentials")),
            "a user row must never use the credentials routes: {requests:#?}"
        );
    }

    /// Deleting asks first, then reloads; a preset with the same id comes back
    /// as a server-managed row rather than being guessed away.
    #[test]
    fn deleting_asks_first_then_reloads_the_remaining_row() {
        let _ = crate::task::init();
        let server = serve(
            |request| match (request.method.as_str(), request.path.as_str()) {
                ("DELETE", "/api/v1/providers/local-llama") => Reply::json(204, ""),
                ("GET", "/api/v1/providers") => Reply::json(
                    200,
                    r#"{"items":[{"id":"local-llama","name":"Local llama","configured":true,"source":"config","api":"openai","models":[]}]}"#,
                ),
                ("GET", "/api/v1/models") => Reply::json(200, r#"{"items":[]}"#),
                _ => Reply::json(404, r#"{"code":"not_found","message":"unexpected"}"#),
            },
        );
        let mut app = provider_app(&server);
        let size = egui::vec2(1440.0, 900.0);
        let mut harness = Harness::new(size, ThemeChoice::Dark);
        app.router.go(Screen::Settings);
        app.settings_data.models = Some(Vec::new());
        let capture = harness.settle(|ui| app.frame_ui(ui));

        let delete = capture
            .label_center("Delete")
            .unwrap_or_else(|| panic!("Delete button: {:?}", capture.texts));
        let capture = harness.click(delete, |ui| app.frame_ui(ui));
        assert_eq!(
            app.settings_data.delete_confirm.as_deref(),
            Some("local-llama"),
            "the first click only asks"
        );
        assert!(
            capture
                .texts
                .iter()
                .any(|text| text.contains("Delete this provider and the key stored with it?")),
            "the confirmation says what is removed: {:?}",
            capture.texts
        );
        assert_eq!(
            server.count("DELETE", "/api/v1/providers/local-llama"),
            0,
            "asking must not delete anything"
        );

        let confirm = capture
            .label_center("Confirm delete")
            .expect("the confirmation's own button");
        harness.click(confirm, |ui| app.frame_ui(ui));
        assert!(
            app.settings_data.delete_pending.contains_key("local-llama"),
            "the confirmation starts the DELETE"
        );
        spin_until("delete", || {
            app.settings_data
                .delete_pending
                .get("local-llama")
                .is_some_and(|promise| promise.poll().is_ready())
        });
        poll_and_reload(&mut app, "delete");

        assert_eq!(
            server.count("DELETE", "/api/v1/providers/local-llama"),
            1,
            "exactly one DELETE"
        );
        let providers = app
            .settings_data
            .providers
            .clone()
            .expect("the reloaded list");
        assert_eq!(providers.len(), 1, "the preset with the same id came back");
        assert_eq!(
            providers[0].source,
            ProviderSource::Config,
            "the row is server-managed now, because the server said so"
        );
        assert!(
            !app.settings_data.edit.contains_key("local-llama"),
            "a deleted row's edit form goes with it"
        );
    }

    /// A passing and a failing test render differently, side by side.
    #[test]
    fn a_connection_test_renders_ok_and_failure_differently() {
        let _ = crate::task::init();
        let server = serve(|request| match request.path.as_str() {
            "/api/v1/providers/local-llama/test" => Reply::json(200, r#"{"ok":true,"models":7}"#),
            "/api/v1/providers/openai/test" => Reply::json(
                200,
                r#"{"ok":false,"error":"connection refused (os error 61)"}"#,
            ),
            _ => Reply::json(404, r#"{"code":"not_found","message":"unexpected"}"#),
        });
        let mut app = provider_app(&server);
        let size = egui::vec2(1440.0, 900.0);
        let mut harness = Harness::new(size, ThemeChoice::Dark);
        app.router.go(Screen::Settings);
        app.settings_data.models = Some(Vec::new());
        let capture = harness.settle(|ui| app.frame_ui(ui));

        // The user row is the topmost "Test connection": clicking the real
        // button starts its own request, not a global one.
        let button = capture
            .label_center("Test connection")
            .unwrap_or_else(|| panic!("Test connection: {:?}", capture.texts));
        harness.click(button, |ui| app.frame_ui(ui));
        assert!(
            app.settings_data.test_pending.contains_key("local-llama"),
            "the topmost Test button belongs to the user row"
        );
        // The second row's test goes through the same action the button sends.
        app.apply_provider_action(ProviderAction::Test("openai".to_owned()));

        spin_until("tests", || {
            app.settings_data
                .test_pending
                .values()
                .all(|promise| promise.poll().is_ready())
                && !app.settings_data.test_pending.is_empty()
        });
        app.poll_settings(&egui::Context::default());
        assert!(
            app.settings_data.test_pending.is_empty(),
            "both results landed"
        );

        let capture = harness.settle(|ui| app.frame_ui(ui));
        capture.assert_drew(
            "connection tests",
            20,
            &[
                "test ok · 7 models",
                "Test failed: connection refused (os error 61)",
            ],
        );
        assert!(
            !capture.texts.iter().any(|text| text.contains("0 models")),
            "a failed test is never 0 models: {:?}",
            capture.texts
        );
        assert_eq!(
            server.count("POST", "/api/v1/providers/local-llama/test"),
            1,
            "one test per click"
        );
        assert_eq!(
            server.count("POST", "/api/v1/providers/openai/test"),
            1,
            "the second row's test is its own request"
        );
    }

    /// Every control the Providers panel draws clears the 44 px phone floor.
    ///
    /// The viewport is 390 px **wide** — which is what decides the floor
    /// (`theme::is_phone_width`) — and tall enough that the add form, the rows
    /// and the open editor are all laid out instead of clipped below a
    /// scroll area that a bare panel does not mount.
    #[test]
    fn every_provider_control_meets_the_phone_floor() {
        const PHONE: egui::Vec2 = egui::vec2(390.0, 2600.0);

        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            let case = format!("providers phone floor {theme:?}");

            // Pass 1: the add form open, the user row collapsed.
            let mut app = fixtures::provider_settings().app();
            app.settings_data.models = Some(Vec::new());
            app.settings_data.add.open = true;
            app.settings_data.add.id = "local-llama".to_owned();
            app.settings_data.add.name = "Local llama".to_owned();
            app.settings_data.add.base_url = "http://127.0.0.1:11434/v1".to_owned();
            let capture = Harness::new(PHONE, theme).settle(|ui| {
                let palette = theme::colors(ui.ctx());
                app.settings_providers_ui(ui, &palette);
            });
            assert_floor(&capture, &case, 12);
            for label in [
                "Close form",
                "Add provider",
                "openai",
                "anthropic",
                "Test connection",
                "Edit",
                "Delete",
            ] {
                assert_floor_named(&capture, &case, label);
            }

            // Pass 2: the add form closed, the user row's editor open.
            let mut app = fixtures::provider_settings().app();
            app.settings_data.models = Some(Vec::new());
            app.settings_data.edit.insert(
                "local-llama".to_owned(),
                EditProviderForm {
                    name: "Local llama".to_owned(),
                    base_url: "http://127.0.0.1:11434/v1".to_owned(),
                    api_key: String::new(),
                    error: None,
                },
            );
            let capture = Harness::new(PHONE, theme).settle(|ui| {
                let palette = theme::colors(ui.ctx());
                app.settings_providers_ui(ui, &palette);
            });
            assert_floor(&capture, &case, 10);
            for label in ["Test connection", "Delete", "Save", "Cancel", "Clear key"] {
                assert_floor_named(&capture, &case, label);
            }

            // Pass 3: both server rows' key forms open, the config row's clear
            // armed and the environment row's not, so every state is measured.
            let mut app = fixtures::provider_settings().app();
            app.settings_data.models = Some(Vec::new());
            app.settings_data
                .credential
                .insert("anthropic".to_owned(), CredentialForm::default());
            app.settings_data
                .credential
                .insert("openai".to_owned(), CredentialForm::default());
            app.settings_data.clear_credential_confirm = Some("anthropic".to_owned());
            let capture = Harness::new(PHONE, theme).settle(|ui| {
                let palette = theme::colors(ui.ctx());
                app.settings_providers_ui(ui, &palette);
            });
            assert_floor(&capture, &case, 12);
            for label in [
                "Close",
                "Save key",
                "Cancel",
                "Confirm clear",
                "Keep key",
                "Clear stored key",
            ] {
                assert_floor_named(&capture, &case, label);
            }
        }
    }

    /// Every input node in the panel clears the floor, and enough were seen.
    fn assert_floor(capture: &Capture, case: &str, minimum: usize) {
        let targets = input_targets(capture);
        assert!(
            targets.len() >= minimum,
            "{case}: the walk measured only {} controls ({targets:?})",
            targets.len()
        );
        let offenders: Vec<String> = targets
            .iter()
            .filter(|(_, rect)| rect.height() < 44.0 - 0.5)
            .map(|(name, rect)| format!("{name}: {:.1} px", rect.height()))
            .collect();
        assert!(
            offenders.is_empty(),
            "{case}: below the 44 px floor:\n{}",
            offenders.join("\n")
        );
    }

    /// The named control exists and clears the floor.
    fn assert_floor_named(capture: &Capture, case: &str, label: &str) {
        let rect = capture
            .rect_of(label)
            .unwrap_or_else(|| panic!("{case}: {label:?} is not addressable: {:?}", capture.texts));
        assert!(
            rect.height() >= 44.0 - 0.5,
            "{case}: {label:?} reports {:.1} px",
            rect.height()
        );
    }

    /// Every input-role node in `capture`, named for a failure message.
    fn input_targets(capture: &Capture) -> Vec<(String, egui::Rect)> {
        let Some(tree) = capture.tree.as_ref() else {
            panic!("no accesskit tree; enable_accesskit must run before the pass");
        };
        tree.nodes
            .iter()
            .filter(|(_, node)| {
                !matches!(node.role(), egui::Role::ScrollBar | egui::Role::Splitter)
                    && (egui::accessibility::is_input(node.role())
                        || node.role() == egui::Role::Unknown)
            })
            .filter_map(|(id, node)| {
                let bounds = node.bounds()?;
                let rect = egui::Rect::from_min_max(
                    egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                    egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                );
                let name = node
                    .label()
                    .or_else(|| node.value())
                    .unwrap_or("<unnamed>")
                    .to_owned();
                Some((format!("{id:?} — role {:?}, {name:?}", node.role()), rect))
            })
            .collect()
    }
}
