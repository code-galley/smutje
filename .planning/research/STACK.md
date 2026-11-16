# Stack Research

**Domain:** dense, desktop-class egui/eframe UI in Rust (native + wasm32), with a design-token system, real text shaping, AccessKit accessibility, and headless frame tests
**Project:** Smutje — milestone "Session view / Agent chat / Settings / First run / editor polish + accessibility pass" (`docs/ui-design.md` §8 steps 2, 3, 4, 7)
**Researched:** 2026-11-16
**Confidence:** HIGH (every version and API below was read from crates.io and from the `0.37.0` source tree, not from training data)

---

## Bottom line

1. **No framework change.** The workspace is already on `egui`/`eframe` 0.37.0 (released 2026-10-15, MSRV 1.95 — exactly the pinned toolchain). 0.37 is the newest stable line. This milestone adds **zero** UI-framework risk.
2. **The design document's shaping requirement is already met — do not add a shaping engine.** `docs/ui-design.md` §2.2 says "cosmic-text or parley integrated with egui". That is obsolete: `epaint` has shaped with **harfrust** since 0.35 (`crates/epaint/CHANGELOG.md`, "Use harfrust for better kerning and ligatures"), and 0.37 splits runs by font face and emits zero-width continuation glyphs for ligature clusters. Adding cosmic-text/parley means painting text outside `Galley` — which loses AccessKit text, selection, caret math, and kittest queries. **Action: correct §2.2 in `docs/decisions.md`.**
3. **Three new dependencies carry the milestone:** `egui_kittest` (headless frame tests *and* a hard accessibility gate), `pulldown-cmark` (agent markdown), `jsonc-parser` (Settings JSONC with error spans). One optional: `egui_virtual_list` (variable-height chat). One asset: JetBrains Mono (OFL-1.1, already in `deny.toml`'s allow list).
4. **Most of the remaining work is egui 0.37 built-ins the client has not adopted yet**, not new crates: `Panel::show_collapsible`, `Modal` (scrim dialog), `Sides`, `Aligned`, `CompletionPopup` (`/` and `@`), `Atoms`/`AtomLayout` (tool lines), `CodeTheme::format_mut` (token-driven syntax colours), `Galley::pos_from_layout_cursor` (presence carets), and `Context::accesskit_node_builder` (live-region announcements).

---

## Recommended Stack

### Core technologies

| Technology | Version | Purpose | Why Recommended | wasm32 | Confidence |
|---|---|---|---|---|---|
| `egui` | 0.37.0 | Widgets, layout, painting, text | Current stable; matches workspace; panels are now one `Panel` type (`Panel::left/right/top/bottom`) | ✅ core | HIGH |
| `eframe` | 0.37.0 | Window/event loop, web runner, persistence | Native = wgpu (default), web = `Renderer::Glow`; both features already enabled deliberately in `bins/client/src/main.rs` | ✅ | HIGH |
| `epaint` (transitive) | 0.37.0 | Text shaping, glyph atlas, tessellation | harfrust shaping + skrifa/vello_cpu rasterisation + fontique-backed fallback: this *is* the "real text shaping" requirement | ✅ | HIGH |
| `accesskit` via `egui::accesskit` | 0.25.x (re-exported) | Accessibility tree | `egui` re-exports the crate (`pub use accesskit; pub use accesskit::Role;`), so never add a direct dep — a mismatch would duplicate types | ✅ native + web screen reader | HIGH |
| `egui_extras` | 0.37.0 | Image loaders, syntax highlighting | `image` feature for the mascot PNG; its **syntect-free** highlighter is the wasm-cheap fallback | ✅ | HIGH |

### Supporting libraries

| Library | Version | Purpose | When to Use | wasm32 | Confidence |
|---|---|---|---|---|---|
| `egui_kittest` | 0.37.0 | Headless frame tests + AccessKit queries | Every rebuilt screen: representative state, phone width, both themes | n/a (dev only) | HIGH |
| `pulldown-cmark` | 0.13.6 | CommonMark parser | Agent message bodies; feed events into our own `LayoutJob`/`Frame` renderer | ✅ pure Rust | HIGH |
| `jsonc-parser` | 0.34.0 | JSONC parse with byte spans + comments | Settings JSON view: syntax errors map to `TextEdit` underline ranges | ✅ (indexmap, rustc-hash, serde_json) | HIGH |
| `egui_virtual_list` | 0.13.0 | Variable-height virtual list | Chat stream once a session exceeds ~200 rows; **optional** — `ScrollArea::show_rows` is enough while rows are uniform | ✅ (deps: `egui ^0.37`, `web-time`) | MEDIUM |
| `serde_path_to_error` | 0.1.20 | Field path for serde errors | Settings Form view: "providers.openai.base_url: invalid type" without hand-written validation | ✅ | HIGH |
| `diffy` | 0.4 (workspace) | Unified-diff parse/apply | Diff view + hunk state; already used by `crates/editor`. 0.5.2 exists — bump is out of scope | ✅ | HIGH |

### Development tools

| Tool | Purpose | Notes |
|---|---|---|
| `egui_kittest` `Harness` | Two-frame settle, queries, input simulation | `Harness::builder().with_size(vec2(390.,844.)).with_theme(..).with_context_setup(theme::apply_fonts).build_ui_state(..)`; then `.run()` |
| kittest accessibility gate | Fails the test when an **input** widget has no accessible name | On by default in 0.37; this *is* the §7 accessibility pass, enforced per screen. Disable only with `.with_accessibility_check(false)` |
| `kittest.toml` | Snapshot/step config | Not needed while we do layout tests only (no image diffing, per PROJECT.md) |

### Assets

| Asset | Source / Licence | Notes |
|---|---|---|
| JetBrains Mono 400/500/700 | OFL-1.1 (`OFL.txt` in the upstream repo) — already allowed by `deny.toml` | `include_bytes!` + `FontData::from_static`. ~550 KB for three static TTFs. Bundle **NL** (no-ligature) build as the escape hatch if ligatures ever disturb gutter/column math |
| Mascot / avatars | PNG in the repo | `egui::include_image!` + `egui_extras::install_image_loaders`; rasterise the SVGs in CI (§5.4 already says so) — do **not** ship `resvg` |

---

## Why each choice (the parts that are easy to get wrong)

### 1. Text shaping: use epaint's harfrust path, add no shaping crate

Verified in `crates/epaint/src/text/text_layout.rs` (0.37.0):

- `shape_text()` builds a `harfrust::Shaper` per font face and calls `shaper.shape(buffer, ShapeOptions::new())`.
- `layout_shaped_run()` converts a `GlyphBuffer` into `Paragraph` glyphs and *"emits zero-width 'continuation' glyphs for the extra"* characters of a ligature cluster — so `char_index → x` stays correct even when `->` collapses to one glyph. That is what the diff gutter and presence carets need.
- Runs are split **by font face, not by script**; the source comment states bidi/RTL is not implemented ("would need script-aware splitting once RTL/bidi support is added").
- `epaint` deps: `harfrust 0.12`, `skrifa 0.44`, `vello_cpu 0.2`, `unicode-segmentation/properties/general-category`. **No `unicode-bidi`.**

Consequences to plan around, not to fix with a crate:

- Ligatures and kerning: work.
- CJK, Greek, Cyrillic, emoji: work *if a font with those glyphs is reachable* — see fallback below.
- Arabic/Hebrew reordering: not supported by epaint 0.37. Out of scope for Smutje (monospace code UI, no RTL requirement in `docs/ui-design.md`), but do not promise it.

### 2. Font fallback: 0.37 gives us system fallback for free — keep `default_fonts`

0.37 replaced the old single-atlas model with two runtime extension points:

- `Context::add_font_provider(Arc<dyn FontProvider>)` — `FontProvider::font_for(&FallbackRequest)` / `fonts_for_family`, used by the new `egui_system_font_provider` crate (font enumeration via **fontique**). `eframe`'s default feature `system_fonts` turns this on **natively only** (the optional dep lives under `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]`).
- `Context::add_glyph_rasterizer` — on web, `eframe` rasterises individual glyphs to an off-screen canvas, so browser system fonts/colour emoji work in the wasm build without shipping CJK or emoji fonts.

Therefore:

- **Do** keep eframe's default features (they include `default_fonts`, `accesskit`, `system_fonts`, `web_screen_reader`, `wayland`, `x11`) and just *prepend* JetBrains Mono to both families.
- **Do not** bundle a CJK font (tens of MB in the `.wasm`) or a Nerd Font symbol font (mixed licences across patched upstreams; `cargo deny` does not audit binary assets). The design's `→ ◆ ✓ ·` marks all exist in JetBrains Mono or are drawn as `Shape`s.
- Note `default_fonts` is **no longer a default feature of `egui`** in 0.37 (`epaint`/`egui` `Cargo.toml` comments): only `eframe` turns it on. Any test harness that builds a bare `egui::Context` without eframe must enable `egui/default_fonts` or install fonts itself.

```rust
// bins/client/src/theme.rs
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default(); // keep egui's fallbacks (emoji, symbols)
    for (name, bytes) in [
        ("jbm-regular", &include_bytes!("../assets/fonts/JetBrainsMonoNL-Regular.ttf")[..]),
        ("jbm-medium",  &include_bytes!("../assets/fonts/JetBrainsMonoNL-Medium.ttf")[..]),
        ("jbm-bold",    &include_bytes!("../assets/fonts/JetBrainsMonoNL-Bold.ttf")[..]),
    ] {
        defs.font_data.insert(name.into(), std::sync::Arc::new(egui::FontData::from_static(bytes)));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            defs.families.entry(family).or_default().insert(0, name.into());
        }
    }
    ctx.set_fonts(defs);
}
```

### 3. Accessibility: egui 0.37 changed the API — build against `Role`, and reach for raw AccessKit only for live regions

0.37 renamed and extended the accessibility surface (verified in source):

- `WidgetType` is gone; `egui::Role` is `accesskit::Role`. `WidgetInfo` still exists for `OutputEvent`, but roles come from AccessKit.
- New: `Response::accessible_name(..)`, `Response::labelled_by(id)`, `Ui::label_inputs_by(label_id, ..)`, `Ui::name_inputs(name, ..)`, `Area::role(..)`, `Response::labelled_by` clears the node's own label so the label wins.
- `egui::accessibility::is_input(role)` lists exactly which roles must be named (Button, CheckBox, ComboBox, Slider, Switch, Tab, TextInput, TreeItem, Splitter, …). `egui_kittest` **panics** when one of those has no name — that is the enforcement mechanism for §7.
- **Live regions are not exposed by egui.** `Context::accesskit_node_builder(id, |node: &mut accesskit::Node| ..)` is public, and `accesskit::Node` has `set_live(Live)`, `set_live_atomic(bool)`, `set_role`, `set_busy`, `set_invalid`, `set_error_message`. So:

```rust
// Streamed agent output: one node, repainted at a human cadence (≈2–4 Hz), not per token.
let resp = ui.label(latest_line);
ctx.accesskit_node_builder(resp.id, |n| {
    n.set_role(egui::accesskit::Role::Status);
    n.set_live(egui::accesskit::Live::Polite);
    n.set_live_atomic(true);
});
```

Confidence MEDIUM for live regions specifically: the escape hatch is public API but has no first-party example, and announcements fire from node *changes*, so throttle the text. Permission prompts should use `Role::AlertDialog` inside `egui::Modal` (which sets `modal` semantics) rather than a raw `Area`.

### 4. Headless frame tests: adopt `egui_kittest`, and do not enable its `snapshot`/`wgpu` features

The current gallery test hand-rolls `egui::Context::run_ui` and clears `textures_delta`. `egui_kittest 0.37` does that properly and adds two things this milestone needs:

- `HarnessBuilder::with_context_setup(|ctx| ..)` — install fonts and the palette *before the first pass* (new in 0.37; without it, font changes mid-test are unreliable).
- `with_size` / `with_pixels_per_point` / `with_theme` / `with_max_steps`, plus `MissingGlyphPolicy` that **panics on tofu by default** — a missing JetBrains Mono glyph, or a font family with no fallback, fails CI instead of rendering a box.
- Queries through AccessKit (`get_by_label`, `get_by_role`) so the test asserts what a screen reader sees, not just that nothing panicked.

Deliberately **not** enabled: `snapshot` (needs `wgpu` + a real GPU and `UPDATE_SNAPSHOTS`; PROJECT.md forbids CI screenshot diffing) and `video`/`recording` (needs `ffmpeg`, and `snapshot`). Keep the dev-dep feature-free.

### 5. Agent markdown: parse with `pulldown-cmark`, render with our own widgets

`egui_commonmark 0.26` *is* compatible (`egui ^0.37.0`, released the same day as 0.37) and would render a message in three lines. It is still the wrong tool here: its customisation surface is `syntax_theme_dark/light`, `indentation_spaces`, `max_image_width`, `alerts`, `render_html_fn` — there is **no hook for font family, type scale, or token colours**, and headings/lists/inline code render as its own widget tree. The chat body has to sit next to `ToolCard`, `ShellBlock`, and diff rows that are painted from tokens; a foreign type scale shows immediately at 13 px body text.

Use `pulldown-cmark` events → small internal renderer: inline emphasis/code/links as one `LayoutJob` per paragraph, fenced code through the syntax path below, lists/quotes as `Frame` + indent. That keeps one typography source and keeps `Role::Document`/`Role::Code` labelling in our hands.

### 6. Syntax highlighting: `egui_extras` fallback + a token map; no syntect

`egui_extras` 0.37 ships a **syntect-free** highlighter (`feature = "syntect"` is opt-in) that covers C, C++, JS, TS, JSON, Python, Rust, shell, SQL, TOML, YAML — exactly Smutje's surfaces (code blocks, Settings JSON, shell output). It is memoised per frame, so calling it every frame is cheap.

It exposes `CodeTheme::format_mut(TokenType)`, so design tokens drive colours… but only across **7** coarse classes: `Comment, Function, Keyword, Literal, StringLiteral, Punctuation, Whitespace`. There is no `type` or `number` class, so §2.1's `type #7AA7FF` and `number #E9C46A` cannot both be honoured:

```rust
let mut ct = egui_extras::syntax_highlighting::CodeTheme::dark(12.0);
*ct.format_mut(TokenType::Keyword) = TextFormat { color: tokens.syntax_keyword, ..Default::default() };
// …Comment / Function / StringLiteral / Punctuation; Literal → tokens.text
```

Recommendation: take that approximation for free (it is 90 % of the visual effect), and only hand-write a tiny lexer if a specific surface (e.g. the Rust diff in a `ToolCard`) must show numbers in yellow. `syntect` itself is rejected: `egui_extras` enables it with `default-fancy` so it *would* compile to wasm, but it adds a large regex engine + syntax dumps and still only offers seven fixed themes, i.e. it is heavier *and* less faithful than the fallback.

### 7. Diffs and editor polish: reuse what exists, paint from `Galley` positions

- Diff rows: `ToolCard`/`ShellBlock` need full-width painted rects behind monospace rows — `LayoutJob` with `TextFormat { line_height: Some(24.0), .. }` plus `painter.rect_filled` per row. No crate needed; `diffy` (already via `crates/editor`) parses the patch that the protocol already carries.
- Presence carets and name flags (§4.3, §3 "Avatar / presence cursor"): `Galley::pos_from_layout_cursor(&LayoutCursor)` (made public in 0.34), `Galley::pos_from_cursor(CCursor)`, `Row::x_offset(CharIndex)`, `Row::char_at(x)`. This is the reason to keep text inside `Galley` rather than a shaping crate.
- Line height 1.6 / 24 px / 1.7 from §2.2: `TextFormat::line_height` per run, plus `extra_text_line_spacing` (added 0.36) for block spacing.
- Reduced motion (§6): there is **no** `Options::reduced_motion` in 0.37. Drive `Style::animation_time = 0.0` from the appearance setting; on web, read `prefers-reduced-motion` with `web-sys` `MediaQueryList` (add those two features to the client's wasm-only `web-sys` list — additive, wasm-only, no native cost).

### 8. Layout primitives that replace hand-rolled chrome

| Need (design §) | Use in 0.37 | Note |
|---|---|---|
| Top bar / status bar / terminal (§4.1) | `Panel::top/bottom(id_salt)` | Already used in `ui_main.rs`; `Panel` is the **only** panel type — `SidePanel`/`TopBottomPanel` no longer exist in 0.37 |
| Sidebar / context panel, resizable + collapsible (§2.3, §7) | `Panel::left/right(..).resizable(true)` + `show_collapsible(&mut bool, ..)`; `PanelState::load(ctx, id)` for persisted sizes | `show_collapsible` handles the collapse animation and one uninterrupted drag |
| Dialog with scrim (§4.4) | `egui::Modal::new(id).backdrop_color(rgba(4,8,18,0.72)).show(ctx, ..)` | Built-in focus trap + `modal` AccessKit semantics; do not hand-roll `Area` + scrim |
| Left/right rows (TopBar, StatusBar) | `egui::Sides::new().height(48.0).show(ui, left, right)` | Handles shrink/truncate/wrap at phone width |
| Centered wizard card, max 1040 px (§4.6) | `egui::Aligned::new(Align2::CENTER_CENTER)` | New in 0.37 |
| Composer `/` + `@`, settings search (§3, §4.5) | `egui::CompletionPopup::new(id).word_boundary(c).show(ui, text_edit, |q| Vec<Suggestion>)` | New in 0.37; `Suggestion::new(insert).description(..)` gives the two-column popup |
| Tool lines (`→ Read path`) | `AtomLayout` / `WidgetAtom` / `ContainerAtom` | New API family (0.36–0.37). MEDIUM confidence: correct tool, but young surface — fall back to `Sides`/horizontal layout if it fights us |
| Toasts / handoff card (§4.4) | `Area` + token `Frame` | Do not add a toast crate |

---

## Installation

```toml
# Cargo.toml [workspace.dependencies]
# — unchanged, already current —
egui           = "0.37"
eframe         = "0.37"
egui_extras    = "0.37"

# — add —
pulldown-cmark      = "0.13"
jsonc-parser        = "0.34"
serde_path_to_error = "0.1"
egui_virtual_list   = "0.13"   # optional

# bins/client/Cargo.toml
[dependencies]
jsonc-parser        = { workspace = true }
pulldown-cmark      = { workspace = true }
serde_path_to_error = { workspace = true }
# egui_virtual_list = { workspace = true }   # only if the chat list needs it

[dev-dependencies]
egui_kittest = { workspace = true }          # no features: no snapshot, no wgpu

# bins/client/Cargo.toml — wasm-only, additive (only if reduced-motion is honoured on web)
[target.'cfg(target_arch = "wasm32")'.dependencies]
web-sys = { workspace = true, features = [ "Document", "History", "HtmlCanvasElement",
  "Location", "Window", "MediaQueryList", "MediaQueryListEvent" ] }
```

Assets: `bins/client/assets/fonts/JetBrainsMonoNL-{Regular,Medium,Bold}.ttf` + the OFL text next to them, referenced with `include_bytes!("../assets/fonts/…")` from `theme.rs`.

No `build.rs`, no codegen, no new toolchain component — nothing here changes how `mbx` drives the build.

---

## Alternatives considered

| Recommended | Alternative | When the alternative is right |
|---|---|---|
| epaint/harfrust (built-in) | `cosmic-text` 0.19 / `parley` 0.13 painted manually | Only if Smutje shipped RTL/Arabic UI text *and* accepted losing AccessKit text nodes, selection, and kittest for those widgets. Not this milestone |
| epaint/harfrust | `parley` + `egui` via a custom `TextShape` | Would need a full parallel layout pass; upstream is not heading that way (0.37 doubled down on `FontProvider`/`GlyphRasterizer`) |
| `egui_kittest` | Raw `Context::run_ui` frames (today's gallery test) | Fine as a "does it panic" smoke test; gives no a11y assertions and no querying |
| `egui_kittest` layout tests | `snapshot` + `wgpu` image diffing | If the team later wants pixel-level visual regression *and* can run a GPU in CI. PROJECT.md currently forbids it |
| `pulldown-cmark` + own renderer | `egui_commonmark` 0.26 | If markdown fidelity mattered more than design-token fidelity (docs viewer, not chat) |
| `jsonc-parser` + `serde_path_to_error` | `jsonschema` 0.61 | If the Settings schema were user-supplied/unknown. Ours is `smutje-config`'s own types; `jsonschema` adds fancy-regex, idna, magnus, num-bigint to the wasm bundle for no gain |
| `egui_virtual_list` 0.13 | `ScrollArea::show_rows` | Uniform-height rows only — simpler, no dep |
| 3 static JetBrains Mono TTFs | Variable font + `var_coords` (`FontData::variation_axes` in 0.34+) | If binary size mattered more than predictability; one file (~200 KB) vs ~550 KB |
| `Panel::show_collapsible` | Hand-rolled animating panel | Never — 0.37's version keeps one drag continuous across the collapse threshold |

---

## What NOT to use

| Avoid | Why | Use instead |
|---|---|---|
| `cosmic-text`, `parley`, `rustybuzz`, `swash`, `fontdb`, `unicode-bidi` | Duplicates shaping that epaint already does, and text painted outside `Galley` loses AccessKit nodes, selection, `char_index ↔ x` mapping and kittest visibility | `epaint` 0.37 + `FontProvider` (native: system fonts; web: glyph rasterizer) |
| `egui_cosmic_text` 0.2.0 | Last release 2024-08, targets `egui ^0.28` (ten minor versions behind) | Nothing; see above |
| `egui-phosphor` / `egui_phosphor` 0.14 | Both declare `egui ^0.36` → a **second egui in the tree**: `cargo deny` warns (`multiple-versions = "warn"`) and the widgets won't type-check against 0.37 | Draw the handful of marks with `Shape`/`Painter`, or glyphs from JetBrains Mono. If an icon font becomes unavoidable, `egui-pop-phosphor` 0.15 is the only fork on `egui ^0.37` |
| `egui_dock` 0.21.1 | Declares `egui ^0.36` (lagging); and docking fights the fixed §4 layout and the phone fallback | `Panel` (0.37) |
| `egui_tiles` 0.18 | Compatible, but it *replaces* the layout model with a tile tree; §4 specifies fixed regions with saved sizes | `Panel` + `PanelState` |
| `egui_code_editor`, `alumina-code`, `egui-pop-editors` | Each brings its own font/theme/highlight model; Smutje's editor is already ropey + tree-sitter + LSP with its own token map | `smutje-editor` + `TextEdit::layouter` |
| `egui_styled`, `egui-pop`, `shadcn-egui*`, `kylig-ui` | A second design-token layer on top of `theme.rs`. PROJECT.md: reuse the §3 library, don't fork the design system | `theme.rs` tokens |
| `syntect` (via `egui_extras/syntect`) | ~1–2 MB extra wasm (fancy-regex + dumps) for 7 fixed themes and 7 token classes | `egui_extras` fallback + `CodeTheme::format_mut` |
| `resvg` (`egui_extras/svg`, `svg_text`) | Heavy wasm; `resvg/system-fonts` is native-only, so `svg_text` can't build for wasm32 | Rasterise brand SVGs to PNG in CI (§5.4), `include_image!` |
| `jsonschema` 0.61 | Heavy dependency cone for a schema we own | `serde_path_to_error` + `jsonc-parser` |
| `egui-notify`, `egui_toast` | Notifications are out of scope this milestone; `egui_toast` also still declares `egui ^0.36` | `Area` + token `Frame` |
| `egui` feature `experimental` (`StyleProvider` theme plugin) | Explicitly "massive breaking changes"; the milestone finishes `Visuals` + tokens, it does not replace them | `Visuals` + `theme.rs` |
| Bundling a CJK or Nerd Font symbols font | Tens of MB in the `.wasm`; Nerd Font patches mix licences that `cargo deny` does not audit | Native system fallback (`system_fonts`, on by default) + web glyph rasterizer |
| Hand-rolled `Area` + scrim dialogs | Loses focus trap and the 0.37 modal/popup accessibility tree fixes | `egui::Modal` |

---

## Stack patterns by variant

**If the widget is a custom-painted surface (tool card, diff row, status dot):**
- Paint with `Painter` + token colours, and attach `Response::accessible_name(..)` (or `ctx.accesskit_node_builder`) — a painted rect is invisible to a screen reader *and* to `kittest`.
- Because it's painted, give it `Role::Button`/`Role::ListItem` via `WidgetInfo` so `kittest` can find it by label.

**If the surface streams (agent output, terminal, tool results):**
- Use `Role::Status` + `Live::Polite` on a **throttled** text node, not on the whole transcript; `Live::Assertive` only for permission prompts.
- Text shaping cost is per-frame `LayoutJob`; memoise with `ctx` cache or `egui::util::cache::FrameCache` and only rebuild on new content.

**If it runs on wasm32:**
- Keep `eframe`'s default features. `system_fonts` is a no-op on wasm (native-only optional dep); the web path uses `add_glyph_rasterizer` (canvas), so emoji and CJK come from the browser.
- Keep `Renderer::Glow` for web and wgpu for native — do not "clean up" to one renderer; the comment in `main.rs` is correct and both features cost only build time.
- Never put a native-only crate in `[dependencies]` of `bins/client`; gate it under `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]` as `image`, `tree-sitter` and the executor crates already do.

**If it's a test:**
- `egui_kittest` dev-dependency, no features. Two-frame settle via `harness.run()`.
- Install fonts through `with_context_setup`, and test both `Theme::Dark`/`Theme::Light` and `vec2(390.0, 844.0)`.
- Let the accessibility check run; if it fires on a legacy widget, fix the label rather than `with_accessibility_check(false)`.

---

## Version compatibility

| Package A | Compatible with | Notes |
|---|---|---|
| `egui` 0.37.0 | `eframe`/`egui_extras`/`egui_kittest` 0.37.0 | egui uses 0.x minors as breaking versions — **all four must move together** |
| `egui` 0.37.0 | rustc 1.95 | workspace `rust-version = "1.95"`, toolchain pinned 1.95.0, `wasm32-unknown-unknown` installed |
| `egui` 0.37.0 | `accesskit` 0.25, `accesskit_consumer` 0.39, `accesskit_winit` 0.34 | Use `egui::accesskit`; a direct `accesskit` dep must be `0.25` or types won't unify |
| `egui_kittest` 0.37.0 | `kittest` 0.5.0 → `accesskit ^0.25`, `accesskit_consumer ^0.39` | Same graph as egui: no duplicate AccessKit |
| `egui_virtual_list` 0.13.0 | `egui ^0.37.0` | Only third-party dep recommended for shipping code |
| `egui_extras` 0.37.0 | `image` 0.25 | Keep `default-features = false, features = ["image"]` if you want to drop `mime_guess2` (client currently enables defaults) — optional hygiene, verify with `mbx` |
| `pulldown-cmark` 0.13.6 | any | Pure Rust, MIT |
| `jsonc-parser` 0.34.0 | `serde_json` 1 | MIT; spans are byte offsets → convert to `CCursor` for `TextEdit` underlines |
| `epaint` 0.37 | `harfrust` 0.12 (pinned) | Upstream can't move to harfrust 0.13: `fontique 0.11` pins `read-fonts 0.41`. Don't add `harfrust` yourself |

---

## wasm32 + `mbx` safety checklist

- [ ] New shipping deps (`pulldown-cmark`, `jsonc-parser`, `serde_path_to_error`, `egui_virtual_list`) are pure Rust with no `std::fs`, no threads: ✅ verified from their dependency lists.
- [ ] `egui_kittest` is a **dev-dependency only** — it would drag `open`, `tempfile`, `wgpu`, `pollster` into a shipping build.
- [ ] Fonts are `include_bytes!` (no filesystem at runtime) → works in the browser.
- [ ] No `egui_extras` `svg`/`svg_text`/`datepicker` feature on the client.
- [ ] `cargo deny`: new crates are MIT / MIT-OR-Apache-2.0; the font is OFL-1.1 (already allowed); no duplicate `egui`/`accesskit`.
- [ ] Run the wasm check the way AGENTS.md requires (`mbx` + `--target wasm32-unknown-unknown -p smutje-client`) after each dependency change, not just at the end.

---

## Corrections this research implies for the design document

| `docs/ui-design.md` | Reality in egui 0.37 | Where to record |
|---|---|---|
| §2.2 "must support … complex shaping (cosmic-text or parley integrated with egui)" | epaint shapes with harfrust; kerning/ligatures/CJK yes, bidi no | `docs/decisions.md` + edit §2.2 |
| §7 "`TopBottomPanel` … `SidePanel` (resizable, collapsible…)" | Single `Panel::top/bottom/left/right(..)`; `show_collapsible` | `docs/decisions.md` (client already uses `Panel`) |
| §7 "`egui::Frame` with `fill`, `stroke`, `rounding`" | Field is `corner_radius`/`CornerRadius` (since 0.32) | Edit §7 wording |
| §7 "`egui::Area` with a scrim layer" for dialogs | `egui::Modal` does scrim + focus trap + modal semantics | `docs/decisions.md` |
| §2.2 "fallback: a Nerd Font symbols font" | Not bundling it (licence + wasm size); 0.37 system fallback covers it | `docs/decisions.md` |

---

## Gaps / open questions

- **Live-region behaviour on real screen readers** (NVDA/VoiceOver/Orca) is unverified; only the API path is verified. Worth a manual check in the accessibility phase, and a decision on announcement cadence.
- **Web accessibility**: `eframe`'s wasm path uses `web_screen_reader` (SpeechSynthesis) rather than AccessKit; the `egui_kittest` gate covers tree shape, not the browser experience.
- **`AtomLayout` stability**: correct tool for `ToolLine`/`StatusBar` density, but it is a young API (0.36–0.37). Treat a fallback to `Sides`/horizontal layout as pre-approved.
- **Binary-size budget**: numbers above (fonts ≈ 550 KB, syntect ≈ 1.5 MB, resvg ≈ 1 MB) are estimates, not measurements. Measure once with `mbx` before deciding whether to subset the font.
- **`diffy` 0.4 → 0.5** exists in the workspace; not this milestone's business, but it will surface in the next `cargo deny`/audit pass.

---

## Sources

- crates.io API — exact versions, release dates, MSRVs, dependencies and licences for `egui`, `eframe`, `egui_extras`, `epaint`, `egui_kittest`, `kittest`, `accesskit`, `egui_virtual_list`, `pulldown-cmark`, `jsonc-parser`, `serde_path_to_error`, `jsonschema`, `egui-phosphor`, `egui_phosphor`, `egui-pop-phosphor`, `egui_dock`, `egui_tiles`, `egui_code_editor`, `egui_commonmark`, `diffy`, `cosmic-text`, `parley`, `harfrust` (HIGH)
- `https://github.com/emilk/egui` at tag `0.37.0`: `CHANGELOG.md`, `crates/epaint/CHANGELOG.md`, `crates/egui_kittest/CHANGELOG.md` + `README.md`, `crates/epaint/src/text/text_layout.rs`, `font_definitions.rs`, `font_provider.rs`, `crates/egui/src/accessibility.rs`, `response.rs`, `context.rs`, `containers/{panel,modal,frame,sides,aligned}.rs`, `widgets/text_edit/completion.rs`, `egui_extras/src/syntax_highlighting.rs`, `Cargo.toml` files (HIGH)
- `https://github.com/AccessKit/accesskit` `accesskit-v0.25.2` — `Live` enum, `Node::set_live`/`set_live_atomic`/`set_role`/`set_busy` (HIGH)
- `https://github.com/JetBrains/JetBrainsMono` — `OFL.txt` (SIL OFL 1.1), NL no-ligature builds under `fonts/ttf` (HIGH)
- Local evidence: `bins/client/Cargo.toml`, `bins/client/src/theme.rs`, `bins/client/src/main.rs` (renderer split), `bins/client/src/ui/gallery.rs` (current hand-rolled frame test), `deny.toml` (licence allow list, OFL-1.1 present) (HIGH)
- `.planning/PROJECT.md` constraints and `docs/ui-design.md` §1–§8 — the requirements this stack is judged against (n/a)

---

*Stack research for: Smutje egui client UI milestone*
*Researched: 2026-11-16*
