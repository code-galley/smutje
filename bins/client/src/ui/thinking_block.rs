// SPDX-License-Identifier: AGPL-3.0-or-later
//! Collapsible reasoning (`docs/ui-design.md` §3).
//!
//! Reasoning is dimmed and italic, collapsed by default once the answer has
//! started, and summarised by how long it took.

use egui::Ui;

use crate::theme::{self, Colors, Role, Weight, space};

/// A reasoning block with a duration summary.
#[derive(Debug, Clone)]
pub struct ThinkingBlock<'a> {
    text: &'a str,
    seconds: Option<f32>,
    default_open: bool,
}

impl<'a> ThinkingBlock<'a> {
    /// A block holding `text`.
    #[must_use]
    pub const fn new(text: &'a str) -> Self {
        Self {
            text,
            seconds: None,
            default_open: false,
        }
    }

    /// How long the model spent reasoning.
    #[must_use]
    pub const fn seconds(mut self, seconds: f32) -> Self {
        self.seconds = Some(seconds);
        self
    }

    /// Start expanded, which is what a block still streaming wants.
    #[must_use]
    pub const fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Paints the block.
    pub fn show(self, ui: &mut Ui, colors: &Colors) {
        let scale = theme::type_scale(ui.ctx());
        let summary = thinking_summary(self.seconds);
        egui::CollapsingHeader::new(
            scale
                .text(Weight::Regular, Role::Meta)
                .rich(summary)
                .color(colors.text_faint),
        )
        .id_salt("thinking")
        .default_open(self.default_open)
        .show(ui, |ui| {
            ui.add_space(space::XXS);
            // Dimmed reasoning is a real italic face, not a tessellator shear.
            ui.label(
                scale
                    .italic(Role::Body)
                    .rich(self.text)
                    .color(colors.text_faint),
            );
        });
    }
}

/// The collapsed summary line.
#[must_use]
pub fn thinking_summary(seconds: Option<f32>) -> String {
    match seconds {
        Some(seconds) if seconds >= 1.0 => format!("Thinking · {}s", seconds.round() as u64),
        Some(_) => "Thinking · <1s".to_owned(),
        None => "Thinking".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_rounds_to_whole_seconds() {
        assert_eq!(thinking_summary(Some(6.4)), "Thinking · 6s");
        assert_eq!(thinking_summary(Some(0.2)), "Thinking · <1s");
        assert_eq!(thinking_summary(None), "Thinking");
    }
}
