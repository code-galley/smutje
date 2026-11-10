// SPDX-License-Identifier: AGPL-3.0-or-later
//! Main shell: top bar, status bar, sidebar, project overview, dialogs, palette.

use egui::{
    Align, CentralPanel, ComboBox, Context, Frame, Label, Layout, Panel, RichText, TextEdit,
    TextStyle, Ui, Window,
};
use smutje_protocol::{
    CreateProjectRequest, CreateSessionRequest, Project, ProjectId, SessionId, SessionStatus,
};

use crate::{
    app::ClientApp,
    components,
    reducer::short_time,
    state::{ContextTab, Dialog, MobileTab, NewProjectForm, NewSessionForm},
    task, theme,
    theme::{Colors, space},
};

impl ClientApp {
    /// Draws the authenticated shell.
    pub fn main_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let colors = theme::colors(&ctx);
        let narrow = ui.available_width() < 720.0;

        Panel::top("smutje-top")
            .frame(chrome_frame(&colors))
            .show(ui, |ui| self.top_bar(ui, narrow));

        if narrow {
            Panel::bottom("smutje-mobile-tabs")
                .exact_size(64.0)
                .frame(mobile_tab_frame(&colors))
                .show(ui, |ui| self.mobile_tabs(ui));
            Panel::bottom("smutje-status")
                .exact_size(26.0)
                .frame(status_frame(&colors))
                .show(ui, |ui| self.status_bar(ui, true));
        } else {
            Panel::bottom("smutje-status")
                .exact_size(26.0)
                .frame(status_frame(&colors))
                .show(ui, |ui| self.status_bar(ui, false));
        }

        if narrow {
            CentralPanel::default_margins()
                .frame(
                    Frame::new()
                        .fill(colors.bg)
                        .inner_margin(theme::margin(space::SM)),
                )
                .show(ui, |ui| match self.mobile_tab {
                    MobileTab::Sessions => self.sidebar(ui),
                    MobileTab::Chat => self.central(ui),
                    MobileTab::Files => self.files_panel(ui),
                    MobileTab::Editor => self.editor_panel(ui),
                    MobileTab::Terminal => self.terminal_panel(ui),
                    MobileTab::Diff => self.diff_panel(ui),
                    MobileTab::Sync => self.sync_panel(ui),
                });
        } else {
            if self.left_open {
                Panel::left("smutje-left")
                    .default_size(252.0)
                    .size_range(190.0..=380.0)
                    .resizable(true)
                    .frame(side_panel_frame(&colors))
                    .show(ui, |ui| self.sidebar(ui));
            }
            if self.right_open {
                Panel::right("smutje-right")
                    .default_size(430.0)
                    .size_range(300.0..=760.0)
                    .resizable(true)
                    .frame(side_panel_frame(&colors))
                    .show(ui, |ui| self.context_panel(ui));
            }
            if self.terminal.open {
                Panel::bottom("smutje-terminal-panel")
                    .default_size(280.0)
                    .size_range(120.0..=520.0)
                    .resizable(true)
                    .frame(
                        Frame::new()
                            .fill(colors.surface)
                            .stroke(egui::Stroke::new(1.0, colors.border))
                            .inner_margin(theme::margin(space::SM)),
                    )
                    .show(ui, |ui| self.terminal_panel(ui));
            }
            CentralPanel::default_margins()
                .frame(
                    Frame::new()
                        .fill(colors.bg)
                        .inner_margin(theme::margin(space::MD)),
                )
                .show(ui, |ui| self.central(ui));
        }
    }

    fn top_bar(&mut self, ui: &mut Ui, narrow: bool) {
        let ctx = ui.ctx().clone();
        let colors = theme::colors(&ctx);
        let mut chosen_project = self.selected_project;
        let mut open_settings = false;
        let mut open_palette = false;
        let mut refresh = false;
        let mut toggle_left = false;
        let mut toggle_right = false;
        let mut toggle_terminal = false;

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(if narrow { "// S" } else { "// SMUTJE" })
                    .monospace()
                    .strong()
                    .color(colors.accent),
            );
            if !narrow {
                ui.label(RichText::new("CONTROLLER").small().color(colors.muted));
            }
            ui.separator();

            let project_name = self.selected_project_meta().map_or_else(
                || "select project".to_owned(),
                |project| project.name.clone(),
            );
            ComboBox::from_id_salt("project-picker")
                .selected_text(RichText::new(project_name).monospace())
                .width(if narrow { 132.0 } else { 180.0 })
                .show_ui(ui, |ui| {
                    for project in &self.projects {
                        ui.selectable_value(
                            &mut chosen_project,
                            Some(project.id),
                            project.name.clone(),
                        );
                    }
                });

            if let Some(session) = self.selected_session_meta().cloned()
                && !narrow
            {
                ui.label(RichText::new("›").color(colors.muted));
                let title_width = (ui.available_width() - 260.0).max(70.0);
                ui.add_sized(
                    [title_width, 18.0],
                    Label::new(RichText::new(session.title).monospace().color(colors.text))
                        .truncate(),
                );
                components::status_chip(ui, self.session.status(), &colors);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button(RichText::new("SET").small())
                    .on_hover_text("Settings")
                    .clicked()
                {
                    open_settings = true;
                }
                if !narrow {
                    if ui
                        .button(RichText::new("REFRESH").small())
                        .on_hover_text("Reload projects and the open session")
                        .clicked()
                    {
                        refresh = true;
                    }
                    if ui
                        .button(RichText::new("LEFT").small())
                        .on_hover_text("Toggle the projects panel")
                        .clicked()
                    {
                        toggle_left = true;
                    }
                    if ui
                        .button(RichText::new("RIGHT").small())
                        .on_hover_text("Toggle files, diff, and jj")
                        .clicked()
                    {
                        toggle_right = true;
                    }
                    if ui
                        .button(RichText::new("TERM").small())
                        .on_hover_text("Toggle the terminal panel")
                        .clicked()
                    {
                        toggle_terminal = true;
                    }
                }
                if ui
                    .button(RichText::new("K").small())
                    .on_hover_text("Command palette (Ctrl/Cmd+K)")
                    .clicked()
                {
                    open_palette = true;
                }
                let (color, label) = connection_style(&self.connection, &colors);
                components::dot(ui, color, if narrow { "" } else { label }, &colors);
            });
        });

        if let Some(project) = chosen_project
            && self.selected_project != Some(project)
        {
            self.select_project(&ctx, project);
        }
        if open_settings {
            self.open_settings();
        }
        if open_palette {
            self.palette.open_fresh();
        }
        if refresh {
            self.refresh_current(&ctx);
        }
        if toggle_left {
            self.left_open = !self.left_open;
        }
        if toggle_right {
            self.right_open = !self.right_open;
        }
        if toggle_terminal {
            self.terminal.open = !self.terminal.open;
            if self.terminal.open
                && self.terminal.terminals.is_empty()
                && let Some(project) = self.selected_project
            {
                self.load_terminals(project);
            }
        }
    }

    fn status_bar(&self, ui: &mut Ui, narrow: bool) {
        let colors = theme::colors(ui.ctx());
        let session = self.session.session.as_ref();
        let executor_status = self.session.executor.as_ref();
        let executor = executor_status
            .and_then(|status| status.device_id)
            .or_else(|| {
                session
                    .and_then(|session| session.executor_device_id)
                    .or_else(|| {
                        self.selected_session_meta()
                            .and_then(|session| session.executor_device_id)
                    })
            });
        let executor_state = executor_status.map(|status| match status.state {
            smutje_protocol::ExecutorState::Online => ("online", colors.accent),
            smutje_protocol::ExecutorState::Busy => ("busy", colors.warn),
            smutje_protocol::ExecutorState::Offline => ("offline", colors.danger),
        });
        let model = session
            .and_then(|session| session.model.clone())
            .or_else(|| self.session.last_model.clone())
            .unwrap_or_else(|| "server default".to_owned());
        let tokens = self.session.total_tokens();
        let cost = self.session.usage.cost_usd;

        ui.horizontal(|ui| {
            let (color, label) = connection_style(&self.connection, &colors);
            components::dot(ui, color, label, &colors);
            let link = self.live.state.label();
            ui.label(RichText::new(link).small().color(colors.muted));
            ui.separator();

            if !narrow {
                components::chip(ui, "CTRL-ONLY", colors.info, colors.surface_alt);
            }
            if self.selected_session.is_some() {
                match executor {
                    Some(device) => {
                        let color = executor_state.map_or(colors.accent, |(_, color)| color);
                        components::chip(ui, "EXEC", color, colors.surface_alt);
                        ui.label(
                            RichText::new(short_id(&device.to_string()))
                                .small()
                                .color(colors.muted),
                        );
                        if let Some((label, color)) = executor_state {
                            ui.label(RichText::new(label).small().color(color));
                        }
                    }
                    None => match executor_state {
                        Some((label, color)) => {
                            components::chip(ui, "SERVER EXEC", color, colors.surface_alt);
                            ui.label(RichText::new(label).small().color(colors.muted));
                        }
                        None => {
                            components::chip(ui, "NO EXECUTOR", colors.warn, colors.surface_alt);
                            if !narrow {
                                ui.label(
                                    RichText::new("no executor attached")
                                        .small()
                                        .color(colors.muted),
                                );
                            }
                        }
                    },
                }
            }

            ui.separator();
            ui.label(
                RichText::new(format!(
                    "{} tok · {}",
                    components::format_tokens(tokens),
                    components::format_cost(cost)
                ))
                .small()
                .color(colors.text),
            );
            if !narrow {
                ui.label(RichText::new(&model).small().color(colors.muted));
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.hyperlink_to(
                    RichText::new("source").small(),
                    "https://github.com/smutje-dev/smutje",
                );
                ui.label(
                    RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .small()
                        .color(colors.muted),
                );
                if !narrow {
                    ui.label(
                        RichText::new(format!("PROTO v{}", smutje_protocol::PROTOCOL_VERSION))
                            .small()
                            .color(colors.muted),
                    );
                    if let Some(error) = &self.live.error {
                        let error = if self.api.token.is_empty() {
                            error.clone()
                        } else {
                            error.replace(&self.api.token, "<redacted>")
                        };
                        ui.label(
                            RichText::new(components::shorten(&error, 70))
                                .small()
                                .color(colors.danger),
                        );
                    }
                }
            });
        });
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let colors = theme::colors(&ctx);
        let mut new_project = false;
        let mut new_session = false;
        let mut choose_project: Option<ProjectId> = None;
        let mut choose_session: Option<SessionId> = None;

        ui.horizontal(|ui| {
            components::emblem(ui, 20.0);
            ui.label(
                RichText::new("Smutje")
                    .monospace()
                    .strong()
                    .color(colors.text),
            );
        });
        ui.add_space(space::SM);

        ui.horizontal(|ui| {
            components::section(ui, "Projects", &colors);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("+").on_hover_text("New project").clicked() {
                    new_project = true;
                }
            });
        });

        let projects = self.projects.clone();
        let projects_height = (ui.available_height() * 0.38).clamp(90.0, 260.0);
        egui::ScrollArea::vertical()
            .id_salt("projects-scroll")
            .max_height(projects_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if projects.is_empty() {
                    components::hint(ui, "No projects yet. Create one below.", &colors);
                }
                for project in &projects {
                    let selected = self.selected_project == Some(project.id);
                    let (response, _) =
                        components::clickable_row(ui, 40.0, selected, &colors, |ui| {
                            ui.add(
                                Label::new(
                                    RichText::new(&project.name)
                                        .monospace()
                                        .strong()
                                        .color(colors.text),
                                )
                                .truncate(),
                            );
                            let detail = project
                                .description
                                .as_deref()
                                .map(|description| components::shorten(description, 46))
                                .unwrap_or_else(|| short_time(project.updated_at));
                            ui.add(
                                Label::new(RichText::new(detail).small().color(colors.muted))
                                    .truncate(),
                            );
                        });
                    if response.clicked() {
                        choose_project = Some(project.id);
                    }
                }
            });

        ui.add_space(space::SM);
        ui.separator();
        ui.add_space(space::XS);
        ui.horizontal(|ui| {
            components::section(ui, "Sessions", &colors);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(
                        self.selected_project.is_some(),
                        egui::Button::new("+").small(),
                    )
                    .on_hover_text("New session")
                    .clicked()
                {
                    new_session = true;
                }
            });
        });

        let sessions = self.sessions.clone();
        let remaining = (ui.available_height() - 34.0).max(80.0);
        egui::ScrollArea::vertical()
            .id_salt("sessions-scroll")
            .max_height(remaining)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.selected_project.is_none() {
                    components::hint(ui, "Select a project first.", &colors);
                } else if sessions.is_empty() {
                    components::hint(ui, "No sessions in this project.", &colors);
                }
                for session in &sessions {
                    let selected = self.selected_session == Some(session.id);
                    let (glyph, glyph_color) =
                        components::session_status_style(session.status, &colors);
                    let (response, _) =
                        components::clickable_row(ui, 40.0, selected, &colors, |ui| {
                            ui.add(
                                Label::new(
                                    RichText::new(format!(
                                        "{} {}",
                                        status_glyph(session.status),
                                        session.title
                                    ))
                                    .monospace()
                                    .strong()
                                    .color(
                                        if session.status == SessionStatus::Idle {
                                            colors.text
                                        } else {
                                            glyph_color
                                        },
                                    ),
                                )
                                .truncate(),
                            );
                            let model = session
                                .model
                                .clone()
                                .unwrap_or_else(|| "server default".to_owned());
                            ui.add(
                                Label::new(
                                    RichText::new(format!(
                                        "{} · {} · {}",
                                        short_time(session.updated_at),
                                        glyph.to_lowercase(),
                                        components::shorten(&model, 24)
                                    ))
                                    .small()
                                    .color(colors.muted),
                                )
                                .truncate(),
                            );
                        });
                    if response.clicked() {
                        choose_session = Some(session.id);
                    }
                }
            });

        ui.add_space(space::SM);
        let half = ((ui.available_width() - space::SM) * 0.5).max(60.0);
        ui.horizontal(|ui| {
            if ui
                .add_sized([half, 28.0], components::secondary_button("+ Project"))
                .clicked()
            {
                new_project = true;
            }
            if ui
                .add_sized(
                    [ui.available_width(), 28.0],
                    components::secondary_button("+ Session"),
                )
                .clicked()
            {
                new_session = true;
            }
        });

        if let Some(project) = choose_project {
            self.select_project(&ctx, project);
        }
        if let Some(session) = choose_session {
            self.select_session(&ctx, session);
        }
        if new_project {
            self.open_new_project();
        }
        if new_session {
            self.open_new_session();
        }
    }

    fn mobile_tabs(&mut self, ui: &mut Ui) {
        let colors = theme::colors(ui.ctx());
        let tabs = [
            MobileTab::Sessions,
            MobileTab::Chat,
            MobileTab::Files,
            MobileTab::Editor,
            MobileTab::Terminal,
            MobileTab::Diff,
            MobileTab::Sync,
        ];
        let width = 64.0;
        egui::ScrollArea::horizontal()
            .id_salt("smutje-mobile-tabs-scroll")
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for tab in tabs {
                        let active = self.mobile_tab == tab;
                        let button = egui::Button::new(
                            RichText::new(tab.label()).small().color(if active {
                                colors.bg
                            } else {
                                colors.text
                            }),
                        )
                        .fill(if active {
                            colors.accent
                        } else {
                            colors.surface_alt
                        })
                        .stroke(egui::Stroke::new(1.0, colors.border))
                        .corner_radius(3)
                        .min_size(egui::vec2(width, 44.0));
                        if ui.add(button).clicked() {
                            self.mobile_tab = tab;
                            match tab {
                                MobileTab::Files => {
                                    if let Some(project) = self.selected_project {
                                        self.load_tree_root(ui.ctx(), project);
                                    }
                                }
                                MobileTab::Diff => {
                                    if let Some(project) = self.selected_project {
                                        self.load_sync_diff(project);
                                    }
                                }
                                MobileTab::Sync => {
                                    if let Some(project) = self.selected_project {
                                        self.load_sync(project);
                                    }
                                }
                                MobileTab::Editor => {}
                                MobileTab::Terminal => {
                                    if self.terminal.terminals.is_empty()
                                        && self.terminal.list_pending.is_none()
                                        && let Some(project) = self.selected_project
                                    {
                                        self.load_terminals(project);
                                    }
                                }
                                MobileTab::Sessions | MobileTab::Chat => {}
                            }
                        }
                    }
                });
            });
    }

    fn central(&mut self, ui: &mut Ui) {
        if self.selected_session.is_some() {
            self.session_view(ui);
        } else if let Some(project) = self.selected_project_meta().cloned() {
            self.project_overview(ui, project);
        } else {
            self.welcome_ui(ui);
        }
    }

    fn welcome_ui(&mut self, ui: &mut Ui) {
        let colors = theme::colors(ui.ctx());
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.18).max(20.0));
            components::emblem(ui, space::XL * 2.0 + space::SM);
            ui.add_space(space::MD);
            ui.label(RichText::new("NO PROJECT SELECTED").small().color(colors.muted));
            ui.add_space(space::XS);
            ui.label(
                RichText::new("Start with a repository")
                    .size(22.0)
                    .monospace()
                    .strong()
                    .color(colors.text),
            );
            ui.add_space(space::XS);
            components::hint(
                ui,
                "Create a project, or pick one in the left panel. Projects live on the server; this client only steers them.",
                &colors,
            );
            ui.add_space(space::MD);
            let mut create = false;
            ui.horizontal(|ui| {
                let width = (ui.available_width() * 0.5 - 4.0).clamp(110.0, 160.0);
                if ui
                    .add_sized([width, 30.0], components::primary_button("New project", &colors))
                    .clicked()
                {
                    create = true;
                }
                if ui
                    .add_sized([width, 30.0], components::secondary_button("Refresh"))
                    .clicked()
                {
                    self.load_projects();
                }
            });
            if create {
                self.open_new_project();
            }
            if let Some(error) = &self.login.error {
                ui.add_space(space::SM);
                components::error_banner(ui, &colors, error);
            }
        });
    }

    fn project_overview(&mut self, ui: &mut Ui, project: Project) {
        let ctx = ui.ctx().clone();
        let colors = theme::colors(&ctx);
        let sessions = self.sessions.clone();

        let narrow = ui.available_width() < 560.0;
        let mut new_session = false;
        let mut refresh = false;
        if narrow {
            Self::project_heading(ui, &project, &colors);
            ui.horizontal(|ui| {
                if ui
                    .add(components::primary_button("New session", &colors))
                    .clicked()
                {
                    new_session = true;
                }
                if ui.button("Refresh").clicked() {
                    refresh = true;
                }
            });
        } else {
            ui.horizontal(|ui| {
                Self::project_heading(ui, &project, &colors);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(components::primary_button("New session", &colors))
                        .clicked()
                    {
                        new_session = true;
                    }
                    if ui.button("Refresh").clicked() {
                        refresh = true;
                    }
                });
            });
        }
        if new_session {
            self.open_new_session();
        }
        if refresh {
            self.load_sessions(project.id);
        }

        ui.add_space(space::MD);
        ui.separator();
        ui.add_space(space::XS);
        components::section(ui, "Conversations", &colors);

        if self.sessions_pending.is_some() && sessions.is_empty() {
            ui.horizontal(|ui| {
                ui.spinner();
                components::hint(ui, "Loading sessions", &colors);
            });
            return;
        }
        if sessions.is_empty() {
            ui.add_space(space::LG);
            ui.vertical_centered(|ui| {
                components::emblem(ui, space::XL * 2.0);
                ui.add_space(space::SM);
                components::hint(
                    ui,
                    "No sessions yet. Create one to start a conversation with the agent.",
                    &colors,
                );
            });
            return;
        }

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for session in &sessions {
                    let mut open = false;
                    Frame::new()
                        .fill(colors.surface)
                        .stroke(egui::Stroke::new(1.0, colors.border))
                        .corner_radius(4)
                        .inner_margin(theme::margin(space::MD))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&session.title)
                                            .monospace()
                                            .strong()
                                            .color(colors.text),
                                    );
                                    let model = session
                                        .model
                                        .clone()
                                        .unwrap_or_else(|| "server default".to_owned());
                                    ui.label(
                                        RichText::new(format!(
                                            "{} · {} · {}",
                                            short_time(session.updated_at),
                                            model,
                                            session
                                                .agent
                                                .clone()
                                                .unwrap_or_else(|| "build".to_owned())
                                        ))
                                        .small()
                                        .color(colors.muted),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.button("Open").clicked() {
                                        open = true;
                                    }
                                    components::status_chip(ui, session.status, &colors);
                                });
                            });
                        });
                    if open {
                        self.select_session(&ctx, session.id);
                    }
                    ui.add_space(space::SM);
                }
            });
    }

    fn project_heading(ui: &mut Ui, project: &Project, colors: &Colors) {
        ui.vertical(|ui| {
            components::section(ui, "Project", colors);
            ui.add(
                Label::new(
                    RichText::new(&project.name)
                        .size(22.0)
                        .monospace()
                        .strong()
                        .color(colors.text),
                )
                .truncate(),
            );
            if let Some(description) = &project.description {
                ui.add(
                    Label::new(RichText::new(description).small().color(colors.muted)).truncate(),
                );
            }
            ui.label(
                RichText::new(format!(
                    "updated {} · created {} · {}",
                    short_time(project.updated_at),
                    short_time(project.created_at),
                    short_id(&project.id.to_string())
                ))
                .small()
                .color(colors.muted),
            );
        });
    }

    /// Opens the create-project dialog.
    pub fn open_new_project(&mut self) {
        self.new_project = NewProjectForm::default();
        self.dialog = Dialog::CreateProject;
    }

    /// Opens the create-session dialog.
    pub fn open_new_session(&mut self) {
        self.new_session = NewSessionForm {
            title: String::new(),
            model: self
                .selected_session_meta()
                .and_then(|session| session.model.clone())
                .or_else(|| {
                    self.session
                        .session
                        .as_ref()
                        .and_then(|session| session.model.clone())
                }),
            pending: None,
        };
        if self.settings_data.models.is_none() {
            self.load_models();
        }
        self.dialog = Dialog::NewSession;
    }

    /// Reloads the current view from the server.
    pub fn refresh_current(&mut self, ctx: &Context) {
        if let Some(session) = self.selected_session {
            self.load_messages(session);
            self.live
                .reconnect(ctx, &self.api.base, &self.api.token, self.now);
        }
        if let Some(project) = self.selected_project {
            self.load_sessions(project);
            self.load_tree_root(ctx, project);
        }
        self.load_projects();
        self.settings_data.providers = None;
        self.settings_data.models = None;
    }

    /// Fetches the project list.
    pub fn load_projects(&mut self) {
        let api = self.api.clone();
        self.projects_pending = task::spawn(async move { api.projects().await });
    }

    /// Fetches sessions for a project.
    pub fn load_sessions(&mut self, project: ProjectId) {
        let api = self.api.clone();
        self.sessions_pending = task::spawn(async move {
            let result = api.sessions(project).await;
            (project, result)
        });
    }

    /// Polls project, session-list, and create-form promises.
    pub fn poll_projects(&mut self, ctx: &Context) {
        if let Some(result) = task::take_ready(&mut self.projects_pending) {
            match result {
                Ok(projects) => {
                    self.connection = crate::state::ConnectionState::Online;
                    self.projects = projects;
                    self.reconcile_project(ctx);
                }
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not load projects: {error}"));
                }
            }
        }

        if let Some((project, result)) = task::take_ready(&mut self.sessions_pending)
            && self.selected_project == Some(project)
        {
            match result {
                Ok(sessions) => {
                    self.sessions = sessions;
                    self.reconcile_session(ctx);
                }
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not load sessions: {error}"));
                }
            }
        }

        if let Some(result) = task::take_ready(&mut self.new_project.pending) {
            match result {
                Ok(project) => {
                    self.dialog = Dialog::None;
                    self.new_project = NewProjectForm::default();
                    self.toast_success(format!("Created project {}", project.name));
                    if !self
                        .projects
                        .iter()
                        .any(|existing| existing.id == project.id)
                    {
                        self.projects.push(project.clone());
                    }
                    self.projects
                        .sort_by_key(|project| std::cmp::Reverse(project.updated_at));
                    self.select_project(ctx, project.id);
                }
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not create project: {error}"));
                }
            }
        }

        if let Some(result) = task::take_ready(&mut self.new_session.pending) {
            match result {
                Ok(session) => {
                    self.dialog = Dialog::None;
                    self.new_session = NewSessionForm::default();
                    self.toast_success(format!("Created session {}", session.title));
                    if !self
                        .sessions
                        .iter()
                        .any(|existing| existing.id == session.id)
                    {
                        self.sessions.push(session.clone());
                    }
                    self.sessions
                        .sort_by_key(|session| std::cmp::Reverse(session.updated_at));
                    self.select_session(ctx, session.id);
                }
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not create session: {error}"));
                }
            }
        }
    }

    fn reconcile_project(&mut self, ctx: &Context) {
        if let Some(selected) = self.selected_project
            && !self.projects.iter().any(|project| project.id == selected)
        {
            self.selected_project = None;
            self.persisted.selected_project = None;
            self.close_session();
            self.sessions.clear();
            self.files.reset();
            self.sync.reset();
            self.editor.reset();
            self.terminal.reset();
        }

        match self.selected_project {
            Some(project) => self.load_sessions(project),
            None => {
                if let Some(first) = self.projects.first().map(|project| project.id) {
                    self.select_project(ctx, first);
                }
            }
        }
    }

    fn reconcile_session(&mut self, ctx: &Context) {
        if let Some(pending) = self.pending_restore_session.take()
            && self.sessions.iter().any(|session| session.id == pending)
        {
            self.select_session(ctx, pending);
            return;
        }
        if let Some(selected) = self.selected_session
            && !self.sessions.iter().any(|session| session.id == selected)
        {
            self.close_session();
        }
    }

    /// Draws modal dialogs.
    pub fn dialogs_ui(&mut self, ctx: &Context) {
        match self.dialog {
            Dialog::CreateProject => self.create_project_dialog(ctx),
            Dialog::NewSession => self.new_session_dialog(ctx),
            Dialog::Settings => self.settings_ui(ctx),
            Dialog::ConfirmUndo => self.undo_dialog(ctx),
            Dialog::None => {}
        }
    }

    fn create_project_dialog(&mut self, ctx: &Context) {
        let colors = theme::colors(ctx);
        let mut close = false;
        let mut submit = false;
        let pending = self.new_project.pending.is_some();

        Window::new("New project")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 64.0).clamp(260.0, 420.0));
                components::section(ui, "Name", &colors);
                ui.add(
                    TextEdit::singleline(&mut self.new_project.name)
                        .desired_width(f32::INFINITY)
                        .font(TextStyle::Monospace)
                        .hint_text("my-project"),
                );
                ui.add_space(space::SM);
                components::section(ui, "Description (optional)", &colors);
                ui.add(
                    TextEdit::multiline(&mut self.new_project.description)
                        .desired_width(f32::INFINITY)
                        .desired_rows(2),
                );
                ui.add_space(space::SM);
                components::section(ui, "Git URL (optional)", &colors);
                ui.add(
                    TextEdit::singleline(&mut self.new_project.git_url)
                        .desired_width(f32::INFINITY)
                        .font(TextStyle::Monospace)
                        .hint_text("https://github.com/owner/repo"),
                );
                components::hint(
                    ui,
                    "Importing a Git repository requires project sync on the server.",
                    &colors,
                );
                ui.add_space(space::MD);
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                    let can_submit = !self.new_project.name.trim().is_empty() && !pending;
                    if ui
                        .add_enabled(
                            can_submit,
                            components::primary_button("Create project", &colors),
                        )
                        .clicked()
                    {
                        submit = true;
                    }
                    if pending {
                        ui.spinner();
                    }
                });
            });

        if close {
            self.dialog = Dialog::None;
        }
        if submit && !pending {
            let name = self.new_project.name.trim().to_owned();
            if name.is_empty() {
                return;
            }
            let request = CreateProjectRequest {
                name,
                description: nonempty(&self.new_project.description),
                git_url: nonempty(&self.new_project.git_url),
                sandbox_image: None,
            };
            let api = self.api.clone();
            self.new_project.pending =
                task::spawn(async move { api.create_project(&request).await });
        }
    }

    fn new_session_dialog(&mut self, ctx: &Context) {
        let colors = theme::colors(ctx);
        let mut close = false;
        let mut submit = false;
        let pending = self.new_session.pending.is_some();
        let models = self.settings_data.models.clone().unwrap_or_default();
        let project = self.selected_project;

        Window::new("New session")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 64.0).clamp(280.0, 440.0));
                if project.is_none() {
                    components::hint(ui, "Select a project first.", &colors);
                }
                components::section(ui, "Title (optional)", &colors);
                ui.add(
                    TextEdit::singleline(&mut self.new_session.title)
                        .desired_width(f32::INFINITY)
                        .font(TextStyle::Monospace)
                        .hint_text("the server picks a title when empty"),
                );
                ui.add_space(space::SM);
                components::section(ui, "Model", &colors);
                let selected_label = self
                    .new_session
                    .model
                    .clone()
                    .unwrap_or_else(|| "server default".to_owned());
                ComboBox::from_id_salt("new-session-model")
                    .selected_text(RichText::new(selected_label).monospace())
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.new_session.model, None, "server default");
                        for model in &models {
                            let qualified = model.qualified_id();
                            ui.selectable_value(
                                &mut self.new_session.model,
                                Some(qualified.clone()),
                                format!("{qualified} · {}", model.name),
                            );
                        }
                    });
                if models.is_empty() {
                    components::hint(
                        ui,
                        "No models reported yet. Configure a provider in settings.",
                        &colors,
                    );
                }
                ui.add_space(space::MD);
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                    let can_submit = project.is_some() && !pending;
                    if ui
                        .add_enabled(
                            can_submit,
                            components::primary_button("Start session", &colors),
                        )
                        .clicked()
                    {
                        submit = true;
                    }
                    if pending {
                        ui.spinner();
                    }
                });
            });

        if close {
            self.dialog = Dialog::None;
        }
        if submit
            && !pending
            && let Some(project) = project
        {
            let request = CreateSessionRequest {
                project_id: project,
                title: nonempty(&self.new_session.title),
                agent: None,
                model: self.new_session.model.clone(),
            };
            let api = self.api.clone();
            self.new_session.pending =
                task::spawn(async move { api.create_session(&request).await });
        }
    }

    /// Draws the command palette.
    pub fn palette_ui(&mut self, ctx: &Context) {
        if !self.palette.open {
            return;
        }
        let colors = theme::colors(ctx);

        let down =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
        let up =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
        let enter =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));

        let actions = self.palette_actions();
        let query = self.palette.query.to_lowercase();
        let filtered: Vec<&PaletteAction> = actions
            .iter()
            .filter(|action| {
                query.is_empty()
                    || action.label.to_lowercase().contains(&query)
                    || action.hint.to_lowercase().contains(&query)
            })
            .collect();
        let count = filtered.len();

        if down && count > 0 {
            self.palette.selected = (self.palette.selected + 1).min(count - 1);
        }
        if up {
            self.palette.selected = self.palette.selected.saturating_sub(1);
        }
        if self.palette.selected >= count {
            self.palette.selected = count.saturating_sub(1);
        }

        let mut run: Option<PaletteActionKind> = None;
        egui::Area::new(egui::Id::unique("smutje-palette"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 64.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(colors.surface)
                    .stroke(egui::Stroke::new(1.0, colors.border))
                    .corner_radius(5)
                    .inner_margin(theme::margin(space::MD))
                    .show(ui, |ui| {
                        ui.set_width(568.0_f32.min(ui.ctx().viewport_rect().width() - 24.0));
                        let response = ui.add(
                            TextEdit::singleline(&mut self.palette.query)
                                .desired_width(f32::INFINITY)
                                .font(TextStyle::Monospace)
                                .hint_text("switch project or session, run a command"),
                        );
                        if self.palette.focus {
                            response.request_focus();
                            self.palette.focus = false;
                        }
                        ui.add_space(space::SM);
                        egui::ScrollArea::vertical()
                            .max_height(340.0)
                            .show(ui, |ui| {
                                if filtered.is_empty() {
                                    components::hint(ui, "No matches.", &colors);
                                }
                                for (index, action) in filtered.iter().enumerate() {
                                    let selected = index == self.palette.selected;
                                    let row = if selected {
                                        egui::Button::new(RichText::new(&action.label).monospace())
                                            .fill(colors.accent_weak)
                                            .frame(true)
                                    } else {
                                        egui::Button::new(RichText::new(&action.label).monospace())
                                            .fill(egui::Color32::TRANSPARENT)
                                            .frame(false)
                                    };
                                    let response = ui.add_sized([ui.available_width(), 28.0], row);
                                    ui.label(
                                        RichText::new(&action.hint).small().color(colors.muted),
                                    );
                                    ui.add_space(space::XS);
                                    if response.clicked() {
                                        run = Some(action.kind.clone());
                                    }
                                }
                            });
                    });
            });

        if enter
            && count > 0
            && let Some(action) = filtered.get(self.palette.selected)
        {
            run = Some(action.kind.clone());
        }
        if let Some(kind) = run {
            self.palette.open = false;
            self.run_palette(ctx, kind);
        }
    }

    fn palette_actions(&self) -> Vec<PaletteAction> {
        let mut actions = Vec::new();
        for project in &self.projects {
            actions.push(PaletteAction {
                label: format!("Switch project · {}", project.name),
                hint: "project".to_owned(),
                kind: PaletteActionKind::Project(project.id),
            });
        }
        for session in &self.sessions {
            actions.push(PaletteAction {
                label: format!("Open session · {}", session.title),
                hint: format!(
                    "{} · {}",
                    components::session_status_style(session.status, &theme::dark()).0,
                    session
                        .model
                        .clone()
                        .unwrap_or_else(|| "server default".to_owned())
                ),
                kind: PaletteActionKind::Session(session.id),
            });
        }
        actions.push(PaletteAction {
            label: "New session".to_owned(),
            hint: "command".to_owned(),
            kind: PaletteActionKind::NewSession,
        });
        actions.push(PaletteAction {
            label: "New project".to_owned(),
            hint: "command".to_owned(),
            kind: PaletteActionKind::NewProject,
        });
        actions.push(PaletteAction {
            label: "Reload current view".to_owned(),
            hint: "command".to_owned(),
            kind: PaletteActionKind::Refresh,
        });
        actions.push(PaletteAction {
            label: "Focus message input".to_owned(),
            hint: "command".to_owned(),
            kind: PaletteActionKind::FocusInput,
        });
        actions.push(PaletteAction {
            label: "Show files".to_owned(),
            hint: "panel".to_owned(),
            kind: PaletteActionKind::Files,
        });
        actions.push(PaletteAction {
            label: "Show working-copy diff".to_owned(),
            hint: "panel".to_owned(),
            kind: PaletteActionKind::Diff,
        });
        actions.push(PaletteAction {
            label: "Show jj change log".to_owned(),
            hint: "panel".to_owned(),
            kind: PaletteActionKind::Sync,
        });
        actions.push(PaletteAction {
            label: "Toggle projects panel".to_owned(),
            hint: "layout".to_owned(),
            kind: PaletteActionKind::ToggleLeft,
        });
        actions.push(PaletteAction {
            label: "Settings".to_owned(),
            hint: "command".to_owned(),
            kind: PaletteActionKind::Settings,
        });
        actions.push(PaletteAction {
            label: "Sign out".to_owned(),
            hint: "account".to_owned(),
            kind: PaletteActionKind::Logout,
        });
        actions
    }

    fn run_palette(&mut self, ctx: &Context, kind: PaletteActionKind) {
        match kind {
            PaletteActionKind::Project(project) => self.select_project(ctx, project),
            PaletteActionKind::Session(session) => self.select_session(ctx, session),
            PaletteActionKind::NewProject => self.open_new_project(),
            PaletteActionKind::NewSession => self.open_new_session(),
            PaletteActionKind::Refresh => self.refresh_current(ctx),
            PaletteActionKind::FocusInput => {
                self.mobile_tab = MobileTab::Chat;
                self.focus_composer = true;
            }
            PaletteActionKind::Files => {
                self.right_tab = ContextTab::Files;
                self.right_open = true;
                self.mobile_tab = MobileTab::Files;
            }
            PaletteActionKind::Diff => {
                self.right_tab = ContextTab::Diff;
                self.right_open = true;
                self.mobile_tab = MobileTab::Diff;
                if let Some(project) = self.selected_project {
                    self.load_sync_diff(project);
                }
            }
            PaletteActionKind::Sync => {
                self.right_tab = ContextTab::Sync;
                self.right_open = true;
                self.mobile_tab = MobileTab::Sync;
                if let Some(project) = self.selected_project {
                    self.load_sync(project);
                }
            }
            PaletteActionKind::ToggleLeft => self.left_open = !self.left_open,
            PaletteActionKind::Settings => self.open_settings(),
            PaletteActionKind::Logout => self.logout(),
        }
    }
}

#[derive(Debug, Clone)]
struct PaletteAction {
    label: String,
    hint: String,
    kind: PaletteActionKind,
}

#[derive(Debug, Clone)]
enum PaletteActionKind {
    Project(ProjectId),
    Session(SessionId),
    NewProject,
    NewSession,
    Refresh,
    FocusInput,
    Files,
    Diff,
    Sync,
    ToggleLeft,
    Settings,
    Logout,
}

fn chrome_frame(colors: &Colors) -> Frame {
    Frame::new()
        .fill(colors.surface)
        .inner_margin(theme::margin_xy(space::MD, space::XS))
}

fn status_frame(colors: &Colors) -> Frame {
    // The status strip is intentionally dense: horizontal padding only.
    Frame::new()
        .fill(colors.surface)
        .inner_margin(theme::margin_xy(space::MD, space::XXS))
}

fn side_panel_frame(colors: &Colors) -> Frame {
    Frame::new()
        .fill(colors.surface)
        .inner_margin(theme::margin(space::MD))
}

fn mobile_tab_frame(colors: &Colors) -> Frame {
    // Extra bottom inset keeps the tab bar clear of the home indicator on phones.
    Frame::new()
        .fill(colors.surface)
        .inner_margin(theme::margin_ltrb(
            space::MD,
            space::SM,
            space::MD,
            space::MD,
        ))
}

fn connection_style(
    connection: &crate::state::ConnectionState,
    colors: &Colors,
) -> (egui::Color32, &'static str) {
    match connection {
        crate::state::ConnectionState::Online => (colors.accent, "online"),
        crate::state::ConnectionState::Checking => (colors.warn, "checking"),
        crate::state::ConnectionState::Offline(_) => (colors.danger, "offline"),
        crate::state::ConnectionState::Unknown => (colors.muted, "not connected"),
    }
}

fn status_glyph(status: SessionStatus) -> &'static str {
    match status {
        SessionStatus::Active => ">",
        SessionStatus::Idle => ".",
        SessionStatus::WaitingForPermission => "!",
        SessionStatus::Migrating => "~",
        SessionStatus::Archived => "#",
    }
}

fn short_id(id: &str) -> String {
    id.chars().take(8).collect()
}

fn nonempty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}
