// SPDX-License-Identifier: AGPL-3.0-or-later
//! One row of the jj change log (`docs/ui-design.md` §3).
//!
//! The node marker says what kind of change it is without a legend: a filled
//! accent dot is the working copy, a hollow dot an earlier change, a diamond a
//! bookmark such as `main`.

use egui::{Response, RichText, Stroke, Ui, vec2};

use crate::theme::{Colors, space};

/// What a log row points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JjNode {
    /// The working copy.
    WorkingCopy,
    /// An earlier change.
    Change,
    /// A bookmark, e.g. `main`.
    Bookmark,
}

/// One change in the log.
pub struct JjLogItem<'a> {
    node: JjNode,
    change_id: &'a str,
    description: &'a str,
    meta: Option<&'a str>,
    undo: bool,
}

impl<'a> JjLogItem<'a> {
    /// A row for `change_id`.
    #[must_use]
    pub const fn new(node: JjNode, change_id: &'a str, description: &'a str) -> Self {
        Self {
            node,
            change_id,
            description,
            meta: None,
            undo: false,
        }
    }

    /// Trailing metadata, e.g. "turn 6".
    #[must_use]
    pub const fn meta(mut self, meta: &'a str) -> Self {
        self.meta = Some(meta);
        self
    }

    /// Offer an "Undo turn" action on this row.
    #[must_use]
    pub const fn undo(mut self, undo: bool) -> Self {
        self.undo = undo;
        self
    }

    /// Paints the row and returns the undo button's response, if offered.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> Option<Response> {
        let mut undo = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::P8;
            let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), egui::Sense::hover());
            let painter = ui.painter();
            match self.node {
                JjNode::WorkingCopy => {
                    painter.circle_filled(rect.center(), 5.0, colors.accent);
                }
                JjNode::Change => {
                    painter.circle_stroke(
                        rect.center(),
                        4.5,
                        Stroke::new(1.5, colors.border_strong),
                    );
                }
                JjNode::Bookmark => {
                    let center = rect.center();
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            center + vec2(0.0, -6.0),
                            center + vec2(6.0, 0.0),
                            center + vec2(0.0, 6.0),
                            center + vec2(-6.0, 0.0),
                        ],
                        colors.info,
                        Stroke::NONE,
                    ));
                }
            }
            ui.label(
                RichText::new(self.change_id)
                    .monospace()
                    .small()
                    .color(node_color(self.node, colors)),
            );
            ui.label(RichText::new(self.description).small().color(colors.text));
            if let Some(meta) = self.meta {
                ui.label(RichText::new(meta).small().color(colors.text_faint));
            }
            if self.undo {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    undo = Some(
                        ui.add(
                            egui::Button::new(
                                RichText::new("Undo turn").small().color(colors.accent),
                            )
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(Stroke::NONE),
                        ),
                    );
                });
            }
        });
        undo
    }
}

/// The change-id colour for a node kind.
#[must_use]
pub const fn node_color(node: JjNode, colors: &Colors) -> egui::Color32 {
    match node {
        JjNode::WorkingCopy => colors.accent,
        JjNode::Change => colors.text_muted,
        JjNode::Bookmark => colors.info,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    #[test]
    fn the_working_copy_is_the_only_accented_node() {
        let colors = theme::dark();
        assert_eq!(node_color(JjNode::WorkingCopy, &colors), colors.accent);
        assert_ne!(node_color(JjNode::Change, &colors), colors.accent);
        assert_ne!(node_color(JjNode::Bookmark, &colors), colors.accent);
    }
}
