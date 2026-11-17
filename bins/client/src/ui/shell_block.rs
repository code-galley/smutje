// SPDX-License-Identifier: AGPL-3.0-or-later
//! A shell command and its output (`docs/ui-design.md` §3).
//!
//! Shell blocks sit on the terminal ground rather than the panel ground so a
//! command reads as something that ran somewhere else, not as chat.

use egui::{RichText, Stroke, Ui};

use crate::theme::{self, Colors, Role, Weight, radius, space};

/// A command, where it ran, and what it printed.
#[derive(Debug, Clone)]
pub struct ShellBlock<'a> {
    command: &'a str,
    meta: Option<&'a str>,
    output: &'a str,
    /// Highlighted as success when the command exited cleanly.
    ok: Option<bool>,
}

impl<'a> ShellBlock<'a> {
    /// A block for `command` with its captured `output`.
    #[must_use]
    pub const fn new(command: &'a str, output: &'a str) -> Self {
        Self {
            command,
            meta: None,
            output,
            ok: None,
        }
    }

    /// Where and how long it ran, e.g. "sandbox · 4.1s".
    #[must_use]
    pub const fn meta(mut self, meta: &'a str) -> Self {
        self.meta = Some(meta);
        self
    }

    /// Whether the command succeeded; drives the trailing `ok` / `failed` word.
    #[must_use]
    pub const fn ok(mut self, ok: bool) -> Self {
        self.ok = Some(ok);
        self
    }

    /// Paints the block.
    pub fn show(self, ui: &mut Ui, colors: &Colors) {
        let scale = theme::type_scale(ui.ctx());
        egui::Frame::new()
            .fill(colors.bg_terminal)
            .stroke(Stroke::new(1.0, colors.border))
            .corner_radius(radius::CARD)
            .inner_margin(theme::margin(space::P12))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = space::P4;
                    ui.label(
                        scale
                            .text(Weight::Bold, Role::Code)
                            .rich("$")
                            .color(colors.accent),
                    );
                    ui.label(
                        scale
                            .text(Weight::Medium, Role::Code)
                            .rich(self.command)
                            .color(colors.text),
                    );
                    if let Some(meta) = self.meta {
                        ui.label(RichText::new("·").small().color(colors.text_faint));
                        ui.label(RichText::new(meta).small().color(colors.text_muted));
                    }
                });
                if !self.output.is_empty() {
                    ui.add_space(space::P4);
                    ui.label(
                        RichText::new(self.output)
                            .monospace()
                            .small()
                            .color(colors.text_muted),
                    );
                }
                if let Some(ok) = self.ok {
                    ui.add_space(space::P4);
                    let (word, color) = if ok {
                        ("ok", colors.success)
                    } else {
                        ("failed", colors.danger)
                    };
                    ui.label(scale.text(Weight::Bold, Role::Code).rich(word).color(color));
                }
            });
    }
}

/// Formats the meta line for a sandboxed command.
#[must_use]
pub fn sandbox_meta(sandboxed: bool, seconds: f32) -> String {
    let where_it_ran = if sandboxed { "sandbox" } else { "host" };
    format!("{where_it_ran} · {seconds:.1}s")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_names_where_the_command_ran() {
        assert_eq!(sandbox_meta(true, 4.13), "sandbox · 4.1s");
        assert_eq!(sandbox_meta(false, 0.04), "host · 0.0s");
    }
}
