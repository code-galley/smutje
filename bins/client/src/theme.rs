// SPDX-License-Identifier: AGPL-3.0-or-later
//! Visual language for the client.
//!
//! The tokens here are the ones in `docs/ui-design.md` §2; the field names are
//! the token names with `.` replaced by `_`, so a token in the design document
//! maps to exactly one field. Dark ("Galley Night") is the default: navy
//! grounds, cream ink, and a single rust accent that marks the agent, the
//! active selection, and primary actions. Light ("Galley Day") inverts the
//! grounds onto the artboard's cream paper.
//!
//! Colour is never the only signal — diff rows also carry `+`/`−`, status dots
//! also carry a word — so the palette only has to stay legible, not carry
//! meaning on its own.

use egui::{Color32, FontFamily, FontId, Stroke, TextStyle, Theme, ThemePreference, Visuals, vec2};
use serde::{Deserialize, Serialize};
use smutje_editor::HighlightKind;

pub mod fonts;

pub use fonts::{font_definitions, log_probe_line, probe_line};

/// Installs the bundled JetBrains Mono NL faces and their fallback chains.
///
/// Called once from `ClientApp::new`: `Context::set_fonts` rebuilds the glyph
/// atlas, so this must never run per preference change — sizes live in the
/// style map, not here.
pub fn install_fonts(ctx: &egui::Context) {
    ctx.set_fonts(font_definitions());
}

/// The complete `docs/ui-design.md` §2.3 spacing scale.
///
/// Thirteen rungs, named by their point value so a call site reads the same
/// number the design document prints: `space::P12` is twelve points. Panels,
/// cards, rows and dialogs take their padding from here, so desktop and
/// narrow layouts keep one rhythm instead of drifting into ad-hoc numbers.
///
/// The list is closed and ascending; the gallery draws every rung at true
/// width and `the_spacing_scale_is_the_design_table` pins the exact values.
pub mod space {
    /// Hairline gap — the smallest separation §2.3 allows.
    pub const P2: f32 = 2.0;
    /// Tight control gap inside a single control.
    pub const P4: f32 = 4.0;
    /// Chip gap: between chips, tags and their labels.
    pub const P6: f32 = 6.0;
    /// Label-to-value gap: a field and its hint.
    pub const P8: f32 = 8.0;
    /// Input padding.
    pub const P10: f32 = 10.0;
    /// Group gap: between form sections and panel blocks.
    pub const P12: f32 = 12.0;
    /// List row gap: the rhythm of a vertical list.
    pub const P14: f32 = 14.0;
    /// Panel padding and generous card padding.
    pub const P16: f32 = 16.0;
    /// Section gap: between one labelled group and the next.
    pub const P20: f32 = 20.0;
    /// Block separation around major blocks and empty states.
    pub const P24: f32 = 24.0;
    /// Page gutter.
    pub const P32: f32 = 32.0;
    /// Hero margin.
    pub const P40: f32 = 40.0;
    /// Phone page margin — the widest rung in §2.3.
    pub const P48: f32 = 48.0;
}

/// Corner radii from `docs/ui-design.md` §2.3.
pub mod radius {
    /// Small chips and inline buttons.
    pub const CHIP: u8 = 4;
    /// Buttons and inputs.
    pub const CONTROL: u8 = 6;
    /// Cards.
    pub const CARD: u8 = 8;
    /// Dialogs and phone cards.
    pub const DIALOG: u8 = 12;
    /// Large containers: grouped surfaces and panel-scale cards.
    pub const LARGE: u8 = 16;
    /// Bottom sheets.
    pub const SHEET: u8 = 20;
}

/// Fixed chrome sizes from `docs/ui-design.md` §2.3.
pub mod size {
    /// Desktop top bar height.
    pub const TOP_BAR: f32 = 48.0;
    /// Desktop status bar height.
    pub const STATUS_BAR: f32 = 30.0;
    /// Default sidebar width.
    pub const SIDEBAR: f32 = 232.0;
    /// Default right-hand context panel width.
    pub const CONTEXT_PANEL: f32 = 340.0;
    /// Default bottom terminal height on the session screen.
    ///
    /// `docs/ui-design.md` §2.3: "bottom terminal 168 px (session) / 230 px
    /// (editor)". This replaces the shipped 280 px, which was one height for
    /// both roles (§2.3 splits the terminal into two).
    pub const TERMINAL_SESSION: f32 = 168.0;
    /// Default bottom terminal height on the editor screen.
    ///
    /// The editor's terminal is not mounted today — the editor is a context
    /// panel tab, not a route, and Phase 8 owns the editor screen — but the
    /// number belongs to §2.3 rather than to that later call site, so it is
    /// decided here and read by [`terminal_height`] instead of being
    /// re-invented there.
    pub const TERMINAL_EDITOR: f32 = 230.0;
    /// Minimum touch target; also the minimum row height on phones.
    pub const TOUCH_TARGET: f32 = 44.0;
    /// Phone primary-button height (§2.3's 48–52 px range).
    pub const PHONE_BUTTON: f32 = 48.0;
    /// Emphasis border, e.g. the active tab underline or a selected executor.
    pub const EMPHASIS_STROKE: f32 = 2.0;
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
///
/// The `artboard` aliases keep settings written by earlier builds loadable:
/// those two palettes were the draft of the design document's themes and are
/// now folded into `Dark` and `Light`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    /// Galley Night: navy grounds, cream ink, rust accent.
    #[default]
    #[serde(alias = "artboard_dark")]
    Dark,
    /// Galley Day: cream paper, white panels, navy ink, rust accent.
    #[serde(alias = "artboard")]
    Light,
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
            Self::System => "System",
        }
    }

    /// The palette name shown next to the label in settings.
    #[must_use]
    pub const fn palette_name(self) -> &'static str {
        match self {
            Self::Dark => "Galley Night",
            Self::Light => "Galley Day",
            Self::System => "follows the system",
        }
    }

    /// Preference passed to egui.
    #[must_use]
    pub const fn preference(self) -> ThemePreference {
        match self {
            Self::Dark => ThemePreference::Dark,
            Self::Light => ThemePreference::Light,
            Self::System => ThemePreference::System,
        }
    }
}

/// A user-selectable accent swatch (`docs/ui-design.md` §2.1, D-01/D-02).
///
/// Each swatch carries an explicit dark and light hex measured against the
/// real grounds; [`Colors::with_accent`] holds the measured table. The
/// persisted preference stores one of these and the gallery row lists
/// [`AccentSwatch::ALL`]; a swatch is always identified by its label as well
/// as its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AccentSwatch {
    /// The design's rust accent — the palettes `dark()`/`light()` carry it.
    #[default]
    Rust,
    /// A brighter ember.
    Ember,
    /// A deeper clay.
    Clay,
}

impl AccentSwatch {
    /// Every swatch, in settings/gallery order.
    pub const ALL: [Self; 3] = [Self::Rust, Self::Ember, Self::Clay];

    /// Short label for the settings row and the gallery swatch.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::Ember => "Ember",
            Self::Clay => "Clay",
        }
    }

    /// One line describing the swatch, for the settings form.
    #[must_use]
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "the Phase 6 settings form reads it")
    )]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Rust => "The design's rust accent.",
            Self::Ember => "A brighter, warmer take on the rust.",
            Self::Clay => "A deeper, earthier take on the rust.",
        }
    }
}

/// Brand navy from the artboard; the light theme's ink.
pub const BRAND_NAVY: Color32 = Color32::from_rgb(0x14, 0x21, 0x3d);
/// Brand cream from the artboard; the light theme's paper.
pub const BRAND_CREAM: Color32 = Color32::from_rgb(0xf4, 0xf1, 0xea);
/// Brand rust from the artboard; the light theme's accent.
pub const BRAND_RUST: Color32 = Color32::from_rgb(0xb7, 0x41, 0x0e);

// ---------------------------------------------------------------------------
// Illustration palette — the painted cook (`ui::cook`).
//
// These are illustration colours, not text tokens: they sit outside the
// `Colors` contrast table on purpose and must not be folded into the token
// system. They are the sample's own hexes
// (`animation-sample/Cooking.dc.html`), with their own names even where one
// equals a brand hex: the cook is a fixed drawing, so it must not read
// `colors.text` (navy on light, cream on dark) or `colors.bg_raised` (white on
// light, navy on dark) and change with the theme.
// ---------------------------------------------------------------------------

/// The illustration's ink: the sample's navy.
pub const BRAND_INK: Color32 = Color32::from_rgb(0x14, 0x21, 0x3d);
/// The illustration's paper: the sample's white coat, sleeves and hat.
pub const BRAND_PAPER: Color32 = Color32::from_rgb(0xff, 0xff, 0xff);
/// The illustration's linen: the sample's apron.
pub const BRAND_LINEN: Color32 = Color32::from_rgb(0xf4, 0xf1, 0xea);
/// The pan's outer well: the sample's darker navy.
pub const BRAND_PAN_WELL: Color32 = Color32::from_rgb(0x2a, 0x33, 0x50);
/// The pan's inner well: the sample's lighter navy.
pub const BRAND_PAN_INNER: Color32 = Color32::from_rgb(0x3b, 0x45, 0x66);

// The cook's skin: the sample's peach.
pub const BRAND_PEACH: Color32 = Color32::from_rgb(0xf2, 0xc8, 0xa0);
/// The nose and the shadowed side of the peach.
pub const BRAND_PEACH_SHADE: Color32 = Color32::from_rgb(0xe3, 0xa7, 0x7f);
/// The pancake's batter.
pub const BRAND_PANCAKE: Color32 = Color32::from_rgb(0xf0, 0xc2, 0x7a);
/// The pancake's crust ring.
pub const BRAND_PANCAKE_CRUST: Color32 = Color32::from_rgb(0xc9, 0x8a, 0x3d);
/// The pancake's highlight.
pub const BRAND_PANCAKE_SHINE: Color32 = Color32::from_rgb(0xff, 0xf3, 0xc4);
/// The cheek accent, pre-blended here because a half-transparent accent would
/// need a forbidden four-channel constructor at the paint site.
///
/// Derivation: the sample paints the accent (`#B7410E`) at 35 % over the peach
/// face (`#F2C8A0`). Blending in sRGB,
/// `0.65·(242, 200, 160) + 0.35·(183, 65, 14) = (221, 153, 109)` = `#DD996D`.
/// The face it sits on is the same peach in both themes, so one fixed colour
/// reads as a cheek in both.
pub const BRAND_BLUSH: Color32 = Color32::from_rgb(0xdd, 0x99, 0x6d);

/// Resolved palette for the active theme.
///
/// Every field is a token from `docs/ui-design.md` §2.1 (dark) and §2.4
/// (light).
#[derive(Debug, Clone, Copy)]
pub struct Colors {
    /// Window background, editor background, main chat area.
    pub bg_app: Color32,
    /// Top bar, sidebars, status bar, cards, tool cards.
    pub bg_panel: Color32,
    /// Selected list item, inputs on panels, buttons on panels.
    pub bg_raised: Color32,
    /// Terminal panels and shell output blocks.
    pub bg_terminal: Color32,
    /// Expanded forms and skeleton placeholders.
    pub bg_muted: Color32,
    /// Panel dividers and card borders.
    pub border: Color32,
    /// Input borders and secondary button borders.
    pub border_strong: Color32,
    /// Primary text.
    pub text: Color32,
    /// Secondary text, labels, metadata.
    pub text_muted: Color32,
    /// Disabled, offline, dimmed reasoning.
    pub text_faint: Color32,
    /// The agent, the active tab underline, primary buttons, the prompt symbol.
    pub accent: Color32,
    /// Background of accent-bordered cards, e.g. a permission prompt.
    pub accent_tint: Color32,
    /// Secondary text on [`Colors::accent_tint`].
    pub accent_tint_text: Color32,
    /// Text on accent-filled buttons.
    pub accent_on: Color32,
    /// Online dots, passing tests, `+` counts.
    pub success: Color32,
    /// Added diff lines.
    pub success_bg: Color32,
    /// Text on added diff lines.
    pub success_fg: Color32,
    /// Accept button fill.
    pub success_button_bg: Color32,
    /// Accept button text.
    pub success_button_fg: Color32,
    /// `−` counts.
    pub danger: Color32,
    /// Removed diff lines.
    pub danger_bg: Color32,
    /// Text on removed diff lines, Deny and Reject text.
    pub danger_fg: Color32,
    /// Reject button border.
    pub danger_border: Color32,
    /// LSP warnings, the modified-file marker `M`.
    pub warning: Color32,
    /// Tool tag chips (`read`, `edit`, `bash`).
    pub info: Color32,
    /// Ground behind [`Colors::info`] chips.
    pub info_bg: Color32,
    /// User message bubble.
    ///
    /// The `ui::message::user_block` component (the transcript's user message
    /// since plan 03-01) paints `bg_panel` with a `user_bar` inset, matching
    /// `docs/ui-design.md` §3's "panel block with a coloured inset bar", so no
    /// screen reads this token today. It stays in the palette because the
    /// design contract still names it and the contrast table measures text on
    /// it; removing it is a palette decision, not a side effect of the
    /// transcript rewrite.
    #[allow(dead_code)]
    pub user_bubble: Color32,
    /// Inset bar on user messages in the agent chat.
    pub user_bar: Color32,
}

impl Colors {
    /// Re-colours the four accent fields to a swatch (D-01/D-02/D-03).
    ///
    /// Only `accent`, `accent_tint`, `accent_tint_text` and `accent_on`
    /// change; every other field stays byte-identical to the palette the call
    /// started from. `accent_on` is an explicit per-swatch value chosen by
    /// rule — the higher-contrast of the theme's `bg_app` and white on that
    /// accent — pinned by tests rather than re-derived per frame. Every value
    /// below was measured to clear 4.5:1 on all four text grounds; two design
    /// hexes that could not (light-column ember and clay) were displaced to the
    /// measured values here, and the corrections are recorded in
    /// `docs/decisions.md` and the 01-03 SUMMARY.
    #[must_use]
    pub fn with_accent(self, swatch: AccentSwatch, is_dark: bool) -> Self {
        let (accent, accent_tint, accent_tint_text, accent_on) = match (swatch, is_dark) {
            (AccentSwatch::Rust, true) => (
                Color32::from_rgb(0xe0, 0x6a, 0x34),
                Color32::from_rgb(0x22, 0x17, 0x0f),
                Color32::from_rgb(0xe3, 0xc3, 0xb3),
                Color32::from_rgb(0x0b, 0x12, 0x22),
            ),
            (AccentSwatch::Rust, false) => (
                BRAND_RUST,
                Color32::from_rgb(0xfb, 0xed, 0xe4),
                Color32::from_rgb(0x8a, 0x3a, 0x17),
                Color32::WHITE,
            ),
            (AccentSwatch::Ember, true) => (
                Color32::from_rgb(0xf0, 0x8a, 0x4b),
                Color32::from_rgb(0x2a, 0x1a, 0x10),
                Color32::from_rgb(0xf3, 0xc9, 0xb0),
                Color32::from_rgb(0x0b, 0x12, 0x22),
            ),
            (AccentSwatch::Ember, false) => (
                Color32::from_rgb(0xa8, 0x44, 0x18),
                Color32::from_rgb(0xfb, 0xee, 0xe2),
                Color32::from_rgb(0x7a, 0x30, 0x10),
                Color32::WHITE,
            ),
            (AccentSwatch::Clay, true) => (
                Color32::from_rgb(0xd9, 0x6a, 0x38),
                Color32::from_rgb(0x2a, 0x16, 0x0c),
                Color32::from_rgb(0xf0, 0xc4, 0xad),
                Color32::from_rgb(0x0b, 0x12, 0x22),
            ),
            (AccentSwatch::Clay, false) => (
                Color32::from_rgb(0x9c, 0x44, 0x18),
                Color32::from_rgb(0xfa, 0xed, 0xe0),
                Color32::from_rgb(0x76, 0x2f, 0x0d),
                Color32::WHITE,
            ),
        };
        Self {
            accent,
            accent_tint,
            accent_tint_text,
            accent_on,
            ..self
        }
    }
}

/// Syntax highlighting colours for the active theme.
#[derive(Debug, Clone, Copy)]
pub struct Syntax {
    /// Keywords.
    pub keyword: Color32,
    /// Type names.
    pub type_name: Color32,
    /// Function names.
    pub function: Color32,
    /// Numeric literals.
    pub number: Color32,
    /// String literals.
    pub string: Color32,
    /// Comments.
    pub comment: Color32,
    /// Gutter line numbers.
    pub line_number: Color32,
    /// Current-line highlight.
    pub current_line: Color32,
}

/// Participant colours, assigned in join order.
///
/// The first two are fixed by `docs/ui-design.md` §2.1; the rest continue the
/// series. All of them are dark enough to carry white initials at 4.5:1, which
/// is checked in `bins/client/src/ui/primitives.rs`. The agent is never taken
/// from here — it is always [`Colors::accent`].
pub const PRESENCE: [Color32; 6] = [
    Color32::from_rgb(0x3b, 0x5b, 0xa9),
    Color32::from_rgb(0x2f, 0x7d, 0x6b),
    Color32::from_rgb(0x7b, 0x5e, 0xa7),
    Color32::from_rgb(0x99, 0x60, 0x1f),
    Color32::from_rgb(0x2f, 0x6f, 0x8f),
    Color32::from_rgb(0x8f, 0x3f, 0x5c),
];

/// Caret colour for the participant at the same index in [`PRESENCE`].
///
/// Carets sit on top of code and need more lift than an avatar chip does.
pub const PRESENCE_CURSOR: [Color32; 6] = [
    Color32::from_rgb(0x6d, 0x8c, 0xdc),
    Color32::from_rgb(0x3f, 0xb5, 0x9a),
    Color32::from_rgb(0xa9, 0x8c, 0xd6),
    Color32::from_rgb(0xd1, 0x97, 0x55),
    Color32::from_rgb(0x5f, 0xa3, 0xc4),
    Color32::from_rgb(0xc2, 0x72, 0x8c),
];

/// The presence colour pair for a participant, by join order.
#[must_use]
pub fn presence(index: usize) -> (Color32, Color32) {
    let slot = index % PRESENCE.len();
    (PRESENCE[slot], PRESENCE_CURSOR[slot])
}

/// Returns the palette for the active egui theme and the applied swatch.
#[must_use]
pub fn colors(ctx: &egui::Context) -> Colors {
    match ctx.theme() {
        Theme::Dark => dark().with_accent(accent(ctx), true),
        Theme::Light => light().with_accent(accent(ctx), false),
    }
}

/// The context slot the applied accent swatch is published in.
fn accent_id() -> egui::Id {
    egui::Id::unique("smutje-accent")
}

/// The accent swatch [`apply`] installed for this context.
///
/// Falls back to the default swatch before `apply` has run, so a component
/// rendered by a test needs no setup.
#[must_use]
pub fn accent(ctx: &egui::Context) -> AccentSwatch {
    ctx.data(|data| data.get_temp::<AccentSwatch>(accent_id()))
        .unwrap_or_default()
}

/// Whether the window is narrow enough to take the phone step (D-07).
///
/// Delegates to [`crate::router::LayoutClass`] so the 600 px boundary has one
/// owner (D-28): the type step and the panel mount cannot disagree about which
/// side of the phone line a width is on.
#[must_use]
pub fn is_phone_width(ctx: &egui::Context) -> bool {
    crate::router::LayoutClass::from_width(ctx.viewport_rect().width()).is_phone()
}

/// Which screen's bottom terminal a height is for (`docs/ui-design.md` §2.3).
///
/// Keyed on the role rather than on one `TERMINAL_HEIGHT` constant because
/// §2.3 gives it two answers — 168 px on the session, 230 px on the editor —
/// and the role joins the panel's id salt, so one role cannot remember the
/// other's size (the research's Pitfall 10). `Hash` is what lets it be part of
/// that salt (`egui::AsIdSalt` is implemented for `Hash + Debug`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(dead_code, reason = "plan 07 keys the terminal panel on it")]
pub enum TerminalRole {
    /// The session screen's terminal.
    Session,
    /// The editor screen's terminal.
    ///
    /// Not mounted today: the editor is a context-panel tab, not a route, and
    /// Phase 8 owns the editor screen. The variant exists so the number is
    /// decided here rather than re-invented there.
    Editor,
}

/// The default bottom terminal height for `role` (`docs/ui-design.md` §2.3).
///
/// A call site names a role, never a number. Both constants are read here, so
/// neither is dead code on its own and the pair cannot drift apart.
#[must_use]
#[allow(dead_code, reason = "plan 07 mounts the terminal with it")]
pub const fn terminal_height(role: TerminalRole) -> f32 {
    match role {
        TerminalRole::Session => size::TERMINAL_SESSION,
        TerminalRole::Editor => size::TERMINAL_EDITOR,
    }
}

/// Whether `colors` is the dark palette.
///
/// Code that already holds a resolved palette should not have to reach back
/// into the context to find out which one it is; both palettes have distinct
/// app grounds, so the ground identifies them.
#[must_use]
pub fn is_dark(colors: &Colors) -> bool {
    colors.bg_app == dark().bg_app
}

/// Returns the syntax palette matching a resolved palette.
#[must_use]
pub fn syntax_for(colors: &Colors) -> Syntax {
    if is_dark(colors) {
        dark_syntax()
    } else {
        light_syntax()
    }
}

/// Maps a highlight kind onto its code colour.
///
/// The table lives here because `Syntax` is the palette and `HighlightKind` is
/// its vocabulary: the mapping belongs next to the palette. Two tables would
/// drift the moment a token is added, and both `ui/markdown.rs` and
/// `ui_editor.rs` need this one.
///
/// `smutje-editor` is a wasm dependency of this crate (`bins/client/Cargo.toml`)
/// and `HighlightKind` is a plain enum, so this adds no native-only code to
/// `theme`.
#[must_use]
pub fn syntax_color(kind: HighlightKind, colors: &Colors) -> Color32 {
    let syntax = syntax_for(colors);
    match kind {
        HighlightKind::Keyword => syntax.keyword,
        HighlightKind::String => syntax.string,
        HighlightKind::Number => syntax.number,
        HighlightKind::Comment => syntax.comment,
        HighlightKind::Type | HighlightKind::Property => syntax.type_name,
        HighlightKind::Function => syntax.function,
        HighlightKind::Operator | HighlightKind::Punctuation => colors.text_muted,
        HighlightKind::Variable => colors.text,
    }
}

/// Galley Night: the default dark palette.
#[must_use]
pub const fn dark() -> Colors {
    Colors {
        bg_app: Color32::from_rgb(0x0b, 0x12, 0x22),
        bg_panel: Color32::from_rgb(0x11, 0x1a, 0x2e),
        bg_raised: Color32::from_rgb(0x18, 0x23, 0x3b),
        bg_terminal: Color32::from_rgb(0x0e, 0x16, 0x28),
        bg_muted: Color32::from_rgb(0x14, 0x1e, 0x33),
        border: Color32::from_rgb(0x26, 0x32, 0x4d),
        border_strong: Color32::from_rgb(0x33, 0x40, 0x5f),
        text: Color32::from_rgb(0xec, 0xe8, 0xdf),
        text_muted: Color32::from_rgb(0xae, 0xb7, 0xcb),
        text_faint: Color32::from_rgb(0x8e, 0x98, 0xae),
        accent: Color32::from_rgb(0xe0, 0x6a, 0x34),
        accent_tint: Color32::from_rgb(0x22, 0x17, 0x0f),
        accent_tint_text: Color32::from_rgb(0xe3, 0xc3, 0xb3),
        accent_on: Color32::from_rgb(0x0b, 0x12, 0x22),
        success: Color32::from_rgb(0x74, 0xc6, 0x9d),
        success_bg: Color32::from_rgb(0x17, 0x35, 0x2a),
        success_fg: Color32::from_rgb(0xa8, 0xe6, 0xc3),
        success_button_bg: Color32::from_rgb(0x1f, 0x4d, 0x38),
        success_button_fg: Color32::from_rgb(0xc9, 0xf2, 0xda),
        danger: Color32::from_rgb(0xf0, 0x8a, 0x80),
        danger_bg: Color32::from_rgb(0x3a, 0x1f, 0x22),
        danger_fg: Color32::from_rgb(0xf7, 0xb5, 0xae),
        danger_border: Color32::from_rgb(0x5a, 0x3a, 0x3a),
        warning: Color32::from_rgb(0xe9, 0xc4, 0x6a),
        info: Color32::from_rgb(0x9d, 0xbb, 0xff),
        info_bg: Color32::from_rgb(0x1d, 0x2a, 0x45),
        user_bubble: Color32::from_rgb(0x1d, 0x2a, 0x45),
        user_bar: Color32::from_rgb(0x7a, 0xa7, 0xff),
    }
}

/// Galley Day: the light palette.
///
/// `docs/ui-design.md` §2.4 fixes the grounds, the ink, and the accent and
/// asks for diff and status colours that stay above 4.5:1 on white; the
/// remaining tokens are derived here and checked by `contrast_is_readable`.
#[must_use]
pub const fn light() -> Colors {
    Colors {
        bg_app: BRAND_CREAM,
        bg_panel: Color32::WHITE,
        bg_raised: Color32::from_rgb(0xed, 0xe8, 0xdd),
        bg_terminal: Color32::from_rgb(0xef, 0xea, 0xdf),
        bg_muted: Color32::from_rgb(0xf0, 0xec, 0xe3),
        border: Color32::from_rgb(0xd9, 0xd2, 0xc3),
        border_strong: Color32::from_rgb(0xbd, 0xb4, 0xa1),
        text: BRAND_NAVY,
        text_muted: Color32::from_rgb(0x4a, 0x53, 0x68),
        text_faint: Color32::from_rgb(0x5f, 0x67, 0x78),
        accent: BRAND_RUST,
        accent_tint: Color32::from_rgb(0xfb, 0xed, 0xe4),
        accent_tint_text: Color32::from_rgb(0x8a, 0x3a, 0x17),
        accent_on: Color32::WHITE,
        success: Color32::from_rgb(0x1f, 0x6b, 0x3a),
        success_bg: Color32::from_rgb(0xe3, 0xf3, 0xe8),
        success_fg: Color32::from_rgb(0x14, 0x53, 0x2b),
        success_button_bg: Color32::from_rgb(0x1f, 0x6b, 0x3a),
        success_button_fg: Color32::WHITE,
        danger: Color32::from_rgb(0xa4, 0x20, 0x1a),
        danger_bg: Color32::from_rgb(0xfb, 0xe6, 0xe3),
        danger_fg: Color32::from_rgb(0x8c, 0x1b, 0x16),
        danger_border: Color32::from_rgb(0xd8, 0xa9, 0xa3),
        warning: Color32::from_rgb(0x8a, 0x5a, 0x00),
        info: Color32::from_rgb(0x1c, 0x5d, 0x99),
        info_bg: Color32::from_rgb(0xe6, 0xee, 0xf8),
        user_bubble: Color32::from_rgb(0xea, 0xf0, 0xf8),
        user_bar: Color32::from_rgb(0x2f, 0x6f, 0xd0),
    }
}

/// Syntax colours for Galley Night.
#[must_use]
pub const fn dark_syntax() -> Syntax {
    Syntax {
        keyword: Color32::from_rgb(0xc7, 0x92, 0xea),
        type_name: Color32::from_rgb(0x7a, 0xa7, 0xff),
        function: Color32::from_rgb(0xf2, 0xd0, 0x7a),
        number: Color32::from_rgb(0xe9, 0xc4, 0x6a),
        string: Color32::from_rgb(0x74, 0xc6, 0x9d),
        comment: Color32::from_rgb(0x8a, 0x93, 0xa8),
        line_number: Color32::from_rgb(0x85, 0x91, 0xac),
        current_line: Color32::from_rgb(0x13, 0x1d, 0x33),
    }
}

/// Syntax colours for Galley Day.
#[must_use]
pub const fn light_syntax() -> Syntax {
    Syntax {
        keyword: Color32::from_rgb(0x7b, 0x3f, 0xa0),
        type_name: Color32::from_rgb(0x1c, 0x5d, 0x99),
        function: Color32::from_rgb(0x8a, 0x5a, 0x00),
        number: Color32::from_rgb(0x8a, 0x5a, 0x00),
        string: Color32::from_rgb(0x1f, 0x6b, 0x3a),
        comment: Color32::from_rgb(0x5f, 0x67, 0x78),
        line_number: Color32::from_rgb(0x5a, 0x62, 0x75),
        current_line: Color32::from_rgb(0xf2, 0xef, 0xe6),
    }
}

/// The three weights the bundled faces carry (`docs/ui-design.md` §2.2).
///
/// egui 0.37's [`FontId`] has no weight field, so each weight is its own named
/// family — see [`fonts`]. A call site never builds a family itself; it names a
/// [`Weight`] and lets the type scale resolve one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    /// 400: body text, prose, code.
    Regular,
    /// 500: section labels, buttons, row names.
    Medium,
    /// 700: page titles and the wordmark.
    Bold,
}

impl Weight {
    /// The family that carries this weight.
    ///
    /// Not a `const fn`: [`FontFamily::Name`] holds an `Arc<str>`.
    #[must_use]
    pub fn family(self) -> FontFamily {
        FontFamily::Name(
            match self {
                Self::Regular => fonts::REGULAR_FAMILY,
                Self::Medium => fonts::MEDIUM_FAMILY,
                Self::Bold => fonts::BOLD_FAMILY,
            }
            .into(),
        )
    }

    /// The numeric weight, for tests and for `docs/ui-design.md` §2.2.
    #[must_use]
    pub const fn points(self) -> u16 {
        match self {
            Self::Regular => 400,
            Self::Medium => 500,
            Self::Bold => 700,
        }
    }
}

/// The smallest point size any role may resolve to.
const MIN_POINTS: f32 = 9.0;

/// The eight roles `docs/ui-design.md` §2.2 names.
///
/// A call site names a role, never a number: `scale.text(Weight::Medium,
/// Role::Label)`. The list is closed — adding a variant breaks every exhaustive
/// match over it, including the gallery's role ladder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "the gallery ladder constructs every role next task"
    )
)]
pub enum Role {
    /// 11 px uppercase section label ("PROJECTS", "CONTEXT").
    Label,
    /// 11 px metadata: timestamps, counts, a row's second line.
    Meta,
    /// 12 px code in cards, diffs and the terminal.
    Code,
    /// 13 px body text at the default base.
    Body,
    /// 16 px logo wordmark.
    Wordmark,
    /// 18 px dialog titles.
    DialogTitle,
    /// 20 px page titles.
    PageTitle,
    /// 24 px hero headings.
    Hero,
}

impl Role {
    /// Every role, in ladder order.
    pub const ALL: [Self; 8] = [
        Self::Label,
        Self::Meta,
        Self::Code,
        Self::Body,
        Self::Wordmark,
        Self::DialogTitle,
        Self::PageTitle,
        Self::Hero,
    ];

    /// §2.2's size as a fraction of the 13 px default (D-05).
    #[must_use]
    pub const fn ratio(self) -> f32 {
        match self {
            Self::Label | Self::Meta => 11.0 / 13.0,
            Self::Code => 12.0 / 13.0,
            Self::Body => 1.0,
            Self::Wordmark => 16.0 / 13.0,
            Self::DialogTitle => 18.0 / 13.0,
            Self::PageTitle => 20.0 / 13.0,
            Self::Hero => 24.0 / 13.0,
        }
    }

    /// D-08: prose sits on 1.6, code and diffs on 1.7.
    #[must_use]
    pub const fn line_ratio(self) -> f32 {
        match self {
            Self::Code => 1.7,
            _ => 1.6,
        }
    }

    /// §2.2: section labels carry 1 px letter-spacing; nothing else does.
    #[must_use]
    pub const fn letter_spacing(self) -> f32 {
        match self {
            Self::Label => 1.0,
            _ => 0.0,
        }
    }

    /// The role's size at a base, rounded to whole points and floored.
    fn size(self, base: f32) -> f32 {
        (base * self.ratio()).round().max(MIN_POINTS)
    }
}

/// One resolved role on one scale: a font, a line height, letter spacing.
///
/// `Clone` rather than `Copy` because [`FontId`] is not `Copy` in egui 0.37 —
/// its [`FontFamily::Name`] holds an `Arc<str>`.
#[derive(Debug, Clone)]
pub struct Text {
    font_id: FontId,
    line_height: f32,
    letter_spacing: f32,
}

impl Text {
    /// The [`egui::RichText`] a label wants, with the text left to the caller.
    #[must_use]
    pub fn rich(self, text: impl Into<String>) -> egui::RichText {
        egui::RichText::new(text.into())
            .font(self.font_id)
            .line_height(Some(self.line_height))
            .extra_letter_spacing(self.letter_spacing)
    }

    /// The resolved font, for painters, galleys and the style map.
    #[must_use]
    pub fn font_id(&self) -> FontId {
        self.font_id.clone()
    }

    /// The resolved line height in points.
    #[must_use]
    #[cfg_attr(not(test), allow(dead_code, reason = "read by tests and painters"))]
    pub fn line_height(&self) -> f32 {
        self.line_height
    }

    /// The resolved extra letter spacing in points.
    #[must_use]
    #[cfg_attr(not(test), allow(dead_code, reason = "read by tests and painters"))]
    pub fn letter_spacing(&self) -> f32 {
        self.letter_spacing
    }

    /// The same size with a different line-height ratio.
    ///
    /// Phase 8's editor asks for 1.85 without reopening the role table (D-08).
    #[must_use]
    #[allow(dead_code, reason = "first consumer is the editor in Phase 8")]
    pub fn with_line_ratio(mut self, ratio: f32) -> Self {
        self.line_height = (self.font_id.size * ratio).round();
        self
    }
}

/// The body-size preference resolved into §2.2's whole ramp.
///
/// Read it once per screen — `let scale = theme::type_scale(ui.ctx());` — then
/// ask for a [`Text`] per (weight, role) pair. Pure and `Copy`, so a test can
/// build any base without touching the context.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeScale {
    base: f32,
}

impl TypeScale {
    /// The default base: §2.2's 13 px desktop body.
    pub const DEFAULT_BASE: Self = Self { base: 13.0 };

    /// A scale over a base size, in points.
    #[must_use]
    pub const fn new(base: f32) -> Self {
        Self { base }
    }

    /// The base body size this scale resolves from.
    #[must_use]
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "read by tests and later screens")
    )]
    pub const fn base(self) -> f32 {
        self.base
    }

    /// The resolved text tokens for a weight and a role.
    #[must_use]
    pub fn text(&self, weight: Weight, role: Role) -> Text {
        let size = role.size(self.base);
        Text {
            font_id: FontId::new(size, weight.family()),
            line_height: (size * role.line_ratio()).round(),
            letter_spacing: role.letter_spacing(),
        }
    }

    /// The role's size in the bundled italic face.
    ///
    /// `RichText::italics()` is a tessellator shear; this is a real face (D-09).
    #[must_use]
    #[allow(dead_code, reason = "first consumer is ThinkingBlock in plan 01-02")]
    pub fn italic(&self, role: Role) -> Text {
        let mut text = self.text(Weight::Regular, role);
        text.font_id = FontId::new(
            text.font_id.size,
            FontFamily::Name(fonts::ITALIC_FAMILY.into()),
        );
        text
    }
}

/// The context slot the resolved scale is published in.
///
/// `Id::new` is deprecated in egui 0.37; `Id::unique` is its replacement.
fn scale_id() -> egui::Id {
    egui::Id::unique("smutje-type-scale")
}

/// The context slot the first-frame glyph probe line is published in.
///
/// `pub(crate)` so the gallery header can read the line without carrying a
/// field of its own. `Id::new` is deprecated in egui 0.37, hence `Id::unique`.
pub(crate) fn probe_id() -> egui::Id {
    egui::Id::unique("smutje-glyph-probe")
}

/// The type scale [`apply`] installed for this context.
///
/// Falls back to [`TypeScale::DEFAULT_BASE`] before `apply` has run, so a
/// component rendered by a test needs no setup.
#[must_use]
pub fn type_scale(ctx: &egui::Context) -> TypeScale {
    ctx.data(|data| data.get_temp::<TypeScale>(scale_id()))
        .unwrap_or(TypeScale::DEFAULT_BASE)
}

/// Applies theme choice, palette, accent swatch, and type scale.
pub fn apply(ctx: &egui::Context, choice: ThemeChoice, font_size: f32, accent: AccentSwatch) {
    ctx.data_mut(|data| data.insert_temp(accent_id(), accent));

    // One read of the class, used by both steps below: the type scale's +1 and
    // the touch floor. `is_phone_width` is a pure derivation (D-28), so asking
    // twice would give the same answer — it is read once so the two steps
    // cannot drift apart in a later edit.
    let phone = is_phone_width(ctx);
    let base = font_size.clamp(11.0, 16.0) + if phone { 1.0 } else { 0.0 };
    let scale = TypeScale::new(base);
    ctx.data_mut(|data| data.insert_temp(scale_id(), scale));

    ctx.set_theme(choice.preference());

    let mut dark_visuals = Visuals::dark();
    style_visuals(&mut dark_visuals, &dark(), true);
    ctx.set_visuals_of(Theme::Dark, dark_visuals);

    let mut light_visuals = Visuals::light();
    style_visuals(&mut light_visuals, &light(), false);
    ctx.set_visuals_of(Theme::Light, light_visuals);

    // The five style entries feed egui's own widgets; every other call site
    // asks the scale for a role. Nothing here is a literal size (D-05).
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (
                TextStyle::Heading,
                scale.text(Weight::Bold, Role::PageTitle).font_id(),
            ),
            (
                TextStyle::Body,
                scale.text(Weight::Regular, Role::Body).font_id(),
            ),
            (
                TextStyle::Monospace,
                scale.text(Weight::Regular, Role::Code).font_id(),
            ),
            (
                TextStyle::Button,
                scale.text(Weight::Medium, Role::Body).font_id(),
            ),
            (
                TextStyle::Small,
                scale.text(Weight::Regular, Role::Label).font_id(),
            ),
        ]
        .into();
        style.spacing.item_spacing = vec2(space::P8, space::P4);
        style.spacing.button_padding = vec2(space::P8, space::P4);
        // `docs/ui-design.md` §2.3: 44 px is the phone's minimum touch target.
        // egui 0.37 derives a stock `Button`'s, `TextEdit`'s and `Checkbox`'s
        // `min_size.y` from this one value (`default_style.rs:98`, `:160`,
        // `:180`), so the phone step here raises every stock control at one
        // site — and re-runs when the 600 px boundary is crossed, because
        // `app.rs` keys `applied_theme` on `is_phone_width` (D-07).
        //
        // It does *not* reach `.small_button` (egui gives the small class
        // `min_size: Vec2::ZERO`) or a hand-painted rect (`ui.put`, a bare
        // `Frame` that only `.interact()`s, `allocate_exact_size`). Those are
        // fixed where they are drawn, one by one, and the phone walk in
        // `ui/screen_tests.rs` is the authority on whether the list is
        // complete (SESSION-09).
        //
        // This is a hit-target rule, not a density step: D-30's "the class
        // decides which panels are mounted, not how tight they are" is why the
        // x component stays 24 at every width and the row heights the design
        // gives a role are untouched.
        style.spacing.interact_size = vec2(
            space::P24,
            if phone {
                size::TOUCH_TARGET
            } else {
                space::P24
            },
        );
        style.spacing.indent = space::P16;
        style.spacing.window_margin = margin(space::P12);
        style.spacing.extra_text_line_spacing = space::P2;
        style.spacing.scroll.bar_width = space::P8;
        style.spacing.scroll.floating = true;
    });
}

fn style_visuals(visuals: &mut Visuals, colors: &Colors, dark: bool) {
    visuals.dark_mode = dark;
    visuals.panel_fill = colors.bg_panel;
    visuals.window_fill = colors.bg_panel;
    visuals.extreme_bg_color = colors.bg_app;
    visuals.faint_bg_color = colors.bg_raised;
    visuals.text_edit_bg_color = Some(colors.bg_app);
    visuals.code_bg_color = colors.bg_raised;
    visuals.window_stroke = Stroke::new(1.0, colors.border);
    visuals.window_corner_radius = egui::CornerRadius::same(radius::DIALOG);
    visuals.hyperlink_color = colors.info;
    visuals.warn_fg_color = colors.warning;
    visuals.error_fg_color = colors.danger;
    visuals.selection.bg_fill = colors.accent.gamma_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0, colors.accent);
    visuals.text_cursor.stroke = Stroke::new(1.5, colors.accent);

    let inactive = &mut visuals.widgets.inactive;
    inactive.bg_fill = colors.bg_raised;
    inactive.weak_bg_fill = colors.bg_raised;
    inactive.bg_stroke = Stroke::new(1.0, colors.border_strong);
    inactive.fg_stroke = Stroke::new(1.0, colors.text);

    let hovered = &mut visuals.widgets.hovered;
    hovered.bg_fill = colors.accent_tint;
    hovered.weak_bg_fill = colors.accent_tint;
    hovered.bg_stroke = Stroke::new(1.0, colors.accent);
    hovered.fg_stroke = Stroke::new(1.0, colors.text);

    let active = &mut visuals.widgets.active;
    active.bg_fill = colors.accent;
    active.weak_bg_fill = colors.accent;
    active.bg_stroke = Stroke::new(size::EMPHASIS_STROKE, colors.accent);
    active.fg_stroke = Stroke::new(1.0, colors.accent_on);

    let noninteractive = &mut visuals.widgets.noninteractive;
    noninteractive.bg_fill = colors.bg_panel;
    noninteractive.weak_bg_fill = colors.bg_panel;
    noninteractive.bg_stroke = Stroke::new(1.0, colors.border);
    noninteractive.fg_stroke = Stroke::new(1.0, colors.text);

    let open = &mut visuals.widgets.open;
    open.bg_fill = colors.bg_raised;
    open.weak_bg_fill = colors.bg_raised;
    open.bg_stroke = Stroke::new(1.0, colors.border_strong);
    open.fg_stroke = Stroke::new(1.0, colors.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG relative luminance.
    fn luminance(color: Color32) -> f32 {
        let channel = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// One declared contrast row: (token label, ground label, fg, bg).
    ///
    /// The ground label rides beside its colour because two grounds can be
    /// the same colour — dark `user_bubble` and `info_bg` are both
    /// `#1D2A45` — so a value-only row could not say which ground failed.
    type ContrastRow = (&'static str, &'static str, Color32, Color32);

    /// The declared table's row count (D-15): dropping a row, adding a row,
    /// or removing every row fails the completeness test rather than
    /// drifting past it.
    const ROW_COUNT: usize = 34;

    /// D-15's field classification: every `Colors` field lands in one of
    /// three classes — an ink drawn as text, a ground text sits on, or
    /// decor that never carries text.
    #[derive(Clone, Copy)]
    struct ColorClasses {
        text_tokens: [(&'static str, Color32); 13],
        grounds: [(&'static str, Color32); 12],
        decor: [(&'static str, Color32); 4],
    }

    /// Classify every `Colors` field, from an exhaustive destructure with
    /// no `..`: a new field fails compilation here first, then fails
    /// clippy's `unused_variables` until it is classified into an array
    /// below, then fails the completeness test until it has a measured row.
    /// Do not "simplify" this back to `..` — the destructure is the
    /// contract, not a convenience.
    fn classify_colors() -> ColorClasses {
        let Colors {
            bg_app,
            bg_panel,
            bg_raised,
            bg_terminal,
            bg_muted,
            border,
            border_strong,
            text,
            text_muted,
            text_faint,
            accent,
            accent_tint,
            accent_tint_text,
            accent_on,
            success,
            success_bg,
            success_fg,
            success_button_bg,
            success_button_fg,
            danger,
            danger_bg,
            danger_fg,
            danger_border,
            warning,
            info,
            info_bg,
            user_bubble,
            user_bar,
        } = dark();
        let text_tokens: [(&str, Color32); 13] = [
            ("text", text),
            ("text_muted", text_muted),
            ("text_faint", text_faint),
            ("accent", accent),
            ("accent_tint_text", accent_tint_text),
            ("accent_on", accent_on),
            ("success", success),
            ("success_fg", success_fg),
            ("success_button_fg", success_button_fg),
            ("danger", danger),
            ("danger_fg", danger_fg),
            ("warning", warning),
            ("info", info),
        ];
        let grounds: [(&str, Color32); 12] = [
            ("bg_app", bg_app),
            ("bg_panel", bg_panel),
            ("bg_raised", bg_raised),
            ("bg_terminal", bg_terminal),
            ("bg_muted", bg_muted),
            ("accent_tint", accent_tint),
            // `accent` is drawn as text *and* filled under button text, so
            // it sits in both classes: these arrays are a classification,
            // not a partition.
            ("accent", accent),
            ("user_bubble", user_bubble),
            ("success_bg", success_bg),
            ("danger_bg", danger_bg),
            ("success_button_bg", success_button_bg),
            ("info_bg", info_bg),
        ];
        // D-16 floors text only: non-text UI contrast (borders, focus
        // rings, emphasis strokes) is A11Y-06's table, and §2.1's
        // `user_bar` is a 3 px bar beside a message, not text.
        let decor: [(&str, Color32); 4] = [
            ("border", border),
            ("border_strong", border_strong),
            ("danger_border", danger_border),
            ("user_bar", user_bar),
        ];
        ColorClasses {
            text_tokens,
            grounds,
            decor,
        }
    }

    /// The declared rows for one resolved palette (D-15/D-16): which ink is
    /// drawn on which ground. Base grounds first (`bg_app`, `bg_panel`,
    /// `bg_raised`, `bg_terminal`), then the fills the UI draws text on
    /// today — `user_bubble` (the user message frame, `ui_session.rs`),
    /// `bg_muted` (the provider-credentials block, `ui_settings.rs`) and
    /// `accent_tint` (`primitives::accent_card`, the selected palette row
    /// in `ui_main.rs`) — then the paired ink/ground tokens. Every value
    /// passes as shipped; this table is coverage, not a palette change.
    fn contrast_rows(c: &Colors) -> Vec<ContrastRow> {
        vec![
            ("text", "bg_app", c.text, c.bg_app),
            ("text", "bg_panel", c.text, c.bg_panel),
            ("text", "bg_raised", c.text, c.bg_raised),
            ("text", "bg_terminal", c.text, c.bg_terminal),
            ("text_muted", "bg_app", c.text_muted, c.bg_app),
            ("text_muted", "bg_panel", c.text_muted, c.bg_panel),
            ("text_muted", "bg_raised", c.text_muted, c.bg_raised),
            ("text_muted", "bg_terminal", c.text_muted, c.bg_terminal),
            ("text_faint", "bg_app", c.text_faint, c.bg_app),
            ("text_faint", "bg_panel", c.text_faint, c.bg_panel),
            ("text_faint", "bg_raised", c.text_faint, c.bg_raised),
            ("text_faint", "bg_terminal", c.text_faint, c.bg_terminal),
            ("accent", "bg_app", c.accent, c.bg_app),
            ("accent", "bg_panel", c.accent, c.bg_panel),
            ("accent", "bg_raised", c.accent, c.bg_raised),
            ("accent", "bg_terminal", c.accent, c.bg_terminal),
            ("text", "user_bubble", c.text, c.user_bubble),
            ("text_muted", "user_bubble", c.text_muted, c.user_bubble),
            ("text", "bg_muted", c.text, c.bg_muted),
            ("text_muted", "bg_muted", c.text_muted, c.bg_muted),
            ("text", "accent_tint", c.text, c.accent_tint),
            ("danger_fg", "accent_tint", c.danger_fg, c.accent_tint),
            (
                "accent_tint_text",
                "accent_tint",
                c.accent_tint_text,
                c.accent_tint,
            ),
            ("accent_on", "accent", c.accent_on, c.accent),
            ("success", "bg_panel", c.success, c.bg_panel),
            ("success", "bg_app", c.success, c.bg_app),
            ("success_fg", "success_bg", c.success_fg, c.success_bg),
            (
                "success_button_fg",
                "success_button_bg",
                c.success_button_fg,
                c.success_button_bg,
            ),
            ("danger", "bg_panel", c.danger, c.bg_panel),
            ("danger", "bg_app", c.danger, c.bg_app),
            ("danger_fg", "danger_bg", c.danger_fg, c.danger_bg),
            ("warning", "bg_panel", c.warning, c.bg_panel),
            ("warning", "bg_app", c.warning, c.bg_app),
            ("info", "info_bg", c.info, c.info_bg),
        ]
    }

    /// D-15/D-16: every text token is measured against every ground the UI
    /// actually draws it on, in both themes and for all three accent
    /// swatches, at a 4.5:1 floor with no size-dependent branching.
    ///
    /// The guarantee that tomorrow's token cannot ship unmeasured is
    /// compile-time first: `classify_colors` destructures `Colors` with no
    /// `..`, so a new field fails compilation here; the new binding then
    /// fails clippy's `unused_variables` under `-D warnings` until it is
    /// classified into one of the three arrays; and a classified ink or
    /// ground fails `every_text_token_and_ground_appears_in_the_contrast_table`
    /// until it has a measured row.
    #[test]
    fn every_text_token_clears_4_5_on_its_declared_grounds() {
        for (theme_name, base, is_dark) in [("dark", dark(), true), ("light", light(), false)] {
            for swatch in AccentSwatch::ALL {
                let palette = base.with_accent(swatch, is_dark);
                for (token, ground, fg, bg) in contrast_rows(&palette) {
                    let ratio = contrast(fg, bg);
                    assert!(
                        ratio >= 4.5,
                        "{theme_name}/{swatch:?}: {token} on {ground} \
                         contrast {ratio:.2} is below 4.5:1"
                    );
                }
            }
        }
    }

    /// D-15's completeness half: every classified ink has a row, every
    /// classified ground has a row drawn on it, no row measures decor as
    /// text, no row escapes the classification, and the table's size is
    /// pinned so a dropped row cannot pass vacuously.
    #[test]
    fn every_text_token_and_ground_appears_in_the_contrast_table() {
        let classes = classify_colors();
        let rows = contrast_rows(&dark());
        for (label, _) in classes.text_tokens {
            assert!(
                rows.iter().any(|(token, _, _, _)| *token == label),
                "{label} is classified as a text token but has no contrast row"
            );
        }
        for (label, _) in classes.grounds {
            assert!(
                rows.iter().any(|(_, ground, _, _)| *ground == label),
                "{label} is classified as a ground but no row is drawn on it"
            );
        }
        // This read is what keeps `decor` a classification rather than an
        // unread array (D-16: non-text UI contrast is A11Y-06, not a row).
        for (label, _) in classes.decor {
            assert!(
                !rows.iter().any(|(token, _, _, _)| *token == label),
                "{label} is decor but a row measures it as text"
            );
        }
        for &(token, ground, _, _) in &rows {
            assert!(
                classes.text_tokens.iter().any(|(label, _)| *label == token),
                "row names the token {token}, which is not a classified text token"
            );
            assert!(
                classes.grounds.iter().any(|(label, _)| *label == ground),
                "row is drawn on {ground}, which is not a classified ground"
            );
        }
        assert_eq!(
            rows.len(),
            ROW_COUNT,
            "a row was added to or removed from the declared contrast table: \
             {} rows, expected {ROW_COUNT}. (token, ground) rows present: {:?}",
            rows.len(),
            rows.iter().map(|(t, g, _, _)| (*t, *g)).collect::<Vec<_>>()
        );
    }

    /// The syntax matrix's row count (D-17): seven inks drawn on three code
    /// grounds.
    const SYNTAX_ROW_COUNT: usize = 21;

    /// D-17's syntax classification: the seven inks drawn as code text, and
    /// the one `Syntax` field that is a fill — `current_line` sits behind a
    /// whole code line, so it is declared as a ground, never measured as
    /// text.
    #[derive(Clone, Copy)]
    struct SyntaxClasses {
        text_tokens: [(&'static str, Color32); 7],
        grounds: [(&'static str, Color32); 1],
    }

    /// Classify every `Syntax` field, from an exhaustive destructure with
    /// no `..` — the same compile-time chain as `classify_colors`: a ninth
    /// field fails compilation here, then `unused_variables` until it is
    /// classified, then the completeness half of
    /// `every_syntax_colour_clears_4_5_on_the_code_grounds` until it has a
    /// measured row.
    fn classify_syntax() -> SyntaxClasses {
        let Syntax {
            keyword,
            type_name,
            function,
            number,
            string,
            comment,
            line_number,
            current_line,
        } = dark_syntax();
        let text_tokens: [(&str, Color32); 7] = [
            ("keyword", keyword),
            ("type_name", type_name),
            ("function", function),
            ("number", number),
            ("string", string),
            ("comment", comment),
            ("line_number", line_number),
        ];
        let grounds: [(&str, Color32); 1] = [("current_line", current_line)];
        SyntaxClasses {
            text_tokens,
            grounds,
        }
    }

    /// The 21 declared code rows for one palette: every syntax ink x the
    /// three code grounds, `bg_terminal`, `bg_raised` and `current_line`
    /// (D-17). D-04: the syntax palette is its own palette and does **not**
    /// follow the accent — presence colours are fixed for the same reason,
    /// and no code path may pass `colors.accent` into a presence slot — so
    /// the matrix takes no swatch and walks `syntax_for(&dark())` /
    /// `syntax_for(&light())` only; the eight syntax hexes are
    /// swatch-invariant and a "make syntax follow the accent" change fails
    /// here first.
    fn syntax_rows(palette: &Colors) -> Vec<ContrastRow> {
        let syntax = syntax_for(palette);
        vec![
            (
                "keyword",
                "bg_terminal",
                syntax.keyword,
                palette.bg_terminal,
            ),
            ("keyword", "bg_raised", syntax.keyword, palette.bg_raised),
            (
                "keyword",
                "current_line",
                syntax.keyword,
                syntax.current_line,
            ),
            (
                "type_name",
                "bg_terminal",
                syntax.type_name,
                palette.bg_terminal,
            ),
            (
                "type_name",
                "bg_raised",
                syntax.type_name,
                palette.bg_raised,
            ),
            (
                "type_name",
                "current_line",
                syntax.type_name,
                syntax.current_line,
            ),
            (
                "function",
                "bg_terminal",
                syntax.function,
                palette.bg_terminal,
            ),
            ("function", "bg_raised", syntax.function, palette.bg_raised),
            (
                "function",
                "current_line",
                syntax.function,
                syntax.current_line,
            ),
            ("number", "bg_terminal", syntax.number, palette.bg_terminal),
            ("number", "bg_raised", syntax.number, palette.bg_raised),
            ("number", "current_line", syntax.number, syntax.current_line),
            ("string", "bg_terminal", syntax.string, palette.bg_terminal),
            ("string", "bg_raised", syntax.string, palette.bg_raised),
            ("string", "current_line", syntax.string, syntax.current_line),
            (
                "comment",
                "bg_terminal",
                syntax.comment,
                palette.bg_terminal,
            ),
            ("comment", "bg_raised", syntax.comment, palette.bg_raised),
            (
                "comment",
                "current_line",
                syntax.comment,
                syntax.current_line,
            ),
            (
                "line_number",
                "bg_terminal",
                syntax.line_number,
                palette.bg_terminal,
            ),
            (
                "line_number",
                "bg_raised",
                syntax.line_number,
                palette.bg_raised,
            ),
            (
                "line_number",
                "current_line",
                syntax.line_number,
                syntax.current_line,
            ),
        ]
    }

    /// D-17: all eight syntax colours are measured against the three code
    /// grounds in both palettes, with `current_line` declared as a ground
    /// rather than as text.
    #[test]
    fn every_syntax_colour_clears_4_5_on_the_code_grounds() {
        for (theme_name, palette) in [("dark", dark()), ("light", light())] {
            for (token, ground, fg, bg) in syntax_rows(&palette) {
                let ratio = contrast(fg, bg);
                assert!(
                    ratio >= 4.5,
                    "{theme_name}: {token} on {ground} contrast {ratio:.2} is below 4.5:1"
                );
            }
        }
        // The gutter's corrected values (plan 01-03, research Q4) are pinned
        // literally: a "restore the design hex" edit fails here, not in a
        // browser.
        assert_eq!(
            dark_syntax().line_number,
            Color32::from_rgb(0x85, 0x91, 0xac),
            "the dark gutter drifted from its measured #8591AC"
        );
        assert_eq!(
            light_syntax().line_number,
            Color32::from_rgb(0x5a, 0x62, 0x75),
            "the light gutter drifted from its measured #5A6275"
        );

        // The same two-way completeness the `Colors` table carries, in the
        // same shape, so the two read as one contract.
        let palette_classes = classify_colors();
        let classes = classify_syntax();
        let rows = syntax_rows(&dark());
        for (label, _) in classes.text_tokens {
            assert!(
                rows.iter().any(|(token, _, _, _)| *token == label),
                "{label} is a syntax ink but no code-ground row measures it"
            );
        }
        for (label, _) in classes.grounds {
            assert!(
                rows.iter().any(|(_, ground, _, _)| *ground == label),
                "{label} is a declared code ground but no row is drawn on it"
            );
        }
        for &(token, ground, _, _) in &rows {
            assert!(
                classes.text_tokens.iter().any(|(label, _)| *label == token),
                "row names the syntax colour {token}, which is not a classified ink"
            );
            assert!(
                classes.grounds.iter().any(|(label, _)| *label == ground)
                    || palette_classes
                        .grounds
                        .iter()
                        .any(|(label, _)| *label == ground),
                "row is drawn on {ground}, which is not a classified ground"
            );
        }
        assert_eq!(
            rows.len(),
            SYNTAX_ROW_COUNT,
            "a row was added to or removed from the syntax matrix: \
             {} rows, expected {SYNTAX_ROW_COUNT}. (token, ground) rows present: {:?}",
            rows.len(),
            rows.iter().map(|(t, g, _, _)| (*t, *g)).collect::<Vec<_>>()
        );
    }

    /// FOUND-06 / D-18 / D-20: the §2.3 table is complete, exact and in
    /// ascending order.
    ///
    /// The array is compared whole rather than iterated, so a dropped rung,
    /// an appended rung and a "close enough" value all fail here: `P8 = 20`
    /// is the plausible-but-wrong edit this test exists to catch.
    #[test]
    fn the_spacing_scale_is_the_design_table() {
        let rungs = [
            space::P2,
            space::P4,
            space::P6,
            space::P8,
            space::P10,
            space::P12,
            space::P14,
            space::P16,
            space::P20,
            space::P24,
            space::P32,
            space::P40,
            space::P48,
        ];
        assert_eq!(
            rungs,
            [
                2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 20.0, 24.0, 32.0, 40.0, 48.0
            ],
            "the spacing scale drifted from docs/ui-design.md §2.3"
        );
        assert!(
            rungs.windows(2).all(|pair| pair[0] < pair[1]),
            "the spacing scale must stay in strictly ascending order: {rungs:?}"
        );

        assert_eq!(radius::LARGE, 16, "§2.3's large-container radius is 16");
        assert_eq!(radius::SHEET, 20, "§2.3's bottom-sheet radius is 20");
        assert_eq!(
            size::PHONE_BUTTON,
            48.0,
            "§2.3's phone primary button is 48 px tall"
        );
    }

    /// Presence colours must be distinguishable from the agent's accent.
    #[test]
    fn presence_never_collides_with_the_agent() {
        for index in 0..PRESENCE.len() {
            let (chip, cursor) = presence(index);
            assert_ne!(chip, dark().accent);
            assert_ne!(cursor, dark().accent);
        }
    }

    /// Settings written before the artboard palettes merged still load.
    #[test]
    fn legacy_theme_names_still_deserialize() {
        let artboard: ThemeChoice = serde_json::from_str("\"artboard\"").expect("artboard");
        assert_eq!(artboard, ThemeChoice::Light);
        let artboard_dark: ThemeChoice =
            serde_json::from_str("\"artboard_dark\"").expect("artboard_dark");
        assert_eq!(artboard_dark, ThemeChoice::Dark);
    }

    /// §2.2's ladder is one ratio table over a single body size (D-05/D-06).
    #[test]
    fn role_sizes_follow_the_design_ratios() {
        let scale = TypeScale::new(13.0);
        for (role, expected) in [
            (Role::Label, 11.0),
            (Role::Meta, 11.0),
            (Role::Code, 12.0),
            (Role::Body, 13.0),
            (Role::Wordmark, 16.0),
            (Role::DialogTitle, 18.0),
            (Role::PageTitle, 20.0),
            (Role::Hero, 24.0),
        ] {
            let size = scale.text(Weight::Regular, role).font_id().size;
            assert!(
                (size - expected).abs() < 0.001,
                "{role:?} resolved {size} at base 13, expected {expected}"
            );
        }
        assert!(
            (scale.text(Weight::Regular, Role::Body).font_id().size - 13.0).abs() < 0.001,
            "the body role at the default base is the body size"
        );
    }

    /// A small preference must not produce a sub-pixel font, and the largest
    /// role must stay inside the bar it is drawn in.
    #[test]
    fn a_role_never_resolves_below_nine_points() {
        for base in [11.0, 13.0, 16.0] {
            let scale = TypeScale::new(base);
            for role in Role::ALL {
                let size = scale.text(Weight::Regular, role).font_id().size;
                assert!(size >= 9.0, "{role:?} resolved {size} at base {base}");
            }
        }
        let hero = TypeScale::new(16.0)
            .text(Weight::Regular, Role::Hero)
            .font_id()
            .size;
        assert!(hero <= 30.0, "hero resolved {hero} at base 16");
    }

    /// Line height and letter spacing are properties of the role (D-08).
    #[test]
    fn line_heights_and_letter_spacing_come_from_the_role() {
        let scale = TypeScale::new(13.0);
        for role in Role::ALL {
            let text = scale.text(Weight::Regular, role);
            let size = text.font_id().size;
            let ratio = if role == Role::Code { 1.7 } else { 1.6 };
            assert!(
                (text.line_height() - size * ratio).abs() <= 0.5,
                "{role:?} line height {} is not {ratio} x {size}",
                text.line_height()
            );
            let spacing = if role == Role::Label { 1.0 } else { 0.0 };
            assert!(
                (text.letter_spacing() - spacing).abs() < 0.001,
                "{role:?} letter spacing is {}, expected {spacing}",
                text.letter_spacing()
            );
        }
    }

    /// A zero-length label is a legal call site and keeps its resolved font.
    #[test]
    fn rich_text_keeps_the_resolved_font() {
        let text = TypeScale::new(13.0).text(Weight::Medium, Role::Label);
        let expected = egui::RichText::new("")
            .font(text.font_id())
            .line_height(Some(text.line_height()))
            .extra_letter_spacing(text.letter_spacing());
        let rich = text.rich("");
        assert_eq!(rich.text(), "");
        assert_eq!(rich, expected, "the resolved font, line height and spacing");
    }

    /// A bold run fits a fixed-height chrome row, and it is really a bold face.
    ///
    /// JetBrains Mono's four faces share their vertical metrics (ascent 1020,
    /// descent -300, line gap 0 per 1000 units), so a line height cannot tell
    /// the weights apart — the atlas footprint can. Equal footprints mean one
    /// family is serving both weights, which is the Pitfall 1 regression.
    #[test]
    fn a_bold_run_fits_a_fixed_height_row() {
        let mut fonts = egui::epaint::text::Fonts::new(
            egui::epaint::text::TextOptions::default(),
            font_definitions(),
        );
        let scale = TypeScale::new(13.0);
        let mut footprints = Vec::new();
        for weight in [Weight::Regular, Weight::Bold] {
            let font_id = scale.text(weight, Role::Body).font_id();
            let galley = fonts.with_pixels_per_point(1.0).layout_no_wrap(
                "smutje".to_owned(),
                font_id,
                Color32::WHITE,
            );
            let height = galley.size().y;
            assert!(
                height <= size::STATUS_BAR,
                "{weight:?} run is {height} high in a {} px bar",
                size::STATUS_BAR
            );
            footprints.push(galley.rows[0].glyphs[0].uv_rect);
        }
        assert_ne!(
            footprints[1], footprints[0],
            "both weights rasterised from the same face; one family is serving every weight"
        );
    }

    /// The clamp's ceiling has a measured budget, not a guess: at base 16 the
    /// wordmark and the hero still fit the 48 px top bar.
    #[test]
    fn role_sizes_fit_the_chrome() {
        let scale = TypeScale::new(16.0);
        for role in [Role::Wordmark, Role::Hero] {
            let height = scale.text(Weight::Bold, role).line_height();
            assert!(
                height <= size::TOP_BAR,
                "{role:?} line height {height} does not fit the {} px top bar",
                size::TOP_BAR
            );
        }
    }

    /// `apply` publishes the scale it resolved, clamped to the 11–16 ladder.
    #[test]
    fn apply_clamps_the_preference_to_the_ladder() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 900.0),
                )),
                ..Default::default()
            },
            |_| {},
        );
        output.textures_delta.clear();
        assert!(
            (type_scale(&ctx).base() - 13.0).abs() < 0.001,
            "an unapplied context falls back to the default base"
        );
        apply(&ctx, ThemeChoice::Dark, 20.0, AccentSwatch::Rust);
        assert!(
            (type_scale(&ctx).base() - 16.0).abs() < 0.001,
            "the preference was not clamped to 16"
        );
        apply(&ctx, ThemeChoice::Dark, 4.0, AccentSwatch::Rust);
        assert!(
            (type_scale(&ctx).base() - 11.0).abs() < 0.001,
            "the preference was not floored at 11"
        );
    }

    /// D-07: the phone step is +1 below 600 px and nothing at or above it,
    /// and re-applying at the new width lands in the same frame.
    #[test]
    fn phone_width_flips_at_600() {
        let ctx = egui::Context::default();
        for (width, expected_phone) in [(599.0, true), (601.0, false)] {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 844.0),
                    )),
                    ..Default::default()
                },
                |_| {},
            );
            output.textures_delta.clear();
            assert_eq!(is_phone_width(&ctx), expected_phone, "width {width}");
            apply(&ctx, ThemeChoice::Dark, 13.0, AccentSwatch::Rust);
            let base = type_scale(&ctx).base();
            let expected_base = if expected_phone { 14.0 } else { 13.0 };
            assert!(
                (base - expected_base).abs() < 0.001,
                "width {width}: base {base}, expected {expected_base}"
            );
        }
    }

    /// §2.3 / SESSION-09: the touch floor is a phone step, and only a phone
    /// step.
    ///
    /// One site raises every stock widget at 390 px; 1440 keeps the shipped
    /// 24 px, so desktop density cannot regress (T-04-26). Both halves in one
    /// test: an unconditional floor would pass the phone half alone.
    #[test]
    fn the_touch_floor_is_a_phone_step() {
        for (width, expected) in [(390.0, size::TOUCH_TARGET), (1440.0, space::P24)] {
            let ctx = egui::Context::default();
            // One priming pass: `is_phone_width` reads `viewport_rect()`, which
            // only settles after a pass has run (the harness primes the same
            // way).
            let mut priming = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 844.0),
                    )),
                    ..Default::default()
                },
                |_| {},
            );
            priming.textures_delta.clear();
            apply(&ctx, ThemeChoice::Dark, 13.0, AccentSwatch::Rust);
            let y = ctx.style_of(egui::Theme::Dark).spacing.interact_size.y;
            assert!(
                (y - expected).abs() < 0.001,
                "width {width}: interact_size.y is {y}, expected {expected}"
            );
        }
    }

    /// `colors` resolves the swatch `apply` installed, and falls back to the
    /// default swatch before the first apply (Pitfall 7).
    #[test]
    fn colors_follow_the_applied_swatch() {
        let ctx = egui::Context::default();
        assert_eq!(accent(&ctx), AccentSwatch::Rust, "pre-apply default");
        for swatch in AccentSwatch::ALL {
            apply(&ctx, ThemeChoice::Dark, 13.0, swatch);
            assert_eq!(accent(&ctx), swatch);
            assert_eq!(
                colors(&ctx).accent,
                dark().with_accent(swatch, true).accent,
                "{swatch:?} did not recolour the dark palette in the same frame"
            );
        }
    }

    /// Every `Colors` field, paired with its name, so a new field breaks the
    /// byte-identity assertions here instead of drifting past them.
    fn color_fields(colors: &Colors) -> [(&'static str, Color32); 28] {
        [
            ("bg_app", colors.bg_app),
            ("bg_panel", colors.bg_panel),
            ("bg_raised", colors.bg_raised),
            ("bg_terminal", colors.bg_terminal),
            ("bg_muted", colors.bg_muted),
            ("border", colors.border),
            ("border_strong", colors.border_strong),
            ("text", colors.text),
            ("text_muted", colors.text_muted),
            ("text_faint", colors.text_faint),
            ("accent", colors.accent),
            ("accent_tint", colors.accent_tint),
            ("accent_tint_text", colors.accent_tint_text),
            ("accent_on", colors.accent_on),
            ("success", colors.success),
            ("success_bg", colors.success_bg),
            ("success_fg", colors.success_fg),
            ("success_button_bg", colors.success_button_bg),
            ("success_button_fg", colors.success_button_fg),
            ("danger", colors.danger),
            ("danger_bg", colors.danger_bg),
            ("danger_fg", colors.danger_fg),
            ("danger_border", colors.danger_border),
            ("warning", colors.warning),
            ("info", colors.info),
            ("info_bg", colors.info_bg),
            ("user_bubble", colors.user_bubble),
            ("user_bar", colors.user_bar),
        ]
    }

    /// D-01/D-02: exactly three named swatches, Rust is the default, and each
    /// carries a distinct label with a one-line description for the settings
    /// form.
    #[test]
    fn the_swatch_table_has_three_entries_with_rust_as_default() {
        assert_eq!(AccentSwatch::ALL.len(), 3);
        assert_eq!(AccentSwatch::default(), AccentSwatch::Rust);
        let labels: Vec<&str> = AccentSwatch::ALL.iter().map(|s| s.label()).collect();
        for (index, label) in labels.iter().enumerate() {
            assert!(!label.is_empty());
            assert!(
                !labels[..index].contains(label),
                "duplicate swatch label {label}"
            );
        }
        for swatch in AccentSwatch::ALL {
            assert!(!swatch.description().is_empty());
            assert!(
                !swatch.description().contains('\n'),
                "{swatch:?} description must be one line"
            );
        }
    }

    /// The measured swatch table (D-02), verbatim: accent, accent_tint,
    /// accent_tint_text and accent_on per swatch per theme.
    #[test]
    fn the_swatches_are_the_measured_hexes() {
        let rgb = Color32::from_rgb;
        let cases: [(AccentSwatch, bool, [Color32; 4]); 6] = [
            (
                AccentSwatch::Rust,
                true,
                [
                    rgb(0xe0, 0x6a, 0x34),
                    rgb(0x22, 0x17, 0x0f),
                    rgb(0xe3, 0xc3, 0xb3),
                    rgb(0x0b, 0x12, 0x22),
                ],
            ),
            (
                AccentSwatch::Rust,
                false,
                [
                    rgb(0xb7, 0x41, 0x0e),
                    rgb(0xfb, 0xed, 0xe4),
                    rgb(0x8a, 0x3a, 0x17),
                    Color32::WHITE,
                ],
            ),
            (
                AccentSwatch::Ember,
                true,
                [
                    rgb(0xf0, 0x8a, 0x4b),
                    rgb(0x2a, 0x1a, 0x10),
                    rgb(0xf3, 0xc9, 0xb0),
                    rgb(0x0b, 0x12, 0x22),
                ],
            ),
            (
                AccentSwatch::Ember,
                false,
                [
                    rgb(0xa8, 0x44, 0x18),
                    rgb(0xfb, 0xee, 0xe2),
                    rgb(0x7a, 0x30, 0x10),
                    Color32::WHITE,
                ],
            ),
            (
                AccentSwatch::Clay,
                true,
                [
                    rgb(0xd9, 0x6a, 0x38),
                    rgb(0x2a, 0x16, 0x0c),
                    rgb(0xf0, 0xc4, 0xad),
                    rgb(0x0b, 0x12, 0x22),
                ],
            ),
            (
                AccentSwatch::Clay,
                false,
                [
                    rgb(0x9c, 0x44, 0x18),
                    rgb(0xfa, 0xed, 0xe0),
                    rgb(0x76, 0x2f, 0x0d),
                    Color32::WHITE,
                ],
            ),
        ];
        for (swatch, dark_flag, [accent, tint, tint_text, on]) in cases {
            let base = if dark_flag { dark() } else { light() };
            let palette = base.with_accent(swatch, dark_flag);
            assert_eq!(
                (
                    palette.accent,
                    palette.accent_tint,
                    palette.accent_tint_text,
                    palette.accent_on
                ),
                (accent, tint, tint_text, on),
                "{swatch:?} (dark={dark_flag}) is not the measured row"
            );
        }
    }

    /// `with_accent` recolours exactly the four accent fields (D-01/D-03).
    #[test]
    fn with_accent_keeps_the_grounds() {
        for swatch in AccentSwatch::ALL {
            for (base, dark_flag) in [(dark(), true), (light(), false)] {
                let patched = base.with_accent(swatch, dark_flag);
                for ((name, before), (_, after)) in
                    color_fields(&base).into_iter().zip(color_fields(&patched))
                {
                    match name {
                        "accent" | "accent_tint" | "accent_tint_text" | "accent_on" => {}
                        _ => assert_eq!(
                            before, after,
                            "{swatch:?} (dark={dark_flag}) changed non-accent field {name}"
                        ),
                    }
                }
            }
        }
    }

    /// Rust is the accent the design started from: recolouring to it is the
    /// identity on both palettes, including `accent_on` (D-02/D-03).
    #[test]
    fn with_accent_of_rust_is_field_identical_to_the_palettes() {
        for ((name, rust), (_, plain)) in
            color_fields(&dark().with_accent(AccentSwatch::Rust, true))
                .into_iter()
                .zip(color_fields(&dark()))
        {
            assert_eq!(rust, plain, "dark field {name} diverges from Rust");
        }
        for ((name, rust), (_, plain)) in
            color_fields(&light().with_accent(AccentSwatch::Rust, false))
                .into_iter()
                .zip(color_fields(&light()))
        {
            assert_eq!(rust, plain, "light field {name} diverges from Rust");
        }
    }

    /// Recolouring never touches `bg_app`, so the palettes stay distinguishable.
    #[test]
    fn is_dark_still_distinguishes_every_swatch() {
        for swatch in AccentSwatch::ALL {
            assert!(
                is_dark(&dark().with_accent(swatch, true)),
                "{swatch:?} on dark"
            );
            assert!(
                !is_dark(&light().with_accent(swatch, false)),
                "{swatch:?} on light"
            );
        }
    }

    /// D-16's floor for every swatch on every text ground, both themes.
    #[test]
    fn every_swatch_clears_4_5_on_every_ground() {
        for swatch in AccentSwatch::ALL {
            for (base, dark_flag, theme_name) in [(dark(), true, "dark"), (light(), false, "light")]
            {
                let palette = base.with_accent(swatch, dark_flag);
                for (ground_name, ground) in [
                    ("bg_app", palette.bg_app),
                    ("bg_panel", palette.bg_panel),
                    ("bg_raised", palette.bg_raised),
                    ("bg_terminal", palette.bg_terminal),
                ] {
                    let ratio = contrast(palette.accent, ground);
                    assert!(
                        ratio >= 4.5,
                        "{theme_name}/{swatch:?} accent on {ground_name}: \
                         contrast {ratio:.2} is below 4.5:1"
                    );
                }
            }
        }
    }

    /// D-03: `accent_tint_text` clears the floor on its `accent_tint`.
    #[test]
    fn every_tint_pair_clears_4_5() {
        for swatch in AccentSwatch::ALL {
            for (base, dark_flag, theme_name) in [(dark(), true, "dark"), (light(), false, "light")]
            {
                let palette = base.with_accent(swatch, dark_flag);
                let ratio = contrast(palette.accent_tint_text, palette.accent_tint);
                assert!(
                    ratio >= 4.5,
                    "{theme_name}/{swatch:?} tint text on tint: \
                     contrast {ratio:.2} is below 4.5:1"
                );
            }
        }
    }

    /// D-03's rule: `accent_on` is the higher-contrast of the theme's
    /// `bg_app` and white on the accent, and it clears the floor.
    #[test]
    fn accent_on_is_the_higher_contrast_ink() {
        for swatch in AccentSwatch::ALL {
            for (base, dark_flag, theme_name) in [(dark(), true, "dark"), (light(), false, "light")]
            {
                let palette = base.with_accent(swatch, dark_flag);
                let by_bg_app = contrast(base.bg_app, palette.accent);
                let by_white = contrast(Color32::WHITE, palette.accent);
                let expected = if by_bg_app >= by_white {
                    base.bg_app
                } else {
                    Color32::WHITE
                };
                assert_eq!(
                    palette.accent_on, expected,
                    "{theme_name}/{swatch:?} accent_on is not the higher-contrast ink \
                     (bg_app {by_bg_app:.2} vs white {by_white:.2})"
                );
                let ratio = contrast(palette.accent_on, palette.accent);
                assert!(
                    ratio >= 4.5,
                    "{theme_name}/{swatch:?} accent_on on accent: \
                     contrast {ratio:.2} is below 4.5:1"
                );
            }
        }
    }

    /// The code gutter clears the floor on every ground it is drawn on, and
    /// stays dimmer than a comment — the second half keeps a future "just
    /// reuse the comment colour" shortcut from flattening the hierarchy.
    #[test]
    fn the_gutter_is_the_dimmest_syntax_colour() {
        for (theme_name, colors, syntax) in [
            ("dark", dark(), dark_syntax()),
            ("light", light(), light_syntax()),
        ] {
            for (ground_name, ground) in [
                ("bg_terminal", colors.bg_terminal),
                ("bg_raised", colors.bg_raised),
                ("current_line", syntax.current_line),
            ] {
                let ratio = contrast(syntax.line_number, ground);
                assert!(
                    ratio >= 4.5,
                    "{theme_name}: line_number on {ground_name}: \
                     contrast {ratio:.2} is below 4.5:1"
                );
            }
            assert!(
                luminance(syntax.line_number) < luminance(syntax.comment),
                "{theme_name}: the gutter is not dimmer than a comment"
            );
        }
    }

    /// §2.3's two terminal heights: 168 on the session, 230 on the editor, and
    /// the pair is distinct. The distinctness line is the one that catches a
    /// collapsed `terminal_height` returning one constant for both roles.
    #[test]
    fn the_terminal_defaults_are_the_designs() {
        assert!((terminal_height(TerminalRole::Session) - 168.0).abs() < 0.001);
        assert!((terminal_height(TerminalRole::Editor) - 230.0).abs() < 0.001);
        assert!(
            (size::TERMINAL_SESSION - size::TERMINAL_EDITOR).abs() > 0.001,
            "the two roles must not share one terminal height"
        );
    }

    /// The lifted table is a real mapping, not a single colour wearing ten
    /// names: two distinct kinds resolve to two distinct colours in each theme.
    #[test]
    fn syntax_color_separates_two_kinds_in_both_themes() {
        for (theme_name, colors) in [("dark", dark()), ("light", light())] {
            let keyword = syntax_color(HighlightKind::Keyword, &colors);
            let string = syntax_color(HighlightKind::String, &colors);
            assert_ne!(
                keyword, string,
                "{theme_name}: a keyword and a string must not share one colour \
                 (keyword {keyword:?}, string {string:?})"
            );
        }
    }
}
