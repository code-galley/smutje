// SPDX-License-Identifier: AGPL-3.0-or-later
//! Terminal tabs, VT screen rendering, and the terminal WebSocket.

use base64::Engine as _;
use egui::{Color32, Context, RichText, Sense, Stroke, StrokeKind, TextFormat, Ui, Vec2, vec2};
use ewebsock::{Options, WsEvent, WsMessage};
use smutje_protocol::{
    CreateTerminalRequest, TerminalClientMessage, TerminalId, TerminalServerMessage,
};
use smutje_terminal::{CellStyle, TerminalScreen, decode_base64};

use crate::{
    app::{ClientApp, FocusTarget},
    editor_util,
    state::{MobileTab, TerminalLinkState, TerminalTabState},
    task, theme,
    theme::{Colors, space},
    ui::primitives::{self, hint, primary_button, secondary_button},
};

impl ClientApp {
    /// Loads the project's terminal list.
    pub fn load_terminals(&mut self, project: smutje_protocol::ProjectId) {
        let api = self.api.clone();
        self.terminal.list_pending = task::spawn(async move {
            let result = api.terminals(project).await;
            (project, result)
        });
    }

    /// Polls terminal HTTP requests and every socket.
    pub fn poll_terminal(&mut self, ctx: &Context) {
        if let Some(promise) = self.terminal.list_pending.take() {
            if promise.poll().is_ready() {
                match promise.try_take() {
                    Ok((project, Ok(terminals))) => {
                        if self.selected_project == Some(project) {
                            self.terminal.terminals = terminals;
                            for info in self.terminal.terminals.clone() {
                                self.terminal
                                    .tabs
                                    .entry(info.id)
                                    .or_insert_with(|| TerminalTabState::new(info));
                            }
                            if self.terminal.active.is_none() {
                                self.terminal.active =
                                    self.terminal.terminals.first().map(|info| info.id);
                            }
                        }
                    }
                    Ok((_, Err(error))) => {
                        self.terminal.message = Some(format!("could not list terminals: {error}"));
                    }
                    Err(promise) => {
                        self.terminal.list_pending = Some(promise);
                    }
                }
            } else {
                self.terminal.list_pending = Some(promise);
            }
        }

        if let Some(promise) = self.terminal.create_pending.take() {
            if promise.poll().is_ready() {
                match promise.try_take() {
                    Ok((project, Ok(info))) => {
                        if self.selected_project == Some(project) {
                            self.terminal.terminals.push(info.clone());
                            self.terminal
                                .tabs
                                .insert(info.id, TerminalTabState::new(info.clone()));
                            self.terminal.active = Some(info.id);
                            self.terminal.open = true;
                            self.ensure_terminal_connected(ctx, info.id);
                        }
                    }
                    Ok((_, Err(error))) => {
                        self.terminal.message = Some(format!("could not create terminal: {error}"));
                    }
                    Err(promise) => {
                        self.terminal.create_pending = Some(promise);
                    }
                }
            } else {
                self.terminal.create_pending = Some(promise);
            }
        }

        let ready: Vec<TerminalId> = self
            .terminal
            .delete_pending
            .iter()
            .filter(|(_, promise)| promise.poll().is_ready())
            .map(|(id, _)| *id)
            .collect();
        for id in ready {
            let Some(promise) = self.terminal.delete_pending.remove(&id) else {
                continue;
            };
            match promise.try_take() {
                Ok((_, Ok(()))) => {}
                Ok((_, Err(error))) => {
                    self.terminal.message = Some(format!("could not close terminal: {error}"));
                }
                Err(promise) => {
                    self.terminal.delete_pending.insert(id, promise);
                }
            }
        }

        let ids: Vec<TerminalId> = self.terminal.tabs.keys().copied().collect();
        for id in ids {
            let Some(mut tab) = self.terminal.tabs.remove(&id) else {
                continue;
            };
            self.poll_terminal_tab(ctx, id, &mut tab);
            self.terminal.tabs.insert(id, tab);
        }
    }

    fn poll_terminal_tab(&mut self, ctx: &Context, id: TerminalId, tab: &mut TerminalTabState) {
        let mut events = Vec::new();
        if let Some(receiver) = &tab.receiver {
            while let Some(event) = receiver.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            match event {
                WsEvent::Opened => {
                    tab.link = TerminalLinkState::Open;
                    tab.attempt = 0;
                    tab.error = None;
                }
                WsEvent::Message(WsMessage::Text(text)) => {
                    match serde_json::from_str::<TerminalServerMessage>(&text) {
                        Ok(TerminalServerMessage::Info { terminal }) => {
                            tab.info = terminal.clone();
                            if let Some(index) = self
                                .terminal
                                .terminals
                                .iter()
                                .position(|info| info.id == id)
                            {
                                self.terminal.terminals[index] = terminal;
                            }
                        }
                        Ok(TerminalServerMessage::Output { data }) => match decode_base64(&data) {
                            Ok(bytes) => tab.screen.feed(&bytes),
                            Err(error) => {
                                tab.error = Some(format!("bad terminal output: {error}"));
                            }
                        },
                        Ok(TerminalServerMessage::Exit { code }) => {
                            tab.link = TerminalLinkState::Closed;
                            tab.error = Some(match code {
                                Some(code) => format!("shell exited ({code})"),
                                None => "shell exited".to_owned(),
                            });
                        }
                        Ok(TerminalServerMessage::Error { message }) => {
                            tab.error = Some(message);
                        }
                        Err(error) => {
                            tab.error = Some(format!("malformed terminal frame: {error}"));
                        }
                    }
                }
                WsEvent::Message(_) => {}
                WsEvent::Error(message) => {
                    tab.error = Some(redact_token(&message, &self.api.token));
                    self.terminal_schedule_retry(tab);
                }
                WsEvent::Closed => {
                    tab.sender = None;
                    tab.receiver = None;
                    if tab.link != TerminalLinkState::Closed {
                        self.terminal_schedule_retry(tab);
                    }
                }
            }
        }

        if tab.link == TerminalLinkState::Retrying && self.now >= tab.retry_at {
            tab.screen = TerminalScreen::new(tab.size.0.max(1), tab.size.1.max(1), 2000);
            tab.after = 0;
            self.terminal_connect(ctx, id, tab);
        }
    }

    fn terminal_schedule_retry(&mut self, tab: &mut TerminalTabState) {
        tab.sender = None;
        tab.receiver = None;
        tab.link = TerminalLinkState::Retrying;
        let delay = match tab.attempt {
            0 => 1.0,
            1 => 2.0,
            2 => 4.0,
            3 => 8.0,
            _ => 15.0,
        };
        tab.attempt = tab.attempt.saturating_add(1);
        tab.retry_at = self.now + delay;
    }

    fn terminal_connect(&mut self, ctx: &Context, id: TerminalId, tab: &mut TerminalTabState) {
        let Some(project) = self.selected_project else {
            return;
        };
        let Some(url) = terminal_socket_url(
            &self.api.base,
            &self.api.token,
            project,
            id,
            Some(tab.after),
        ) else {
            tab.link = TerminalLinkState::Failed;
            tab.error = Some("invalid server URL for the terminal".to_owned());
            return;
        };
        let wake_ctx = ctx.clone();
        let wake = move || wake_ctx.request_repaint();
        match ewebsock::connect_with_wakeup(url, Options::default(), wake) {
            Ok((sender, receiver)) => {
                tab.sender = Some(sender);
                tab.receiver = Some(receiver);
                tab.link = TerminalLinkState::Connecting;
            }
            Err(error) => {
                tab.error = Some(redact_token(&error, &self.api.token));
                self.terminal_schedule_retry(tab);
            }
        }
    }

    fn ensure_terminal_connected(&mut self, ctx: &Context, id: TerminalId) {
        let Some(mut tab) = self.terminal.tabs.remove(&id) else {
            return;
        };
        if tab.sender.is_none()
            && matches!(
                tab.link,
                TerminalLinkState::Idle | TerminalLinkState::Failed
            )
        {
            self.terminal_connect(ctx, id, &mut tab);
        }
        self.terminal.tabs.insert(id, tab);
    }

    fn create_terminal(&mut self) {
        let Some(project) = self.selected_project else {
            return;
        };
        let (cols, rows) = self.terminal.last_size;
        let request = CreateTerminalRequest {
            session_id: None,
            title: None,
            cols: cols.max(20),
            rows: rows.max(5),
        };
        let api = self.api.clone();
        self.terminal.create_pending = task::spawn(async move {
            let result = api.create_terminal(project, &request).await;
            (project, result)
        });
    }

    fn close_terminal(&mut self, id: TerminalId) {
        let Some(project) = self.selected_project else {
            return;
        };
        if let Some(mut tab) = self.terminal.tabs.remove(&id) {
            send_terminal_frame(&mut tab, &TerminalClientMessage::Close);
        }
        self.terminal.terminals.retain(|info| info.id != id);
        if self.terminal.active == Some(id) {
            self.terminal.active = self.terminal.terminals.first().map(|info| info.id);
        }
        let api = self.api.clone();
        if let Some(promise) = task::spawn(async move {
            let result = api.delete_terminal(project, id).await;
            (id, result)
        }) {
            self.terminal.delete_pending.insert(id, promise);
        }
    }

    fn send_terminal_output(&mut self) {
        let Some(id) = self.terminal.active else {
            return;
        };
        let Some(tab) = self.terminal.tabs.get(&id) else {
            return;
        };
        let output = tab.screen.contents();
        if output.trim().is_empty() {
            return;
        }
        if !self.composer.is_empty() {
            self.composer.push_str("\n\n");
        }
        self.composer.push_str(&output);
        self.request_focus(FocusTarget::SessionComposer);
        self.mobile_tab = MobileTab::Chat;
    }

    /// The terminal panel shown at the bottom of the desktop shell and in the
    /// narrow Terminal tab.
    pub fn terminal_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let colors = theme::colors(&ctx);
        if self.selected_project.is_none() {
            hint(ui, "Select a project to open a terminal.", &colors);
            return;
        }
        if self.terminal.terminals.is_empty() && self.terminal.list_pending.is_none() {
            ui.vertical_centered(|ui| {
                ui.add_space(space::P12);
                hint(ui, "No terminals yet.", &colors);
                if ui.add(primary_button("New terminal", &colors)).clicked() {
                    self.create_terminal();
                }
            });
            return;
        }

        let mut activate: Option<TerminalId> = None;
        let mut close: Option<TerminalId> = None;
        let mut create = false;
        let mut send = false;
        ui.horizontal_wrapped(|ui| {
            primitives::section_label(ui, "Terminal", &colors);
            for info in &self.terminal.terminals {
                let active = self.terminal.active == Some(info.id);
                if ui
                    .selectable_label(active, RichText::new(&info.title).small().monospace())
                    .clicked()
                {
                    activate = Some(info.id);
                }
                let close_button = ui.add(
                    egui::Button::new("×")
                        .small()
                        .min_size(primitives::touch_min_size(ui)),
                );
                close_button.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, "Close terminal")
                });
                if close_button.clicked() {
                    close = Some(info.id);
                }
            }
            let new_terminal = ui
                .add(
                    egui::Button::new("+")
                        .small()
                        .min_size(primitives::touch_min_size(ui)),
                )
                .on_hover_text("New terminal");
            new_terminal.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, "New terminal")
            });
            if new_terminal.clicked() {
                create = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(secondary_button("SEND OUTPUT"))
                    .on_hover_text("Copy the terminal viewport to the chat composer")
                    .clicked()
                {
                    send = true;
                }
                if let Some(id) = self.terminal.active
                    && let Some(tab) = self.terminal.tabs.get(&id)
                {
                    let color = match tab.link {
                        TerminalLinkState::Open => colors.accent,
                        TerminalLinkState::Connecting | TerminalLinkState::Retrying => {
                            colors.warning
                        }
                        TerminalLinkState::Closed => colors.text_muted,
                        TerminalLinkState::Failed => colors.danger,
                        TerminalLinkState::Idle => colors.text_muted,
                    };
                    primitives::dot(ui, color, tab.link.label(), &colors);
                }
            });
        });
        if let Some(id) = activate {
            self.terminal.active = Some(id);
            if let Some(tab) = self.terminal.tabs.get_mut(&id)
                && tab.link == TerminalLinkState::Closed
            {
                tab.link = TerminalLinkState::Idle;
            }
            self.ensure_terminal_connected(&ctx, id);
        }
        if let Some(id) = close {
            self.close_terminal(id);
        }
        if create {
            self.create_terminal();
        }
        if send {
            self.send_terminal_output();
        }
        if let Some(message) = &self.terminal.message {
            hint(ui, message, &colors);
        }

        let Some(id) = self.terminal.active else {
            hint(ui, "Select a terminal tab.", &colors);
            return;
        };
        self.ensure_terminal_connected(&ctx, id);
        let Some(tab) = self.terminal.tabs.get_mut(&id) else {
            return;
        };
        if let Some(error) = &tab.error {
            hint(ui, error, &colors);
            ui.add_space(space::P4);
        }
        let font_size = self.persisted.terminal_font_size.clamp(9.0, 20.0);
        self.terminal.last_size = terminal_grid_size(ui, font_size);
        render_terminal(ui, tab, &colors, font_size, self.now);
        if let Some((cols, rows)) = tab.pending_size
            && self.now - tab.pending_size_at >= 0.3
        {
            tab.screen.resize(cols, rows);
            tab.size = (cols, rows);
            tab.info.cols = cols;
            tab.info.rows = rows;
            tab.pending_size = None;
            send_terminal_frame(tab, &TerminalClientMessage::Resize { cols, rows });
        }
    }
}

fn render_terminal(
    ui: &mut Ui,
    tab: &mut TerminalTabState,
    colors: &Colors,
    font_size: f32,
    now: f64,
) {
    let font_id = egui::FontId::monospace(font_size);
    let cell_width = ui
        .ctx()
        .fonts_mut(|fonts| fonts.glyph_width(&font_id, 'M'))
        .max(4.0);
    let row_height = (font_size * 1.25).round().max(8.0);
    let target = terminal_grid_size_for(ui.available_size(), cell_width, row_height);
    if target != tab.size {
        if tab.pending_size != Some(target) {
            tab.pending_size = Some(target);
            tab.pending_size_at = now;
        }
    } else {
        tab.pending_size = None;
    }

    let cols = tab.screen.cols();
    let rows = tab.screen.rows();
    let desired = vec2(cols as f32 * cell_width, rows as f32 * row_height);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    if response.clicked() {
        response.request_focus();
    }
    ui.painter().rect_filled(rect, 2.0, colors.bg_app);

    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    for row in 0..rows {
        for col in 0..cols {
            let cell = tab.screen.cell(row, col).unwrap_or_else(default_cell);
            let (fg, bg) = cell_colors(&cell, colors);
            let mut format = TextFormat {
                font_id: font_id.clone(),
                color: fg,
                background: bg,
                italics: cell.italic,
                line_height: Some(row_height),
                expand_bg: 0.0,
                ..Default::default()
            };
            if cell.underline {
                format.underline = Stroke::new(1.0, fg);
            }
            job.append(&cell.ch.to_string(), 0.0, format);
        }
        job.append(
            "\n",
            0.0,
            TextFormat {
                font_id: font_id.clone(),
                color: colors.text,
                line_height: Some(row_height),
                ..Default::default()
            },
        );
    }
    let galley = ui.ctx().fonts_mut(|fonts| fonts.layout_job(job));
    ui.painter().galley(rect.min, galley, colors.text);

    let (cursor_row, cursor_col) = tab.screen.cursor();
    let cursor = egui::Rect::from_min_size(
        rect.min
            + vec2(
                cursor_col as f32 * cell_width,
                cursor_row as f32 * row_height,
            ),
        vec2(cell_width, row_height),
    );
    ui.painter().rect_stroke(
        cursor,
        0.0,
        Stroke::new(1.0, colors.accent),
        StrokeKind::Inside,
    );

    if response.has_focus() {
        let events = ui.ctx().input(|input| input.events.clone());
        let modifiers = ui.ctx().input(|input| input.modifiers);
        let mut bytes = Vec::new();
        for event in events {
            match event {
                egui::Event::Text(text) if !modifiers.ctrl => {
                    if modifiers.alt {
                        bytes.push(0x1b);
                    }
                    bytes.extend_from_slice(text.as_bytes());
                }
                egui::Event::Paste(text) => bytes.extend_from_slice(text.as_bytes()),
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if let Some(sequence) = editor_util::terminal_key_bytes(key, modifiers) {
                        bytes.extend(sequence);
                    }
                }
                _ => {}
            }
        }
        if !bytes.is_empty() {
            send_terminal_input(tab, &bytes);
        }
    }
}

fn terminal_grid_size(ui: &Ui, font_size: f32) -> (u16, u16) {
    let font_id = egui::FontId::monospace(font_size);
    let cell_width = ui
        .ctx()
        .fonts_mut(|fonts| fonts.glyph_width(&font_id, 'M'))
        .max(4.0);
    let row_height = (font_size * 1.25).round().max(8.0);
    terminal_grid_size_for(ui.available_size(), cell_width, row_height)
}

fn terminal_grid_size_for(size: Vec2, cell_width: f32, row_height: f32) -> (u16, u16) {
    let cols = (size.x / cell_width).floor().max(20.0);
    let rows = (size.y / row_height).floor().max(5.0);
    (
        u16::try_from(cols as u32).unwrap_or(u16::MAX),
        u16::try_from(rows as u32).unwrap_or(u16::MAX),
    )
}

fn cell_colors(cell: &CellStyle, colors: &Colors) -> (Color32, Color32) {
    let mut fg = cell
        .fg
        .map_or(colors.text, |(r, g, b)| Color32::from_rgb(r, g, b));
    let mut bg = cell
        .bg
        .map_or(Color32::TRANSPARENT, |(r, g, b)| Color32::from_rgb(r, g, b));
    if cell.inverse {
        let previous_fg = fg;
        fg = if bg == Color32::TRANSPARENT {
            colors.bg_app
        } else {
            bg
        };
        bg = previous_fg;
    }
    if cell.bold {
        fg = brighten(fg);
    }
    (fg, bg)
}

fn brighten(color: Color32) -> Color32 {
    Color32::from_rgb(
        color.r().saturating_add(24),
        color.g().saturating_add(24),
        color.b().saturating_add(24),
    )
}

fn default_cell() -> CellStyle {
    CellStyle {
        ch: ' ',
        fg: None,
        bg: None,
        bold: false,
        italic: false,
        underline: false,
        inverse: false,
    }
}

fn redact_token(text: &str, token: &str) -> String {
    if token.is_empty() {
        text.to_owned()
    } else {
        text.replace(token, "<redacted>")
    }
}

fn send_terminal_input(tab: &mut TerminalTabState, bytes: &[u8]) {
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
    send_terminal_frame(tab, &TerminalClientMessage::Input { data });
}

fn send_terminal_frame(tab: &mut TerminalTabState, message: &TerminalClientMessage) {
    let Ok(text) = serde_json::to_string(message) else {
        return;
    };
    if let Some(sender) = &mut tab.sender {
        sender.send(WsMessage::Text(text));
    }
}

/// Builds the terminal socket URL with the token and replay cursor.
#[must_use]
fn terminal_socket_url(
    base: &str,
    token: &str,
    project: smutje_protocol::ProjectId,
    terminal: TerminalId,
    after: Option<u64>,
) -> Option<String> {
    let raw = format!(
        "{}/api/v1/projects/{project}/terminals/{terminal}/ws",
        base.trim_end_matches('/')
    );
    let mut url = url::Url::parse(&raw).ok()?;
    let scheme: &'static str = match url.scheme() {
        "https" => "wss",
        "http" => "ws",
        "ws" => "ws",
        "wss" => "wss",
        _ => return None,
    };
    url.set_scheme(scheme).ok()?;
    if !token.is_empty() {
        url.query_pairs_mut().append_pair("token", token);
    }
    if let Some(after) = after {
        url.query_pairs_mut()
            .append_pair("after", &after.to_string());
    }
    Some(url.to_string())
}
