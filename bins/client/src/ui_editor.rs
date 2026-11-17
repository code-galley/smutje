// SPDX-License-Identifier: AGPL-3.0-or-later
//! Editable file tabs: buffer mirroring, LSP popups, diagnostics, and hunks.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui::text::{CCursor, CCursorRange};
use egui::{
    Align2, Color32, Context, Frame, Id, RichText, ScrollArea, Sense, TextEdit, TextStyle, Ui,
};
use smutje_editor::{HighlightKind, Key, Language, LineHighlights, VimMode, highlight_line};
use smutje_protocol::{
    CodeLocation, DiagnosticsRequest, EditorSeverity, FormatRequest, LspPositionRequest,
    RenameRequest, TextEdit as ProtocolTextEdit,
};

use crate::{
    app::ClientApp,
    components, editor_util,
    state::{CompletionPopup, ContextTab, HoverPopup, LocationKind, LocationsPopup, MobileTab},
    task, theme,
    theme::{Colors, Syntax, space},
    ui::{
        diff::{DiffKind, DiffRow},
        primitives,
    },
};

/// Stable id of the editor text field for a path.
#[must_use]
pub fn editor_text_id(path: &str) -> Id {
    Id::unique(("smutje-editor-text", path))
}

impl ClientApp {
    /// Polls file reads, saves, diagnostics, and LSP requests.
    pub fn poll_editor(&mut self, ctx: &Context) {
        let ready: Vec<String> = self
            .editor
            .pending_read
            .iter()
            .filter(|(_, promise)| promise.poll().is_ready())
            .map(|(path, _)| path.clone())
            .collect();
        for path in ready {
            let Some(promise) = self.editor.pending_read.remove(&path) else {
                continue;
            };
            match promise.try_take() {
                Ok((path, Ok(file))) => {
                    let focus = !self.editor.pending_edits.contains_key(&path);
                    self.open_document(path, file.content, focus);
                }
                Ok((_, Err(error))) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not open file: {error}"));
                }
                Err(promise) => {
                    self.editor.pending_read.insert(path, promise);
                }
            }
        }

        let ready: Vec<String> = self
            .editor
            .disk_pending
            .iter()
            .filter(|(_, promise)| promise.poll().is_ready())
            .map(|(path, _)| path.clone())
            .collect();
        for path in ready {
            let Some(promise) = self.editor.disk_pending.remove(&path) else {
                continue;
            };
            match promise.try_take() {
                Ok((path, Ok(file))) => self.apply_disk_text(path, file.content),
                Ok((path, Err(error))) => {
                    self.editor.message = Some(format!("Could not reload {}: {error}", path));
                }
                Err(promise) => {
                    self.editor.disk_pending.insert(path, promise);
                }
            }
        }

        if let Some(promise) = self.editor.pending_save.take() {
            if promise.poll().is_ready() {
                match promise.try_take() {
                    Ok((path, Ok(_))) => {
                        if let Some(document) = self.editor.store.get_mut(Path::new(path.as_str()))
                        {
                            document.buffer.mark_saved();
                        }
                        self.editor.message = Some(format!("saved {path}"));
                        self.request_diagnostics(path);
                    }
                    Ok((_, Err(error))) => {
                        self.editor.message = Some(format!("could not save: {error}"));
                        self.note_error(&error);
                    }
                    Err(promise) => {
                        self.editor.pending_save = Some(promise);
                    }
                }
            } else {
                self.editor.pending_save = Some(promise);
            }
        }

        let ready: Vec<String> = self
            .editor
            .pending_diagnostics
            .iter()
            .filter(|(_, promise)| promise.poll().is_ready())
            .map(|(path, _)| path.clone())
            .collect();
        for path in ready {
            let Some(promise) = self.editor.pending_diagnostics.remove(&path) else {
                continue;
            };
            match promise.try_take() {
                Ok((path, version, Ok(response))) => {
                    let current = self
                        .editor
                        .store
                        .get(Path::new(path.as_str()))
                        .map_or(0, |document| document.buffer.version());
                    if let Some(tab) = self.editor.tabs.get_mut(&path)
                        && current == version
                    {
                        tab.diagnostics = response.items;
                        tab.diagnostics_due = false;
                    }
                }
                Ok((_, _, Err(error))) => {
                    self.editor.message = Some(format!("diagnostics failed: {error}"));
                }
                Err(promise) => {
                    self.editor.pending_diagnostics.insert(path, promise);
                }
            }
        }

        if let Some(promise) = self.editor.pending_completion.take() {
            if promise.poll().is_ready() {
                match promise.try_take() {
                    Ok((path, caret, anchor, Ok(response))) => {
                        self.editor.completion = Some(CompletionPopup {
                            path,
                            items: response.items,
                            selected: 0,
                            anchor,
                        });
                        let _ = caret;
                    }
                    Ok((_, _, _, Err(error))) => {
                        self.editor.message = Some(format!("completion failed: {error}"));
                    }
                    Err(promise) => {
                        self.editor.pending_completion = Some(promise);
                    }
                }
            } else {
                self.editor.pending_completion = Some(promise);
            }
        }

        if let Some(promise) = self.editor.pending_hover.take() {
            if promise.poll().is_ready() {
                match promise.try_take() {
                    Ok((path, anchor, Ok(response))) => {
                        self.editor.hover = Some(HoverPopup {
                            path,
                            text: response.contents,
                            anchor,
                        });
                    }
                    Ok((_, _, Err(error))) => {
                        self.editor.message = Some(format!("hover failed: {error}"));
                    }
                    Err(promise) => {
                        self.editor.pending_hover = Some(promise);
                    }
                }
            } else {
                self.editor.pending_hover = Some(promise);
            }
        }

        if let Some(promise) = self.editor.pending_locations.take() {
            if promise.poll().is_ready() {
                match promise.try_take() {
                    Ok((path, kind, Ok(response))) => {
                        self.editor.locations = Some(LocationsPopup {
                            path,
                            kind,
                            locations: response.locations,
                        });
                    }
                    Ok((_, _, Err(error))) => {
                        self.editor.message = Some(format!("lookup failed: {error}"));
                    }
                    Err(promise) => {
                        self.editor.pending_locations = Some(promise);
                    }
                }
            } else {
                self.editor.pending_locations = Some(promise);
            }
        }

        if let Some(promise) = self.editor.pending_rename.take() {
            if promise.poll().is_ready() {
                match promise.try_take() {
                    Ok((path, Ok(response))) => {
                        self.apply_workspace_edits(&path, response.edits);
                        self.editor.message = Some("rename applied".to_owned());
                    }
                    Ok((_, Err(error))) => {
                        self.editor.message = Some(format!("rename failed: {error}"));
                        self.note_error(&error);
                    }
                    Err(promise) => {
                        self.editor.pending_rename = Some(promise);
                    }
                }
            } else {
                self.editor.pending_rename = Some(promise);
            }
        }

        if let Some(promise) = self.editor.pending_format.take() {
            if promise.poll().is_ready() {
                match promise.try_take() {
                    Ok((path, save_after, Ok(response))) => {
                        self.apply_workspace_edits(&path, response.edits);
                        if save_after {
                            self.save_path_now(path);
                        }
                    }
                    Ok((path, save_after, Err(error))) => {
                        self.editor.message = Some(format!("format failed: {error}"));
                        if save_after {
                            self.save_path_now(path);
                        }
                    }
                    Err(promise) => {
                        self.editor.pending_format = Some(promise);
                    }
                }
            } else {
                self.editor.pending_format = Some(promise);
            }
        }

        self.debounce_diagnostics();
        let _ = ctx;
    }

    /// Opens a file, focusing it and switching to the editor panel.
    pub fn open_editor_path(&mut self, path: String) {
        let target = PathBuf::from(&path);
        if self.editor.store.set_active(&target) {
            if let Some((pending_path, char_offset)) = self.editor.pending_open_at.clone()
                && pending_path == path
            {
                if let Some(tab) = self.editor.tabs.get_mut(&path) {
                    tab.pending_cursor = Some(char_offset);
                }
                self.editor.pending_open_at = None;
            }
            self.right_tab = ContextTab::Editor;
            self.mobile_tab = MobileTab::Editor;
            return;
        }
        self.request_open(path);
    }

    /// Opens a file and places the caret at a character offset.
    pub fn open_editor_at(&mut self, path: String, char_offset: usize) {
        self.editor.pending_open_at = Some((path.clone(), char_offset));
        self.open_editor_path(path);
    }

    fn request_open(&mut self, path: String) {
        if self.editor.pending_read.contains_key(&path) {
            return;
        }
        let Some(project) = self.selected_project else {
            return;
        };
        let api = self.api.clone();
        let requested = path.clone();
        let promise = task::spawn(async move {
            let result = api.read_file(project, &requested).await;
            (requested, result)
        });
        if let Some(promise) = promise {
            self.editor.pending_read.insert(path, promise);
        } else {
            self.toast_error("Async runtime unavailable");
        }
    }

    fn open_document(&mut self, path: String, content: String, focus: bool) {
        let previous = self
            .editor
            .store
            .active()
            .and_then(|document| document.buffer.path().map(Path::to_path_buf));
        let existed = self.editor.tabs.contains_key(&path);
        self.editor.store.open(&path, &content);
        if !existed {
            let text = self
                .editor
                .store
                .active()
                .map_or_else(|| content.clone(), |document| document.buffer.text());
            self.editor.tabs.insert(
                path.clone(),
                crate::state::EditorTabState::new(path.clone(), text),
            );
        }
        if let Some(edits) = self.editor.pending_edits.remove(&path)
            && let Some(document) = self.editor.store.get_mut(Path::new(path.as_str()))
        {
            document.buffer.apply_edits(&edits);
            let text = document.buffer.text();
            if let Some(tab) = self.editor.tabs.get_mut(&path) {
                tab.text = text;
                tab.diagnostics_due = true;
                tab.last_edit_at = self.now;
                tab.highlights_version = u64::MAX;
            }
        }
        if let Some((pending_path, char_offset)) = self.editor.pending_open_at.clone()
            && pending_path == path
        {
            if let Some(tab) = self.editor.tabs.get_mut(&path) {
                tab.pending_cursor = Some(char_offset);
            }
            self.editor.pending_open_at = None;
        }
        if focus {
            self.right_tab = ContextTab::Editor;
            self.mobile_tab = MobileTab::Editor;
        } else if let Some(previous) = previous {
            self.editor.store.set_active(&previous);
        }
        if self.session.live_diffs.contains_key(&path) {
            self.request_disk(path.clone());
        }
        self.files.selected = Some(path);
    }

    fn apply_disk_text(&mut self, path: String, content: String) {
        let reload = self.editor.reload_pending.remove(&path);
        if reload && let Some(document) = self.editor.store.get_mut(Path::new(path.as_str())) {
            document.buffer.set_text(&content);
        }
        let Some(tab) = self.editor.tabs.get_mut(&path) else {
            return;
        };
        tab.disk_text = Some(content.clone());
        tab.stale = !reload;
        if reload {
            tab.text = content;
            tab.diagnostics_due = true;
            tab.highlights_version = u64::MAX;
        }
    }

    fn request_disk(&mut self, path: String) {
        if self.editor.disk_pending.contains_key(&path) {
            return;
        }
        let Some(project) = self.selected_project else {
            return;
        };
        let api = self.api.clone();
        let requested = path.clone();
        let promise = task::spawn(async move {
            let result = api.read_file(project, &requested).await;
            (requested, result)
        });
        if let Some(promise) = promise {
            self.editor.disk_pending.insert(path, promise);
        }
    }

    /// Detects new live agent diffs and marks open files stale.
    pub fn note_live_diffs(&mut self) {
        let patches: Vec<(String, String)> = self
            .session
            .live_diffs
            .values()
            .map(|diff| (diff.path.clone(), diff.patch.clone()))
            .collect();
        for (path, patch) in patches {
            if self.editor.seen_patches.get(&path) == Some(&patch) {
                continue;
            }
            self.editor.seen_patches.insert(path.clone(), patch);
            if self.editor.store.get(Path::new(&path)).is_some() {
                if let Some(tab) = self.editor.tabs.get_mut(&path) {
                    tab.stale = true;
                }
                self.request_disk(path);
            }
        }
    }

    fn debounce_diagnostics(&mut self) {
        if !self.persisted.diagnostics_enabled {
            return;
        }
        let paths: Vec<String> = self
            .editor
            .tabs
            .iter()
            .filter(|(_, tab)| {
                tab.diagnostics_due
                    && self.now - tab.last_edit_at >= 0.6
                    && !self.editor.pending_diagnostics.contains_key(&tab.path)
            })
            .map(|(path, _)| path.clone())
            .collect();
        for path in paths {
            self.request_diagnostics(path);
        }
    }

    fn request_diagnostics(&mut self, path: String) {
        if !self.persisted.diagnostics_enabled {
            return;
        }
        let Some(project) = self.selected_project else {
            return;
        };
        let Some(document) = self.editor.store.get(Path::new(path.as_str())) else {
            return;
        };
        let version = document.buffer.version();
        let request = DiagnosticsRequest {
            path: path.clone(),
            content: Some(document.buffer.text()),
        };
        let api = self.api.clone();
        let requested = path.clone();
        let promise = task::spawn(async move {
            let result = api.lsp_diagnostics(project, &request).await;
            (requested, version, result)
        });
        if let Some(promise) = promise {
            self.editor.pending_diagnostics.insert(path, promise);
        }
    }

    fn active_path(&self) -> Option<String> {
        self.editor
            .store
            .active()
            .and_then(|document| document.buffer.path())
            .and_then(|path| path.to_str())
            .map(ToOwned::to_owned)
    }

    /// Saves the active buffer, formatting first when the setting is on.
    pub fn save_active(&mut self) {
        let Some(path) = self.active_path() else {
            return;
        };
        if self.persisted.format_on_save {
            self.request_format(path, true);
        } else {
            self.save_path_now(path);
        }
    }

    fn save_path_now(&mut self, path: String) {
        let Some(project) = self.selected_project else {
            return;
        };
        let Some(document) = self.editor.store.get(Path::new(path.as_str())) else {
            return;
        };
        let content = document.buffer.text();
        let api = self.api.clone();
        let saved_path = path.clone();
        let promise = task::spawn(async move {
            let result = api.write_file(project, &saved_path, &content).await;
            (saved_path, result)
        });
        if let Some(promise) = promise {
            self.editor.pending_save = Some(promise);
        } else {
            self.toast_error("Async runtime unavailable");
        }
    }

    fn request_format(&mut self, path: String, save_after: bool) {
        let Some(project) = self.selected_project else {
            return;
        };
        let Some(document) = self.editor.store.get(Path::new(path.as_str())) else {
            return;
        };
        let request = FormatRequest {
            path: path.clone(),
            content: Some(document.buffer.text()),
            ..FormatRequest::default()
        };
        let api = self.api.clone();
        let requested = path.clone();
        let promise = task::spawn(async move {
            let result = api.lsp_format(project, &request).await;
            (requested, save_after, result)
        });
        if let Some(promise) = promise {
            self.editor.pending_format = Some(promise);
        }
    }

    fn apply_workspace_edits(&mut self, default_path: &str, edits: Vec<ProtocolTextEdit>) {
        let mut by_path: HashMap<String, Vec<ProtocolTextEdit>> = HashMap::new();
        for edit in edits {
            let path = if edit.path.is_empty() {
                default_path.to_owned()
            } else {
                edit.path.clone()
            };
            by_path.entry(path).or_default().push(edit);
        }
        for (path, edits) in by_path {
            if let Some(document) = self.editor.store.get_mut(Path::new(path.as_str())) {
                document.buffer.apply_edits(&edits);
                let text = document.buffer.text();
                if let Some(tab) = self.editor.tabs.get_mut(&path) {
                    tab.text = text;
                    tab.diagnostics_due = true;
                    tab.last_edit_at = self.now;
                    tab.highlights_version = u64::MAX;
                }
            } else {
                self.editor.pending_edits.insert(path.clone(), edits);
                self.request_open(path);
            }
        }
    }

    /// Whether the editor text field currently owns keyboard focus.
    #[must_use]
    pub fn editor_text_focused(&self, ctx: &Context) -> bool {
        self.active_path()
            .is_some_and(|path| ctx.memory(|memory| memory.has_focus(editor_text_id(&path))))
    }

    fn request_completion(&mut self) {
        if !self.persisted.completion_enabled {
            return;
        }
        let Some(path) = self.active_path() else {
            return;
        };
        let Some(project) = self.selected_project else {
            return;
        };
        let Some(tab) = self.editor.tabs.get(&path) else {
            return;
        };
        let Some(document) = self.editor.store.get(Path::new(&path)) else {
            return;
        };
        let request = LspPositionRequest {
            path: path.clone(),
            content: Some(document.buffer.text()),
            position: editor_util::lsp_position(&document.buffer, tab.caret),
        };
        let anchor = tab.caret_pos;
        let caret = tab.caret;
        let api = self.api.clone();
        let requested = path.clone();
        let promise = task::spawn(async move {
            let result = api.lsp_completion(project, &request).await;
            (requested, caret, anchor, result)
        });
        if let Some(promise) = promise {
            self.editor.pending_completion = Some(promise);
        }
    }

    fn request_hover(&mut self) {
        let Some(path) = self.active_path() else {
            return;
        };
        let Some(project) = self.selected_project else {
            return;
        };
        let Some(tab) = self.editor.tabs.get(&path) else {
            return;
        };
        let Some(document) = self.editor.store.get(Path::new(&path)) else {
            return;
        };
        let request = LspPositionRequest {
            path: path.clone(),
            content: Some(document.buffer.text()),
            position: editor_util::lsp_position(&document.buffer, tab.caret),
        };
        let anchor = tab.caret_pos;
        let api = self.api.clone();
        let requested = path.clone();
        let promise = task::spawn(async move {
            let result = api.lsp_hover(project, &request).await;
            (requested, anchor, result)
        });
        if let Some(promise) = promise {
            self.editor.pending_hover = Some(promise);
        }
    }

    fn request_locations(&mut self, kind: LocationKind) {
        let Some(path) = self.active_path() else {
            return;
        };
        let Some(project) = self.selected_project else {
            return;
        };
        let Some(tab) = self.editor.tabs.get(&path) else {
            return;
        };
        let Some(document) = self.editor.store.get(Path::new(&path)) else {
            return;
        };
        let request = LspPositionRequest {
            path: path.clone(),
            content: Some(document.buffer.text()),
            position: editor_util::lsp_position(&document.buffer, tab.caret),
        };
        let api = self.api.clone();
        let requested = path.clone();
        let promise = task::spawn(async move {
            let result = match kind {
                LocationKind::Definition => api.lsp_definition(project, &request).await,
                LocationKind::References => api.lsp_references(project, &request).await,
            };
            (requested, kind, result)
        });
        if let Some(promise) = promise {
            self.editor.pending_locations = Some(promise);
        }
    }

    fn request_rename(&mut self) {
        let Some(path) = self.active_path() else {
            return;
        };
        let Some(project) = self.selected_project else {
            return;
        };
        let new_name = self.editor.rename_value.trim().to_owned();
        if new_name.is_empty() {
            return;
        }
        let Some(tab) = self.editor.tabs.get(&path) else {
            return;
        };
        let Some(document) = self.editor.store.get(Path::new(&path)) else {
            return;
        };
        let request = RenameRequest {
            path: path.clone(),
            content: Some(document.buffer.text()),
            position: editor_util::lsp_position(&document.buffer, tab.caret),
            new_name,
        };
        let api = self.api.clone();
        let requested = path.clone();
        let promise = task::spawn(async move {
            let result = api.lsp_rename(project, &request).await;
            (requested, result)
        });
        if let Some(promise) = promise {
            self.editor.pending_rename = Some(promise);
            self.editor.rename_path = None;
        }
    }

    fn request_definition_at_click(&mut self, char_offset: usize) {
        let Some(path) = self.active_path() else {
            return;
        };
        let Some(project) = self.selected_project else {
            return;
        };
        let Some(document) = self.editor.store.get(Path::new(&path)) else {
            return;
        };
        let request = LspPositionRequest {
            path: path.clone(),
            content: Some(document.buffer.text()),
            position: editor_util::lsp_position(&document.buffer, char_offset),
        };
        let api = self.api.clone();
        let requested = path.clone();
        let promise = task::spawn(async move {
            let result = api.lsp_definition(project, &request).await;
            (requested, LocationKind::Definition, result)
        });
        if let Some(promise) = promise {
            self.editor.pending_locations = Some(promise);
        }
    }

    fn insert_completion(&mut self, item: &str) {
        let Some(path) = self.active_path() else {
            return;
        };
        let Some(document) = self.editor.store.get_mut(Path::new(&path)) else {
            return;
        };
        let tab = self.editor.tabs.get(&path);
        let Some(tab) = tab else {
            return;
        };
        let caret = tab.caret.min(document.buffer.len_chars());
        document.buffer.insert(caret, item);
        let text = document.buffer.text();
        let inserted = item.chars().count();
        if let Some(tab) = self.editor.tabs.get_mut(&path) {
            tab.text = text;
            tab.pending_cursor = Some(caret + inserted);
            tab.diagnostics_due = true;
            tab.last_edit_at = self.now;
            tab.highlights_version = u64::MAX;
        }
        self.editor.completion = None;
    }

    fn send_selection(&mut self) {
        let Some(path) = self.active_path() else {
            return;
        };
        let Some(tab) = self.editor.tabs.get(&path) else {
            return;
        };
        let Some(document) = self.editor.store.get(Path::new(&path)) else {
            return;
        };
        let text =
            editor_util::selection_or_line(&document.buffer, tab.selection.clone(), tab.caret);
        if text.trim().is_empty() {
            return;
        }
        if !self.composer.is_empty() {
            self.composer.push_str("\n\n");
        }
        self.composer.push_str(&text);
        self.focus_composer = true;
        self.mobile_tab = MobileTab::Chat;
    }

    /// Shortcut handling for the focused editor.
    fn editor_shortcuts(&mut self, ctx: &Context) {
        let Some(path) = self.active_path() else {
            return;
        };
        let id = editor_text_id(&path);
        let focused = ctx.memory(|memory| memory.has_focus(id));

        if focused && self.editor.completion.is_some() {
            let up =
                ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
            let down = ctx
                .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
            let enter =
                ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
            let esc =
                ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            let mut chosen = None;
            if let Some(popup) = self.editor.completion.as_mut() {
                if up {
                    popup.selected = popup.selected.saturating_sub(1);
                } else if down {
                    popup.selected = (popup.selected + 1).min(popup.items.len().saturating_sub(1));
                }
                if enter {
                    chosen = popup
                        .items
                        .get(popup.selected)
                        .map(|item| (popup.path.clone(), item.insert_text.clone()));
                }
            }
            if let Some((path, text)) = chosen
                && self.active_path().as_deref() == Some(path.as_str())
            {
                self.insert_completion(&text);
            }
            if esc {
                self.editor.completion = None;
            }
        }

        if !focused && !self.editor.finder_open {
            return;
        }

        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
            self.save_active();
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::W)) {
            self.request_close(path.clone());
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::P)) {
            self.open_finder();
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
            self.undo_active();
        }
        if ctx.input_mut(|input| {
            input.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::Z,
            ) || input.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)
        }) {
            self.redo_active();
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::Space)) {
            self.request_completion();
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::SHIFT, egui::Key::F12)) {
            self.request_locations(LocationKind::References);
        } else if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F12)) {
            self.request_locations(LocationKind::Definition);
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F2)) {
            self.editor.rename_path = Some(path.clone());
            self.editor.rename_value.clear();
        }
        if ctx.input_mut(|input| {
            input.consume_key(egui::Modifiers::SHIFT | egui::Modifiers::ALT, egui::Key::F)
        }) {
            self.request_format(path.clone(), false);
        }
        if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
            self.request_hover();
        }

        if focused && self.persisted.vim_mode {
            let mode = self.editor.vim.mode;
            if mode != VimMode::Insert {
                self.vim_keys(ctx, &path);
            } else if ctx
                .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
            {
                let outcome = {
                    let Some(document) = self.editor.store.get_mut(Path::new(&path)) else {
                        return;
                    };
                    if let Some(tab) = self.editor.tabs.get(&path) {
                        document.selections.primary_mut().head = tab.caret;
                    }
                    self.editor
                        .vim
                        .handle(Key::Esc, &mut document.buffer, &mut document.selections)
                };
                let _ = outcome;
                self.sync_tab_from_buffer(&path);
            }
        }
    }

    fn vim_keys(&mut self, ctx: &Context, path: &str) {
        let events = ctx.input(|input| input.events.clone());
        let mut keys = Vec::new();
        for event in &events {
            match event {
                egui::Event::Text(text) => {
                    if let Some(ch) = text.chars().next() {
                        keys.push(Key::Char(ch));
                    }
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if let Some(key) = vim_key(*key, *modifiers) {
                        keys.push(key);
                    }
                }
                _ => {}
            }
        }
        if keys.is_empty() {
            return;
        }
        let Some(document) = self.editor.store.get_mut(Path::new(path)) else {
            return;
        };
        if let Some(tab) = self.editor.tabs.get(path) {
            document.selections.primary_mut().head = tab.caret;
        }
        let mut save = false;
        for key in keys {
            let outcome =
                self.editor
                    .vim
                    .handle(key, &mut document.buffer, &mut document.selections);
            if outcome.command == Some(smutje_editor::EditorCommand::Save) {
                save = true;
            }
            if let Some(status) = &outcome.status
                && !status.is_empty()
                && !matches!(status.as_str(), "i" | "a" | "I" | "A")
            {
                self.editor.message = Some(status.clone());
            }
        }
        let caret = document.selections.primary().head;
        if let Some(tab) = self.editor.tabs.get_mut(path) {
            tab.caret = caret;
            tab.pending_cursor = Some(caret);
            tab.text = document.buffer.text();
            tab.diagnostics_due = true;
            tab.last_edit_at = self.now;
            tab.highlights_version = u64::MAX;
        }
        ctx.input_mut(|input| {
            input
                .events
                .retain(|event| !matches!(event, egui::Event::Key { .. } | egui::Event::Text(_)));
        });
        if save {
            self.save_active();
        }
    }

    fn sync_tab_from_buffer(&mut self, path: &str) {
        let Some(document) = self.editor.store.get(Path::new(path)) else {
            return;
        };
        let text = document.buffer.text();
        let caret = document.selections.primary().head;
        if let Some(tab) = self.editor.tabs.get_mut(path) {
            tab.text = text;
            tab.caret = caret;
            tab.pending_cursor = Some(caret);
            tab.diagnostics_due = true;
            tab.last_edit_at = self.now;
            tab.highlights_version = u64::MAX;
        }
    }

    fn undo_active(&mut self) {
        let Some(path) = self.active_path() else {
            return;
        };
        if let Some(document) = self.editor.store.get_mut(Path::new(&path))
            && document.buffer.undo()
        {
            self.sync_tab_from_buffer(&path);
        }
    }

    fn redo_active(&mut self) {
        let Some(path) = self.active_path() else {
            return;
        };
        if let Some(document) = self.editor.store.get_mut(Path::new(&path))
            && document.buffer.redo()
        {
            self.sync_tab_from_buffer(&path);
        }
    }

    fn request_close(&mut self, path: String) {
        let dirty = self
            .editor
            .store
            .get(Path::new(path.as_str()))
            .is_some_and(|document| document.buffer.is_dirty());
        if dirty {
            self.editor.close_confirm = Some(path);
        } else {
            self.close_tab(&path);
        }
    }

    fn close_tab(&mut self, path: &str) {
        self.editor.store.close(Path::new(path));
        self.editor.tabs.remove(path);
        self.editor.pending_edits.remove(path);
        self.editor.disk_pending.remove(path);
        self.editor.reload_pending.remove(path);
        #[cfg(not(target_arch = "wasm32"))]
        self.editor.highlighters.remove(path);
        if self.active_path().is_none() {
            self.editor.message = None;
        }
    }

    fn open_finder(&mut self) {
        self.editor.finder_paths = self.collect_project_paths();
        self.editor.finder_open = true;
        self.editor.finder_query.clear();
        self.editor.finder_selected = 0;
    }

    fn collect_project_paths(&self) -> Vec<String> {
        fn walk(
            entries: &[smutje_protocol::FileEntry],
            dirs: &HashMap<String, smutje_protocol::FileTree>,
            out: &mut Vec<String>,
        ) {
            for entry in entries {
                if entry.is_dir {
                    if let Some(tree) = dirs.get(&entry.path) {
                        walk(&tree.entries, dirs, out);
                    }
                } else {
                    out.push(entry.path.clone());
                }
            }
        }
        let mut paths = Vec::new();
        if let Some(root) = &self.files.root {
            walk(&root.entries, &self.files.dirs, &mut paths);
        }
        paths.sort();
        paths.dedup();
        paths
    }

    /// The editor panel shown in the right context panel and the narrow tab.
    pub fn editor_panel(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let colors = theme::colors(&ctx);
        if self.selected_project.is_none() {
            components::hint(ui, "Select a project to open files.", &colors);
            return;
        }

        self.editor_shortcuts(&ctx);

        if self.editor.store.is_empty() {
            ui.add_space(space::P16);
            ui.vertical_centered(|ui| {
                components::emblem(ui, 48.0);
                ui.add_space(space::P8);
                components::hint(
                    ui,
                    "Pick a file in the Files tab. Tabs, save, and language tools live here.",
                    &colors,
                );
                ui.add_space(space::P8);
                if ui
                    .add(components::secondary_button("Find file (Ctrl/Cmd+P)"))
                    .clicked()
                {
                    self.open_finder();
                }
            });
            self.finder_ui(ui, &colors);
            return;
        }

        self.editor_tabs(ui, &colors);
        self.editor_toolbar(ui, &colors);
        self.editor_messages(ui, &colors);
        self.finder_ui(ui, &colors);
        self.editor_body(ui, &colors);
        self.problems_ui(ui, &colors);
        self.editor_popups(&ctx, &colors);
        self.close_confirmation(&ctx, &colors);
        self.rename_dialog(&ctx, &colors);
    }

    fn editor_tabs(&mut self, ui: &mut Ui, colors: &Colors) {
        let paths: Vec<String> = self
            .editor
            .store
            .paths()
            .into_iter()
            .filter_map(|path| path.to_str().map(ToOwned::to_owned))
            .collect();
        let active = self.active_path();
        let mut activate: Option<String> = None;
        let mut close: Option<String> = None;
        ui.horizontal_wrapped(|ui| {
            for path in paths {
                let selected = active.as_deref() == Some(path.as_str());
                let dirty = self
                    .editor
                    .store
                    .get(Path::new(&path))
                    .is_some_and(|document| document.buffer.is_dirty());
                let name = Path::new(&path)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or(&path)
                    .to_owned();
                let label = if dirty {
                    RichText::new(format!("{name} ●"))
                } else {
                    RichText::new(name)
                };
                if ui.selectable_label(selected, label.small()).clicked() {
                    activate = Some(path.clone());
                }
                if ui.small_button("×").on_hover_text("Close tab").clicked() {
                    close = Some(path);
                }
            }
        });
        if let Some(path) = activate
            && self.editor.store.set_active(Path::new(&path))
        {
            self.files.selected = Some(path);
        }
        if let Some(path) = close {
            self.request_close(path);
        }
        let _ = colors;
    }

    fn editor_toolbar(&mut self, ui: &mut Ui, colors: &Colors) {
        let mut save = false;
        let mut find = false;
        let mut send = false;
        let mut format = false;
        ui.horizontal_wrapped(|ui| {
            primitives::section_label(ui, "Editor", colors);
            if ui
                .add(components::primary_button("SAVE", colors))
                .on_hover_text("Ctrl/Cmd+S")
                .clicked()
            {
                save = true;
            }
            if ui
                .add(components::secondary_button("FIND"))
                .on_hover_text("Ctrl/Cmd+P")
                .clicked()
            {
                find = true;
            }
            if ui
                .add(components::secondary_button("FORMAT"))
                .on_hover_text("Shift+Alt+F")
                .clicked()
            {
                format = true;
            }
            if ui
                .add(components::secondary_button("SEND SELECTION"))
                .on_hover_text("Copy the selection or current line to the chat composer")
                .clicked()
            {
                send = true;
            }
            let mode = if self.persisted.vim_mode {
                match self.editor.vim.mode {
                    VimMode::Normal => "VIM NORMAL",
                    VimMode::Insert => "VIM INSERT",
                    VimMode::Visual => "VIM VISUAL",
                }
            } else {
                "INSERT"
            };
            ui.label(RichText::new(mode).small().color(colors.text_muted));
        });
        if save {
            self.save_active();
        }
        if find {
            self.open_finder();
        }
        if format && let Some(path) = self.active_path() {
            self.request_format(path, false);
        }
        if send {
            self.send_selection();
        }
    }

    fn editor_messages(&mut self, ui: &mut Ui, colors: &Colors) {
        let Some(path) = self.active_path() else {
            return;
        };
        let stale = self.editor.tabs.get(&path).is_some_and(|tab| tab.stale);
        if stale {
            let mut reload = false;
            let mut keep = false;
            Frame::new()
                .fill(colors.bg_raised)
                .stroke(egui::Stroke::new(1.0, colors.warning))
                .corner_radius(3)
                .inner_margin(theme::margin(space::P8))
                .show(ui, |ui| {
                    components::hint(
                        ui,
                        "The agent changed this file on disk. Reload from disk or keep your buffer.",
                        colors,
                    );
                    ui.horizontal(|ui| {
                        if ui
                            .add(components::primary_button("Reload", colors))
                            .clicked()
                        {
                            reload = true;
                        }
                        if ui
                            .add(components::secondary_button("Keep mine"))
                            .clicked()
                        {
                            keep = true;
                        }
                    });
                });
            if reload {
                self.editor.reload_pending.insert(path.clone());
                self.request_disk(path.clone());
            }
            if keep && let Some(tab) = self.editor.tabs.get_mut(&path) {
                tab.stale = false;
            }
            ui.add_space(space::P4);
        }
        if let Some(message) = &self.editor.message {
            components::hint(ui, message, colors);
            ui.add_space(space::P4);
        }
    }

    fn editor_body(&mut self, ui: &mut Ui, colors: &Colors) {
        let Some(path) = self.active_path() else {
            return;
        };
        let font_id = ui
            .style()
            .text_styles
            .get(&TextStyle::Monospace)
            .cloned()
            .unwrap_or_else(|| egui::FontId::monospace(12.0));
        let row_height = (font_id.size * 1.35).round();
        let palette = *colors;

        let needs_highlight = self.editor.tabs.get(&path).is_some_and(|tab| {
            let version = self
                .editor
                .store
                .get(Path::new(&path))
                .map_or(0, |document| document.buffer.version());
            tab.highlights_version != version
        });
        if needs_highlight {
            let language = self
                .editor
                .store
                .get(Path::new(&path))
                .map_or(Language::Other, |document| document.language);
            let text = self
                .editor
                .tabs
                .get(&path)
                .map_or_else(String::new, |tab| tab.text.clone());
            let version = self
                .editor
                .store
                .get(Path::new(&path))
                .map_or(0, |document| document.buffer.version());
            let highlights = self.compute_highlights(&path, language, &text);
            if let Some(tab) = self.editor.tabs.get_mut(&path) {
                tab.highlights = highlights;
                tab.highlights_version = version;
            }
        }

        let line_count = self
            .editor
            .store
            .get(Path::new(&path))
            .map_or(1, |document| document.buffer.line_count());
        let Some(tab) = self.editor.tabs.get_mut(&path) else {
            return;
        };
        let diagnostics = tab.diagnostics.clone();
        let highlights = tab.highlights.clone();
        let id = editor_text_id(&path);
        if let Some(cursor) = tab.pending_cursor.take() {
            let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
            state
                .cursor
                .set_char_range(Some(CCursorRange::one(CCursor::new(cursor))));
            state.store(ui.ctx(), id);
        }

        let mut changed = false;
        let mut caret = tab.caret;
        let mut selection = tab.selection.clone();
        let mut caret_pos = tab.caret_pos;
        let mut clicked_definition = false;
        let caret_line = line_of(&tab.text, tab.caret);
        let gutter_width = 46.0;
        let content_height = (line_count.max(1) as f32) * row_height;
        let layouter_font = font_id.clone();
        let mut layouter = move |ui: &Ui, text: &dyn egui::text_edit::TextBuffer, wrap_width| {
            let job = layout_editor(
                text.as_str(),
                &highlights,
                &palette,
                layouter_font.clone(),
                wrap_width,
            );
            ui.ctx().fonts_mut(|fonts| fonts.layout_job(job))
        };
        ScrollArea::vertical()
            .id_salt(("editor-scroll", &path))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    let (gutter_rect, _) = ui.allocate_exact_size(
                        egui::vec2(gutter_width, content_height),
                        Sense::hover(),
                    );
                    let syntax = theme::syntax_for(&palette);
                    ui.painter()
                        .rect_filled(gutter_rect, 0.0, palette.bg_raised);
                    // The caret's row is banded across the gutter so the eye
                    // can find the active line without reading the numbers.
                    if caret_line < line_count {
                        let band = egui::Rect::from_min_size(
                            egui::pos2(
                                gutter_rect.left(),
                                gutter_rect.top() + caret_line as f32 * row_height,
                            ),
                            egui::vec2(gutter_rect.width(), row_height),
                        );
                        ui.painter().rect_filled(band, 0.0, syntax.current_line);
                    }
                    for line in 0..line_count {
                        let y = gutter_rect.top() + line as f32 * row_height;
                        ui.painter().text(
                            egui::pos2(gutter_rect.right() - 6.0, y),
                            Align2::RIGHT_TOP,
                            (line + 1).to_string(),
                            font_id.clone(),
                            syntax.line_number,
                        );
                    }
                    for diagnostic in &diagnostics {
                        let line = diagnostic.range.start.line as usize;
                        let (severity_color, _) = severity_style(diagnostic.severity, &palette);
                        let dot = egui::Rect::from_min_size(
                            egui::pos2(
                                gutter_rect.left() + 4.0,
                                gutter_rect.top() + line as f32 * row_height + row_height * 0.5
                                    - 2.0,
                            ),
                            egui::vec2(4.0, 4.0),
                        );
                        ui.painter()
                            .circle_filled(dot.center(), 2.0, severity_color);
                        let response = ui.interact(
                            dot,
                            Id::unique(("diag", &path, line, diagnostic.range.start.character)),
                            Sense::hover(),
                        );
                        response.on_hover_text(format!(
                            "{}: {}",
                            editor_util::severity_label(diagnostic.severity),
                            diagnostic.message
                        ));
                    }

                    ui.vertical(|ui| {
                        let output = TextEdit::multiline(&mut tab.text)
                            .id(id)
                            .font(TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .desired_rows(30)
                            .frame(Frame::NONE)
                            .layouter(&mut layouter)
                            .show(ui);
                        changed = output.response.changed();
                        if let Some(cursor) = output.cursor_range {
                            let range = cursor.as_sorted_char_range();
                            caret = range.start.0;
                            selection = if range.start.0 == range.end.0 {
                                None
                            } else {
                                Some(range.start.0..range.end.0)
                            };
                            let cursor_rect = output.galley.pos_from_cursor(cursor.primary);
                            caret_pos = output.galley_pos + cursor_rect.left_bottom().to_vec2();
                        }
                        let modifier = ui.input(|input| input.modifiers);
                        if (modifier.command || modifier.ctrl) && output.response.clicked() {
                            clicked_definition = true;
                        }
                        let line = line_of_char(&tab.text, caret);
                        let y = output.galley_pos.y + line as f32 * row_height;
                        let rect = egui::Rect::from_min_size(
                            egui::pos2(output.galley_pos.x, y),
                            egui::vec2(output.text_clip_rect.width(), row_height),
                        );
                        ui.painter()
                            .rect_filled(rect, 0.0, palette.accent.gamma_multiply(0.06));
                    });
                });
            });

        if changed {
            self.apply_mirror_change(&path);
            if let Some(tab) = self.editor.tabs.get_mut(&path) {
                tab.last_edit_at = self.now;
                tab.diagnostics_due = true;
            }
        }
        if let Some(tab) = self.editor.tabs.get_mut(&path) {
            tab.caret = caret;
            tab.caret_pos = caret_pos;
            tab.selection = selection;
        }
        if clicked_definition {
            self.request_definition_at_click(caret);
        }
    }

    fn apply_mirror_change(&mut self, path: &str) {
        let Some(tab) = self.editor.tabs.get(path) else {
            return;
        };
        let mirror = tab.text.clone();
        let Some(document) = self.editor.store.get_mut(Path::new(path)) else {
            return;
        };
        if let Some(replacement) = editor_util::minimal_edit(&document.buffer.text(), &mirror) {
            let range = replacement.start..(replacement.start + replacement.removed);
            document.buffer.replace(range, &replacement.inserted);
        }
    }

    fn compute_highlights(
        &mut self,
        _path: &str,
        language: Language,
        text: &str,
    ) -> Vec<LineHighlights> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            use smutje_editor::TreeSitterHighlighter;
            if !self.editor.highlighters.contains_key(_path)
                && let Ok(highlighter) = TreeSitterHighlighter::new(language)
            {
                self.editor
                    .highlighters
                    .insert(_path.to_owned(), highlighter);
            }
            if let Some(highlighter) = self.editor.highlighters.get_mut(_path) {
                return highlighter.highlight(text);
            }
        }
        fallback_highlights(language, text)
    }

    fn problems_ui(&mut self, ui: &mut Ui, colors: &Colors) {
        let Some(path) = self.active_path() else {
            return;
        };
        let mut diagnostics = self
            .editor
            .tabs
            .get(&path)
            .map_or_else(Vec::new, |tab| tab.diagnostics.clone());
        diagnostics.sort_by_key(|diagnostic| editor_util::severity_rank(diagnostic.severity));
        if diagnostics.is_empty() {
            return;
        }
        ui.add_space(space::P4);
        ui.separator();
        primitives::section_label(ui, "Problems", colors);
        ScrollArea::vertical()
            .id_salt(("problems", &path))
            .max_height(140.0)
            .show(ui, |ui| {
                for diagnostic in diagnostics {
                    let (color, glyph) = severity_style(diagnostic.severity, colors);
                    let line = diagnostic.range.start.line as usize + 1;
                    if ui
                        .selectable_label(
                            false,
                            RichText::new(format!(
                                "{glyph} {line}: {} · {}",
                                editor_util::severity_label(diagnostic.severity),
                                diagnostic.message
                            ))
                            .small()
                            .color(color),
                        )
                        .clicked()
                    {
                        let char_offset =
                            self.editor
                                .store
                                .get(Path::new(&path))
                                .map_or(0, |document| {
                                    editor_util::char_from_position(
                                        &document.buffer,
                                        diagnostic.range.start,
                                    )
                                });
                        if let Some(tab) = self.editor.tabs.get_mut(&path) {
                            tab.pending_cursor = Some(char_offset);
                        }
                    }
                }
            });
    }

    fn finder_ui(&mut self, ui: &mut Ui, colors: &Colors) {
        if !self.editor.finder_open {
            return;
        }
        let mut close = false;
        let mut open: Option<String> = None;
        let esc = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let enter =
            ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        let down =
            ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
        let up = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
        Frame::new()
            .fill(colors.bg_panel)
            .stroke(egui::Stroke::new(1.0, colors.accent))
            .corner_radius(4)
            .inner_margin(theme::margin(space::P8))
            .show(ui, |ui| {
                primitives::section_label(ui, "Find file", colors);
                let response = ui.add(
                    TextEdit::singleline(&mut self.editor.finder_query)
                        .desired_width(f32::INFINITY)
                        .font(TextStyle::Monospace)
                        .hint_text("type part of a path"),
                );
                response.request_focus();
                let matches =
                    editor_util::rank_files(&self.editor.finder_query, &self.editor.finder_paths);
                let mut selected = self
                    .editor
                    .finder_selected
                    .min(matches.len().saturating_sub(1));
                if down {
                    selected = (selected + 1).min(matches.len().saturating_sub(1));
                    self.editor.finder_selected = selected;
                }
                if up {
                    selected = selected.saturating_sub(1);
                    self.editor.finder_selected = selected;
                }
                if esc {
                    close = true;
                }
                if enter && let Some(path) = matches.get(selected) {
                    open = Some(path.clone());
                }
                ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                    for (index, path) in matches.iter().take(80).enumerate() {
                        if ui
                            .selectable_label(
                                index == selected,
                                RichText::new(path).small().monospace(),
                            )
                            .clicked()
                        {
                            open = Some(path.clone());
                        }
                    }
                    if matches.is_empty() {
                        components::hint(ui, "No matching files.", colors);
                    }
                });
            });
        if close {
            self.editor.finder_open = false;
        }
        if let Some(path) = open {
            self.editor.finder_open = false;
            self.open_editor_path(path);
        }
        ui.add_space(space::P4);
    }

    fn editor_popups(&mut self, ctx: &Context, colors: &Colors) {
        if let Some(popup) = self.editor.completion.take() {
            let mut chosen: Option<String> = None;
            let selected = popup.selected;
            let anchor = clamp_popup(popup.anchor, ctx);
            egui::Area::new(Id::unique("smutje-completion"))
                .fixed_pos(anchor)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    Frame::new()
                        .fill(colors.bg_panel)
                        .stroke(egui::Stroke::new(1.0, colors.border))
                        .corner_radius(4)
                        .inner_margin(theme::margin(space::P8))
                        .show(ui, |ui| {
                            ui.set_max_width(340.0);
                            ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                                for (index, item) in popup.items.iter().enumerate() {
                                    if ui
                                        .selectable_label(
                                            index == selected,
                                            RichText::new(&item.label).monospace().small(),
                                        )
                                        .clicked()
                                    {
                                        chosen = Some(item.insert_text.clone());
                                    }
                                }
                            });
                            if let Some(item) = popup.items.get(selected) {
                                ui.add_space(space::P4);
                                if let Some(detail) = &item.detail {
                                    ui.label(RichText::new(detail).small().color(colors.accent));
                                }
                                if let Some(documentation) = &item.documentation {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(documentation)
                                                .small()
                                                .color(colors.text_muted),
                                        )
                                        .wrap(),
                                    );
                                }
                            }
                        });
                });
            if let Some(text) = chosen {
                if self.active_path().as_deref() == Some(popup.path.as_str()) {
                    self.insert_completion(&text);
                }
            } else {
                self.editor.completion = Some(popup);
            }
        }

        if let Some(popup) = self.editor.locations.take() {
            let mut chosen: Option<CodeLocation> = None;
            let mut close = false;
            if ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                close = true;
            }
            egui::Window::new(format!("{} · {}", popup.kind.label(), popup.path))
                .collapsible(false)
                .resizable(false)
                .default_width(340.0)
                .show(ctx, |ui| {
                    if popup.locations.is_empty() {
                        components::hint(ui, "No locations.", colors);
                    }
                    for location in &popup.locations {
                        let label = format!(
                            "{}:{}:{}",
                            location.path,
                            location.position.line + 1,
                            location.position.character + 1
                        );
                        if ui
                            .selectable_label(false, RichText::new(label).small().monospace())
                            .clicked()
                        {
                            chosen = Some(location.clone());
                        }
                        if let Some(preview) = &location.preview {
                            components::hint(ui, preview, colors);
                        }
                    }
                });
            if let Some(location) = chosen {
                let char_offset = self
                    .editor
                    .store
                    .get(Path::new(&location.path))
                    .map_or(0, |document| {
                        editor_util::char_from_position(&document.buffer, location.position)
                    });
                self.open_editor_at(location.path, char_offset);
            } else if !close {
                self.editor.locations = Some(popup);
            }
        }

        if let Some(popup) = self.editor.hover.take() {
            let matches_active = self.active_path().as_deref() == Some(popup.path.as_str());
            if matches_active {
                let anchor = clamp_popup(popup.anchor, ctx);
                egui::Area::new(Id::unique("smutje-hover"))
                    .fixed_pos(anchor)
                    .order(egui::Order::Foreground)
                    .show(ctx, |ui| {
                        Frame::new()
                            .fill(colors.bg_raised)
                            .stroke(egui::Stroke::new(1.0, colors.border))
                            .corner_radius(4)
                            .inner_margin(theme::margin(space::P8))
                            .show(ui, |ui| {
                                ui.set_max_width(360.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&popup.text)
                                            .small()
                                            .monospace()
                                            .color(colors.text),
                                    )
                                    .wrap(),
                                );
                            });
                    });
                let esc = ctx
                    .input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
                if !esc {
                    self.editor.hover = Some(popup);
                }
            }
        }
    }

    fn close_confirmation(&mut self, ctx: &Context, colors: &Colors) {
        let Some(path) = self.editor.close_confirm.clone() else {
            return;
        };
        let mut close = false;
        let mut discard = false;
        egui::Window::new("Close unsaved file?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!("{path} has unsaved changes."))
                        .small()
                        .color(colors.text),
                );
                ui.add_space(space::P12);
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                    if ui
                        .add(components::danger_button("Discard and close", colors))
                        .clicked()
                    {
                        discard = true;
                    }
                });
            });
        if close {
            self.editor.close_confirm = None;
        }
        if discard {
            self.editor.close_confirm = None;
            self.close_tab(&path);
        }
    }

    fn rename_dialog(&mut self, ctx: &Context, colors: &Colors) {
        let Some(path) = self.editor.rename_path.clone() else {
            return;
        };
        let mut close = false;
        let mut submit = false;
        egui::Window::new("Rename symbol")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(320.0);
                ui.label(RichText::new(&path).small().color(colors.text_muted));
                ui.add_space(space::P4);
                let response = ui.add(
                    TextEdit::singleline(&mut self.editor.rename_value)
                        .desired_width(f32::INFINITY)
                        .font(TextStyle::Monospace)
                        .hint_text("new name"),
                );
                response.request_focus();
                ui.add_space(space::P12);
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                    if ui
                        .add_enabled(
                            !self.editor.rename_value.trim().is_empty(),
                            components::primary_button("Rename", colors),
                        )
                        .clicked()
                    {
                        submit = true;
                    }
                });
            });
        if close {
            self.editor.rename_path = None;
        }
        if submit {
            self.request_rename();
        }
    }
}

fn line_of_char(text: &str, char_offset: usize) -> usize {
    text.chars()
        .take(char_offset)
        .filter(|ch| *ch == '\n')
        .count()
}

fn severity_style(severity: EditorSeverity, colors: &Colors) -> (Color32, &'static str) {
    match severity {
        EditorSeverity::Error => (colors.danger, "×"),
        EditorSeverity::Warning => (colors.warning, "!"),
        EditorSeverity::Information => (colors.info, "i"),
        EditorSeverity::Hint => (colors.text_muted, "·"),
    }
}

fn clamp_popup(anchor: egui::Pos2, ctx: &Context) -> egui::Pos2 {
    let screen = ctx.content_rect();
    egui::pos2(
        anchor
            .x
            .min(screen.right() - 360.0)
            .max(screen.left() + 8.0),
        anchor
            .y
            .min(screen.bottom() - 240.0)
            .max(screen.top() + 8.0),
    )
}

fn vim_key(key: egui::Key, modifiers: egui::Modifiers) -> Option<Key> {
    if modifiers.ctrl {
        return match key {
            egui::Key::R => Some(Key::Ctrl('r')),
            egui::Key::S => Some(Key::Ctrl('s')),
            egui::Key::Z => Some(Key::Ctrl('z')),
            egui::Key::Y => Some(Key::Ctrl('y')),
            _ => None,
        };
    }
    match key {
        egui::Key::Enter => Some(Key::Enter),
        egui::Key::Backspace => Some(Key::Backspace),
        egui::Key::Delete => Some(Key::Delete),
        egui::Key::ArrowLeft => Some(Key::Left),
        egui::Key::ArrowRight => Some(Key::Right),
        egui::Key::ArrowUp => Some(Key::Up),
        egui::Key::ArrowDown => Some(Key::Down),
        egui::Key::Home => Some(Key::Home),
        egui::Key::End => Some(Key::End),
        egui::Key::Tab if modifiers.shift => Some(Key::ShiftTab),
        egui::Key::Tab => Some(Key::Tab),
        egui::Key::Escape => Some(Key::Esc),
        _ => None,
    }
}

fn fallback_highlights(language: Language, text: &str) -> Vec<LineHighlights> {
    let mut spans = Vec::new();
    let mut in_block = false;
    for line in text.split('\n') {
        let (line_spans, next) = highlight_line(language, line, in_block);
        in_block = next;
        spans.push(LineHighlights { spans: line_spans });
    }
    spans
}

fn layout_editor(
    text: &str,
    highlights: &[LineHighlights],
    colors: &Colors,
    font_id: egui::FontId,
    wrap_width: f32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let line_height = (font_id.size * 1.35).round();
    for (index, chunk) in text.split_inclusive('\n').enumerate() {
        let (line, newline) = match chunk.strip_suffix('\n') {
            Some(line) => (line, "\n"),
            None => (chunk, ""),
        };
        let line_spans = highlights.get(index);
        append_highlighted(&mut job, line, line_spans, colors, &font_id, line_height);
        if !newline.is_empty() {
            job.append(
                newline,
                0.0,
                text_format(font_id.clone(), colors.text, line_height),
            );
        }
    }
    job
}

fn append_highlighted(
    job: &mut egui::text::LayoutJob,
    line: &str,
    highlights: Option<&LineHighlights>,
    colors: &Colors,
    font_id: &egui::FontId,
    line_height: f32,
) {
    let char_count = line.chars().count();
    let mut cursor = 0;
    let syntax = theme::syntax_for(colors);
    if let Some(highlights) = highlights {
        for span in &highlights.spans {
            let start = span.range.start.min(char_count);
            let end = span.range.end.min(char_count);
            if start > cursor {
                append_range(job, line, cursor..start, colors.text, font_id, line_height);
            }
            if end > start {
                append_range(
                    job,
                    line,
                    start..end,
                    highlight_color(span.kind, &syntax, colors),
                    font_id,
                    line_height,
                );
            }
            cursor = cursor.max(end);
        }
    }
    if cursor < char_count {
        append_range(
            job,
            line,
            cursor..char_count,
            colors.text,
            font_id,
            line_height,
        );
    }
}

fn append_range(
    job: &mut egui::text::LayoutJob,
    line: &str,
    range: std::ops::Range<usize>,
    color: Color32,
    font_id: &egui::FontId,
    line_height: f32,
) {
    let text = editor_util::char_slice(line, range);
    if !text.is_empty() {
        job.append(&text, 0.0, text_format(font_id.clone(), color, line_height));
    }
}

fn text_format(font_id: egui::FontId, color: Color32, line_height: f32) -> egui::TextFormat {
    egui::TextFormat {
        font_id,
        line_height: Some(line_height),
        color,
        ..Default::default()
    }
}

/// The zero-based line holding a character offset.
#[must_use]
fn line_of(text: &str, caret: usize) -> usize {
    text.chars().take(caret).filter(|c| *c == '\n').count()
}

/// Maps a highlight kind onto the theme's syntax palette.
///
/// Code colours are their own scale (`docs/ui-design.md` §2.1): reusing the UI
/// accent for keywords would put the agent's colour on ordinary code.
fn highlight_color(kind: HighlightKind, syntax: &Syntax, colors: &Colors) -> Color32 {
    match kind {
        HighlightKind::Keyword => syntax.keyword,
        HighlightKind::String => syntax.string,
        HighlightKind::Number => syntax.number,
        HighlightKind::Comment => syntax.comment,
        HighlightKind::Type | HighlightKind::Property => syntax.type_name,
        HighlightKind::Function => syntax.function,
        HighlightKind::Operator | HighlightKind::Punctuation => colors.text_muted,
        HighlightKind::Variable => colors.text,
    }
}

/// Renders per-hunk accept/reject controls for an open live diff.
pub fn live_diff_hunks_ui(
    ui: &mut Ui,
    path: &str,
    current: &str,
    disk: &str,
    colors: &Colors,
) -> Vec<(usize, bool)> {
    let hunks = editor_util::hunks_for(current, disk);
    // One parse, two presentations (D-33): the same `diffy` patch that yields
    // the applier's character ranges also yields the rows this card paints.
    let rows = crate::ui::diff::parse(&editor_util::patch_for(current, disk));
    let ranges = crate::ui::diff::hunk_ranges(&rows);
    let mut actions = Vec::new();
    if hunks.is_empty() {
        components::hint(ui, "Buffer matches disk.", colors);
        return actions;
    }
    for (index, hunk) in hunks.iter().enumerate() {
        // A missing range degrades to a header-only card rather than a panic.
        // `hunk_rows_match_the_editor_hunks` in this module's tests is where a
        // mismatch between the applier and the painter must fail.
        let hunk_rows: &[DiffRow] = match ranges.get(index) {
            Some(range) => &rows[range.clone()],
            None => &[],
        };
        let counts = crate::ui::diff::counts(hunk_rows);
        Frame::new()
            .fill(colors.bg_raised)
            .stroke(egui::Stroke::new(1.0, colors.border))
            .corner_radius(3)
            .inner_margin(theme::margin(space::P4))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(&hunk.header)
                            .small()
                            .monospace()
                            .color(colors.info),
                    );
                    // D-33: the counts come from the same rows the body paints.
                    crate::ui::primitives::diff_counts(ui, counts.0, counts.1, colors);
                    let accept = egui::Button::new(
                        RichText::new("Accept")
                            .small()
                            .strong()
                            .color(colors.success_button_fg),
                    )
                    .fill(colors.success_button_bg)
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(theme::radius::CONTROL);
                    if ui.add(accept).clicked() {
                        actions.push((index, true));
                    }
                    let reject =
                        egui::Button::new(RichText::new("Reject").small().color(colors.danger_fg))
                            .fill(Color32::TRANSPARENT)
                            .stroke(egui::Stroke::new(1.0, colors.danger_border))
                            .corner_radius(theme::radius::CONTROL);
                    if ui.add(reject).clicked() {
                        actions.push((index, false));
                    }
                });
                ui.add(
                    egui::Label::new(
                        RichText::new(hunk_preview(hunk_rows))
                            .small()
                            .monospace()
                            .color(colors.text_muted),
                    )
                    .wrap(),
                );
            });
        ui.add_space(space::P2);
    }
    let _ = path;
    actions
}

/// The two-gutter preview of one hunk's parsed rows.
///
/// The card's header label already shows the hunk header, so the leading
/// `Hunk` row and any `File` row contribute no preview line — printing them
/// again would duplicate it.
///
/// Each remaining `Add` / `Del` / `Context` row becomes one line whose two
/// gutters and sign match `ui::diff::show`'s prefix character for character
/// (`{old:>4} {new:>4} {sign} `, then the text), so the preview and the unified
/// painter cannot disagree: a `Del` row carries its old number on the left and
/// a blank right gutter, an `Add` row the reverse, a `Context` row both. The
/// six-row window is the card's unchanged height.
fn hunk_preview(rows: &[DiffRow]) -> String {
    rows.iter()
        .filter(|row| !matches!(row.kind, DiffKind::Hunk | DiffKind::File))
        .take(6)
        .map(|row| {
            let old = row.old_no.map(|n| n.to_string()).unwrap_or_default();
            let new = row.new_no.map(|n| n.to_string()).unwrap_or_default();
            let sign = match row.kind {
                DiffKind::Add => "+",
                DiffKind::Del => "-",
                _ => " ",
            };
            format!(
                "{old:>4} {new:>4} {sign} {text}",
                old = old,
                new = new,
                sign = sign,
                text = row.text
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Applies hunk actions to the buffer for `path`.
pub fn apply_hunk_actions(app: &mut ClientApp, path: &str, actions: &[(usize, bool)]) {
    let Some(document) = app.editor.store.get_mut(Path::new(path)) else {
        return;
    };
    let Some(tab) = app.editor.tabs.get(path) else {
        return;
    };
    let Some(disk) = tab.disk_text.clone() else {
        return;
    };
    let accepted: Vec<usize> = actions
        .iter()
        .filter(|(_, accept)| *accept)
        .map(|(index, _)| *index)
        .collect();
    editor_util::apply_accepted_hunks(&mut document.buffer, &disk, &accepted);
    let text = document.buffer.text();
    if let Some(tab) = app.editor.tabs.get_mut(path) {
        tab.text = text;
        tab.diagnostics_due = true;
        tab.last_edit_at = app.now;
        tab.highlights_version = u64::MAX;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The toolbar can accept exactly as many hunks as the painter draws,
    /// because both come from one `diffy` patch (D-33, T-02-09).
    #[test]
    fn hunk_rows_match_the_editor_hunks() {
        for (old, new) in [
            ("a\nb\nc\nd\ne\nf\ng\nh\n", "a\nB\nc\nd\ne\nf\ng\nh\n"),
            (
                "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\n",
                "a\nB\nc\nd\ne\nf\ng\nh\ni\nJ\nk\n",
            ),
        ] {
            let hunks = editor_util::hunks_for(old, new);
            let rows = crate::ui::diff::parse(&editor_util::patch_for(old, new));
            let ranges = crate::ui::diff::hunk_ranges(&rows);
            assert!(!hunks.is_empty(), "the pair must produce at least one hunk");
            assert_eq!(
                hunks.len(),
                ranges.len(),
                "the editor's hunk count must equal the parsed Hunk rows: {rows:?}"
            );
        }
    }

    /// The preview paints two gutters: `old_no` left, `new_no` right, and the
    /// kind's sign before the text, matching `ui::diff::show` character for
    /// character.
    #[test]
    fn the_hunk_card_prints_both_gutters() {
        let old = "a\nb\nc\n";
        let new = "a\nB\nc\nd\n";
        let capture = crate::ui::test_harness::Harness::render_with(
            egui::vec2(1440.0, 900.0),
            theme::ThemeChoice::Dark,
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    live_diff_hunks_ui(ui, "src/x.rs", old, new, &theme::colors(ui.ctx()));
                });
            },
        );

        // The same format strings the painter uses, built here so a spacing
        // change cannot silently turn the assertions into sign-only checks.
        let deletion = format!("{:>4} {:>4} - b", 2, "");
        let addition = format!("{:>4} {:>4} + d", "", 4);
        assert!(
            capture.texts.iter().any(|text| text.contains(&deletion)),
            "a Del row must paint its old number on the left and blank the right: \
             {deletion:?} absent from {:?}",
            capture.texts
        );
        assert!(
            capture.texts.iter().any(|text| text.contains(&addition)),
            "an Add row must paint its new number on the right and blank the left: \
             {addition:?} absent from {:?}",
            capture.texts
        );
        assert!(
            capture
                .texts
                .iter()
                .any(|text| text.contains("@@ -1,3 +1,4 @@")),
            "the hunk header must still paint: {:?}",
            capture.texts
        );
    }
}
