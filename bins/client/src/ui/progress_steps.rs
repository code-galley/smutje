// SPDX-License-Identifier: AGPL-3.0-or-later
//! The ordered step list used by executor handoff (`docs/ui-design.md` §3).

use egui::{RichText, Stroke, Ui, vec2};

use crate::theme::{Colors, space};

/// Where one step stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    /// Finished.
    Done,
    /// Running now.
    Current,
    /// Not started.
    Pending,
}

/// An ordered list of steps with a progress bar underneath.
pub struct ProgressSteps<'a> {
    steps: &'a [(&'a str, StepState)],
}

impl<'a> ProgressSteps<'a> {
    /// A list over `steps`, in order.
    #[must_use]
    pub const fn new(steps: &'a [(&'a str, StepState)]) -> Self {
        Self { steps }
    }

    /// Paints the steps and the bar.
    pub fn show(self, ui: &mut Ui, colors: &Colors) {
        for (label, state) in self.steps {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = space::SM;
                let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), egui::Sense::hover());
                let painter = ui.painter();
                match state {
                    StepState::Done => {
                        painter.circle_filled(rect.center(), 7.0, colors.success);
                        painter.text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "✓",
                            egui::FontId::proportional(9.0),
                            colors.bg_app,
                        );
                    }
                    StepState::Current => {
                        painter.circle_stroke(rect.center(), 6.0, Stroke::new(2.0, colors.accent));
                    }
                    StepState::Pending => {
                        painter.circle_stroke(
                            rect.center(),
                            6.0,
                            Stroke::new(1.0, colors.border_strong),
                        );
                    }
                }
                ui.label(RichText::new(*label).small().color(match state {
                    StepState::Done => colors.text_muted,
                    StepState::Current => colors.accent,
                    StepState::Pending => colors.text_faint,
                }));
            });
        }

        ui.add_space(space::SM);
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, 3.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 1.5, colors.bg_raised);
        let done =
            egui::Rect::from_min_size(rect.left_top(), vec2(width * completion(self.steps), 3.0));
        ui.painter().rect_filled(done, 1.5, colors.accent);
    }
}

/// How far through the list the run is, as 0…1.
///
/// The step in progress counts as half, so the bar moves when a step starts
/// rather than only when it finishes.
#[must_use]
pub fn completion(steps: &[(&str, StepState)]) -> f32 {
    if steps.is_empty() {
        return 0.0;
    }
    let score: f32 = steps
        .iter()
        .map(|(_, state)| match state {
            StepState::Done => 1.0,
            StepState::Current => 0.5,
            StepState::Pending => 0.0,
        })
        .sum();
    score / steps.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_step_counts_as_half() {
        let steps = [
            ("a", StepState::Done),
            ("b", StepState::Current),
            ("c", StepState::Pending),
            ("d", StepState::Pending),
        ];
        assert!((completion(&steps) - 0.375).abs() < f32::EPSILON);
    }

    #[test]
    fn an_empty_list_has_no_progress() {
        assert_eq!(completion(&[]), 0.0);
    }
}
