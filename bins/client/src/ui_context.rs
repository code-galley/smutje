// SPDX-License-Identifier: AGPL-3.0-or-later
//! Files, diff, and jj context panels plus their data loading.

use egui::{CollapsingHeader, Frame, Label, RichText, ScrollArea, TextEdit, Ui, Window};
use smutje_protocol::{FileEntry, ProjectId, SyncChange, SyncChangeStatus, SyncFileDiff};

use crate::{
    app::ClientApp,
    reducer::short_time,
    router::LayoutClass,
    state::{ContextTab, Dialog, SyncActionKind},
    task, theme,
    theme::{Colors, space},
    ui::{
        chat_sidebar::NOT_REPORTED,
        mcp::{self, McpPanelBody},
        primitives::{self, danger_button, error_banner, hint, primary_button, secondary_button},
        text,
    },
};

impl ClientApp {
    /// The six tab buttons every version of the context panel draws (D-29).
    ///
    /// At Compact this strip is the only part of the panel still mounted, so it
    /// is a function the expanded panel and the compact shell both call — the
    /// strip can never drift from the panel's own tabs.
    ///
    /// The array below is the one site a new variant does not break: every
    /// other match over [`ContextTab`] is exhaustive and the compiler names it,
    /// but a missing entry here would leave the tab in the type and nowhere on
    /// screen. `the_todo_tab_is_on_the_strip` is what catches that.
    pub fn context_tabs(&self, ui: &mut Ui) -> Option<ContextTab> {
        let colors = theme::colors(ui.ctx());
        let mut chosen = None;
        ui.horizontal(|ui| {
            for tab in [
                ContextTab::Files,
                ContextTab::Editor,
                ContextTab::Diff,
                ContextTab::Sync,
                ContextTab::Todo,
                ContextTab::Mcp,
            ] {
                let active = self.right_tab == tab;
                let button = egui::Button::new(
                    RichText::new(tab.label())
                        .small()
                        .strong()
                        .color(if active { colors.bg_app } else { colors.text }),
                )
                .fill(if active {
                    colors.accent
                } else {
                    colors.bg_raised
                })
                .stroke(egui::Stroke::new(1.0, colors.border))
                .corner_radius(3);
                if ui.add(button).clicked() {
                    chosen = Some(tab);
                }
            }
        });
        chosen
    }

    /// Switches the panel's tab and loads whatever the new tab needs.
    pub(crate) fn select_context_tab(&mut self, ctx: &egui::Context, tab: ContextTab) {
        if tab == self.right_tab {
            return;
        }
        self.right_tab = tab;
        match tab {
            ContextTab::Files => {
                if self.files.root.is_none()
                    && let Some(project) = self.selected_project
                {
                    self.load_tree_root(ctx, project);
                }
            }
            ContextTab::Editor => {}
            ContextTab::Diff => {
                if let Some(project) = self.selected_project {
                    self.load_sync_diff(project);
                }
            }
            ContextTab::Sync => {
                if let Some(project) = self.selected_project {
                    self.load_sync(project);
                }
            }
            // Nothing to fetch: the list is already in `SessionState`, and
            // inventing a route for it would make the panel depend on one that
            // does not exist.
            ContextTab::Todo => {}
            // One shared source for the panel and focus mode's sheet; loaded
            // once per project, or again from the panel's refresh control.
            ContextTab::Mcp => self.ensure_mcp_loaded(),
        }
    }

    /// The right-hand context panel (Files, Diff, jj).
    ///
    /// `compact` says the panel is drawn as an overlay over the main column, so
    /// its `×` closes the overlay rather than the desktop panel (D-29, D-31).
    pub fn context_panel(&mut self, ui: &mut Ui, compact: bool) {
        let ctx = ui.ctx().clone();
        let mut chosen = self.right_tab;

        ui.horizontal(|ui| {
            if let Some(tab) = self.context_tabs(ui) {
                chosen = tab;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // SESSION-09: the small class gives a button no minimum, so at
                // phone width the panel's `×` asks for the touch floor itself.
                // Its accessible name is the word, never the glyph.
                let hide = ui
                    .add(
                        egui::Button::new("×")
                            .small()
                            .min_size(primitives::touch_min_size(ui)),
                    )
                    .on_hover_text("Hide panel");
                hide.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, "Hide panel")
                });
                if hide.clicked() {
                    if compact {
                        self.context_overlay_open = false;
                    } else {
                        // The desktop panel's collapsed state is a per-class
                        // preference, so it writes through to `Persisted`. The
                        // overlay's is view state — a fresh compact frame opens
                        // closed — and stays volatile.
                        self.right_open = false;
                        let layout = LayoutClass::from_width(ctx.viewport_rect().width());
                        self.persist_open_flags(layout);
                    }
                }
            });
        });
        ui.add_space(space::P8);

        self.select_context_tab(&ctx, chosen);

        match self.right_tab {
            ContextTab::Files => self.files_panel(ui),
            ContextTab::Editor => self.editor_panel(ui),
            ContextTab::Diff => self.diff_panel(ui),
            ContextTab::Sync => self.sync_panel(ui),
            ContextTab::Todo => self.todo_panel(ui),
            ContextTab::Mcp => self.mcp_panel(ui),
        }
    }

    /// The agent's todo list, drawn from state rather than from the stream
    /// (`docs/ui-design.md` §4.1, D-41).
    ///
    /// There is no control here: the list belongs to the agent, and a client
    /// that cannot honour an edit must not offer one. The mapping from the
    /// reducer's status string is `TodoItem::from_status` so it is tested once
    /// beside the component instead of improvised at this call site.
    fn todo_panel(&self, ui: &mut Ui) {
        let colors = theme::colors(ui.ctx());
        let items: Vec<crate::ui::todo_list::TodoItem> = self
            .session
            .todos
            .iter()
            .map(|todo| {
                crate::ui::todo_list::TodoItem::from_status(todo.content.clone(), &todo.status)
            })
            .collect();

        if items.is_empty() {
            // An empty box would read as a failed load; an honest absence is
            // the milestone's rule for a state nothing has reported yet.
            hint(ui, "No todos reported yet.", &colors);
            return;
        }

        ui.label(
            RichText::new(crate::ui::todo_list::todo_progress(&items))
                .small()
                .color(colors.text_muted),
        );
        ui.add_space(space::P4);
        ScrollArea::vertical()
            .id_salt("context-todos")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                crate::ui::todo_list::TodoList::new(&items).show(ui, &colors);
            });
    }

    /// Fetches the root file tree for a project.
    pub fn load_tree_root(&mut self, _ctx: &egui::Context, project: ProjectId) {
        let api = self.api.clone();
        self.files.root_pending = task::spawn(async move {
            let result = api.tree(project, "").await;
            (project, result)
        });
    }

    fn load_dir(&mut self, project: ProjectId, path: &str) {
        if self.files.dir_pending.contains_key(path) {
            return;
        }
        let api = self.api.clone();
        let requested = path.to_owned();
        if let Some(promise) = task::spawn(async move {
            let result = api.tree(project, &requested).await;
            (project, requested, result)
        }) {
            self.files.dir_pending.insert(path.to_owned(), promise);
        } else {
            self.toast_error("Async runtime unavailable");
        }
    }

    fn toggle_dir(&mut self, project: ProjectId, path: &str) {
        if self.files.expanded.contains(path) {
            self.files.expanded.remove(path);
        } else {
            self.files.expanded.insert(path.to_owned());
            if !self.files.dirs.contains_key(path) {
                self.load_dir(project, path);
            }
        }
    }

    /// Opens a file in the editor.
    pub fn load_file(&mut self, _project: ProjectId, path: &str) {
        self.files.selected = Some(path.to_owned());
        self.files.error = None;
        self.open_editor_path(path.to_owned());
    }

    /// Fetches jj status for a project.
    pub fn load_sync(&mut self, project: ProjectId) {
        if self.sync.project != Some(project) {
            self.sync.status = None;
            self.sync.diff = None;
            self.sync.attempted_status = false;
            self.sync.attempted_diff = false;
        }
        self.sync.project = Some(project);
        self.sync.attempted_status = true;
        let api = self.api.clone();
        self.sync.status_pending = task::spawn(async move {
            let result = api.sync_status(project).await;
            (project, result)
        });
    }

    /// Fetches the working-copy diff for a project.
    pub fn load_sync_diff(&mut self, project: ProjectId) {
        if self.sync.project != Some(project) {
            self.sync.status = None;
            self.sync.diff = None;
            self.sync.attempted_status = false;
            self.sync.attempted_diff = false;
        }
        self.sync.project = Some(project);
        self.sync.attempted_diff = true;
        let api = self.api.clone();
        self.sync.diff_pending = task::spawn(async move {
            let result = api.sync_diff(project).await;
            (project, result)
        });
    }

    /// Fetches the project's MCP server status.
    ///
    /// One request per call: a project change clears the previous list, and the
    /// caller decides when to call (first tab open, focus route, refresh).
    pub fn load_mcp(&mut self, project: ProjectId) {
        if self.mcp.project != Some(project) {
            self.mcp.servers = None;
            self.mcp.error = None;
            self.mcp.attempted = false;
        }
        self.mcp.project = Some(project);
        self.mcp.attempted = true;
        self.mcp.error = None;
        let api = self.api.clone();
        self.mcp.pending = task::spawn(async move {
            let result = api.mcp_servers(project).await;
            (project, result)
        });
    }

    /// Loads MCP status once per project, for a surface that has not asked yet.
    ///
    /// `attempted` is what makes this safe to call from a draw pass: the first
    /// frame that needs the list spawns one promise, and every later frame is a
    /// no-op. A failed request is not retried per frame — the panel's refresh
    /// control is the explicit retry.
    pub(crate) fn ensure_mcp_loaded(&mut self) {
        if self.mcp.attempted {
            return;
        }
        if let Some(project) = self.selected_project {
            self.load_mcp(project);
        }
    }

    /// The project's configured MCP servers, from the one list focus mode's
    /// sheet also reads.
    ///
    /// Before the list has loaded the panel says [`NOT_REPORTED`]; an empty
    /// list is a different answer and says [`mcp::NO_MCP_SERVERS`]. Both are
    /// painted as words, never as an empty box.
    fn mcp_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let colors = theme::colors(&ctx);
        let Some(project) = self.selected_project else {
            hint(ui, "Select a project to see its MCP servers.", &colors);
            return;
        };

        // The tab route (`select_context_tab`) normally gets here first; this
        // covers a panel drawn without a tab switch and is a no-op afterwards.
        self.ensure_mcp_loaded();

        let mut refresh = false;
        ui.horizontal(|ui| {
            primitives::section_label(ui, "MCP servers", &colors);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // SESSION-09: the small class gives no minimum; the reload
                // control is raised to the phone's touch floor where it is
                // drawn, and named by the word rather than the glyph.
                let reload = ui
                    .add(
                        egui::Button::new("↻")
                            .small()
                            .min_size(primitives::touch_min_size(ui)),
                    )
                    .on_hover_text("Reload MCP servers");
                reload.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, "Reload MCP servers")
                });
                if reload.clicked() {
                    refresh = true;
                }
            });
        });
        ui.add_space(space::P4);

        if refresh {
            // The same reload convention as the jj panel: drop the old answer
            // so a stale list cannot sit beside a fresher one, and let the
            // spinner say the request is in flight.
            self.mcp.servers = None;
            self.mcp.error = None;
            self.load_mcp(project);
        }

        if let Some(error) = &self.mcp.error {
            error_banner(ui, &colors, error);
            ui.add_space(space::P4);
        }

        ScrollArea::vertical()
            .id_salt("context-mcp")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.mcp.pending.is_some() && self.mcp.servers.is_none() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        hint(ui, NOT_REPORTED, &colors);
                    });
                    return;
                }
                match mcp::panel_body(self.mcp.servers.as_deref()) {
                    McpPanelBody::NotReported => hint(ui, NOT_REPORTED, &colors),
                    McpPanelBody::Empty => hint(ui, mcp::NO_MCP_SERVERS, &colors),
                    McpPanelBody::Servers(rows) => {
                        for row in &rows {
                            mcp::show_row(ui, row, &colors);
                        }
                    }
                }
            });
    }

    fn run_checkpoint(&mut self, project: ProjectId) {
        let message = {
            let trimmed = self.sync.checkpoint_message.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        };
        let api = self.api.clone();
        self.sync.action = task::spawn(async move {
            let result = api.sync_checkpoint(project, message).await.map(Some);
            (project, SyncActionKind::Checkpoint, result)
        });
    }

    fn run_fetch(&mut self, project: ProjectId) {
        let api = self.api.clone();
        self.sync.action = task::spawn(async move {
            let result = api
                .sync_fetch(project)
                .await
                .map(|()| None::<smutje_protocol::SyncCheckpointResponse>);
            (project, SyncActionKind::Fetch, result)
        });
    }

    fn run_undo(&mut self, project: ProjectId) {
        let api = self.api.clone();
        self.sync.action = task::spawn(async move {
            let result = api
                .sync_undo(project)
                .await
                .map(|()| None::<smutje_protocol::SyncCheckpointResponse>);
            (project, SyncActionKind::Undo, result)
        });
    }

    /// Polls file and jj promises.
    pub fn poll_context(&mut self, ctx: &egui::Context) {
        if let Some((project, result)) = task::take_ready(&mut self.files.root_pending)
            && self.selected_project == Some(project)
        {
            match result {
                Ok(tree) => {
                    self.files.root = Some(tree);
                    self.files.error = None;
                }
                Err(error) => {
                    self.files.error = Some(error.to_string());
                    self.note_error(&error);
                }
            }
        }

        let ready_dirs: Vec<String> = self
            .files
            .dir_pending
            .iter()
            .filter(|(_, promise)| promise.poll().is_ready())
            .map(|(path, _)| path.clone())
            .collect();
        for path in ready_dirs {
            let key = path.clone();
            let Some(promise) = self.files.dir_pending.remove(&path) else {
                continue;
            };
            match promise.try_take() {
                Ok((project, _path, Ok(tree))) => {
                    if self.selected_project == Some(project) {
                        self.files.dirs.insert(key, tree);
                    }
                }
                Ok((_, _, Err(error))) => {
                    self.files.error = Some(error.to_string());
                }
                Err(promise) => {
                    self.files.dir_pending.insert(key, promise);
                }
            }
        }

        if let Some((project, result)) = task::take_ready(&mut self.sync.status_pending)
            && self.selected_project == Some(project)
        {
            match result {
                Ok(status) => {
                    self.sync.status = Some(status);
                    self.sync.error = None;
                }
                Err(error) => {
                    self.sync.error = Some(error.to_string());
                    self.note_error(&error);
                }
            }
        }

        if let Some((project, result)) = task::take_ready(&mut self.sync.diff_pending)
            && self.selected_project == Some(project)
        {
            match result {
                Ok(diff) => {
                    self.sync.diff = Some(diff);
                    self.sync.error = None;
                }
                Err(error) => {
                    self.sync.error = Some(error.to_string());
                    self.note_error(&error);
                }
            }
        }

        if let Some((project, kind, result)) = task::take_ready(&mut self.sync.action)
            && self.selected_project == Some(project)
        {
            match result {
                Ok(checkpoint) => {
                    match &checkpoint {
                        Some(response) if !response.conflicts.is_empty() => {
                            self.toast_info(format!(
                                "{} finished with {} conflict(s)",
                                kind.label(),
                                response.conflicts.len()
                            ));
                        }
                        Some(_) => {
                            self.toast_success(format!("{} pushed", kind.label()));
                        }
                        None => {
                            self.toast_success(format!("{} complete", kind.label()));
                        }
                    }
                    if kind == SyncActionKind::Checkpoint {
                        self.sync.checkpoint_message.clear();
                    }
                    self.load_sync(project);
                    self.load_sync_diff(project);
                    self.load_tree_root(ctx, project);
                }
                Err(error) => {
                    self.sync.error = Some(error.to_string());
                    self.note_error(&error);
                    self.toast_error(format!("{} failed: {error}", kind.label()));
                }
            }
        }
    }

    /// Polls the MCP listing promise.
    ///
    /// Kept apart from [`ClientApp::poll_context`] because the list is read by
    /// two surfaces, one of which (focus mode) mounts no context panel.
    pub fn poll_mcp(&mut self, _ctx: &egui::Context) {
        if let Some((project, result)) = task::take_ready(&mut self.mcp.pending)
            && self.selected_project == Some(project)
        {
            match result {
                Ok(servers) => {
                    self.mcp.servers = Some(servers);
                    self.mcp.error = None;
                }
                Err(error) => {
                    self.mcp.error = Some(error.to_string());
                    self.note_error(&error);
                }
            }
        }
    }

    pub fn files_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let colors = theme::colors(&ctx);
        let mut refresh = false;

        ui.horizontal(|ui| {
            primitives::section_label(ui, "Files", &colors);
            if let Some(project) = self.selected_project_meta() {
                ui.label(
                    RichText::new(&project.name)
                        .small()
                        .color(colors.text_muted),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // SESSION-09: the small class gives no minimum; the reload
                // control is raised to the phone's touch floor where it is
                // drawn, and named by the word rather than the glyph.
                let reload = ui
                    .add(
                        egui::Button::new("↻")
                            .small()
                            .min_size(primitives::touch_min_size(ui)),
                    )
                    .on_hover_text("Reload tree");
                reload.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, "Reload tree")
                });
                if reload.clicked() {
                    refresh = true;
                }
            });
        });
        ui.add_space(space::P4);

        if refresh && let Some(project) = self.selected_project {
            self.files.dirs.clear();
            self.files.expanded.clear();
            self.load_tree_root(&ctx, project);
        }

        if let Some(error) = &self.files.error {
            error_banner(ui, &colors, error);
        }

        let height = (ui.available_height() * 0.40).clamp(110.0, 320.0);
        ScrollArea::vertical()
            .id_salt("file-tree")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.files.root.is_none() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        hint(ui, "Loading tree", &colors);
                    });
                } else {
                    let entries = self
                        .files
                        .root
                        .as_ref()
                        .map(|tree| tree.entries.clone())
                        .unwrap_or_default();
                    if entries.is_empty() {
                        hint(ui, "This project has no files yet.", &colors);
                    }
                    if let Some(project) = self.selected_project {
                        self.file_tree_entries(ui, &entries, 0, project, &colors);
                    }
                }
            });

        ui.add_space(space::P8);
        ui.separator();
        ui.add_space(space::P4);
        hint(
            ui,
            "Select a file to open it in the editor. Edits are saved through the server.",
            &colors,
        );
        if let Some(path) = self.files.selected.clone() {
            ui.add_space(space::P4);
            ui.horizontal(|ui| {
                ui.add(
                    Label::new(RichText::new(&path).monospace().strong().color(colors.text))
                        .truncate(),
                );
                // SESSION-09: a word-labelled small button asks for the phone
                // floor itself; at desktop width `touch_min_size` is zero and
                // the control keeps the small class's size.
                let open = ui.add(
                    egui::Button::new("Open editor")
                        .small()
                        .min_size(primitives::touch_min_size(ui)),
                );
                if open.clicked() {
                    self.open_editor_path(path);
                }
            });
        }
    }

    fn file_tree_entries(
        &mut self,
        ui: &mut Ui,
        entries: &[FileEntry],
        depth: usize,
        project: ProjectId,
        colors: &Colors,
    ) {
        if depth > 32 {
            return;
        }
        for entry in entries {
            let is_dir = entry.is_dir;
            let expanded = is_dir && self.files.expanded.contains(&entry.path);
            let selected = !is_dir && self.files.selected.as_deref() == Some(entry.path.as_str());
            let glyph = if is_dir {
                if expanded { "▾" } else { "▸" }
            } else {
                "·"
            };
            let indent = depth as f32 * space::P12;

            // SESSION-09: a hand-allocated row is exactly as tall as it is
            // told, and at phone width a thumb needs the touch floor. The
            // desktop's 21 px row is unchanged (`touch_min_size` is
            // `Vec2::ZERO` above the phone boundary).
            let row_height = 21.0_f32.max(primitives::touch_min_size(ui).y);
            let (response, _) = primitives::clickable_row(ui, row_height, selected, colors, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(indent);
                    ui.label(
                        RichText::new(format!("{glyph} {}", entry.name))
                            .small()
                            .monospace()
                            .color(if is_dir {
                                colors.info
                            } else if selected {
                                colors.accent
                            } else {
                                colors.text
                            }),
                    );
                });
            });
            if response.clicked() {
                if is_dir {
                    self.toggle_dir(project, &entry.path);
                } else {
                    self.load_file(project, &entry.path);
                }
            }

            if is_dir && expanded {
                let children = self
                    .files
                    .dirs
                    .get(&entry.path)
                    .map(|tree| tree.entries.clone())
                    .unwrap_or_default();
                if children.is_empty() {
                    if self.files.dir_pending.contains_key(&entry.path) {
                        ui.horizontal(|ui| {
                            ui.add_space(indent + space::P12);
                            ui.spinner();
                        });
                    }
                } else {
                    self.file_tree_entries(ui, &children, depth + 1, project, colors);
                }
            }
        }
    }

    pub fn diff_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let colors = theme::colors(&ctx);
        let mut refresh = false;

        ui.horizontal(|ui| {
            primitives::section_label(ui, "Working-copy diff", &colors);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // SESSION-09: the small class gives no minimum; the reload
                // control is raised to the phone's touch floor where it is
                // drawn, and named by the word rather than the glyph.
                let reload = ui
                    .add(
                        egui::Button::new("↻")
                            .small()
                            .min_size(primitives::touch_min_size(ui)),
                    )
                    .on_hover_text("Reload diff");
                reload.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, "Reload diff")
                });
                if reload.clicked() {
                    refresh = true;
                }
            });
        });
        ui.add_space(space::P4);

        if let Some(project) = self.selected_project
            && (refresh || (!self.sync.attempted_diff && self.sync.diff.is_none()))
        {
            if refresh {
                self.sync.diff = None;
            }
            self.load_sync_diff(project);
        }

        if let Some(error) = &self.sync.error {
            error_banner(ui, &colors, error);
        }

        let mut hunk_actions: Vec<(String, Vec<(usize, bool)>)> = Vec::new();
        ScrollArea::vertical()
            .id_salt("diff-panel")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.sync.diff_pending.is_some() && self.sync.diff.is_none() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        hint(ui, "Loading diff", &colors);
                    });
                }

                if let Some(diff) = self.sync.diff.as_ref() {
                    if diff.files.is_empty() {
                        hint(
                            ui,
                            "The working copy is clean against the last checkpoint.",
                            &colors,
                        );
                    }
                    for file in &diff.files {
                        self.sync_file_ui(ui, file, &colors);
                    }
                }

                ui.add_space(space::P8);
                primitives::section_label(ui, "Live agent diffs", &colors);
                if self.session.live_diffs.is_empty() {
                    hint(
                        ui,
                        "File changes stream here while the agent is working.",
                        &colors,
                    );
                }
                for live in self.session.live_diffs.values() {
                    Frame::new()
                        .fill(colors.bg_panel)
                        .stroke(egui::Stroke::new(1.0, colors.border))
                        .corner_radius(4)
                        .inner_margin(theme::margin(space::P8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                primitives::chip(ui, "LIVE", colors.info, colors.bg_raised);
                                ui.add(
                                    Label::new(
                                        RichText::new(&live.path).monospace().color(colors.text),
                                    )
                                    .truncate(),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "+{} −{}",
                                        live.additions, live.deletions
                                    ))
                                    .small()
                                    .color(colors.text_muted),
                                );
                            });
                            ui.add_space(space::P2);
                            CollapsingHeader::new(
                                RichText::new("patch").small().color(colors.text_muted),
                            )
                            .id_salt(("live-diff", &live.path))
                            .default_open(true)
                            .show(ui, |ui| {
                                crate::ui::diff::show_patch(
                                    ui,
                                    &live.patch,
                                    self.persisted.compact_diffs,
                                    &colors,
                                );
                            });
                            let current = self
                                .editor
                                .store
                                .get(std::path::Path::new(&live.path))
                                .map(|document| document.buffer.text());
                            let disk = self
                                .editor
                                .tabs
                                .get(&live.path)
                                .and_then(|tab| tab.disk_text.clone());
                            ui.add_space(space::P4);
                            primitives::section_label(ui, "Hunks", &colors);
                            match (current, disk) {
                                (Some(current), Some(disk)) => {
                                    let actions = crate::ui_editor::live_diff_hunks_ui(
                                        ui, &live.path, &current, &disk, &colors,
                                    );
                                    if !actions.is_empty() {
                                        hunk_actions.push((live.path.clone(), actions));
                                    }
                                }
                                (Some(_), None) => {
                                    hint(ui, "Loading the disk version...", &colors);
                                }
                                _ => {
                                    hint(
                                        ui,
                                        "Open this file in the editor to accept hunks.",
                                        &colors,
                                    );
                                }
                            }
                        });
                    ui.add_space(space::P8);
                }
            });

        for (path, actions) in hunk_actions {
            crate::ui_editor::apply_hunk_actions(self, &path, &actions);
        }
    }

    fn sync_file_ui(&self, ui: &mut Ui, file: &SyncFileDiff, colors: &Colors) {
        Frame::new()
            .fill(colors.bg_panel)
            .stroke(egui::Stroke::new(1.0, colors.border))
            .corner_radius(4)
            .inner_margin(theme::margin(space::P8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    primitives::chip(
                        ui,
                        change_status_label(file.status),
                        sync_status_color(file.status, colors),
                        colors.bg_raised,
                    );
                    ui.add(
                        Label::new(RichText::new(&file.path).monospace().color(colors.text))
                            .truncate(),
                    );
                    ui.label(
                        RichText::new(format!("+{} −{}", file.additions, file.deletions))
                            .small()
                            .color(colors.text_muted),
                    );
                    if file.binary {
                        primitives::chip(ui, "BINARY", colors.warning, colors.bg_raised);
                    }
                });
                ui.add_space(space::P2);
                CollapsingHeader::new(RichText::new("patch").small().color(colors.text_muted))
                    .id_salt(("sync-diff", &file.path))
                    .default_open(true)
                    .show(ui, |ui| {
                        crate::ui::diff::show_patch(
                            ui,
                            &file.patch,
                            self.persisted.compact_diffs,
                            colors,
                        );
                    });
            });
        ui.add_space(space::P8);
    }

    pub fn sync_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let colors = theme::colors(&ctx);
        let Some(project) = self.selected_project else {
            hint(ui, "Select a project to see its jj log.", &colors);
            return;
        };

        if !self.sync.attempted_status && self.sync.status.is_none() {
            self.load_sync(project);
        }

        let status = self.sync.status.clone();
        let busy = self.sync.action.is_some();

        ui.horizontal(|ui| {
            primitives::section_label(ui, "Jujutsu", &colors);
            if let Some(status) = &status {
                ui.label(
                    RichText::new(format!(
                        "{} · {}",
                        if status.initialized {
                            "initialised"
                        } else {
                            "not initialised"
                        },
                        status.bookmark
                    ))
                    .small()
                    .color(colors.text_muted),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // SESSION-09: the small class gives no minimum; the reload
                // control is raised to the phone's touch floor where it is
                // drawn, and named by the word rather than the glyph.
                let reload = ui
                    .add(
                        egui::Button::new("↻")
                            .small()
                            .min_size(primitives::touch_min_size(ui)),
                    )
                    .on_hover_text("Reload jj state");
                reload.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, "Reload jj state")
                });
                if reload.clicked() {
                    self.sync.status = None;
                    self.sync.attempted_status = false;
                    self.load_sync(project);
                }
            });
        });

        ui.add_space(space::P4);
        if let Some(error) = &self.sync.error {
            error_banner(ui, &colors, error);
        }

        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.sync.checkpoint_message)
                    .desired_width((ui.available_width() - 280.0).max(100.0))
                    .hint_text("checkpoint message (optional)"),
            );
            if ui
                .add_enabled(!busy, primary_button("Checkpoint", &colors))
                .clicked()
            {
                self.run_checkpoint(project);
            }
            if ui.add_enabled(!busy, secondary_button("Fetch")).clicked() {
                self.run_fetch(project);
            }
            if ui
                .add_enabled(!busy, danger_button("Undo", &colors))
                .clicked()
            {
                self.dialog = Dialog::ConfirmUndo;
            }
            if busy {
                ui.spinner();
            }
        });
        ui.add_space(space::P4);
        hint(
            ui,
            "Checkpoint snapshots the working copy, describes it, and pushes. Undo replays the jj operation log.",
            &colors,
        );
        ui.add_space(space::P8);

        if let Some(checkpoint) = self.session.last_checkpoint.clone() {
            Frame::new()
                .fill(colors.bg_raised)
                .stroke(egui::Stroke::new(1.0, colors.border))
                .corner_radius(4)
                .inner_margin(theme::margin(space::P8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        primitives::chip(ui, "LAST CHECKPOINT", colors.accent, colors.bg_panel);
                        ui.label(
                            RichText::new(text::short_change(&checkpoint.change.change_id, 10))
                                .small()
                                .monospace()
                                .color(colors.text_muted),
                        );
                        ui.label(
                            RichText::new(if checkpoint.pushed {
                                "pushed"
                            } else {
                                "local only"
                            })
                            .small()
                            .color(if checkpoint.pushed {
                                colors.accent
                            } else {
                                colors.warning
                            }),
                        );
                    });
                });
            ui.add_space(space::P8);
        }

        if let Some(status) = &status {
            if !status.conflicts.is_empty() {
                Frame::new()
                    .fill(colors.bg_raised)
                    .stroke(egui::Stroke::new(1.0, colors.danger))
                    .corner_radius(4)
                    .inner_margin(theme::margin(space::P12))
                    .show(ui, |ui| {
                        primitives::section_label(ui, "Conflicts", &colors);
                        for conflict in &status.conflicts {
                            ui.add(
                                Label::new(
                                    RichText::new(format!(
                                        "⚠ {} — {}",
                                        conflict.path, conflict.detail
                                    ))
                                    .small()
                                    .color(colors.danger),
                                )
                                .wrap(),
                            );
                        }
                        hint(
                            ui,
                            "Resolve by editing the file (or asking the agent to) until jj sees one version, then checkpoint.",
                            &colors,
                        );
                    });
            }
            if !status.large_files.is_empty() {
                primitives::section_label(ui, "Large files", &colors);
                for file in &status.large_files {
                    ui.label(
                        RichText::new(format!(
                            "{} · {}",
                            file.path,
                            text::format_bytes(file.bytes)
                        ))
                        .small()
                        .color(colors.warning),
                    );
                }
            }
        }

        ui.add_space(space::P8);
        primitives::section_label(ui, "Change log", &colors);
        ScrollArea::vertical()
            .id_salt("jj-log")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.sync.status_pending.is_some() && status.is_none() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        hint(ui, "Loading jj log", &colors);
                    });
                }
                let Some(status) = &status else {
                    return;
                };
                if status.changes.is_empty() {
                    hint(ui, "No changes yet.", &colors);
                }
                let head = status.head.as_ref().map(|head| head.change_id.clone());
                for change in &status.changes {
                    self.change_ui(ui, change, head.as_deref(), &colors);
                }
            });
    }

    fn change_ui(&self, ui: &mut Ui, change: &SyncChange, head: Option<&str>, colors: &Colors) {
        let is_head = head == Some(change.change_id.as_str());
        Frame::new()
            .fill(if is_head {
                colors.bg_raised
            } else {
                colors.bg_panel
            })
            .stroke(egui::Stroke::new(
                1.0,
                if change.conflicted {
                    colors.danger
                } else {
                    colors.border
                },
            ))
            .corner_radius(4)
            .inner_margin(theme::margin(space::P8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(text::short_change(&change.change_id, 10))
                            .small()
                            .monospace()
                            .color(colors.accent),
                    );
                    if is_head {
                        primitives::chip(ui, "HEAD", colors.accent, colors.bg_panel);
                    }
                    if change.conflicted {
                        primitives::chip(ui, "CONFLICT", colors.danger, colors.bg_panel);
                    }
                    for bookmark in &change.bookmarks {
                        primitives::chip(ui, bookmark, colors.info, colors.bg_panel);
                    }
                    ui.label(
                        RichText::new(short_time(change.timestamp))
                            .small()
                            .color(colors.text_muted),
                    );
                });
                ui.add_space(space::P2);
                let description = text::first_line(&change.description);
                ui.add(
                    Label::new(
                        RichText::new(if description.is_empty() {
                            "(no description)"
                        } else {
                            description
                        })
                        .small()
                        .color(colors.text),
                    )
                    .truncate(),
                );
            });
        ui.add_space(space::P4);
    }

    /// Confirmation dialog for jj undo.
    pub fn undo_dialog(&mut self, ctx: &egui::Context) {
        let colors = theme::colors(ctx);
        let mut close = false;
        let mut confirm = false;
        Window::new("Undo the last jj operation?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 64.0).clamp(260.0, 420.0));
                ui.label(
                    RichText::new(
                        "Undo moves the working copy back one operation. Agent edits made since the last operation can be lost.",
                    )
                    .small()
                    .color(colors.text),
                );
                ui.add_space(space::P12);
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                    if ui
                        .add(danger_button("Undo operation", &colors))
                        .clicked()
                    {
                        confirm = true;
                    }
                });
            });
        if close {
            self.dialog = Dialog::None;
        }
        if confirm {
            self.dialog = Dialog::None;
            if let Some(project) = self.selected_project {
                self.run_undo(project);
            }
        }
    }
}

fn change_status_label(status: SyncChangeStatus) -> &'static str {
    match status {
        SyncChangeStatus::Added => "ADDED",
        SyncChangeStatus::Modified => "MODIFIED",
        SyncChangeStatus::Deleted => "DELETED",
        SyncChangeStatus::Renamed => "RENAMED",
        SyncChangeStatus::Copied => "COPIED",
        SyncChangeStatus::Unknown => "CHANGED",
    }
}

fn sync_status_color(status: SyncChangeStatus, colors: &Colors) -> egui::Color32 {
    match status {
        SyncChangeStatus::Added => colors.success_fg,
        SyncChangeStatus::Modified => colors.info,
        SyncChangeStatus::Deleted => colors.danger_fg,
        SyncChangeStatus::Renamed | SyncChangeStatus::Copied => colors.warning,
        SyncChangeStatus::Unknown => colors.text_muted,
    }
}

#[cfg(test)]
mod tests {
    use egui::vec2;

    use crate::{
        reducer::TodoItem,
        router::Screen,
        state::ContextTab,
        theme::ThemeChoice,
        ui::{fixtures, test_harness::Harness},
    };

    /// A settled Session frame for `app` at the desktop test size.
    fn session_frame(app: &mut crate::app::ClientApp) -> crate::ui::test_harness::Capture {
        app.router.go(Screen::Session);
        Harness::new(vec2(1440.0, 900.0), ThemeChoice::Dark).settle(|ui| app.frame_ui(ui))
    }

    /// The tab is in the type (the compiler names every exhaustive match) *and*
    /// on the strip. Only this test covers the literal array, which would
    /// otherwise ship a tab nobody can click (T-03-20).
    #[test]
    fn the_todo_tab_is_on_the_strip() {
        let mut app = fixtures::mid_stream().app();
        let capture = session_frame(&mut app);
        assert!(
            capture.texts.iter().any(|text| text == "TODO"),
            "the Todo tab is missing from the strip: {:?}",
            capture.texts
        );
    }

    /// An empty list says it has nothing; it does not paint an empty box.
    #[test]
    fn the_empty_panel_says_it_has_nothing() {
        let mut app = fixtures::mid_stream().app();
        app.right_tab = ContextTab::Todo;
        let capture = session_frame(&mut app);
        assert!(
            capture
                .texts
                .iter()
                .any(|text| text.contains("No todos reported yet.")),
            "the empty panel painted no sentence: {:?}",
            capture.texts
        );
        assert!(
            !capture.texts.iter().any(|text| text.contains("[ ]")),
            "the empty panel painted a checklist marker: {:?}",
            capture.texts
        );
    }

    /// The populated panel paints the list and its progress line, which proves
    /// the status mapping ran: a panel painting raw reducer strings could not
    /// produce `N of M done`.
    #[test]
    fn a_populated_panel_draws_the_list() {
        let mut app = fixtures::mid_stream().app();
        app.right_tab = ContextTab::Todo;
        app.session.todos = vec![
            TodoItem {
                id: "1".into(),
                content: "add a retry".into(),
                status: "in_progress".into(),
                priority: "high".into(),
            },
            TodoItem {
                id: "2".into(),
                content: "run the suite".into(),
                status: "completed".into(),
                priority: "medium".into(),
            },
        ];
        let capture = session_frame(&mut app);
        for signature in ["add a retry", "run the suite", "1 of 2 done"] {
            assert!(
                capture.texts.iter().any(|text| text.contains(signature)),
                "the populated panel is missing {signature:?}: {:?}",
                capture.texts
            );
        }
    }

    /// The MCP tab is in the type and on the strip, beside the five that
    /// already ship.
    #[test]
    fn the_mcp_tab_is_on_the_strip() {
        let mut app = fixtures::mid_stream().app();
        let capture = session_frame(&mut app);
        assert!(
            capture.label_center("MCP").is_some(),
            "the MCP tab is missing from the strip: {:?}",
            capture.texts
        );
    }

    /// The MCP panel lists every configured server in both themes at the two
    /// reference sizes, and the refresh control takes the phone floor.
    ///
    /// `context_panel` is rendered directly because the phone shell has no
    /// right panel or context-panel tab bar; the panel component itself must
    /// still hold up at 390×844, which is where `touch_min_size` is non-zero.
    /// The connected row shows its tool count, the failed row shows the
    /// server's own failure, and the disabled row is present rather than
    /// hidden.
    #[test]
    fn the_mcp_tab_lists_every_server_at_both_widths_in_both_themes() {
        for (width, height) in [(1440.0, 900.0), (390.0, 844.0)] {
            for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
                let case = format!("MCP panel {width}×{height} {theme:?}");
                let mut app = fixtures::mid_stream().app();
                app.right_tab = ContextTab::Mcp;
                app.mcp.servers = Some(crate::ui::mcp::sample_servers());
                app.mcp.attempted = true;
                app.mcp.project = app.selected_project;

                let capture = Harness::new(vec2(width, height), theme)
                    .settle(|ui| app.context_panel(ui, false));

                capture.assert_drew(
                    &case,
                    8,
                    &[
                        "MCP",
                        "MCP SERVERS",
                        "github",
                        "stdio",
                        "connected",
                        "7 tools",
                        "search",
                        "http",
                        "failed",
                        "connection refused",
                        "postgres",
                        "disabled",
                    ],
                );

                let reload = capture
                    .rect_of("Reload MCP servers")
                    .unwrap_or_else(|| panic!("{case}: the refresh control has no AccessKit name"));
                if width < 600.0 {
                    assert!(
                        reload.height() >= 43.5,
                        "{case}: the refresh control must meet the phone touch floor, \
                         measured {:?}",
                        reload.height()
                    );
                }
            }
        }
    }

    /// "Not loaded" and "loaded and empty" are two sentences, never one box.
    #[test]
    fn the_mcp_panel_speaks_its_absent_and_empty_states() {
        let mut app = fixtures::mid_stream().app();
        app.right_tab = ContextTab::Mcp;
        app.mcp.attempted = true;
        app.mcp.servers = None;
        let absent = Harness::new(vec2(340.0, 600.0), ThemeChoice::Dark)
            .settle(|ui| app.context_panel(ui, false));
        assert!(
            absent.texts.iter().any(|text| text == "not reported"),
            "an unloaded list must say `not reported`: {:?}",
            absent.texts
        );

        app.mcp.servers = Some(Vec::new());
        let empty = Harness::new(vec2(340.0, 600.0), ThemeChoice::Dark)
            .settle(|ui| app.context_panel(ui, false));
        assert!(
            empty
                .texts
                .iter()
                .any(|text| text.contains("No MCP servers are configured.")),
            "an empty list must say the project configures none: {:?}",
            empty.texts
        );
        assert!(
            !empty.texts.iter().any(|text| text == "not reported"),
            "an empty list is a fact, not an absence: {:?}",
            empty.texts
        );
    }
}
