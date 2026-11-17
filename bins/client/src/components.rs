// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shared screen helpers — scheduled for deletion.
//!
//! Plan 10 of Phase 2 deletes this module: every helper a screen still uses is
//! replaced by its `ui/` equivalent before the phase closes (D-34).
//!
//! What remains at the plan-09 waypoint is exactly five helpers — `emblem`,
//! `brand_strip`, `dot`, `status_chip` and `clickable_row`. The six widget
//! helpers (`hint`, `primary_button`, `secondary_button`, `danger_button`,
//! `error_banner`, `notice_banner`) moved to `ui::primitives` and their call
//! sites were repointed in the same change, so nothing here has a second copy.
//!
//! The diff parser and painter live in `ui/diff.rs`; this module never parsed a
//! patch again after phase 1.

use egui::{Color32, RichText, Stroke, Ui, vec2};
use smutje_protocol::SessionStatus;

use crate::theme::{Colors, space};
use crate::ui::text::session_status_style;

/// The circular Smutje emblem, embedded at compile time.
///
/// The source is square, so an exact square size never stretches it. Linear
/// filtering keeps the downscaled emblem smooth on both desktop and the web.
pub fn emblem(ui: &mut Ui, size: f32) {
    ui.add(
        egui::Image::new(egui::include_image!(
            "../../../assets/branding/smutje-emblem.png"
        ))
        .fit_to_exact_size(vec2(size, size))
        .texture_options(egui::TextureOptions::LINEAR),
    );
}

/// Navy/cream/rust swatches used as a subtle brand strip.
pub fn brand_strip(ui: &mut Ui, colors: &Colors) {
    ui.horizontal(|ui| {
        for swatch in [
            crate::theme::BRAND_NAVY,
            crate::theme::BRAND_CREAM,
            crate::theme::BRAND_RUST,
        ] {
            let (rect, _) = ui.allocate_exact_size(vec2(20.0, 6.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 2.0, swatch);
            ui.painter().rect_stroke(
                rect,
                2.0,
                Stroke::new(1.0, colors.border),
                egui::StrokeKind::Inside,
            );
        }
    });
}

/// A status dot with a label.
pub fn dot(ui: &mut Ui, color: Color32, label: &str, colors: &Colors) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("●").small().color(color));
        ui.label(RichText::new(label).small().color(colors.text));
    });
}

/// Coloured status chip for a session.
pub fn status_chip(ui: &mut Ui, status: SessionStatus, colors: &Colors) {
    let (label, color) = session_status_style(status, colors);
    crate::ui::primitives::chip(ui, label, color, colors.bg_raised);
}

/// A full-width row that highlights on hover and selection.
pub fn clickable_row<R>(
    ui: &mut Ui,
    height: f32,
    selected: bool,
    colors: &Colors,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> (egui::Response, R) {
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), egui::Sense::click());
    let fill = if selected {
        colors.accent_tint
    } else if response.hovered() {
        colors.bg_raised
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(space::P8, space::P2)))
            .layout(egui::Layout::top_down(egui::Align::LEFT)),
    );
    let inner = add_contents(&mut child);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    (response, inner)
}
