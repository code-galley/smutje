// SPDX-License-Identifier: AGPL-3.0-or-later
//! The compact one-line form of a tool call (`docs/ui-design.md` §3).
//!
//! Reads, globs, and greps are noise when expanded, so they collapse to a
//! single arrow line: the verb in the info colour, the target and the outcome
//! muted behind it. Anything that changed a file gets a
//! [`ToolCard`](super::tool_card::ToolCard) instead.

use egui::{RichText, Ui};

use crate::theme::{self, Colors, Role, Weight, space};

/// One tool call rendered as `→ Verb target · detail`.
#[derive(Debug, Clone)]
pub struct ToolLine<'a> {
    verb: &'a str,
    target: &'a str,
    detail: Option<&'a str>,
    failed: bool,
}

impl<'a> ToolLine<'a> {
    /// A tool line with a verb and the thing it acted on.
    #[must_use]
    pub const fn new(verb: &'a str, target: &'a str) -> Self {
        Self {
            verb,
            target,
            detail: None,
            failed: false,
        }
    }

    /// Trailing outcome, e.g. "no matches" or "4 matches in 2 files".
    #[must_use]
    pub const fn detail(mut self, detail: &'a str) -> Self {
        self.detail = Some(detail);
        self
    }

    /// Marks the call as failed, which recolours the detail.
    #[must_use]
    pub const fn failed(mut self, failed: bool) -> Self {
        self.failed = failed;
        self
    }

    /// Paints the line.
    pub fn show(self, ui: &mut Ui, colors: &Colors) {
        let scale = theme::type_scale(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            ui.label(RichText::new("→").small().color(colors.text_faint));
            ui.label(
                scale
                    .text(Weight::Medium, Role::Code)
                    .rich(self.verb)
                    .color(colors.info),
            );
            ui.label(RichText::new(self.target).small().color(colors.text));
            if let Some(detail) = self.detail {
                ui.label(RichText::new("·").small().color(colors.text_faint));
                ui.label(RichText::new(detail).small().color(if self.failed {
                    colors.danger
                } else {
                    colors.text_muted
                }));
            }
        });
    }
}

/// Summarises a grep result the way the design document writes it.
#[must_use]
pub fn grep_detail(matches: usize, files: usize) -> String {
    if matches == 0 {
        return "no matches".to_owned();
    }
    let match_word = if matches == 1 { "match" } else { "matches" };
    let file_word = if files == 1 { "file" } else { "files" };
    format!("{matches} {match_word} in {files} {file_word}")
}

/// Summarises a glob result.
#[must_use]
pub fn glob_detail(matches: usize) -> String {
    match matches {
        0 => "no matches".to_owned(),
        1 => "1 match".to_owned(),
        count => format!("{count} matches"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grep_details_agree_with_the_count() {
        assert_eq!(grep_detail(0, 0), "no matches");
        assert_eq!(grep_detail(1, 1), "1 match in 1 file");
        assert_eq!(grep_detail(4, 2), "4 matches in 2 files");
    }

    #[test]
    fn glob_details_agree_with_the_count() {
        assert_eq!(glob_detail(0), "no matches");
        assert_eq!(glob_detail(1), "1 match");
        assert_eq!(glob_detail(9), "9 matches");
    }
}
