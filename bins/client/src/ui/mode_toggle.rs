// SPDX-License-Identifier: AGPL-3.0-or-later
//! The build/plan segmented control (`docs/ui-design.md` §3).

use egui::{Stroke, Ui};

use crate::theme::{self, Colors, Role, Weight, radius, space};

/// Ground behind the active segment: the accent tint, warmed.
const ACTIVE_GROUND: egui::Color32 = egui::Color32::from_rgb(0x2a, 0x1c, 0x17);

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
                        let button = egui::Button::new(
                            scale
                                .text(Weight::Medium, Role::Label)
                                .rich(mode.label())
                                .color(if active {
                                    colors.accent
                                } else {
                                    colors.text_muted
                                }),
                        )
                        .fill(if active {
                            active_ground(colors)
                        } else {
                            egui::Color32::TRANSPARENT
                        })
                        .stroke(Stroke::NONE)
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

/// The ground behind the active segment.
///
/// Dark themes use the design's warmed tint; on light grounds that would be a
/// black smear, so the light theme uses its own accent tint.
#[must_use]
pub fn active_ground(colors: &Colors) -> egui::Color32 {
    if theme::is_dark(colors) {
        ACTIVE_GROUND
    } else {
        colors.accent_tint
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
    fn the_active_ground_follows_the_theme() {
        assert_eq!(active_ground(&theme::dark()), ACTIVE_GROUND);
        assert_eq!(active_ground(&theme::light()), theme::light().accent_tint);
    }
}
