// SPDX-License-Identifier: AGPL-3.0-or-later
//! Files, diff, and jj context panels plus their data loading.

use egui::{CollapsingHeader, Frame, Label, RichText, ScrollArea, TextEdit, Ui, Window};
use smutje_protocol::{FileEntry, ProjectId, SyncChange, SyncChangeStatus, SyncFileDiff};

use crate::{
    app::ClientApp,
    components,
    reducer::short_time,
    state::{ContextTab, Dialog, SyncActionKind},
    task, theme,
    theme::{Colors, space},
    ui::{primitives, text},
};

impl ClientApp {
    /// The four tab buttons every version of the context panel draws (D-29).
    ///
    /// At Compact this strip is the only part of the panel still mounted, so it
    /// is a function the expanded panel and the compact shell both call — the
    /// strip can never drift from the panel's own tabs.
    pub fn context_tabs(&self, ui: &mut Ui) -> Option<ContextTab> {
        let colors = theme::colors(ui.ctx());
        let mut chosen = None;
        ui.horizontal(|ui| {
            for tab in [
                ContextTab::Files,
                ContextTab::Editor,
                ContextTab::Diff,
                ContextTab::Sync,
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
                if ui.small_button("×").on_hover_text("Hide panel").clicked() {
                    if compact {
                        self.context_overlay_open = false;
                    } else {
                        self.right_open = false;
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
        }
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
                if ui.small_button("↻").on_hover_text("Reload tree").clicked() {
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
            components::error_banner(ui, &colors, error);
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
                        components::hint(ui, "Loading tree", &colors);
                    });
                } else {
                    let entries = self
                        .files
                        .root
                        .as_ref()
                        .map(|tree| tree.entries.clone())
                        .unwrap_or_default();
                    if entries.is_empty() {
                        components::hint(ui, "This project has no files yet.", &colors);
                    }
                    if let Some(project) = self.selected_project {
                        self.file_tree_entries(ui, &entries, 0, project, &colors);
                    }
                }
            });

        ui.add_space(space::P8);
        ui.separator();
        ui.add_space(space::P4);
        components::hint(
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
                if ui.small_button("Open editor").clicked() {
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

            let (response, _) = components::clickable_row(ui, 21.0, selected, colors, |ui| {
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
                if ui.small_button("↻").on_hover_text("Reload diff").clicked() {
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
            components::error_banner(ui, &colors, error);
        }

        let mut hunk_actions: Vec<(String, Vec<(usize, bool)>)> = Vec::new();
        ScrollArea::vertical()
            .id_salt("diff-panel")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.sync.diff_pending.is_some() && self.sync.diff.is_none() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        components::hint(ui, "Loading diff", &colors);
                    });
                }

                if let Some(diff) = self.sync.diff.as_ref() {
                    if diff.files.is_empty() {
                        components::hint(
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
                    components::hint(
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
                                    components::hint(ui, "Loading the disk version...", &colors);
                                }
                                _ => {
                                    components::hint(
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
            components::hint(ui, "Select a project to see its jj log.", &colors);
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
                if ui
                    .small_button("↻")
                    .on_hover_text("Reload jj state")
                    .clicked()
                {
                    self.sync.status = None;
                    self.sync.attempted_status = false;
                    self.load_sync(project);
                }
            });
        });

        ui.add_space(space::P4);
        if let Some(error) = &self.sync.error {
            components::error_banner(ui, &colors, error);
        }

        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.sync.checkpoint_message)
                    .desired_width((ui.available_width() - 280.0).max(100.0))
                    .hint_text("checkpoint message (optional)"),
            );
            if ui
                .add_enabled(!busy, components::primary_button("Checkpoint", &colors))
                .clicked()
            {
                self.run_checkpoint(project);
            }
            if ui
                .add_enabled(!busy, components::secondary_button("Fetch"))
                .clicked()
            {
                self.run_fetch(project);
            }
            if ui
                .add_enabled(!busy, components::danger_button("Undo", &colors))
                .clicked()
            {
                self.dialog = Dialog::ConfirmUndo;
            }
            if busy {
                ui.spinner();
            }
        });
        ui.add_space(space::P4);
        components::hint(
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
                            RichText::new(short_change(&checkpoint.change.change_id))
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
                        components::hint(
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
                        components::hint(ui, "Loading jj log", &colors);
                    });
                }
                let Some(status) = &status else {
                    return;
                };
                if status.changes.is_empty() {
                    components::hint(ui, "No changes yet.", &colors);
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
                        RichText::new(short_change(&change.change_id))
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
                        .add(components::danger_button("Undo operation", &colors))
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

fn short_change(change_id: &str) -> String {
    let short: String = change_id.chars().take(10).collect();
    if change_id.chars().count() > 10 {
        format!("{short}…")
    } else {
        short
    }
}
