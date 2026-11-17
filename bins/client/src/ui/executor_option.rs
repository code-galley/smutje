// SPDX-License-Identifier: AGPL-3.0-or-later
//! One row of the executor switcher (`docs/ui-design.md` §3 and §4.4).
//!
//! An offline executor is drawn with a dashed border and faint text and cannot
//! be chosen, so the dialog never offers a move that would fail.

use egui::{Response, RichText, Stroke, Ui};

use crate::theme::{self, Colors, Role, Weight, radius, size, space};
use crate::ui::primitives::{StatusDot, StatusTone};

/// Whether an executor can take the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutorState {
    /// Connected and able to run the loop.
    Online,
    /// Reachable but busy with another session.
    Busy,
    /// Not reachable.
    Offline,
}

impl ExecutorState {
    /// The word shown next to the dot.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Busy => "busy",
            Self::Offline => "offline",
        }
    }

    /// The dot tone.
    #[must_use]
    pub const fn tone(self) -> StatusTone {
        match self {
            Self::Online => StatusTone::Good,
            Self::Busy => StatusTone::Waiting,
            Self::Offline => StatusTone::Idle,
        }
    }

    /// Whether this executor can be selected.
    #[must_use]
    pub const fn selectable(self) -> bool {
        !matches!(self, Self::Offline)
    }
}

/// A selectable executor row.
pub struct ExecutorOption<'a> {
    name: &'a str,
    detail: &'a str,
    state: ExecutorState,
    selected: bool,
}

impl<'a> ExecutorOption<'a> {
    /// A row for `name`, explained by `detail`.
    #[must_use]
    pub const fn new(name: &'a str, detail: &'a str, state: ExecutorState) -> Self {
        Self {
            name,
            detail,
            state,
            selected: false,
        }
    }

    /// Marks this row as the current choice.
    #[must_use]
    pub const fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Paints the row and returns its response; offline rows do not respond to
    /// clicks.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> Response {
        let scale = theme::type_scale(ui.ctx());
        let selectable = self.state.selectable();
        let stroke = if self.selected {
            Stroke::new(size::EMPHASIS_STROKE, colors.accent)
        } else if selectable {
            Stroke::new(1.0, colors.border_strong)
        } else {
            // egui has no dashed frame stroke; a faint hairline reads as the
            // same "not available" signal next to the faint text and the word
            // "offline".
            Stroke::new(1.0, colors.border)
        };
        let fill = if self.selected {
            colors.accent_tint
        } else {
            colors.bg_panel
        };
        let ink = if selectable {
            colors.text
        } else {
            colors.text_faint
        };

        let response = egui::Frame::new()
            .fill(fill)
            .stroke(stroke)
            .corner_radius(radius::CARD)
            .inner_margin(theme::margin(space::P12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            scale
                                .text(Weight::Medium, Role::Body)
                                .rich(self.name)
                                .color(ink),
                        );
                        ui.label(RichText::new(self.detail).small().color(if selectable {
                            colors.text_muted
                        } else {
                            colors.text_faint
                        }));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        StatusDot::new(self.state.tone(), self.state.word()).show(ui, colors);
                    });
                });
            })
            .response;

        let response = if selectable {
            response.interact(egui::Sense::click())
        } else {
            response
        };
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, selectable, self.selected, self.name)
        });
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_reachable_executors_can_be_picked() {
        assert!(ExecutorState::Online.selectable());
        assert!(ExecutorState::Busy.selectable());
        assert!(!ExecutorState::Offline.selectable());
    }

    #[test]
    fn every_state_carries_a_word_as_well_as_a_colour() {
        for state in [
            ExecutorState::Online,
            ExecutorState::Busy,
            ExecutorState::Offline,
        ] {
            assert!(!state.word().is_empty());
        }
    }
}
