// SPDX-License-Identifier: AGPL-3.0-or-later
//! The small parts every other component is built from.
//!
//! Status dots always carry a word, and diff-like rows always carry a sign, so
//! nothing in the widget set depends on hue alone (`docs/ui-design.md` §1).

use egui::{Color32, Rect, Response, RichText, Stroke, Ui, vec2};
use smutje_protocol::SessionStatus;

use crate::theme::{self, Colors, Role, Weight, radius, size, space};
use crate::ui::text::session_status_style;

/// What a status dot reports.
///
/// The tone picks the colour; the caller supplies the word that goes next to
/// it, because "online" and "running" need the same green but read
/// differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusTone {
    /// Healthy, connected, passing.
    Good,
    /// Waiting on a person or on the network.
    Waiting,
    /// Failing or denied.
    Bad,
    /// Offline, disabled, not applicable.
    Idle,
    /// The agent itself.
    Agent,
}

impl StatusTone {
    /// The dot colour for this tone.
    #[must_use]
    pub const fn color(self, colors: &Colors) -> Color32 {
        match self {
            Self::Good => colors.success,
            Self::Waiting => colors.warning,
            Self::Bad => colors.danger,
            Self::Idle => colors.text_faint,
            Self::Agent => colors.accent,
        }
    }
}

/// A status dot followed by the word that explains it.
#[derive(Debug, Clone)]
pub struct StatusDot<'a> {
    tone: StatusTone,
    /// Empty only where the surrounding row already spells the state out.
    label: &'a str,
}

impl<'a> StatusDot<'a> {
    /// A dot with the word that explains it.
    #[must_use]
    pub const fn new(tone: StatusTone, label: &'a str) -> Self {
        Self { tone, label }
    }

    /// A bare dot, for rows whose own text already says the state.
    #[must_use]
    pub const fn bare(tone: StatusTone) -> Self {
        Self { tone, label: "" }
    }

    /// Paints the dot and, when it has one, its label.
    pub fn show(self, ui: &mut Ui, colors: &Colors) {
        ui.horizontal(|ui| {
            let diameter = 8.0;
            let (rect, _) = ui.allocate_exact_size(vec2(diameter, diameter), egui::Sense::hover());
            ui.painter()
                .circle_filled(rect.center(), diameter / 2.0, self.tone.color(colors));
            if !self.label.is_empty() {
                ui.label(RichText::new(self.label).small().color(colors.text_muted));
            }
        });
    }
}

/// A round participant badge.
///
/// The agent's badge is accent-filled; people get their presence colour from
/// [`theme::presence`].
#[derive(Debug, Clone)]
pub struct Avatar<'a> {
    initials: &'a str,
    /// The accessible name; the initials are only a fallback.
    label: &'a str,
    fill: Color32,
    ink: Color32,
    diameter: f32,
}

impl<'a> Avatar<'a> {
    /// A participant badge in their presence colour.
    #[must_use]
    pub fn new(initials: &'a str, fill: Color32) -> Self {
        Self {
            initials,
            label: initials,
            fill,
            ink: on_fill(fill),
            diameter: 28.0,
        }
    }

    /// The agent's badge: accent fill, "S".
    ///
    /// The accent is the one fill whose ink is fixed by the palette rather
    /// than derived, because `accent.on` is tuned per theme.
    #[must_use]
    pub const fn agent(colors: &Colors) -> Self {
        Self {
            initials: "S",
            label: "Smutje",
            fill: colors.accent,
            ink: colors.accent_on,
            diameter: 28.0,
        }
    }

    /// The accessible name a screen reader announces, e.g. the person's name.
    #[must_use]
    pub const fn label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }

    /// Override the badge size; the design uses 28 px in presence stacks.
    #[must_use]
    pub const fn diameter(mut self, diameter: f32) -> Self {
        self.diameter = diameter;
        self
    }

    /// Paints the badge and returns its response for hover and click.
    ///
    /// The node is a `Label`, not a `Button`: a badge has no click action, so
    /// declaring it a button put a 24–28 px "control" on the phone session
    /// screen that a thumb was never meant to hit (SESSION-09's walk reported
    /// it). `Role::Label` keeps the accessible name — a screen reader still
    /// announces who the badge is — and `Sense::hover` keeps the hover text the
    /// presence stack attaches.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> Response {
        let (rect, response) =
            ui.allocate_exact_size(vec2(self.diameter, self.diameter), egui::Sense::hover());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, self.label));
        let painter = ui.painter();
        painter.circle_filled(rect.center(), self.diameter / 2.0, self.fill);
        painter.circle_stroke(
            rect.center(),
            self.diameter / 2.0,
            Stroke::new(1.0, colors.bg_panel),
        );
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            self.initials,
            egui::FontId::proportional((self.diameter * 0.45).round()),
            self.ink,
        );
        response
    }
}

/// Picks readable ink for a filled badge.
///
/// Presence colours are the same in both themes, so the ink is chosen from the
/// fill rather than from the palette: dark fills take white, light fills take
/// brand navy. Both are outside the palette on purpose — a theme's cream ink
/// is not dark enough for the mid-tone fills.
#[must_use]
pub fn on_fill(fill: Color32) -> Color32 {
    // Rec. 601 luma is enough to choose between two inks and avoids a gamma
    // pass in the paint loop.
    let luma =
        0.299 * f32::from(fill.r()) + 0.587 * f32::from(fill.g()) + 0.114 * f32::from(fill.b());
    if luma > 150.0 {
        crate::theme::BRAND_NAVY
    } else {
        Color32::WHITE
    }
}

/// An uppercase section label, e.g. "PROJECTS" or "CONTEXT".
///
/// §2.2 fixes the shape: 11 px, uppercase, 1 px letter-spacing, `text.muted`.
/// Every screen shares this helper rather than re-deriving the shape.
pub fn section_label(ui: &mut Ui, text: &str, colors: &Colors) {
    let scale = theme::type_scale(ui.ctx());
    ui.label(
        scale
            .text(Weight::Medium, Role::Label)
            .rich(text.to_uppercase())
            .color(colors.text_muted),
    );
    ui.add_space(space::P2);
}

/// Muted explanatory text under a heading or beside a control.
///
/// Small at `text.muted`, so it never competes with the control it explains.
pub fn hint(ui: &mut Ui, text: &str, colors: &Colors) {
    ui.label(RichText::new(text).small().color(colors.text_muted));
}

/// Primary action button: accent fill and the accent's own ink.
///
/// Returned as a builder rather than added, so a screen can size it with
/// `add_sized`. Wrapping it in a `Frame` would take the button's interaction.
pub fn primary_button(text: impl Into<String>, colors: &Colors) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.into()).color(colors.accent_on))
        .fill(colors.accent)
        .stroke(Stroke::NONE)
        .corner_radius(3)
}

/// Secondary action button: the style's own ground and ink.
pub fn secondary_button(text: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.into())).corner_radius(3)
}

/// Destructive action button: danger ink on the raised ground.
pub fn danger_button(text: impl Into<String>, colors: &Colors) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.into()).color(colors.danger))
        .fill(colors.bg_raised)
        .stroke(Stroke::new(1.0, colors.danger))
        .corner_radius(3)
}

/// Prominent error banner: raised ground, danger stroke, a bold `!` glyph.
///
/// The glyph's emphasis is a real [`Weight`] at [`Role::Label`] rather than
/// `RichText`'s colour shortcut, so the widget set stays on Phase 1's rule
/// (`no_strong_in_ui`) as the helper moves under `ui/`.
pub fn error_banner(ui: &mut Ui, colors: &Colors, text: &str) {
    let scale = theme::type_scale(ui.ctx());
    egui::Frame::new()
        .fill(colors.bg_raised)
        .stroke(Stroke::new(1.0, colors.danger))
        .corner_radius(3)
        .inner_margin(theme::margin(space::P8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    scale
                        .text(Weight::Bold, Role::Label)
                        .rich("!")
                        .color(colors.danger),
                );
                ui.label(RichText::new(text).small().color(colors.text));
            });
        });
}

/// Informational banner: raised ground, info stroke.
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

/// A tag chip such as `read`, `edit`, or `bash · sandbox`.
pub fn tag_chip(ui: &mut Ui, text: &str, colors: &Colors) {
    chip(ui, text, colors.info, colors.info_bg);
}
/// A small filled chip.
pub fn chip(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    let scale = theme::type_scale(ui.ctx());
    egui::Frame::new()
        .fill(bg)
        .corner_radius(radius::CHIP)
        .inner_margin(theme::margin_xy(space::P4, space::P2))
        .show(ui, |ui| {
            ui.label(scale.text(Weight::Medium, Role::Label).rich(text).color(fg));
        });
}

/// A pill with a leading status dot, e.g. the executor chip in the status bar.
///
/// A pill is a [`egui::Frame`] that only `.interact()`s, so
/// `style.spacing.interact_size` never reaches it and its node is about 20 px
/// tall. At phone width `docs/ui-design.md` §2.3 wants a 44 px touch target, so
/// the pill is allocated inside a `TOUCH_TARGET`-tall band and the accessible
/// node and the click sense hang on **that band**: the bounds AccessKit reports
/// are the bounds a thumb has to hit, not the capsule drawn inside them
/// (SESSION-09). Attaching them to the inner frame's response instead would
/// leave a 20 px node whose hit area merely extended.
pub fn pill(ui: &mut Ui, tone: StatusTone, text: &str, colors: &Colors) -> Response {
    let phone = theme::is_phone_width(ui.ctx());
    let response = if phone {
        ui.scope_builder(
            egui::UiBuilder::new()
                .sense(egui::Sense::click())
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                // Reserves the band from the cursor before the frame draws, so
                // the scope's `min_rect` — and therefore its reported bounds —
                // is the tall rect while its width stays the pill's own.
                ui.set_min_height(size::TOUCH_TARGET);
                pill_body(ui, tone, text, colors);
            },
        )
        .response
    } else {
        pill_body(ui, tone, text, colors).interact(egui::Sense::click())
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    response
}

/// The capsule itself: raised ground, a dot, and the word.
fn pill_body(ui: &mut Ui, tone: StatusTone, text: &str, colors: &Colors) -> Response {
    egui::Frame::new()
        .fill(colors.bg_raised)
        .stroke(Stroke::new(1.0, colors.border_strong))
        // A pill is fully rounded; egui clamps the radius to half the height.
        .corner_radius(u8::MAX)
        .inner_margin(theme::margin_xy(space::P8, space::P2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                StatusDot::bare(tone).show(ui, colors);
                ui.label(RichText::new(text).small().color(colors.text));
            });
        })
        .response
}

/// The minimum size a thumb-reachable control gets at this width.
///
/// `docs/ui-design.md` §2.3's 44 px phone target, or `Vec2::ZERO` above the
/// 600 px boundary, where a control keeps the size its class gives it. It is
/// the companion of the `interact_size` step in [`crate::theme::apply`]: that
/// one covers the stock widgets, this one covers the controls the phone walk
/// finds below the floor — a `.small_button`, a hand-painted rect, a scrolled
/// overlay (SESSION-09).
#[must_use]
pub fn touch_min_size(ui: &Ui) -> egui::Vec2 {
    if theme::is_phone_width(ui.ctx()) {
        vec2(size::TOUCH_TARGET, size::TOUCH_TARGET)
    } else {
        egui::Vec2::ZERO
    }
}

/// A keyboard hint such as `Ctrl K`.
pub fn keycap(ui: &mut Ui, text: &str, colors: &Colors) {
    egui::Frame::new()
        .fill(colors.bg_raised)
        .stroke(Stroke::new(1.0, colors.border))
        .corner_radius(radius::CHIP)
        .inner_margin(theme::margin_xy(space::P4, space::P2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(colors.text_muted));
        });
}

/// A card frame: panel ground, hairline border, card radius.
pub fn card(colors: &Colors) -> egui::Frame {
    egui::Frame::new()
        .fill(colors.bg_panel)
        .stroke(Stroke::new(1.0, colors.border))
        .corner_radius(radius::CARD)
        .inner_margin(theme::margin(space::P12))
}

/// A card that needs attention: accent ground and an accent border.
pub fn accent_card(colors: &Colors) -> egui::Frame {
    egui::Frame::new()
        .fill(colors.accent_tint)
        .stroke(Stroke::new(1.0, colors.accent))
        .corner_radius(radius::CARD)
        .inner_margin(theme::margin(space::P12))
}

/// Paints a vertical inset bar along the left edge of `rect`.
///
/// Used for user messages (`user.bar`) and agent hunks in the editor.
pub fn inset_bar(ui: &Ui, rect: Rect, color: Color32, width: f32) {
    let bar = Rect::from_min_size(rect.left_top(), vec2(width, rect.height()));
    ui.painter()
        .rect_filled(bar, radius::CHIP as f32 / 2.0, color);
}

/// A `+N` / `−N` pair for changed-line counts.
///
/// The sign is part of the text, so the counts survive a greyscale print.
pub fn diff_counts(ui: &mut Ui, added: u32, removed: u32, colors: &Colors) {
    let scale = theme::type_scale(ui.ctx());
    ui.horizontal(|ui| {
        if added > 0 {
            ui.label(
                scale
                    .text(Weight::Medium, Role::Meta)
                    .rich(format!("+{added}"))
                    .color(colors.success),
            );
        }
        if removed > 0 {
            // The design gives the removal count the heavier mark.
            ui.label(
                scale
                    .text(Weight::Bold, Role::Meta)
                    .rich(format!("−{removed}"))
                    .color(colors.danger),
            );
        }
    });
}

/// The circular Smutje emblem, embedded at compile time.
///
/// The source is square, so an exact square size never stretches it. Linear
/// filtering keeps the downscaled emblem smooth on both desktop and the web.
///
/// D-34: this lived in the retired module one directory shallower, so the
/// asset path carries four `..` segments here rather than three.
pub fn emblem(ui: &mut Ui, size: f32) {
    ui.add(
        egui::Image::new(egui::include_image!(
            "../../../../assets/branding/smutje-emblem.png"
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
///
/// D-34: the colour stays a raw [`Color32`] rather than a [`StatusTone`]. Its
/// call sites pass `theme::presence` colours, `colors.warning` and
/// `colors.text_faint`; mapping them onto the five tones would collapse
/// information the caller already knows.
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

/// A full-width row that highlights on hover and selection.
///
/// D-34: returns `(Response, R)` so the caller can act on the row and read
/// what the contents returned. Its accessible role and label are Phase 9's
/// (A11Y-03, the custom-painted hit-target sweep) because the gallery does not
/// draw it — only the jj log in `ui_context.rs` uses it.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    #[test]
    fn tones_map_to_palette_colours() {
        let colors = theme::dark();
        assert_eq!(StatusTone::Good.color(&colors), colors.success);
        assert_eq!(StatusTone::Waiting.color(&colors), colors.warning);
        assert_eq!(StatusTone::Bad.color(&colors), colors.danger);
        assert_eq!(StatusTone::Idle.color(&colors), colors.text_faint);
        assert_eq!(StatusTone::Agent.color(&colors), colors.accent);
    }

    #[test]
    fn badge_ink_contrasts_with_every_presence_colour() {
        for index in 0..theme::PRESENCE.len() {
            let (chip, _) = theme::presence(index);
            assert!(
                contrast(on_fill(chip), chip) >= 4.5,
                "presence slot {index} badge ink is unreadable"
            );
        }
    }

    /// The agent badge takes its ink from the palette, not from [`on_fill`].
    #[test]
    fn the_agent_badge_is_readable_in_both_themes() {
        for palette in [theme::dark(), theme::light()] {
            assert!(contrast(palette.accent_on, palette.accent) >= 4.5);
        }
    }

    /// The section label is §2.2's shape, asserted rather than eyeballed.
    #[test]
    fn section_labels_carry_one_pixel_of_letter_spacing() {
        let text = theme::TypeScale::new(13.0).text(theme::Weight::Medium, theme::Role::Label);
        assert!(
            (text.letter_spacing() - 1.0).abs() < 0.001,
            "a label resolved {} px of letter spacing, expected 1",
            text.letter_spacing()
        );
        let expected = egui::RichText::new("PROJECTS")
            .font(text.font_id())
            .line_height(Some(text.line_height()))
            .extra_letter_spacing(text.letter_spacing());
        assert_eq!(
            text.rich("PROJECTS"),
            expected,
            "Text::rich must carry the label's letter spacing"
        );
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let luminance = |color: Color32| {
            let channel = |value: u8| {
                let value = f32::from(value) / 255.0;
                if value <= 0.040_45 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
        };
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}
