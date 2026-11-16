# Phase 1: Typography and design tokens - Pattern Map

**Mapped:** 2026-11-16
**Files analyzed:** 40 (6 created, 34 modified)
**Analogs found:** 37 / 40 (3 partial/none, listed at the bottom)

Every analog named below is a git-tracked source file (verified with
`git ls-files`). No path here points into `target/`, `bins/client/dist/`, or any
mbx cache mirror. All Cargo commands in this repo go through `mbx`; every file
starts with `// SPDX-License-Identifier: AGPL-3.0-or-later`.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|
| `bins/client/src/theme.rs` | module (tokens + theme apply) | config / transform (pure fns + one `set_*` side effect) | itself (existing 595-line file) | exact (self) |
| `bins/client/src/theme/fonts.rs` **(new)** | utility module | one-shot init + static asset load | `theme.rs:400-416` (`install_fonts`), `main.rs:30-34` (`include_bytes!`) | role-match |
| `assets/fonts/JetBrainsMonoNL-{Regular,Medium,Bold,Italic}.ttf`, `assets/fonts/OFL.txt` **(new)** | asset | static bytes | `assets/branding/*` (committed, compiled in) | exact (asset precedent) |
| `bins/client/src/ui/gallery.rs` | component + frame-test harness | render + test | itself (`gallery.rs:404-449`) | exact (self) |
| `bins/client/src/ui/primitives.rs` | component / shared vocabulary | render + luma transform | itself (`on_fill` 152-163, `section_label` 165-174) | exact (self) |
| `bins/client/src/ui/{composer,executor_option,message,mode_toggle,permission_prompt,shell_block,task_card,tool_line,top_bar}.rs` | component | render | `ui/primitives.rs`, `ui/executor_option.rs` | role-match |
| `bins/client/src/ui/{jj_log_item,progress_steps,sidebar,status_bar,tabs,thinking_block,todo_list,tool_card}.rs` | component | render | same | role-match |
| `bins/client/src/ui/mod.rs` | module root | — | itself + `theme.rs` test module (container for the new source-scan test) | partial (no scan analog) |
| `bins/client/src/app.rs` | app shell | lifecycle + request-response | itself (`new` 131-217, `apply_theme` 232-242, `ui` 635-659) | exact (self) |
| `bins/client/src/state.rs` | model (persistence) | serialization | itself (`Persisted` 24-84) | exact (self) |
| `bins/client/src/main.rs` | entry point | startup | itself (wasm `main` 88-119) | exact (self) |
| `bins/client/src/platform.rs` | platform shim | cfg-split glue | itself (`take_login_code` 147-190) | role-match |
| `bins/client/src/ui_terminal.rs` | renderer (allowed exception) | grid render / VT100 | itself (`cell_colors` 558-586) | exact (self) |
| `bins/client/src/components.rs` | legacy vocabulary (Phase 2) | render | itself (`section`/`hint` 18-34) | rename-only |
| `bins/client/src/{ui_main,ui_session,ui_login,ui_context,ui_editor,ui_settings,ui_executor}.rs` | screen | render | n/a — token call-site edits only | rename-only |
| `bins/client/Cargo.toml` | config | — | itself (`web-sys` features 44-50) | exact (self) |
| `bins/client/index.html` | config (DOM shell) | — | itself (`#boot` 44-64, canvas 65-74) | read-only reference |
| `docs/ui-design.md`, `docs/decisions.md` | docs | — | existing 2026-11-11 entries | exact |

**Crate shape constraint (applies to every test below):** `bins/client/Cargo.toml:14-16`
declares only `[[bin]]` — there is no `lib`, no `tests/` directory. Every test,
including the two source-scan tests, must be an inline `#[cfg(test)] mod tests`
inside the crate. Precedent: `theme.rs:514-595`, `ui/primitives.rs:273-321`,
`ui/gallery.rs:404-449`.

---

## Pattern Assignments

### `bins/client/src/theme.rs` (module, config/transform) — the phase's main file

**Analog:** itself (595 lines, fully read).

**File header pattern** (lines 1-16) — keep the `//!` block and update the
"until that font ships" claim:
```rust
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Visual language for the client.
//! ...
use egui::{Color32, FontFamily, FontId, Stroke, TextStyle, Theme, ThemePreference, Visuals, vec2};
use serde::{Deserialize, Serialize};
```

#### Spacing / radius / size module shape (lines 24-65) — extend, do not restyle

```rust
pub mod space {
    /// Hairline gap, e.g. between a chip and its label.
    pub const XXS: f32 = 2.0;
    ...
    pub const XL: f32 = 24.0;
}

/// Corner radii from `docs/ui-design.md` §2.3.
pub mod radius {
    /// Small chips and inline buttons.
    pub const CHIP: u8 = 4;
    /// Dialogs and phone cards.
    pub const DIALOG: u8 = 12;
}

/// Fixed chrome sizes from `docs/ui-design.md` §2.3.
pub mod size {
    pub const TOP_BAR: f32 = 48.0;
    pub const EMPHASIS_STROKE: f32 = 2.0;
}
```
Copy the *style* exactly for the thirteen new rungs: `pub const P2: f32 = 2.0;`
… `P48 = 48.0`, one `///` line per rung naming its use, `radius::{LARGE, SHEET}`
as `u8`, `size::PHONE_BUTTON` as `f32`. Delete the six semantic names in the
same edit so `mbx build` enumerates every call site (D-18).

#### Margin helpers (lines 67-88) — unchanged, they are helpers not rungs

```rust
#[must_use]
pub const fn margin(points: f32) -> egui::Margin {
    egui::Margin::same(points as i8)
}

#[must_use]
pub const fn margin_xy(x: f32, y: f32) -> egui::Margin {
    egui::Margin::symmetric(x as i8, y as i8)
}

#[must_use]
pub const fn margin_ltrb(left: f32, top: f32, right: f32, bottom: f32) -> egui::Margin { ... }
```

#### The closed-table enum pattern — use it for `Role`, `Weight`, `AccentSwatch`

This crate's idiom for "a closed set of choices, each mapping to a value", is
`ThemeChoice` (lines 95-139):

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeChoice {
    /// Galley Night: navy grounds, cream ink, rust accent.
    #[default]
    #[serde(alias = "artboard_dark")]
    Dark,
    ...
}

impl ThemeChoice {
    #[must_use]
    pub const fn label(self) -> &'static str { match self { Self::Dark => "Dark", ... } }

    #[must_use]
    pub const fn preference(self) -> ThemePreference { ... }
}
```
and `StatusTone::color` (`ui/primitives.rs:30-42`) / `ExecutorState`'s
`word`/`tone`/`selectable` (`ui/executor_option.rs:23-49`) for the const-fn
match-arms-over-tokens shape. `AccentSwatch::ALL` follows `AgentMode::all()`
(`ui/mode_toggle.rs:31-35`) and the `PRESENCE: [Color32; 6]` array style
(`theme.rs:239-258`).

#### `Colors` struct (lines 148-210) — the contract the contrast test enumerates

```rust
/// Resolved palette for the active theme.
///
/// Every field is a token from `docs/ui-design.md` §2.1 (dark) and §2.4 (light).
#[derive(Debug, Clone, Copy)]
pub struct Colors {
    /// Window background, editor background, main chat area.
    pub bg_app: Color32,
    ...
    /// Text on accent-filled buttons.
    pub accent_on: Color32,
}
```
Do **not** add fields for the accent swatches or the task marker (D-13); the
only shape change here is `impl Colors { pub const fn with_accent(self, swatch, is_dark) -> Self }`
plus `AccentSwatch` beside `ThemeChoice`.

#### Palette construction (lines 296-398) — `const fn`, one field per token

```rust
/// Galley Night: the default dark palette.
#[must_use]
pub const fn dark() -> Colors {
    Colors {
        bg_app: Color32::from_rgb(0x0b, 0x12, 0x22),
        ...
        accent: Color32::from_rgb(0xe0, 0x6a, 0x34),
        accent_tint: Color32::from_rgb(0x22, 0x17, 0x0f),
        accent_tint_text: Color32::from_rgb(0xe3, 0xc3, 0xb3),
        accent_on: Color32::from_rgb(0x0b, 0x12, 0x22),
    }
}
```
`light()` (337-368) uses the brand consts (`BRAND_CREAM` 144, `BRAND_NAVY` 142,
`BRAND_RUST` 146). `with_accent` must stay `const fn`-compatible in spirit and
must not touch `bg_app` — `is_dark` (282-284) identifies the palette by that
field:
```rust
#[must_use]
pub fn is_dark(colors: &Colors) -> bool {
    colors.bg_app == dark().bg_app
}
```
Correct the gutter hex in `dark_syntax()` (380: `line_number`) and
`light_syntax()` (395) — measured failures, Research §Contrast, Pitfall 9.

#### The context-backed lookup (lines 267-294) — where the accent swatch rides

```rust
/// Returns the palette for the active egui theme.
#[must_use]
pub fn colors(ctx: &egui::Context) -> Colors {
    match ctx.theme() {
        Theme::Dark => dark(),
        Theme::Light => light(),
    }
}

/// Returns the syntax palette matching a resolved palette.
#[must_use]
pub fn syntax_for(colors: &Colors) -> Syntax {
    if is_dark(colors) { dark_syntax() } else { light_syntax() }
}
```
`colors(ctx)` grows the `ctx.data_mut(get_temp)` read (Research Pattern 3); its
25 call sites do not change. `syntax_for` is the new call in
`ui/task_card.rs` (D-13).

#### `apply` (lines 418-464) — the one place the preference enters egui

```rust
/// Applies theme choice, palette, and type scale.
pub fn apply(ctx: &egui::Context, choice: ThemeChoice, font_size: f32) {
    let font_size = font_size.clamp(10.0, 22.0);
    ctx.set_theme(choice.preference());

    let mut dark_visuals = Visuals::dark();
    style_visuals(&mut dark_visuals, &dark(), true);
    ctx.set_visuals_of(Theme::Dark, dark_visuals);
    ...

    ctx.all_styles_mut(|style| {
        style.text_styles = [ (TextStyle::Heading, FontId::new(font_size + 5.0, ..)), ... ].into();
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
```
Three edits live here: the clamp becomes the 11–16 ladder (D-07), the
`all_styles_mut` closure's `space::` names become numeric, and the new
`insert_temp(accent)` write happens next to `set_theme`. The five `TextStyle`s
(431-454) are the *only* place a literal size survives — they feed egui's own
widgets; role sizes come from `TypeScale`. `style_visuals` (466-512) is
unchanged except the accent it reads now already contains the swatch.

`TypeScale` / `Role` / `Weight` / `Text` belong in this module (or in
`theme/fonts.rs` only if `theme.rs` crosses ~800 lines); the recommended shape
is Research Pattern 2 — `TypeScale::text(Weight, Role) -> Text`,
`Text::rich(...) -> RichText`, `Text::font_id() -> FontId`. Do not return a
`RichText` with the text pre-set (Pitfall 12).

#### Test module shape (lines 514-595) — the test the phase grows

```rust
#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG relative luminance.
    fn luminance(color: Color32) -> f32 {
        let channel = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_tokens_meet_contrast_floor() {
        for palette in [dark(), light()] {
            let pairs = [ ("text on app", palette.text, palette.bg_app), ... ];
            for (what, fg, bg) in pairs {
                let ratio = contrast(fg, bg);
                assert!(ratio >= 4.5, "{what}: contrast {ratio:.2} is below 4.5:1");
            }
        }
    }

    #[test]
    fn legacy_theme_names_still_deserialize() {
        let artboard: ThemeChoice = serde_json::from_str("\"artboard\"").expect("artboard");
        assert_eq!(artboard, ThemeChoice::Light);
    }
}
```
Grow `text_tokens_meet_contrast_floor` (D-15/D-16/D-17: declared-grounds rows +
completeness + `for swatch in AccentSwatch::ALL` loop) — do **not** add a second
contrast helper (Research "Don't Hand-Roll"); the same helper is duplicated in
`ui/primitives.rs:307-321`, leave that one alone.

---

### `bins/client/src/theme/fonts.rs` (new utility module, one-shot init)

**Analog:** `theme.rs:400-416` + `main.rs:30-34`.

**Today's `install_fonts`** (theme.rs:400-416) — the whole function being
replaced, with the comment that becomes false:
```rust
/// Installs a monospace-first font stack.
///
/// The design document asks for bundled JetBrains Mono; until that font (and
/// its licence) ships in the repository, egui's built-in Hack carries the same
/// dense terminal feel in both families without extra files.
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
```

**The compiled-in asset pattern** (`main.rs:30-34`) — same `include_bytes!`
shape, same "no runtime asset directory" rationale, `cfg`-gated when native-only:
```rust
/// The Smutje avatar on its navy tile, embedded so the binary needs no asset
/// directory at runtime. ...
#[cfg(not(target_arch = "wasm32"))]
const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/branding/smutje-app-icon-256.png");
```
Four faces at `include_bytes!("../../../../assets/fonts/JetBrainsMonoNL-Regular.ttf")` etc. — from `bins/client/src/theme/fonts.rs` the depth is four `..` (one deeper than `main.rs`, which sits at `bins/client/src/main.rs`). Three `..` is the invariant for `bins/client/src/**`, not for `bins/client/src/theme/**`.

Two API facts the implementation must not re-derive: `FontDefinitions::default()`
keeps Hack/Ubuntu-Light/egui-icons (keep it), and each `FontFamily::Name` family
must repeat the **full** fallback tail (Pitfall 2). The module also owns the
shared glyph fixture constant (D-21) — one `pub const` consumed by the native
test, the wasm probe and the gallery header.

Split rule (discretion item): move to `theme/fonts.rs` only if `theme.rs` passes
~800 lines; both layouts are legal (`theme.rs` + `theme/fonts.rs` coexist), and
`theme.rs` re-exports so no call site changes.

---

### `bins/client/src/ui/gallery.rs` (component + frame-test harness)

**Analog:** itself (450 lines, fully read).

**Header + component list** (lines 1-31) — the `use crate::theme::{self, Colors, space};`
line is where a new `Role`/`Weight` import lands:
```rust
use crate::theme::{self, Colors, space};
```

**`show` + the header, where the probe line goes** (lines 47-63):
```rust
impl Gallery {
    /// Draws the gallery.
    pub fn show(&mut self, ui: &mut Ui, colors: &Colors) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Component gallery");
            ui.label(
                RichText::new("Fixtures for every component in docs/ui-design.md §3.")
                    .small()
                    .color(colors.text_muted),
            );
            ui.add_space(space::LG);
            self.palette(ui, colors);
            ...
```
The probe line reads `ui.ctx().data_mut(get_temp)` here (Research Q7) — no new
`Gallery` field, no constructor change.

**The palette group: insertion point for the accent swatch row** (lines 65-98):
```rust
fn palette(&mut self, ui: &mut Ui, colors: &Colors) {
    group(ui, "Palette", colors, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (name, color) in [ ("app", colors.bg_app), ..., ("accent", colors.accent) ] {
                swatch(ui, name, color, colors);
            }
        });
        ...
```
**The swatch painter** (lines 390-402) — the exact component to reuse for the
three accent swatches (it already takes a `Color32` and paints radius + border,
so a clickable variant is a `ui.allocate_exact_size(..., Sense::click())` away):
```rust
fn swatch(ui: &mut Ui, name: &str, color: egui::Color32, colors: &Colors) {
    ui.vertical(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(56.0, 28.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, theme::radius::CHIP, color);
        ui.painter().rect_stroke(rect, theme::radius::CHIP,
            egui::Stroke::new(1.0, colors.border), egui::StrokeKind::Inside);
        ui.label(RichText::new(name).small().color(colors.text_muted));
    });
}
```

**The frame test to extend** (lines 404-449) — construct a `Context`, run two
frames, **clear `textures_delta`** (epaint panics otherwise), then assert:
```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn lay_out(width: f32, height: f32, palette: &Colors) {
        let ctx = egui::Context::default();
        let mut gallery = Gallery::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO, egui::vec2(width, height))),
            ..Default::default()
        };
        for _ in 0..2 {
            let mut output = ctx.run_ui(input.clone(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| { gallery.show(ui, palette); });
            });
            output.textures_delta.clear();
        }
    }

    #[test]
    fn the_gallery_lays_out_in_both_themes() {
        for palette in [theme::dark(), theme::light()] { lay_out(1280.0, 900.0, &palette); }
    }

    #[test]
    fn the_gallery_lays_out_at_phone_width() { lay_out(390.0, 844.0, &theme::dark()); }
}
```
Add the 1440×900 case and light-at-390 (success criterion 5). Note
`ctx.run_ui` (0.37's API), `Gallery::default()`, and `&Colors` by reference —
keep all three.

---

### `bins/client/src/ui/primitives.rs` (shared vocabulary)

**Analog:** itself (322 lines, fully read).

**`section_label` — the canonical `.strong()` → role migration** (lines 165-174):
```rust
/// An uppercase section label, e.g. "PROJECTS" or "CONTEXT".
pub fn section_label(ui: &mut Ui, text: &str, colors: &Colors) {
    ui.label(
        RichText::new(text.to_uppercase())
            .small()
            .strong()
            .color(colors.text_muted),
    );
    ui.add_space(space::XXS);
}
```
becomes `Role::Label` + `Weight::Medium` + `letter_spacing 1.0` + `text_muted`
(§2.2 "section labels: 11 px, uppercase, letter-spacing 1 px"). This helper is
the one place to get the label shape right; every screen's own label helper
(`components.rs:19-28`) copies it and stays out of scope.

**Other patterns here:** `chip` (181-190) and `pill`/`keycap` (192-220) take
`RichText` + `theme::margin_xy(space::…, space::…)`; `card`/`accent_card`
(222-238) are the frame builders the gallery's `group` uses. The four
`.strong()` sites in this file are `section_label` (168), `chip` (188),
`diff_counts` `+N` (258) and `−N` (267) — the last two become
`Weight::Medium`/`Bold` labels.

**`on_fill` (152-163) — the named `Color32::WHITE` allowlist case (D-12):**
```rust
pub fn on_fill(fill: Color32) -> Color32 {
    let luma =
        0.299 * f32::from(fill.r()) + 0.587 * f32::from(fill.g()) + 0.114 * f32::from(fill.b());
    if luma > 150.0 { crate::theme::BRAND_NAVY } else { Color32::WHITE }
}
```
`Color32::WHITE` here is the one non-`from_rgb` literal the source scan must
allowlist by name (the research counts exactly one).

**Test module** (273-321) — `use super::*; use crate::theme;`, palette assertions
with `assert_eq!`, and a local `contrast` helper. Leave as-is; the swatch work
does not touch it.

---

### The remaining `ui/` components (16 `.strong()` sites across 10 files)

**Analog:** `ui/primitives.rs` above, plus each file's own shape. All follow
"data struct + `show(self, ui: &mut Ui, colors: &Colors)`", `#[must_use] pub
const fn` builders, `space::` for every gap.

**`ui/task_card.rs` — D-13, delete the orphan colour** (lines 12-13, 37-44):
```rust
/// Marker colour for subagent cards, matching the design's keyword violet.
const TASK_MARKER: egui::Color32 = egui::Color32::from_rgb(0xc7, 0x92, 0xea);
...
ui.label(RichText::new("◆").small().color(TASK_MARKER));
ui.label(RichText::new("Task").small().strong().color(TASK_MARKER));
```
Replace with `let marker = theme::syntax_for(colors).keyword;` at the top of
`show`, then use `marker` at both labels and `Weight::Bold` on "Task". The
module already imports `crate::theme::{Colors, space}` — widen to
`{self, Colors, space}`.

**`ui/mode_toggle.rs` — D-14, delete `ACTIVE_GROUND`** (lines 8-9, 62-100) —
the selected convention to copy is `ExecutorOption` (below):
```rust
const ACTIVE_GROUND: egui::Color32 = egui::Color32::from_rgb(0x2a, 0x1c, 0x17);
...
let button = egui::Button::new(RichText::new(mode.label()).small().strong().color(
        if active { colors.accent } else { colors.text_muted }))
    .fill(if active { active_ground(colors) } else { egui::Color32::TRANSPARENT })
    .stroke(Stroke::NONE)
    .corner_radius(radius::CHIP);
```
becomes `fill = accent_tint`, `stroke = Stroke::new(1.0, accent)`,
label colour `accent_tint_text`. Delete both `active_ground` (89-100) and its
test (112-116) in the same edit; the existing `the_active_ground_follows_the_theme`
test must not survive as a stale assertion.

**`ui/executor_option.rs` — the selected-state convention to copy verbatim**
(lines 82-107):
```rust
let stroke = if self.selected {
    Stroke::new(size::EMPHASIS_STROKE, colors.accent)
} else if selectable {
    Stroke::new(1.0, colors.border_strong)
} else {
    Stroke::new(1.0, colors.border)
};
let fill = if self.selected { colors.accent_tint } else { colors.bg_panel };
...
egui::Frame::new().fill(fill).stroke(stroke).corner_radius(radius::CARD)
    .inner_margin(theme::margin(space::MD))
```
Its one `.strong()` (line 111, the row name) is a `Weight::Medium` candidate.

**`ui/thinking_block.rs` — D-10, italic `text_faint` via the real italic family**
(lines 44-59):
```rust
pub fn show(self, ui: &mut Ui, colors: &Colors) {
    let summary = thinking_summary(self.seconds);
    egui::CollapsingHeader::new(RichText::new(summary).small().color(colors.text_faint))
        .id_salt("thinking")
        .default_open(self.default_open)
        .show(ui, |ui| {
            ui.add_space(space::XXS);
            ui.label(RichText::new(self.text).small().italics().color(colors.text_faint));
        });
}
```
`.italics()` (55) is a tessellator shear — use `Weight`/italic family from
`theme::text` instead (`FontFamily::Name("…-italic")`) and keep
`colors.text_faint`.

**`ui/top_bar.rs` — the wordmark is `Role::Wordmark` + `Weight::Bold`**
(lines 135-151):
```rust
fn wordmark(ui: &mut Ui, compact: bool, colors: &Colors) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        if !compact {
            ui.label(
                RichText::new("smutje").monospace().strong().size(16.0).color(colors.text),
            );
        }
        let (rect, _) = ui.allocate_exact_size(vec2(8.0, 16.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 0.0, colors.accent);
    });
}
```
`.size(16.0)` is the only `.size()` in `ui/` — it becomes `Role::Wordmark`, and
the 8×16 accent block cursor keeps its literal (it is a 2:1 shape, not text).

**Simple rename-only component files** (`space::XXS|XS|SM|MD|LG|XL` → numeric,
no role work forced by FOUND-03): `ui/{jj_log_item (1), progress_steps (2),
sidebar (8), status_bar (1), tabs (1), todo_list (1), tool_card (3)}.rs`.
`ui/{composer(2 strong), shell_block(2), permission_prompt(2), message(1),
tool_line(1)}.rs` take the `.strong()` → `Weight` change as well.

---

### `bins/client/src/app.rs` (app shell, lifecycle)

**Analog:** itself.

**Startup: fonts once, preference clamped, theme applied before the first frame**
(lines 131-147 and 206):
```rust
pub fn new(cc: &CreationContext<'_>) -> Self {
    let runtime_error = task::init().err();
    egui_extras::install_image_loaders(&cc.egui_ctx);
    theme::install_fonts(&cc.egui_ctx);
    ...
    persisted.font_size = persisted.font_size.clamp(10.0, 22.0);
    ...
    app.apply_theme(&cc.egui_ctx, true);   // line 206 — before the first frame (Pitfall 7)
```
Clamp becomes `11.0, 16.0` (D-07). `install_fonts` stays exactly here and is
never called from `apply` (Pitfall 11).

**`apply_theme`: the change key** (lines 232-242):
```rust
/// Applies the theme and font size if they changed.
pub fn apply_theme(&mut self, ctx: &Context, force: bool) {
    let key = (
        self.persisted.theme,
        (self.persisted.font_size.clamp(10.0, 22.0) * 10.0).round() as u32,
    );
    if force || self.applied_theme != Some(key) {
        theme::apply(ctx, self.persisted.theme, self.persisted.font_size);
        self.applied_theme = Some(key);
    }
}
```
The key tuple grows `accent` and the phone boolean (Research Q5), otherwise a
resize across 600 px or a swatch change never re-applies.

**`impl eframe::App` — note the 0.37 method is `ui`, not `update`** (635-659):
```rust
impl eframe::App for ClientApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.now = ui.input(|input| input.time);
        ...
        self.apply_theme(&ctx, false);
```
The glyph probe runs at the top of **this** function guarded by the new
`probed: bool` field (Pitfall 6 — `ctx.fonts_mut` panics before the first
`Context::run`). Struct field list to extend is `app.rs:26-127` (the
`ClientApp` struct opens at line 27, fields through 127), constructed at 150-198.

---

### `bins/client/src/state.rs` (persistence model)

**Analog:** itself.

**The struct + serde default** (24-61) — `accent` lands here, tolerant of old blobs:
```rust
/// Preferences and last selection persisted on every platform.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Persisted {
    ...
    /// Theme selection.
    pub theme: ThemeChoice,
    /// Body font size.
    pub font_size: f32,
    ...
}
```
**Defaults** (63-84):
```rust
impl Default for Persisted {
    fn default() -> Self {
        Self {
            ...
            theme: ThemeChoice::Dark,
            font_size: 13.0,
            ...
            terminal_font_size: 12.0,
        }
    }
}
```
Add `accent: AccentSwatch` to both; `AccentSwatch: Default` gives old blobs a
value with no migration. The serde-compat test idiom is
`theme.rs:586-594` (`legacy_theme_names_still_deserialize`, `serde_json::from_str`).

---

### `bins/client/src/main.rs` (entry point) + `bins/client/src/platform.rs` (shim)

**Analog:** `main.rs:88-119` (wasm `main`) and `platform.rs:147-190`
(`take_login_code`) for cfg-gated `web_sys` glue.

**Wasm entry, and where the hook installs** (main.rs:88-119):
```rust
#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast as _;

    let Some(window) = web_sys::window() else { return; };
    let Some(document) = window.document() else { return; };
    let Some(element) = document.get_element_by_id("smutje-canvas") else { return; };
    let Ok(canvas) = element.dyn_into::<web_sys::HtmlCanvasElement>() else { return; };
    ...
```
`install_panic_hook()` is called **first** in this function (before the canvas
lookup, so an early DOM failure is still visible). Follow the file's
`let … else { return; }` style and its `#[cfg]` attribute placement.

**The cfg-split shim style to copy** (platform.rs:106-117):
```rust
pub fn current_origin() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let window = web_sys::window()?;
        let location = window.location();
        location.origin().ok()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}
```
If the hook lives here instead of `main.rs`, it is this exact shape: one
`#[cfg(target_arch = "wasm32")]` block, no new crate, `web_sys::console::error_1`
via `wasm_bindgen::JsValue::from_str` — the file already depends on both.

**`bins/client/Cargo.toml` (config)** — the wasm feature list (lines 44-50):
```toml
web-sys = { workspace = true, features = [
  "Document",
  "History",
  "HtmlCanvasElement",
  "Location",
  "Window",
] }
```
Add `"Element"`, `"HtmlElement"`, `"Node"`, `"console"` (Research
"Code Examples → panic hook"). No other dependency changes; nothing is removed
(`persistence`, `glow`, eframe defaults stay on).

**`bins/client/index.html` (read-only reference)** — `#boot` has no `z-index`
(44-55) while `#smutje-canvas` is `z-index: 1` (65-74). That is why the panic
`<pre>` must be a **new** node at `z-index: 3` appended to `body`, not a write
into `#boot` (Pitfall 5). No edit to this file is needed.

---

### `bins/client/src/ui_terminal.rs` (allowed exception, D-12)

**Analog:** itself. Only two things happen here: `space::` renames (2 sites) and
the allowlist entry. The exception is lines 558-586:
```rust
fn cell_colors(cell: &CellStyle, colors: &Colors) -> (Color32, Color32) {
    let mut fg = cell.fg.map_or(colors.text, |(r, g, b)| Color32::from_rgb(r, g, b));
    let mut bg = cell.bg.map_or(Color32::TRANSPARENT, |(r, g, b)| Color32::from_rgb(r, g, b));
    ...
}

fn brighten(color: Color32) -> Color32 {
    Color32::from_rgb(
        color.r().saturating_add(24),
        color.g().saturating_add(24),
        color.b().saturating_add(24),
    )
}
```
Three `from_rgb` sites, all three on this list (561, 564, 581). The source scan
exempts this **file**, not the function. `terminal_font_size` (409-411) and
`FontId::monospace` (432) are untouched (D-11).

---

### `bins/client/src/ui_settings.rs` (screen — content edit only)

**Analog:** itself. The only change is the now-false hint (802-814):
```rust
let response = ui.add(
    Slider::new(&mut self.persisted.font_size, 10.0..=20.0)
        .step_by(0.5)
        .text("body size (px)"),
);
if response.changed() { self.dirty_persist = true; }
components::hint(
    ui,
    "The client is monospace-first; the bundled Hack face is used for both UI and code.",
    colors,
);
```
Reword the hint (the bundled face is JetBrains Mono NL — the sentence is now
false). D-07 says the slider range belongs to Phase 6; do not re-lay-out this
screen. `terminal_font_size` at 847-856 stays. `space::` renames apply (41
sites, mechanical only).

---

### `bins/client/src/components.rs` and the other screen files (rename-only)

**Analog:** `components.rs:18-34` (`section`, `hint`) — the pre-`ui/` vocabulary
that Phase 2 replaces:
```rust
/// Uppercase section label.
pub fn section(ui: &mut Ui, text: &str, colors: &Colors) {
    ui.label(RichText::new(text.to_uppercase()).small().strong().color(colors.text_muted));
    ui.add_space(space::XXS);
}

/// Muted explanatory text.
pub fn hint(ui: &mut Ui, text: &str, colors: &Colors) {
    ui.label(RichText::new(text).small().color(colors.text_muted));
}
```
Its `.strong()` sites (4) are **not** this phase's (the `ui/` list is 16, and
FOUND-03 scopes `bins/client/src/ui`). Touching them is out of scope.
`ui_main.rs`, `ui_session.rs`, `ui_login.rs`, `ui_context.rs`, `ui_editor.rs`
keep their layout numbers; they receive only the mechanical `space::` rename
(36 / 29 / 22 / 27 / 17 sites) so the crate compiles after the six names are
deleted. `ui_settings.rs` (41 sites) is in the same class. `bins/client/src/ui_executor.rs`
— a screen-ish module that sits at `src/` rather than under `ui/` and holds
6 `space::` uses at lines 102, 119, 122, 158, 160 and 217 — is also
rename-only and belongs to that set; the phase's 30-file spacing inventory
includes it.

---

### Source-scan tests (FOUND-05, D-12) — **no analog in the repo**

No test in this repository reads source files (`grep CARGO_MANIFEST_DIR` finds
only `CARGO_PKG_VERSION` uses). Build it from the `theme.rs` test-module shape:

- Inline `#[cfg(test)] mod tests` — put it in `ui/mod.rs` (scan of `ui/`) or in
  `theme.rs`; either way it is a module inside the bin crate.
- Root: `std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")`, recursive
  `std::fs::read_dir` walk; skip non-`.rs`.
- Allowlist as a `const &[&str]` of relative paths (`theme.rs`,
  `ui_terminal.rs`, `ui/primitives.rs` for the luma branch); assert the
  `Color32::from_rgb(` count equals the allowlisted count so a new literal in an
  allowlisted file still fails.
- Same walk, second assertion: `space::XXS|XS|SM|MD|LG|XL` occur zero times.
- `assert!` message style follows `theme.rs:571` (`"{what}: contrast {ratio:.2} is
  below 4.5:1"`) — name the file and line the scan found.

---

## Shared Patterns

### SPDX header (every file, no exceptions)
**Source:** any file, e.g. `theme.rs:1`, `ui/gallery.rs:1`, `Cargo.toml:1`
```rust
// SPDX-License-Identifier: AGPL-3.0-or-later
```
New files (`theme/fonts.rs`) start with it; `.ttf`/`OFL.txt` are assets (the OFL
text carries its own licence, do not prepend anything to it).

### `#[must_use]` + const-fn lookup tables
**Source:** `theme.rs:109-139`, `ui/primitives.rs:30-42`, `ui/executor_option.rs:23-49`
**Apply to:** `Role`, `Weight`, `AccentSwatch`
```rust
#[must_use]
pub const fn color(self, colors: &Colors) -> Color32 {
    match self { Self::Good => colors.success, ... }
}
```

### Doc-comment style: one line per public item, design-doc section cited
**Source:** `theme.rs:24-65`, `ui/primitives.rs:44-51`
```rust
/// A status dot followed by the word that explains it.
```
Every new token/rung gets `/// §2.3 — <use>`; every role variant gets a `///`.

### Palette access is `&Colors` in, never a global
**Source:** every `ui/` component's `show(self, ui: &mut Ui, colors: &Colors)`
**Apply to:** all `ui/` edits. The swatch/type preference never reaches a
component; it arrives already resolved through `theme::colors(ctx)`.

### `ctx.data_mut` for the two context-carried values
**Source:** no existing use in this crate; Research Pattern 3 verified the API.
New code adds `accent_id()` and `probe_id()` helpers beside `colors(ctx)`, both
`#[must_use] fn id() -> egui::Id { egui::Id::new("smutje-accent") }`.

### `#[cfg(target_arch = "wasm32")]` blocks inside a shared fn
**Source:** `platform.rs:106-117`, `main.rs:55-119`
**Apply to:** the panic hook, the console log of the probe line. Both branches
must exist on native (`eprintln!`) so `mbx build` on the host compiles.

### Test module conventions
**Source:** `theme.rs:514-595`, `ui/gallery.rs:404-449`, `ui/primitives.rs:273-321`
- `#[cfg(test)] mod tests { use super::*; … }`
- `#[test] fn sentence_like_name()`
- Assert messages interpolate the offending value
- Frame tests: `egui::Context::default()`, `RawInput { screen_rect: Some(..) }`,
  two `ctx.run_ui` passes, `output.textures_delta.clear()`

### Tooling (AGENTS.md, non-negotiable)
`mbx fmt --all` · `mbx clippy --workspace --all-targets -- -D warnings` ·
`mbx test --workspace` · `mbx build -p smutje-client --target
wasm32-unknown-unknown` · `mbx deny check`. Never plain `cargo`, never `cargo
clean`.

---

## No Analog Found

| File / work item | Role | Data Flow | Reason |
|---|---|---|---|
| `#[cfg(test)]` source-scan tests (`Color32::from_rgb` allowlist, `space::` absence) — FOUND-05/D-12 | test | file I/O (walks `bins/client/src`) | The only file-reading code in the repo is runtime tool/service code (`crates/tools`, `crates/config`, `bins/server`); no test walks source. Use the sketch above; no new dev-dependency. |
| Font **asset** bundling (`assets/fonts/`) | asset | static bytes | `assets/branding/` is the compiled-in-asset precedent, but no binary font has ever been committed. Copy the directory convention and the `include_bytes!` depth (`main.rs:34`), not a font loader. |
| Wasm panic hook writing a DOM node | shim | event (panic) | `platform.rs` has the cfg-gated `web_sys` style and `main.rs` the wasm entry, but nothing in the repo calls `std::panic::set_hook` or `console::error_1`. Research "Code Examples → The panic hook" is the reference; the `let … else { return; }` style comes from the two analogs named above. |
| `LayoutClass::Phone` (+1 body size) | model | config | Phase 2 owns `LayoutClass`; today only ad-hoc width tests exist (`ui_main.rs:25` `available_width() < 720.0`, `ui_settings.rs:170` `viewport.width() < 640.0`). Phase 1 uses the boolean form of that idiom and puts it in the `apply_theme` key (Research Q5). |
| `TypeScale` / `Role` / `Weight` / `Text` | module (type scale) | transform | No type-scale abstraction exists; the nearest shape is `ThemeChoice`'s const-fn table plus `PRESENCE`'s `const` array. Research Pattern 2 is the reference implementation. |

## Metadata

**Analog search scope:** `bins/client/src` (root + `ui/`), `bins/client/Cargo.toml`,
`bins/client/index.html`, `assets/`, `docs/`; cross-checked `Cargo.toml` for the
`web-sys` workspace dependency.
**Files read in full:** `theme.rs` (595), `ui/gallery.rs` (450),
`ui/primitives.rs` (322), `platform.rs` (190), `main.rs` (119),
`ui/mode_toggle.rs` (117), `ui/executor_option.rs` (154), `ui/thinking_block.rs`
(82), `ui/task_card.rs` (76), `index.html` (100), `bins/client/Cargo.toml` (68).
**Ranges read:** `app.rs:120-249`, `app.rs:630-699`, `state.rs:1-110`,
`ui_terminal.rs:395-464`, `ui_terminal.rs:550-589`, `ui_settings.rs:780-869`,
`ui/top_bar.rs:125-174`, `ui/progress_steps.rs:30-45`, `ui_main.rs:20-50`,
`docs/ui-design.md:18-147`, `docs/decisions.md:557-600`.
**Tracked-source gate:** all analog paths verified with `git ls-files`; no
generated or cache path is referenced.
**Pattern extraction date:** 2026-11-16
