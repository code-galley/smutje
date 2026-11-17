// SPDX-License-Identifier: AGPL-3.0-or-later
//! Session view: streamed messages, tool cards, diffs, permissions, composer.

use std::collections::{HashMap, HashSet};

use egui::{CollapsingHeader, Frame, Label, Panel, RichText, ScrollArea, TextEdit, TextStyle, Ui};
use smutje_protocol::{Message, MessageRole, Part, PermissionDecision, SessionStatus};

use crate::{
    app::ClientApp,
    components,
    reducer::short_time,
    task, theme,
    theme::Colors,
    theme::space,
    ui::{primitives, text},
};

impl ClientApp {
    /// Fetches message history for a session.
    pub fn load_messages(&mut self, session_id: smutje_protocol::SessionId) {
        let api = self.api.clone();
        self.messages_pending = task::spawn(async move {
            let result = api.messages(session_id, 500).await;
            (session_id, result)
        });
    }

    /// Polls message, send, and permission promises.
    pub fn poll_session(&mut self, _ctx: &egui::Context) {
        if let Some((session_id, result)) = task::take_ready(&mut self.messages_pending)
            && self.selected_session == Some(session_id)
        {
            match result {
                Ok(messages) => self.session.apply_history(messages),
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not load messages: {error}"));
                }
            }
        }

        if let Some((session_id, result)) = task::take_ready(&mut self.send_pending) {
            match result {
                Ok(response) => {
                    self.pending_send_text = None;
                    if self.selected_session == Some(session_id) {
                        self.session.apply(response.event.payload);
                        self.focus_composer = true;
                    }
                }
                Err(error) => {
                    if self.composer.is_empty()
                        && let Some(text) = self.pending_send_text.take()
                    {
                        self.composer = text;
                    }
                    self.note_error(&error);
                    self.toast_error(format!("Could not send message: {error}"));
                }
            }
        }

        let ready: Vec<String> = self
            .permission_pending
            .iter()
            .filter(|(_, promise)| promise.poll().is_ready())
            .map(|(request, _)| request.clone())
            .collect();
        for request in ready {
            let Some(promise) = self.permission_pending.remove(&request) else {
                continue;
            };
            match promise.try_take() {
                Ok((request_id, Ok(()))) => {
                    self.session
                        .permissions
                        .retain(|prompt| prompt.request_id != request_id);
                }
                Ok((_, Err(error))) => {
                    self.toast_error(format!("Permission answer failed: {error}"));
                }
                Err(pending) => {
                    self.permission_pending.insert(request, pending);
                }
            }
        }
    }

    /// Draws the open session.
    pub fn session_view(&mut self, ui: &mut Ui) {
        let colors = theme::colors(ui.ctx());
        let status = self.session.status();
        let metadata = self
            .session
            .session
            .clone()
            .or_else(|| self.selected_session_meta().cloned());
        let title = metadata.as_ref().map_or_else(
            || "untitled session".to_owned(),
            |session| session.title.clone(),
        );
        let model = metadata
            .as_ref()
            .and_then(|session| session.model.clone())
            .or_else(|| self.session.last_model.clone())
            .unwrap_or_else(|| "server default".to_owned());
        let agent = metadata
            .as_ref()
            .and_then(|session| session.agent.clone())
            .unwrap_or_else(|| "build".to_owned());
        let narrow = ui.available_width() < 540.0;

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.add(
                    Label::new(
                        RichText::new(title)
                            .monospace()
                            .strong()
                            .size(17.0)
                            .color(colors.text),
                    )
                    .truncate(),
                );
                ui.label(
                    RichText::new(format!(
                        "{} · {} · {} events{}",
                        agent,
                        model,
                        self.session.event_count,
                        if self.session.is_streaming() {
                            " · streaming"
                        } else {
                            ""
                        }
                    ))
                    .small()
                    .color(colors.text_muted),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if narrow {
                    if ui.small_button("↻").on_hover_text("Reconnect").clicked() {
                        let ctx = ui.ctx().clone();
                        self.live
                            .reconnect(&ctx, &self.api.base, &self.api.token, self.now);
                    }
                    if ui
                        .small_button("↻")
                        .on_hover_text("Reload messages")
                        .clicked()
                        && let Some(session) = self.selected_session
                    {
                        self.load_messages(session);
                    }
                } else {
                    if ui
                        .button(RichText::new("RECONNECT").small())
                        .on_hover_text("Reconnect the event stream")
                        .clicked()
                    {
                        let ctx = ui.ctx().clone();
                        self.live
                            .reconnect(&ctx, &self.api.base, &self.api.token, self.now);
                    }
                    if ui.button(RichText::new("REFRESH").small()).clicked()
                        && let Some(session) = self.selected_session
                    {
                        self.load_messages(session);
                    }
                }
                components::status_chip(ui, status, &colors);
                components::dot(
                    ui,
                    if self.live.state.is_open() {
                        colors.accent
                    } else {
                        colors.warning
                    },
                    if narrow { "" } else { self.live.state.label() },
                    &colors,
                );
            });
        });

        ui.add_space(space::P4);
        if let Some(error) = &self.live.error {
            components::error_banner(ui, &colors, error);
        }
        if status == SessionStatus::WaitingForPermission && self.session.permissions.is_empty() {
            components::notice_banner(
                ui,
                &colors,
                "The executor is waiting for a permission answer that is not in this stream.",
            );
        }

        ui.add_space(space::P8);
        self.compaction_ui(ui, &colors);
        self.permissions_ui(ui, &colors);
        self.todos_ui(ui, &colors);

        Panel::bottom("smutje-composer")
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(colors.bg_panel)
                    .stroke(egui::Stroke::new(1.0, colors.border))
                    .inner_margin(theme::margin(space::P12)),
            )
            .show(ui, |ui| self.composer_ui(ui, &colors));

        ScrollArea::vertical()
            .id_salt("chat-scroll")
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.chat_ui(ui, &colors);
                // Keep the last message clear of the composer edge.
                ui.add_space(space::P12);
            });
    }

    fn compaction_ui(&self, ui: &mut Ui, colors: &Colors) {
        if self.session.compacted.is_empty() {
            return;
        }
        let latest = self.session.compacted.last();
        CollapsingHeader::new(
            RichText::new(format!(
                "CONTEXT COMPACTED · {} marker(s)",
                self.session.compacted.len()
            ))
            .small()
            .color(colors.warning),
        )
        .id_salt("compaction-banner")
        .default_open(false)
        .show(ui, |ui| {
            if let Some(marker) = latest {
                components::hint(
                    ui,
                    &format!(
                        "{} older messages replaced with a summary:",
                        marker.removed_messages
                    ),
                    colors,
                );
                ui.add(
                    Label::new(
                        RichText::new(&marker.summary)
                            .small()
                            .color(colors.text_muted)
                            .italics(),
                    )
                    .wrap(),
                );
            }
        });
        ui.add_space(space::P4);
    }

    fn permissions_ui(&mut self, ui: &mut Ui, colors: &Colors) {
        let prompts = self.session.permissions.clone();
        if prompts.is_empty() {
            return;
        }
        let Some(session_id) = self.selected_session else {
            return;
        };

        for prompt in prompts {
            let pending = self.permission_pending.contains_key(&prompt.request_id);
            Frame::new()
                .fill(colors.bg_raised)
                .stroke(egui::Stroke::new(1.5, colors.warning))
                .corner_radius(4)
                .inner_margin(theme::margin(space::P12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        primitives::chip(
                            ui,
                            "PERMISSION REQUIRED",
                            colors.warning,
                            colors.bg_panel,
                        );
                        primitives::chip(ui, &prompt.tool, colors.text, colors.bg_panel);
                        if pending {
                            ui.spinner();
                            components::hint(ui, "sending answer", colors);
                        }
                    });
                    ui.add_space(space::P4);
                    ui.add(
                        Label::new(
                            RichText::new(&prompt.description)
                                .monospace()
                                .color(colors.text),
                        )
                        .wrap(),
                    );
                    ui.add_space(space::P8);
                    ui.horizontal_wrapped(|ui| {
                        for decision in &prompt.choices {
                            let label = permission_label(*decision);
                            let button = if decision.is_allow() {
                                components::primary_button(label, colors)
                            } else {
                                components::danger_button(label, colors)
                            };
                            if ui.add_enabled(!pending, button).clicked() {
                                self.answer_permission(session_id, &prompt.request_id, *decision);
                            }
                        }
                    });
                });
            ui.add_space(space::P8);
        }
    }

    fn todos_ui(&self, ui: &mut Ui, colors: &Colors) {
        if self.session.todos.is_empty() {
            return;
        }
        let done = self
            .session
            .todos
            .iter()
            .filter(|todo| todo.is_closed())
            .count();
        CollapsingHeader::new(
            RichText::new(format!(
                "TODOS · {done}/{} complete",
                self.session.todos.len()
            ))
            .small()
            .strong()
            .color(colors.text),
        )
        .id_salt("session-todos")
        .default_open(true)
        .show(ui, |ui| {
            for todo in &self.session.todos {
                ui.horizontal_wrapped(|ui| {
                    let color = match todo.status.as_str() {
                        "completed" => colors.text_muted,
                        "in_progress" => colors.accent,
                        "cancelled" => colors.text_muted,
                        _ => colors.text,
                    };
                    ui.label(RichText::new(todo.glyph()).monospace().small().color(color));
                    let mut text = RichText::new(&todo.content).small().color(color);
                    if todo.is_closed() {
                        text = text.strikethrough();
                    }
                    ui.label(text);
                    primitives::chip(ui, &todo.priority, colors.text_muted, colors.bg_panel);
                });
                ui.add_space(space::P2);
            }
        });
        ui.add_space(space::P4);
    }

    fn composer_ui(&mut self, ui: &mut Ui, colors: &Colors) {
        let status = self.session.status();
        let narrow = ui.available_width() < 520.0;
        ui.horizontal(|ui| {
            primitives::section_label(ui, "Message", colors);
            let (label, color) = text::session_status_style(status, colors);
            ui.label(RichText::new(label).small().color(color));
            if !self.session.permissions.is_empty() && !narrow {
                ui.label(
                    RichText::new(format!(
                        "{} permission(s) pending",
                        self.session.permissions.len()
                    ))
                    .small()
                    .color(colors.warning),
                );
            }
        });
        ui.add_space(space::P4);

        let ime_active = ui.input(|input| {
            input.events.iter().any(|event| match event {
                egui::Event::Ime(egui::ImeEvent::Preedit { text, .. }) => !text.is_empty(),
                egui::Event::Ime(egui::ImeEvent::Commit(_))
                | egui::Event::Ime(egui::ImeEvent::DeleteSurrounding { .. }) => true,
                _ => false,
            })
        });
        let plain_enter = !ime_active
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        if plain_enter {
            if self.composer.ends_with('\n') {
                self.composer.pop();
                if self.composer.ends_with('\r') {
                    self.composer.pop();
                }
            }
            if !self.composer.trim().is_empty() && self.send_pending.is_none() {
                self.send_requested = true;
            }
        }

        let response = ui.add(
            TextEdit::multiline(&mut self.composer)
                .desired_width(f32::INFINITY)
                .desired_rows(3)
                .font(TextStyle::Monospace)
                .hint_text(
                    "Describe the next step. The agent sees the conversation, not this panel.",
                ),
        );
        if self.focus_composer {
            response.request_focus();
            self.focus_composer = false;
        }

        ui.add_space(space::P2);
        if narrow {
            components::hint(ui, "Enter sends · Shift+Enter newline", colors);
        } else {
            ui.horizontal(|ui| {
                primitives::keycap(ui, "Enter to send · Shift+Enter for newline", colors);
            });
        }

        if self.send_requested {
            self.send_requested = false;
            self.send_current_message();
        }

        ui.add_space(space::P4);
        ui.horizontal(|ui| {
            let sending = self.send_pending.is_some();
            let can_send = !self.composer.trim().is_empty() && !sending;
            if ui
                .add_enabled(can_send, components::primary_button("SEND", colors))
                .clicked()
            {
                self.send_current_message();
            }
            if ui.button("Focus").clicked() {
                self.focus_composer = true;
            }
            if sending {
                ui.spinner();
                components::hint(ui, "sending", colors);
            }
            if !narrow {
                let model = self
                    .session
                    .session
                    .as_ref()
                    .and_then(|session| session.model.clone())
                    .or_else(|| self.session.last_model.clone())
                    .unwrap_or_else(|| "server default".to_owned());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(model).small().color(colors.text_muted));
                });
            }
        });
        if narrow {
            // Extra bottom inset for phones with a home indicator.
            ui.add_space(space::P4);
        }
    }

    fn chat_ui(&self, ui: &mut Ui, colors: &Colors) {
        if self.session.messages.is_empty() {
            ui.add_space(space::P24);
            ui.vertical_centered(|ui| {
                components::emblem(ui, space::P24 * 2.0);
                ui.add_space(space::P8);
                components::hint(
                    ui,
                    "No messages yet. Send the first message to start the agent turn.",
                    colors,
                );
            });
            return;
        }

        let mut results: HashMap<String, ToolResultView<'_>> = HashMap::new();
        let mut call_ids: HashSet<String> = HashSet::new();
        for message in &self.session.messages {
            for part in &message.parts {
                match part {
                    Part::ToolCall { call_id, .. } => {
                        call_ids.insert(call_id.clone());
                    }
                    Part::ToolResult {
                        call_id,
                        tool,
                        output,
                        is_error,
                        ..
                    } => {
                        results.insert(
                            call_id.clone(),
                            ToolResultView {
                                tool,
                                output,
                                is_error: *is_error,
                            },
                        );
                    }
                    _ => {}
                }
            }
        }

        for message in &self.session.messages {
            if message.role == MessageRole::Tool {
                let unmatched: Vec<&Part> = message
                    .parts
                    .iter()
                    .filter(|part| match part {
                        Part::ToolResult { call_id, .. } => !call_ids.contains(call_id),
                        _ => true,
                    })
                    .collect();
                if unmatched.is_empty() {
                    continue;
                }
                self.message_ui(ui, message, &unmatched, &results, colors);
                continue;
            }
            let parts: Vec<&Part> = message.parts.iter().collect();
            self.message_ui(ui, message, &parts, &results, colors);
        }
    }

    fn message_ui(
        &self,
        ui: &mut Ui,
        message: &Message,
        parts: &[&Part],
        results: &HashMap<String, ToolResultView<'_>>,
        colors: &Colors,
    ) {
        let role = text::role_label(message.role);
        let role_color = match message.role {
            MessageRole::User => colors.info,
            MessageRole::Assistant => colors.accent,
            MessageRole::System => colors.text_muted,
            MessageRole::Tool => colors.warning,
        };
        let author = message
            .author
            .as_ref()
            .and_then(|author| author.display_name.clone());

        ui.add_space(space::P8);
        ui.horizontal(|ui| {
            ui.label(RichText::new(role).small().strong().color(role_color));
            ui.label(
                RichText::new(short_time(message.created_at))
                    .small()
                    .color(colors.text_muted),
            );
            if let Some(author) = author {
                ui.label(RichText::new(author).small().color(colors.text_muted));
            }
        });
        ui.add_space(space::P4);

        let body = |ui: &mut Ui| {
            for part in parts {
                self.part_ui(ui, part, results, colors, message.role);
            }
        };

        match message.role {
            MessageRole::User => {
                Frame::new()
                    .fill(colors.user_bubble)
                    .stroke(egui::Stroke::new(1.0, colors.border))
                    .corner_radius(4)
                    .inner_margin(theme::margin(space::P12))
                    .show(ui, body);
            }
            MessageRole::System => {
                CollapsingHeader::new(
                    RichText::new(format!("system message · {} part(s)", parts.len()))
                        .small()
                        .color(colors.text_muted),
                )
                .id_salt(("system", message.id.to_string()))
                .default_open(false)
                .show(ui, |ui| body(ui));
            }
            MessageRole::Tool => {
                Frame::new()
                    .fill(colors.bg_panel)
                    .stroke(egui::Stroke::new(1.0, colors.border))
                    .corner_radius(4)
                    .inner_margin(theme::margin(space::P8))
                    .show(ui, body);
            }
            MessageRole::Assistant => body(ui),
        }
    }

    fn part_ui(
        &self,
        ui: &mut Ui,
        part: &Part,
        results: &HashMap<String, ToolResultView<'_>>,
        colors: &Colors,
        role: MessageRole,
    ) {
        match part {
            Part::Text { text, .. } => {
                if text.is_empty() {
                    return;
                }
                let text = if role == MessageRole::Tool {
                    truncate_text(text, 8_000)
                } else {
                    text.clone()
                };
                ui.add(
                    Label::new(RichText::new(text).monospace().color(colors.text))
                        .selectable(true)
                        .wrap(),
                );
            }
            Part::Reasoning { id, text } => {
                if !self.persisted.show_reasoning {
                    components::hint(
                        ui,
                        &format!("reasoning hidden · {} chars", text.chars().count()),
                        colors,
                    );
                    return;
                }
                if text.trim().is_empty() {
                    return;
                }
                CollapsingHeader::new(
                    RichText::new(format!("REASONING · {} lines", text.lines().count()))
                        .small()
                        .color(colors.text_muted),
                )
                .id_salt(("reasoning", id.to_string()))
                .default_open(false)
                .show(ui, |ui| {
                    ui.add(
                        Label::new(
                            RichText::new(truncate_text(text, 12_000))
                                .small()
                                .italics()
                                .color(colors.text_muted),
                        )
                        .wrap(),
                    );
                });
            }
            Part::ToolCall {
                call_id,
                tool,
                input,
                ..
            } => {
                self.tool_call_ui(ui, tool, call_id, input, results, colors);
            }
            Part::ToolResult {
                call_id,
                tool,
                output,
                is_error,
                ..
            } => {
                self.tool_result_ui(ui, call_id, tool, output, *is_error, colors);
            }
            Part::FileDiff {
                id,
                path,
                patch,
                additions,
                deletions,
            } => {
                CollapsingHeader::new(
                    RichText::new(format!("DIFF · {path}  +{additions} −{deletions}"))
                        .small()
                        .strong()
                        .color(colors.info),
                )
                .id_salt(("file-diff", id.to_string()))
                .default_open(true)
                .show(ui, |ui| {
                    crate::ui::diff::show_patch(ui, patch, self.persisted.compact_diffs, colors);
                });
            }
        }
    }

    fn tool_call_ui(
        &self,
        ui: &mut Ui,
        tool: &str,
        call_id: &str,
        input: &serde_json::Value,
        results: &HashMap<String, ToolResultView<'_>>,
        colors: &Colors,
    ) {
        let result = results.get(call_id);
        let (status, status_color) = match result {
            Some(result) if result.is_error => ("ERROR", colors.danger),
            Some(_) => ("OK", colors.accent),
            None => ("RUNNING", colors.warning),
        };

        Frame::new()
            .fill(colors.bg_panel)
            .stroke(egui::Stroke::new(
                1.0,
                if result.is_some_and(|result| result.is_error) {
                    colors.danger
                } else {
                    colors.border
                },
            ))
            .corner_radius(4)
            .inner_margin(theme::margin(space::P8))
            .show(ui, |ui| {
                let header = format!("{tool} · {} · {status}", short_id(call_id));
                CollapsingHeader::new(
                    RichText::new(header)
                        .small()
                        .monospace()
                        .color(status_color),
                )
                .id_salt(("tool-call", call_id))
                .default_open(false)
                .show(ui, |ui| {
                    ui.add_space(space::P4);
                    primitives::section_label(ui, "Input", colors);
                    let pretty =
                        serde_json::to_string_pretty(input).unwrap_or_else(|_| input.to_string());
                    ui.add(
                        Label::new(
                            RichText::new(truncate_text(&pretty, 20_000))
                                .small()
                                .monospace()
                                .color(colors.text_muted),
                        )
                        .selectable(true)
                        .wrap(),
                    );
                    if let Some(result) = result {
                        ui.add_space(space::P4);
                        primitives::section_label(
                            ui,
                            if result.is_error { "Error" } else { "Result" },
                            colors,
                        );
                        self.tool_result_body(
                            ui,
                            result.tool,
                            result.output,
                            result.is_error,
                            colors,
                        );
                    }
                });
            });
        ui.add_space(space::P2);
    }

    fn tool_result_ui(
        &self,
        ui: &mut Ui,
        call_id: &str,
        tool: &str,
        output: &str,
        is_error: bool,
        colors: &Colors,
    ) {
        Frame::new()
            .fill(colors.bg_panel)
            .stroke(egui::Stroke::new(
                1.0,
                if is_error {
                    colors.danger
                } else {
                    colors.border
                },
            ))
            .corner_radius(4)
            .inner_margin(theme::margin(space::P8))
            .show(ui, |ui| {
                CollapsingHeader::new(
                    RichText::new(format!(
                        "{tool} result · {}",
                        if is_error { "ERROR" } else { "OK" }
                    ))
                    .small()
                    .monospace()
                    .color(if is_error {
                        colors.danger
                    } else {
                        colors.text_muted
                    }),
                )
                .id_salt(("tool-result", call_id))
                .default_open(false)
                .show(ui, |ui| {
                    ui.add_space(space::P4);
                    self.tool_result_body(ui, tool, output, is_error, colors)
                });
            });
        ui.add_space(space::P2);
    }

    fn tool_result_body(
        &self,
        ui: &mut Ui,
        _tool: &str,
        output: &str,
        is_error: bool,
        colors: &Colors,
    ) {
        if output.trim().is_empty() {
            components::hint(ui, "(no output)", colors);
            return;
        }
        ui.add(
            Label::new(
                RichText::new(truncate_text(output, 12_000))
                    .small()
                    .monospace()
                    .color(if is_error { colors.danger } else { colors.text }),
            )
            .selectable(true)
            .wrap(),
        );
    }
}

struct ToolResultView<'a> {
    tool: &'a str,
    output: &'a str,
    is_error: bool,
}

fn permission_label(decision: PermissionDecision) -> &'static str {
    match decision {
        PermissionDecision::AllowOnce => "Allow once",
        PermissionDecision::AllowSession => "Allow session",
        PermissionDecision::AllowAlways => "Allow always",
        PermissionDecision::DenyOnce => "Deny once",
        PermissionDecision::DenySession => "Deny session",
        PermissionDecision::DenyAlways => "Deny always",
    }
}

fn short_id(id: &str) -> String {
    id.chars().take(10).collect()
}

fn truncate_text(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let mut shortened: String = text.chars().take(max_chars).collect();
    shortened.push_str("\n... (truncated)");
    shortened
}
