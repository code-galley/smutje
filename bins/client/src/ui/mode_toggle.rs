// SPDX-License-Identifier: AGPL-3.0-or-later
//! The build/plan segmented control (`docs/ui-design.md` §3).

use egui::{Color32, Stroke, Ui};

use crate::theme::{self, Colors, Role, Weight, radius, space};

/// What the agent is allowed to do this turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AgentMode {
    /// Edit files and run commands.
    #[default]
    Build,
    /// Read and propose, but change nothing.
    Plan,
}

impl AgentMode {
    /// The segment label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Build => "build",
            Self::Plan => "plan",
        }
    }

    /// Both modes, in display order.
    #[must_use]
    pub const fn all() -> [Self; 2] {
        [Self::Build, Self::Plan]
    }
}

/// The (fill, stroke, ink) of one segment.
///
/// D-14: the active segment follows the same selected convention as the
/// executor rows — an `accent_tint` fill, a 1 px `accent` border — except the
/// ink is `accent_tint_text` because a segment is a smaller target than a row.
/// The inactive segment is transparent with muted ink.
#[must_use]
pub fn segment_style(active: bool, colors: &Colors) -> (Color32, Stroke, Color32) {
    if active {
        (
            colors.accent_tint,
            Stroke::new(1.0, colors.accent),
            colors.accent_tint_text,
        )
    } else {
        (Color32::TRANSPARENT, Stroke::NONE, colors.text_muted)
    }
}

/// A segmented control over [`AgentMode`].
#[derive(Debug, Clone, Copy)]
pub struct ModeToggle {
    mode: AgentMode,
}

impl ModeToggle {
    /// A toggle showing `mode` as active.
    #[must_use]
    pub const fn new(mode: AgentMode) -> Self {
        Self { mode }
    }

    /// Paints the toggle and returns the mode the viewer picked, if it changed.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> Option<AgentMode> {
        let mut picked = None;
        let scale = theme::type_scale(ui.ctx());
        egui::Frame::new()
            .fill(colors.bg_raised)
            .stroke(Stroke::new(1.0, colors.border))
            .corner_radius(radius::CONTROL)
            .inner_margin(theme::margin(space::XXS))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = space::XXS;
                    for mode in AgentMode::all() {
                        let active = mode == self.mode;
                        let (fill, stroke, ink) = segment_style(active, colors);
                        let button = egui::Button::new(
                            scale
                                .text(Weight::Medium, Role::Label)
                                .rich(mode.label())
                                .color(ink),
                        )
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(radius::CHIP);
                        if ui.add(button).clicked() && !active {
                            picked = Some(mode);
                        }
                    }
                });
            });
        picked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_are_labelled_lowercase() {
        assert_eq!(AgentMode::Build.label(), "build");
        assert_eq!(AgentMode::Plan.label(), "plan");
    }

    #[test]
    fn the_mode_toggle_uses_the_selected_convention() {
        for palette in [theme::dark(), theme::light()] {
            let (fill, stroke, ink) = segment_style(true, &palette);
            assert_eq!(fill, palette.accent_tint);
            assert_eq!(stroke.width, 1.0);
            assert_eq!(stroke.color, palette.accent);
            assert_eq!(ink, palette.accent_tint_text);

            let (fill, stroke, ink) = segment_style(false, &palette);
            assert_eq!(fill, Color32::TRANSPARENT);
            assert_eq!(stroke, Stroke::NONE);
            assert_eq!(ink, palette.text_muted);
        }
    }
}
