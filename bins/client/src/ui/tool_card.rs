// SPDX-License-Identifier: AGPL-3.0-or-later
//! The expanded form of a tool call (`docs/ui-design.md` §3).
//!
//! A card is used when the call produced something worth reading: a diff, a
//! file, a command's output. The header carries the tag chip, the path, the
//! `+N`/`−N` counts and an optional action; the footer carries whatever the
//! language server said about the result afterwards.

use egui::{Response, RichText, Ui};

use crate::components;
use crate::theme::{Colors, space};
use crate::ui::primitives;

/// What fills the body of a tool card.
pub enum ToolCardBody<'a> {
    /// A unified diff, rendered with line numbers and `+`/`−` signs.
    Diff {
        /// The patch text.
        patch: &'a str,
        /// Collapse long runs of unchanged context.
        compact: bool,
    },
    /// Preformatted output, e.g. a file excerpt.
    Text(&'a str),
    /// Nothing but the header.
    Empty,
}

/// A tool call with a body worth showing.
pub struct ToolCard<'a> {
    tag: &'a str,
    path: &'a str,
    added: u32,
    removed: u32,
    action: Option<&'a str>,
    footer: Option<&'a str>,
    body: ToolCardBody<'a>,
}

impl<'a> ToolCard<'a> {
    /// A card for `tag` acting on `path`.
    #[must_use]
    pub const fn new(tag: &'a str, path: &'a str) -> Self {
        Self {
            tag,
            path,
            added: 0,
            removed: 0,
            action: None,
            footer: None,
            body: ToolCardBody::Empty,
        }
    }

    /// Changed-line counts shown in the header.
    #[must_use]
    pub const fn counts(mut self, added: u32, removed: u32) -> Self {
        self.added = added;
        self.removed = removed;
        self
    }

    /// A header action such as "Open in editor".
    #[must_use]
    pub const fn action(mut self, label: &'a str) -> Self {
        self.action = Some(label);
        self
    }

    /// A footer line such as "rust-analyzer: no errors".
    #[must_use]
    pub const fn footer(mut self, footer: &'a str) -> Self {
        self.footer = Some(footer);
        self
    }

    /// The card body.
    #[must_use]
    pub const fn body(mut self, body: ToolCardBody<'a>) -> Self {
        self.body = body;
        self
    }

    /// Paints the card and returns the action button's response, if any.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> Option<Response> {
        let mut action = None;
        primitives::card(colors).show(ui, |ui| {
            ui.horizontal(|ui| {
                primitives::tag_chip(ui, self.tag, colors);
                ui.label(RichText::new(self.path).small().color(colors.text));
                primitives::diff_counts(ui, self.added, self.removed, colors);
                if let Some(label) = self.action {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        action = Some(
                            ui.add(
                                egui::Button::new(
                                    RichText::new(label).small().color(colors.accent),
                                )
                                .fill(egui::Color32::TRANSPARENT)
                                .stroke(egui::Stroke::NONE),
                            ),
                        );
                    });
                }
            });

            match self.body {
                ToolCardBody::Diff { patch, compact } => {
                    ui.add_space(space::SM);
                    components::render_diff(ui, patch, compact, colors);
                }
                ToolCardBody::Text(text) => {
                    ui.add_space(space::SM);
                    ui.label(RichText::new(text).monospace().small().color(colors.text));
                }
                ToolCardBody::Empty => {}
            }

            if let Some(footer) = self.footer {
                ui.add_space(space::SM);
                ui.label(RichText::new(footer).small().color(colors.text_muted));
            }
        });
        action
    }
}

/// Counts added and removed lines in a unified diff.
///
/// The header counts and the body must agree, so both read the same patch.
#[must_use]
pub fn count_changes(patch: &str) -> (u32, u32) {
    let mut added = 0;
    let mut removed = 0;
    for line in components::parse_unified(patch) {
        match line.kind {
            components::DiffKind::Add => added += 1,
            components::DiffKind::Del => removed += 1,
            _ => {}
        }
    }
    (added, removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_ignore_headers_and_context() {
        let patch =
            "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,3 @@\n keep\n-gone\n+new\n+also";
        assert_eq!(count_changes(patch), (2, 1));
    }

    #[test]
    fn a_patch_with_no_changes_counts_nothing() {
        assert_eq!(count_changes("@@ -1 +1 @@\n unchanged"), (0, 0));
    }
}
