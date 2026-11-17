// SPDX-License-Identifier: AGPL-3.0-or-later
//! Underlined tab strips (`docs/ui-design.md` §3).
//!
//! Tabs are text buttons with a 2 px bottom border; only the active one gets
//! the accent and the full-strength ink.

use egui::{RichText, Stroke, Ui, vec2};

use crate::theme::{Colors, size, space};

/// A horizontal tab strip.
pub struct Tabs<'a> {
    labels: &'a [&'a str],
    selected: usize,
}

impl<'a> Tabs<'a> {
    /// A strip over `labels` with `selected` active.
    #[must_use]
    pub const fn new(labels: &'a [&'a str], selected: usize) -> Self {
        Self { labels, selected }
    }

    /// Paints the strip and returns the index the viewer clicked, if any.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> Option<usize> {
        let mut clicked = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::P12;
            for (index, label) in self.labels.iter().enumerate() {
                let active = index == self.selected;
                let color = if active {
                    colors.text
                } else {
                    colors.text_muted
                };
                let response = ui.add(
                    egui::Button::new(RichText::new(*label).small().color(color))
                        .fill(egui::Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Tab, true, active, *label)
                });
                let underline = egui::Rect::from_min_size(
                    response.rect.left_bottom(),
                    vec2(response.rect.width(), size::EMPHASIS_STROKE),
                );
                ui.painter().rect_filled(
                    underline,
                    0.0,
                    if active {
                        colors.accent
                    } else {
                        egui::Color32::TRANSPARENT
                    },
                );
                if response.clicked() {
                    clicked = Some(index);
                }
            }
        });
        clicked
    }
}
