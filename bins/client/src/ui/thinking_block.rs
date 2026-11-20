// SPDX-License-Identifier: AGPL-3.0-or-later
//! Collapsible reasoning (`docs/ui-design.md` §3).
//!
//! Reasoning is dimmed and italic, collapsed by default once the answer has
//! started, and summarised by how long it took.
//!
//! The block is a **presentation of a decision the screen makes**: `open` is an
//! input, not a widget-side default, and the screen re-derives it every frame
//! from the reader's remembered choice and the automatic rule (D-53). That is
//! why the session screen and the focus route cannot disagree — there is one
//! painter and one component, and neither keeps a latch of its own (D-47).

use egui::Ui;

use crate::theme::{self, Colors, Role, Weight, space};

/// A reasoning block with a duration summary.
#[derive(Debug, Clone)]
pub struct ThinkingBlock<'a> {
    text: &'a str,
    seconds: Option<f32>,
    open: bool,
}

impl<'a> ThinkingBlock<'a> {
    /// A block holding `text`.
    #[must_use]
    pub const fn new(text: &'a str) -> Self {
        Self {
            text,
            seconds: None,
            open: false,
        }
    }

    /// How long the model spent reasoning.
    #[must_use]
    pub const fn seconds(mut self, seconds: f32) -> Self {
        self.seconds = Some(seconds);
        self
    }

    /// Whether the body is open **this frame** (D-53).
    ///
    /// An input, not a default: the caller re-derives it every frame from the
    /// user's remembered choice and the automatic rule, so a block can close
    /// itself when the answer starts. `CollapsingHeader::default_open` latches
    /// the first frame it is seen and cannot express that.
    #[must_use]
    pub const fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Paints the block, returning the header's response.
    ///
    /// The response is what a caller needs to record a click: the component
    /// itself never decides who owns the block, so the screen is the only place
    /// that can turn `header.clicked()` into a remembered choice.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> egui::Response {
        let scale = theme::type_scale(ui.ctx());
        let summary = thinking_summary(self.seconds);
        egui::CollapsingHeader::new(
            scale
                .text(Weight::Regular, Role::Meta)
                .rich(summary)
                .color(colors.text_faint),
        )
        .id_salt("thinking")
        // Forced every frame, not a one-shot default: `None` here would let the
        // widget keep whatever it remembered and the rule would latch.
        .open(Some(self.open))
        .show(ui, |ui| {
            ui.add_space(space::P2);
            // Dimmed reasoning is a real italic face, not a tessellator shear.
            ui.label(
                scale
                    .italic(Role::Body)
                    .rich(self.text)
                    .color(colors.text_faint),
            );
        })
        .header_response
    }
}

/// Who owns "open" (D-53).
///
/// `Some` is a choice the person made by clicking the header; `None` means
/// they never touched it, so the automatic rule decides — every frame, so a
/// block that was open while the model thought closes when the answer starts.
#[must_use]
pub const fn thinking_open(user: Option<bool>, automatic: bool) -> bool {
    match user {
        Some(choice) => choice,
        None => automatic,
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

    /// The remembered choice beats the rule in both directions, and the rule
    /// alone decides when nobody clicked.
    ///
    /// What this catches: a `match` that ignores `user` (`automatic` always
    /// winning) and one that ignores `automatic` (`false` always winning). Both
    /// wrong versions pass two of the four rows, so all four are asserted.
    #[test]
    fn thinking_open_prefers_the_users_choice_over_the_rule() {
        assert!(
            thinking_open(Some(true), false),
            "a user's open must beat a closed rule"
        );
        assert!(
            !thinking_open(Some(false), true),
            "a user's close must beat an open rule"
        );
        assert!(
            thinking_open(None, true),
            "with no choice the rule decides (open)"
        );
        assert!(
            !thinking_open(None, false),
            "with no choice the rule decides (closed)"
        );
    }
}
