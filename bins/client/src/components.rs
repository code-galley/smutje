// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shared screen helpers.
//!
//! The diff parser and painter live in `ui/diff.rs` now; this module holds the
//! screen-level helpers only.

use egui::{Color32, RichText, Stroke, Ui, vec2};
use smutje_protocol::{MessageRole, Platform, SessionStatus};

use crate::theme::{self, Colors, space};

/// Uppercase section label.
pub fn section(ui: &mut Ui, text: &str, colors: &Colors) {
    ui.label(
        RichText::new(text.to_uppercase())
            .small()
            .strong()
            .color(colors.text_muted),
    );
    // Small breathing room between a section header and the field beneath it.
    ui.add_space(space::P2);
}

/// Muted explanatory text.
pub fn hint(ui: &mut Ui, text: &str, colors: &Colors) {
    ui.label(RichText::new(text).small().color(colors.text_muted));
}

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

/// A small framed label.
pub fn chip(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(3)
        .inner_margin(theme::margin_xy(space::P4, space::P2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().strong().color(fg));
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
    chip(ui, label, color, colors.bg_raised);
}

/// Label and colour for a session status.
#[must_use]
pub fn session_status_style(status: SessionStatus, colors: &Colors) -> (&'static str, Color32) {
    match status {
        SessionStatus::Active => ("WORKING", colors.accent),
        SessionStatus::Idle => ("IDLE", colors.text_muted),
        SessionStatus::WaitingForPermission => ("PERMISSION", colors.warning),
        SessionStatus::Migrating => ("MIGRATING", colors.info),
        SessionStatus::Archived => ("ARCHIVED", colors.text_muted),
    }
}

/// Human readable role label.
#[must_use]
pub fn role_label(role: MessageRole) -> &'static str {
    match role {
        MessageRole::User => "YOU",
        MessageRole::Assistant => "AGENT",
        MessageRole::System => "SYSTEM",
        MessageRole::Tool => "TOOL",
    }
}

/// Human readable platform name for a device row.
#[must_use]
pub fn platform_name(platform: Platform) -> &'static str {
    match platform {
        Platform::Linux => "Linux",
        Platform::Macos => "macOS",
        Platform::Windows => "Windows",
        Platform::Android => "Android",
        Platform::Ios => "iOS",
        Platform::Web => "Web",
        Platform::Server => "Server",
        Platform::Unknown => "Unknown",
    }
}

/// Primary action button.
pub fn primary_button(text: impl Into<String>, colors: &Colors) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.into()).color(colors.bg_app).strong())
        .fill(colors.accent)
        .stroke(Stroke::NONE)
        .corner_radius(3)
}

/// Secondary action button.
pub fn secondary_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.into())).corner_radius(3)
}

/// Destructive action button.
pub fn danger_button(text: impl Into<String>, colors: &Colors) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.into()).color(colors.danger))
        .fill(colors.bg_raised)
        .stroke(Stroke::new(1.0, colors.danger))
        .corner_radius(3)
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

/// Prominent error banner.
pub fn error_banner(ui: &mut Ui, colors: &Colors, text: &str) {
    egui::Frame::new()
        .fill(colors.bg_raised)
        .stroke(Stroke::new(1.0, colors.danger))
        .corner_radius(3)
        .inner_margin(theme::margin(space::P8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("!").strong().color(colors.danger));
                ui.label(RichText::new(text).small().color(colors.text));
            });
        });
}

/// Informational banner.
pub fn notice_banner(ui: &mut Ui, colors: &Colors, text: &str) {
    egui::Frame::new()
        .fill(colors.bg_raised)
        .stroke(Stroke::new(1.0, colors.info))
        .corner_radius(3)
        .inner_margin(theme::margin(space::P8))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(colors.text));
        });
}

/// Keyboard hint such as `⌘K`.
pub fn keycap(ui: &mut Ui, text: &str, colors: &Colors) {
    egui::Frame::new()
        .fill(colors.bg_raised)
        .stroke(Stroke::new(1.0, colors.border))
        .corner_radius(3)
        .inner_margin(theme::margin_xy(space::P4, space::P2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(colors.text_muted));
        });
}

/// Formats a token count compactly.
#[must_use]
pub fn format_tokens(tokens: u64) -> String {
    if tokens >= 1_000_000 {
        format!("{:.1}m", tokens as f64 / 1_000_000.0)
    } else if tokens >= 1_000 {
        format!("{:.1}k", tokens as f64 / 1_000.0)
    } else {
        tokens.to_string()
    }
}

/// Formats a cost in USD.
#[must_use]
pub fn format_cost(cost: Option<f64>) -> String {
    match cost {
        Some(cost) if cost < 0.01 => format!("${cost:.4}"),
        Some(cost) => format!("${cost:.3}"),
        None => "$—".to_owned(),
    }
}

/// Formats a byte count.
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MiB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

/// Shortens text to at most `max` characters, ending in an ellipsis.
#[must_use]
pub fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max || max == 0 {
        return text.to_owned();
    }
    let mut shortened: String = text.chars().take(max.saturating_sub(1)).collect();
    shortened.push('…');
    shortened
}

/// Returns the first non-empty line of a block of text.
#[must_use]
pub fn first_line(text: &str) -> &str {
    text.lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortening_counts_characters() {
        assert_eq!(shorten("abcdef", 3), "ab…");
        assert_eq!(shorten("abc", 3), "abc");
    }
}
