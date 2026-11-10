// SPDX-License-Identifier: AGPL-3.0-or-later
//! Visual language for the client.
//!
//! The client is monospace-first and intentionally dense: near-black surfaces,
//! hairline borders, one phosphor accent, and colour used only as a secondary
//! signal. Light mode is warm paper rather than pure white.

use egui::{Color32, FontFamily, FontId, Stroke, TextStyle, Theme, ThemePreference, Visuals, vec2};
use serde::{Deserialize, Serialize};

/// One spacing scale shared by every panel.
///
/// All values are logical points and deliberately few: 2/4/8/12/16/24. Panels,
/// cards, rows, and dialogs take their padding from here so desktop and narrow
/// layouts keep the same rhythm instead of drifting into ad-hoc numbers.
pub mod space {
    /// Hairline gap, e.g. between a chip and its label.
    pub const XXS: f32 = 2.0;
    /// Tight gap inside a control, e.g. a field and its hint.
    pub const XS: f32 = 4.0;
    /// Standard gap between related widgets and list rows.
    pub const SM: f32 = 8.0;
    /// Group gap: between form sections and panel blocks.
    pub const MD: f32 = 12.0;
    /// Panel padding and generous card padding.
    pub const LG: f32 = 16.0;
    /// Separation around major blocks and empty states.
    pub const XL: f32 = 24.0;
}

/// A uniform inner margin on the spacing scale.
#[must_use]
pub const fn margin(points: f32) -> egui::Margin {
    egui::Margin::same(points as i8)
}

/// A horizontal/vertical inner margin on the spacing scale.
#[must_use]
pub const fn margin_xy(x: f32, y: f32) -> egui::Margin {
    egui::Margin::symmetric(x as i8, y as i8)
}

/// A four-sided inner margin for chrome that needs an uneven bottom inset.
#[must_use]
pub const fn margin_ltrb(left: f32, top: f32, right: f32, bottom: f32) -> egui::Margin {
    egui::Margin {
        left: left as i8,
        top: top as i8,
        right: right as i8,
        bottom: bottom as i8,
    }
}

/// User-selected theme mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    /// Dark terminal surfaces.
    #[default]
    Dark,
    /// Warm paper surfaces.
    Light,
    /// Cream, white, navy, and rust from the Smutje artboard.
    Artboard,
    /// The artboard palette at night: deep navy, cream ink, brighter rust.
    ArtboardDark,
    /// Follow the operating system.
    System,
}

impl ThemeChoice {
    /// Short label for segmented controls.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::Artboard => "Artboard",
            Self::ArtboardDark => "Artboard Dark",
            Self::System => "System",
        }
    }

    /// Preference passed to egui.
    #[must_use]
    pub const fn preference(self) -> ThemePreference {
        match self {
            Self::Dark | Self::ArtboardDark => ThemePreference::Dark,
            Self::Light | Self::Artboard => ThemePreference::Light,
            Self::System => ThemePreference::System,
        }
    }
}

/// Brand navy from the artboard.
pub const BRAND_NAVY: Color32 = Color32::from_rgb(0x14, 0x21, 0x3d);
/// Brand cream from the artboard.
pub const BRAND_CREAM: Color32 = Color32::from_rgb(0xf4, 0xf1, 0xea);
/// Brand rust from the artboard.
pub const BRAND_RUST: Color32 = Color32::from_rgb(0xb7, 0x41, 0x0e);
/// Brand muted blue-grey from the artboard, used for hairline borders.
pub const BRAND_BLUE_GREY: Color32 = Color32::from_rgb(0xa9, 0xb3, 0xc7);

/// Resolved palette for the active theme.
#[derive(Debug, Clone, Copy)]
pub struct Colors {
    /// App background.
    pub bg: Color32,
    /// Panel surface.
    pub surface: Color32,
    /// Slightly raised surface for cards and inputs.
    pub surface_alt: Color32,
    /// Hairline border.
    pub border: Color32,
    /// Primary text.
    pub text: Color32,
    /// Secondary text.
    pub muted: Color32,
    /// Accent used for actions, live state, and focus.
    pub accent: Color32,
    /// Translucent accent for selected rows.
    pub accent_weak: Color32,
    /// Warning colour.
    pub warn: Color32,
    /// Error/destructive colour.
    pub danger: Color32,
    /// Informational colour.
    pub info: Color32,
    /// Added diff text.
    pub add: Color32,
    /// Removed diff text.
    pub del: Color32,
    /// Added diff background.
    pub add_bg: Color32,
    /// Removed diff background.
    pub del_bg: Color32,
    /// User message background.
    pub user_bg: Color32,
}

/// Returns the palette for the active egui theme.
#[must_use]
pub fn colors(ctx: &egui::Context) -> Colors {
    match ctx.theme() {
        Theme::Dark => {
            // Artboard Dark reuses egui's dark preference with its own palette.
            if ctx.style_of(Theme::Dark).visuals.panel_fill == artboard_dark().surface {
                artboard_dark()
            } else {
                dark()
            }
        }
        Theme::Light => {
            // The artboard theme reuses egui's light preference but swaps in its
            // own palette, so recover it from the light visuals we installed.
            if ctx.style_of(Theme::Light).visuals.panel_fill == artboard().surface {
                artboard()
            } else {
                light()
            }
        }
    }
}

/// Dark terminal palette.
#[must_use]
pub const fn dark() -> Colors {
    Colors {
        bg: Color32::from_rgb(0x0b, 0x0e, 0x10),
        surface: Color32::from_rgb(0x12, 0x17, 0x1a),
        surface_alt: Color32::from_rgb(0x17, 0x1d, 0x21),
        border: Color32::from_rgb(0x26, 0x30, 0x36),
        text: Color32::from_rgb(0xd8, 0xe2, 0xe4),
        muted: Color32::from_rgb(0x7f, 0x92, 0x98),
        accent: Color32::from_rgb(0x7e, 0xe7, 0xb0),
        accent_weak: Color32::from_rgba_premultiplied(0x2a, 0x55, 0x42, 0xff),
        warn: Color32::from_rgb(0xe6, 0xb4, 0x50),
        danger: Color32::from_rgb(0xff, 0x7b, 0x72),
        info: Color32::from_rgb(0x79, 0xc0, 0xff),
        add: Color32::from_rgb(0x7e, 0xe7, 0x87),
        del: Color32::from_rgb(0xff, 0x7b, 0x72),
        add_bg: Color32::from_rgb(0x12, 0x26, 0x1a),
        del_bg: Color32::from_rgb(0x2a, 0x14, 0x16),
        user_bg: Color32::from_rgb(0x14, 0x20, 0x24),
    }
}

/// Light paper palette.
#[must_use]
pub const fn light() -> Colors {
    Colors {
        bg: Color32::from_rgb(0xf4, 0xf1, 0xe9),
        surface: Color32::from_rgb(0xfb, 0xf9, 0xf3),
        surface_alt: Color32::from_rgb(0xee, 0xeb, 0xe2),
        border: Color32::from_rgb(0xd5, 0xd0, 0xc4),
        text: Color32::from_rgb(0x1b, 0x23, 0x25),
        muted: Color32::from_rgb(0x67, 0x74, 0x6f),
        accent: Color32::from_rgb(0x0f, 0x76, 0x6e),
        accent_weak: Color32::from_rgb(0xd9, 0xec, 0xe7),
        warn: Color32::from_rgb(0x9a, 0x67, 0x00),
        danger: Color32::from_rgb(0xb4, 0x23, 0x18),
        info: Color32::from_rgb(0x0b, 0x5c, 0xad),
        add: Color32::from_rgb(0x11, 0x63, 0x29),
        del: Color32::from_rgb(0xa4, 0x0e, 0x26),
        add_bg: Color32::from_rgb(0xe3, 0xf5, 0xe6),
        del_bg: Color32::from_rgb(0xfb, 0xe6, 0xe6),
        user_bg: Color32::from_rgb(0xe7, 0xf0, 0xec),
    }
}

/// Smutje artboard palette: cream paper, white surfaces, navy ink, rust accent.
///
/// Secondary text uses a darker blue-grey than the artboard swatch so small
/// labels stay readable; the lighter blue-grey is kept for hairline borders.
#[must_use]
pub const fn artboard() -> Colors {
    Colors {
        bg: BRAND_CREAM,
        surface: Color32::WHITE,
        surface_alt: Color32::from_rgb(0xef, 0xea, 0xdf),
        border: BRAND_BLUE_GREY,
        text: BRAND_NAVY,
        muted: Color32::from_rgb(0x5b, 0x65, 0x7a),
        accent: BRAND_RUST,
        accent_weak: Color32::from_rgb(0xf4, 0xe1, 0xd5),
        warn: Color32::from_rgb(0x8a, 0x5a, 0x00),
        danger: Color32::from_rgb(0xa4, 0x1e, 0x18),
        info: Color32::from_rgb(0x1c, 0x5d, 0x99),
        add: Color32::from_rgb(0x1f, 0x6b, 0x3a),
        del: Color32::from_rgb(0xa4, 0x1e, 0x18),
        add_bg: Color32::from_rgb(0xe6, 0xf3, 0xea),
        del_bg: Color32::from_rgb(0xf8, 0xe4, 0xe1),
        user_bg: Color32::from_rgb(0xec, 0xe4, 0xd5),
    }
}

/// Smutje artboard at night: deep navy paper, lighter navy surfaces, cream ink.
///
/// The rust accent is brightened so it stays readable on navy, and the diff,
/// warning, error, and info colours are tuned to keep their glyphs and labels
/// legible without relying on hue alone.
#[must_use]
pub const fn artboard_dark() -> Colors {
    Colors {
        bg: Color32::from_rgb(0x0e, 0x18, 0x2e),
        surface: Color32::from_rgb(0x1b, 0x2a, 0x4a),
        surface_alt: Color32::from_rgb(0x22, 0x34, 0x5a),
        border: Color32::from_rgb(0x3b, 0x4d, 0x73),
        text: BRAND_CREAM,
        muted: BRAND_BLUE_GREY,
        accent: Color32::from_rgb(0xe0, 0x7a, 0x4f),
        accent_weak: Color32::from_rgb(0x4a, 0x30, 0x27),
        warn: Color32::from_rgb(0xe6, 0xb4, 0x50),
        danger: Color32::from_rgb(0xff, 0x8a, 0x80),
        info: Color32::from_rgb(0x8a, 0xb4, 0xf8),
        add: Color32::from_rgb(0x8f, 0xe3, 0xa8),
        del: Color32::from_rgb(0xff, 0x9b, 0x93),
        add_bg: Color32::from_rgb(0x16, 0x35, 0x1f),
        del_bg: Color32::from_rgb(0x3a, 0x1a, 0x1e),
        user_bg: Color32::from_rgb(0x24, 0x36, 0x5c),
    }
}

/// Installs a monospace-first font stack.
///
/// egui ships Hack (monospace) and Ubuntu Light (proportional). Putting Hack
/// first in both families gives the dense terminal feel without shipping extra
/// font files; a user-supplied Nerd Font can be added here later.
pub fn install_fonts(ctx: &egui::Context) {
    let mut definitions = egui::FontDefinitions::default();
    if let Some(family) = definitions.families.get_mut(&FontFamily::Proportional) {
        family.insert(0, "Hack".to_owned());
    }
    if let Some(family) = definitions.families.get_mut(&FontFamily::Monospace)
        && !family.iter().any(|name| name == "Hack")
    {
        family.insert(0, "Hack".to_owned());
    }
    ctx.set_fonts(definitions);
}

/// Applies theme choice, palette, and type scale.
pub fn apply(ctx: &egui::Context, choice: ThemeChoice, font_size: f32) {
    let font_size = font_size.clamp(10.0, 22.0);
    ctx.set_theme(choice.preference());

    let mut dark_visuals = Visuals::dark();
    let dark_palette = if choice == ThemeChoice::ArtboardDark {
        artboard_dark()
    } else {
        dark()
    };
    style_visuals(&mut dark_visuals, &dark_palette, true);
    ctx.set_visuals_of(Theme::Dark, dark_visuals);

    let mut light_visuals = Visuals::light();
    let light_palette = if choice == ThemeChoice::Artboard {
        artboard()
    } else {
        light()
    };
    style_visuals(&mut light_visuals, &light_palette, false);
    ctx.set_visuals_of(Theme::Light, light_visuals);

    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(font_size + 5.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Body,
                FontId::new(font_size, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(font_size, FontFamily::Monospace),
            ),
            (
                TextStyle::Button,
                FontId::new(font_size, FontFamily::Proportional),
            ),
            (
                TextStyle::Small,
                FontId::new((font_size - 1.5).max(8.0), FontFamily::Proportional),
            ),
        ]
        .into();
        style.spacing.item_spacing = vec2(space::SM, space::XS);
        style.spacing.button_padding = vec2(space::SM, space::XS);
        style.spacing.interact_size = vec2(space::XL, space::XL);
        style.spacing.indent = space::LG;
        style.spacing.window_margin = margin(space::MD);
        style.spacing.extra_text_line_spacing = space::XXS;
        style.spacing.scroll.bar_width = space::SM;
        style.spacing.scroll.floating = true;
    });
}

fn style_visuals(visuals: &mut Visuals, colors: &Colors, dark: bool) {
    visuals.dark_mode = dark;
    visuals.panel_fill = colors.surface;
    visuals.window_fill = colors.surface;
    visuals.extreme_bg_color = colors.bg;
    visuals.faint_bg_color = colors.surface_alt;
    visuals.text_edit_bg_color = Some(colors.bg);
    visuals.code_bg_color = colors.surface_alt;
    visuals.window_stroke = Stroke::new(1.0, colors.border);
    visuals.window_corner_radius = egui::CornerRadius::same(4);
    visuals.hyperlink_color = colors.info;
    visuals.warn_fg_color = colors.warn;
    visuals.error_fg_color = colors.danger;
    visuals.selection.bg_fill = colors.accent.gamma_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0, colors.accent);
    visuals.text_cursor.stroke = Stroke::new(1.5, colors.accent);

    let inactive = &mut visuals.widgets.inactive;
    inactive.bg_fill = colors.surface_alt;
    inactive.weak_bg_fill = colors.surface_alt;
    inactive.bg_stroke = Stroke::new(1.0, colors.border);
    inactive.fg_stroke = Stroke::new(1.0, colors.text);

    let hovered = &mut visuals.widgets.hovered;
    hovered.bg_fill = colors.accent_weak;
    hovered.weak_bg_fill = colors.accent_weak;
    hovered.bg_stroke = Stroke::new(1.0, colors.accent);
    hovered.fg_stroke = Stroke::new(1.0, colors.text);

    let active = &mut visuals.widgets.active;
    active.bg_fill = colors.accent;
    active.weak_bg_fill = colors.accent;
    active.bg_stroke = Stroke::new(1.5, colors.accent);
    active.fg_stroke = Stroke::new(1.0, colors.bg);

    let noninteractive = &mut visuals.widgets.noninteractive;
    noninteractive.bg_fill = colors.surface;
    noninteractive.weak_bg_fill = colors.surface;
    noninteractive.bg_stroke = Stroke::new(1.0, colors.border);
    noninteractive.fg_stroke = Stroke::new(1.0, colors.text);

    let open = &mut visuals.widgets.open;
    open.bg_fill = colors.surface_alt;
    open.weak_bg_fill = colors.surface_alt;
    open.bg_stroke = Stroke::new(1.0, colors.border);
    open.fg_stroke = Stroke::new(1.0, colors.text);
}
