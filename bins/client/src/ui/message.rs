// SPDX-License-Identifier: AGPL-3.0-or-later
//! Message headers and grounds (`docs/ui-design.md` §3).
//!
//! A user message is a panel block with a coloured inset bar; an agent message
//! is a header line plus prose. Both say where the message came from, because
//! the same session is steered from several devices at once.

use egui::{Response, RichText, Ui, vec2};

use crate::theme::{self, Colors, Role, Weight, radius, space};
use crate::ui::primitives::{self, Avatar};

/// The meta line above a person's message.
#[derive(Debug, Clone)]
pub struct UserMessageHeader<'a> {
    name: &'a str,
    origin: Option<&'a str>,
    time: &'a str,
    presence_slot: usize,
}

impl<'a> UserMessageHeader<'a> {
    /// A header for `name` at `time`.
    #[must_use]
    pub const fn new(name: &'a str, time: &'a str) -> Self {
        Self {
            name,
            origin: None,
            time,
            presence_slot: 0,
        }
    }

    /// Where the message was typed, e.g. "from phone".
    #[must_use]
    pub const fn origin(mut self, origin: &'a str) -> Self {
        self.origin = Some(origin);
        self
    }

    /// The participant's slot in the presence palette.
    #[must_use]
    pub const fn presence_slot(mut self, slot: usize) -> Self {
        self.presence_slot = slot;
        self
    }

    /// Paints the header and returns the avatar's response.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> Response {
        let (chip, _) = theme::presence(self.presence_slot);
        let initials = initials(self.name);
        let mut response = None;
        ui.horizontal(|ui| {
            response = Some(Avatar::new(&initials, chip).diameter(24.0).show(ui, colors));
            ui.label(
                RichText::new(meta_line(self.name, self.origin, self.time))
                    .small()
                    .color(colors.text_muted),
            );
        });
        response.expect("the avatar always allocates")
    }
}

/// The header line above an agent message.
#[derive(Debug, Clone)]
pub struct AgentMessageHeader<'a> {
    mode: &'a str,
    model: &'a str,
    time: &'a str,
}

impl<'a> AgentMessageHeader<'a> {
    /// A header for a turn run in `mode` on `model`.
    #[must_use]
    pub const fn new(mode: &'a str, model: &'a str, time: &'a str) -> Self {
        Self { mode, model, time }
    }

    /// Paints the header.
    pub fn show(self, ui: &mut Ui, colors: &Colors) {
        let scale = theme::type_scale(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = space::P4;
            ui.label(
                scale
                    .text(Weight::Medium, Role::Meta)
                    .rich(self.mode)
                    .color(colors.accent),
            );
            for part in ["smutje", self.model, self.time] {
                ui.label(RichText::new("·").small().color(colors.text_faint));
                ui.label(RichText::new(part).small().color(colors.text_muted));
            }
        });
    }
}

/// Wraps a person's message in the panel block with its inset bar.
pub fn user_block<R>(ui: &mut Ui, colors: &Colors, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    let response = egui::Frame::new()
        .fill(colors.bg_panel)
        .corner_radius(radius::CARD)
        .inner_margin(theme::margin_ltrb(
            space::P12,
            space::P8,
            space::P12,
            space::P8,
        ))
        .show(ui, |ui| {
            ui.set_width(ui.available_width() - space::P12);
            add_contents(ui)
        });
    primitives::inset_bar(ui, response.response.rect, colors.user_bar, 3.0);
    response.inner
}

/// The agent's round badge, for chat rows that lead with one.
pub fn agent_avatar(ui: &mut Ui, colors: &Colors) -> Response {
    Avatar::agent(colors).diameter(24.0).show(ui, colors)
}

/// A live status line with a pulsing dot, e.g. "Writing docs/decisions.md…".
///
/// `phase` runs 0…1 and drives the pulse; callers that honour reduced motion
/// pass a constant.
pub fn live_status(ui: &mut Ui, text: &str, phase: f32, colors: &Colors) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(8.0, 8.0), egui::Sense::hover());
        let alpha = 0.45 + 0.55 * (phase.clamp(0.0, 1.0) * std::f32::consts::TAU).sin().abs();
        ui.painter()
            .circle_filled(rect.center(), 4.0, colors.accent.gamma_multiply(alpha));
        ui.label(RichText::new(text).small().color(colors.text_muted));
    });
}

/// The meta line for a person's message.
#[must_use]
pub fn meta_line(name: &str, origin: Option<&str>, time: &str) -> String {
    match origin {
        Some(origin) => format!("{name} · {origin} · {time}"),
        None => format!("{name} · {time}"),
    }
}

/// Up to two initials for a display name.
#[must_use]
pub fn initials(name: &str) -> String {
    let mut initials = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(first) = word.chars().next() {
            initials.extend(first.to_uppercase());
        }
    }
    if initials.is_empty() {
        "?".to_owned()
    } else {
        initials
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_lines_name_the_device_when_there_is_one() {
        assert_eq!(
            meta_line("Jonas", Some("from phone"), "14:02"),
            "Jonas · from phone · 14:02"
        );
        assert_eq!(meta_line("Jonas", None, "14:02"), "Jonas · 14:02");
    }

    #[test]
    fn initials_take_at_most_two_words() {
        assert_eq!(initials("Ana Oliveira"), "AO");
        assert_eq!(initials("jonas"), "J");
        assert_eq!(initials("  "), "?");
    }
}
