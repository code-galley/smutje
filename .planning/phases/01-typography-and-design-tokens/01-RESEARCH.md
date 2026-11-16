# Phase 1: Typography and design tokens - Research

**Researched:** 2026-11-16
**Domain:** egui/eframe 0.37 theming, bundled font assets, WASM glyph fallback, WCAG contrast testing
**Confidence:** HIGH (every API claim below was read in the vendored `egui`/`epaint`/`eframe` 0.37.0 source in `~/.cargo/registry`, every version from `Cargo.lock`, every in-repo line reference opened this session, every asset number measured)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Accent
- **D-01:** The accent is **user-configurable this milestone**. `Colors::with_accent(swatch, is_dark)` recolours `accent`, `accent_tint`, `accent_tint_text` and `accent_on`; the contrast test loops the three swatches × both themes; the gallery shows a swatch row so the API is exercised. SETTINGS-06 ("theme, accent and body size") therefore stands unamended. — **Reversibility:** costly — undoing it means amending SETTINGS-06, dropping the persisted accent field, removing the gallery row and reverting the palette to two `const fn`s.
- **D-02:** Each swatch carries an **explicit dark and light hex**, hand-tuned once and recorded in `docs/ui-design.md` §2.1; `with_accent` selects the column from `is_dark`. No algorithmic darkening. The existing `#E06A34`/`#B7410E` pair is the default ("Rust"); the light values for the other two swatches (`#F08A4B`, `#C9562A`) are chosen to clear 4.5:1 and are new content this phase. — **Reversibility:** costly — the table becomes the documented colour contract, so changing a hex later is an edit to `docs/ui-design.md` plus a palette change.
- **D-03:** `accent_tint` and `accent_tint_text` are **explicit per swatch per theme** (18 values total, documented in §2.1). `accent_on` is **derived by rule**: whichever of the theme's `bg_app` / white clears 4.5:1 on that accent, asserted by the contrast loop.
- **D-04:** Syntax colours do **not** follow the accent, and presence colours do not either — the 2026-11-11 decisions stand (syntax is its own palette; the agent is always `accent`, presence is fixed).

#### Type scale
- **D-05:** One **body-size preference scales the whole nine-size ramp proportionally** — label 11/13, code 12/13, wordmark 16/13, dialog title 18/13, page title 20/13, hero 24/13. There is no second mechanism and no per-screen size. — **Reversibility:** costly — every frame test's expected metrics and every component's padding assume the ratios.
- **D-06:** Call sites name a **role from a closed table**, not a number: `theme::text(Weight, Role)` with `Role` the §2.2 list (label, meta, code, body, wordmark, dialog title, page title, hero) plus the weight axis (regular 400, medium 500, bold 700). The ramp resolves each role from the current base at paint time. This is FOUND-03's `theme::text(weight, size)` with "size" as a token; the wording deviation is recorded in `docs/decisions.md`. — **Reversibility:** costly — every call site in `ui/` and every later screen writes roles, so reverting to literals re-touches all of them.
- **D-07:** The preference stores a **base body size on the §2.2 ladder, 11–16, default 13** (`Persisted::font_size`, today clamped 10–22 at `app.rs:147` and `app.rs:236`, slider at `ui_settings.rs:803`). `LayoutClass::Phone` adds **+1** on top of the preference, which is where the design's 14 px phone body comes from. The top bar (48) and status bar (30) stay fixed and the ramp is clamped so the wordmark fits.
- **D-08:** Line heights are **ratios of each role's size** — prose ≈ 1.6, editor ≈ 1.85 (24/13), terminal and diff ≈ 1.7 — so §2.2's px figures are the default-base projections and a bold run in a fixed-height row cannot clip. Fixed chrome heights stay fixed. — **Reversibility:** costly — the ratios are baked into row heights across `ui/` and the frame-test geometry assertions.
- **D-09:** `install_fonts` bundles **four** static JetBrains Mono NL faces: Regular (400), Medium (500), Bold (700) and **Italic** (registered as its own family, one italic entry point), each `include_bytes!`d with the OFL text, prepended to both `Proportional` and `Monospace`, with `eframe`'s `default_fonts` / `system_fonts` left on. No Nerd Font, no full CJK face.
- **D-10:** `ThinkingBlock` is **italic `text_faint`**. §3's `#9AA4BA` is not a §2.1 token and is recorded as superseded by §2.1's "dimmed reasoning" assignment; no `text_reasoning` token is invented.
- **D-11:** The **terminal's** `terminal_font_size` is not part of the prose ramp — it sizes a character grid, keeps its own 9–20 range and stays independent.

#### Colour discipline
- **D-12:** `FOUND-05` is enforced by a **source-scan test** over `bins/client/src` that fails on `Color32::from_rgb` outside `theme.rs`, the VT100 renderer (`ui_terminal.rs`) and a named allowlist for luma-picked on-fill ink. — **Reversibility:** reversible — a test and an allowlist.
- **D-13:** The task-card violet becomes **`Syntax::keyword`** (`theme::syntax_for(colors).keyword`), the same violet in both themes with a light value that passes 4.5:1. `TASK_MARKER` is deleted; no new `Colors` field.
- **D-14:** The mode toggle's active segment becomes **`accent_tint` ground + 1 px `accent` border + `accent_tint_text` label**, matching `ExecutorOption`'s selected convention. `ACTIVE_GROUND` is deleted; the "warmed" nuance is dropped and recorded.
- **D-15:** The contrast test is a **per-token declared-grounds table plus a completeness assertion** that every text-capable field of `Colors` and `Syntax` appears at least once — a new token or a new ground fails the test until declared. — **Reversibility:** costly — every later token addition depends on this shape.
- **D-16:** The floor is **4.5:1 for every text token on every declared ground, both themes**, with no size-dependent branching. Non-text UI contrast (borders, focus rings, emphasis strokes) is explicitly **not** in this phase; it belongs to A11Y-06.
- **D-17:** The table covers **all eight `Syntax` colours** against `bg_terminal`, `bg_raised` and `current_line`, not just the meaning-carrying ones.

#### Spacing
- **D-18:** `theme::space` carries **all thirteen §2.3 rungs**, named **numerically** `P2, P4, P6, P8, P10, P12, P14, P16, P20, P24, P32, P40, P48`. The semantic names `XXS/XS/SM/MD/LG/XL` are **deleted**, and every call site in `ui/` and the gallery is migrated in the same change so the compiler enumerates them. — **Reversibility:** costly — the rename touches ~20 modules and every later screen must use the new names anyway.
- **D-19:** This phase **migrates `ui/` and the gallery** onto the new scale. Screen files keep their own numbers until their phase rewrites them. The gallery is the proof surface (success criterion 5). — **Reversibility:** reversible.
- **D-20:** The §2.3 table is **closed now**: `radius::LARGE` (16), `radius::SHEET` (20) and `size::PHONE_BUTTON` (48) land as constants with no call sites yet, so no later phase reopens `theme.rs` for one number.

#### Web glyphs and failure
- **D-21:** Glyph coverage is proved by a **runtime probe**, not a wasm test harness. Once fonts are installed the client probes one **shared fixture constant** (letters, arrows, ticks, CJK, emoji) — the same constant the native test and the frame fixtures use — logs a one-line result to the browser console and shows the same line in the gallery header. Phase acceptance records that line from a real browser at desktop and phone width. No `wasm-bindgen-test`, no headless Chrome. — **Reversibility:** reversible — a probe and a recorded artifact.
- **D-22:** If the probe fails on wasm, the **pre-authorised subset CJK face is armed**: bundle it, measure the wasm size with `mbx`, amend FOUND-04 in the same phase, and record the number in `docs/decisions.md`. If it passes, FOUND-04 stands untouched and no download is spent.
- **D-23:** The wasm **panic hook writes the panic message and location into a visible `<pre>` over the canvas** (replacing the boot splash) as well as the console stack.

### Agent's Discretion
- The exact light hex of the two non-default accent swatches and their `accent_tint`/`accent_tint_text` partners — subject to D-16's loop.
- Swatch display names and their order in the gallery row.
- Where the italic font family lives in the module split (`theme.rs` vs a `theme/fonts.rs`), and the name of the italic entry point.
- The `Role` enum's exact variant names, and whether `theme::text` takes `Weight` by value.
- The mechanics of the line-height ratios (one `TextFormat` helper vs per-role `FontId` + `extra_text_line_spacing`); the constraint is D-08.
- Whether `space` keeps helper functions (`margin`, `margin_xy`, `margin_ltrb`) unchanged — they should, they are not rungs.
- How the source-scan test locates the crate root (`env!("CARGO_MANIFEST_DIR")` is fine) and its allowlist representation.

### Deferred Ideas (OUT OF SCOPE)

None — discussion stayed within phase scope. Two adjacent items were deliberately left where they belong: non-text UI contrast (borders, focus rings, emphasis strokes) goes to A11Y-06 in Phase 9, and screen-file layout numbers stay with the phase that rewrites each screen.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| FOUND-03 | The theme exposes 400/500/700 as real font families behind `theme::text(weight, size)`; no `RichText::strong()` remains in `bins/client/src/ui` | §Weight-family mechanism below: `FontFamily::Name` per weight is the only weight axis egui 0.37 has (`FontId` is `(family, size)` — `text/font_id.rs:5-13`). 16 of the 37 `.strong()` calls live in `ui/`; the rest are in screen files and `components.rs`, which this phase does not own. `RichText::strong()` verified as colour-only (`widget_text.rs:252`). |
| FOUND-04 | JetBrains Mono NL is bundled in three weights with a documented fallback chain; no Nerd Font or CJK face is bundled | Downloaded and measured JetBrains Mono **v2.304** NL faces (Regular 208,576 B / Medium 208,276 B / Bold 210,988 B / Italic 211,624 B); 1363 codepoints each; OFL-1.1 with no Reserved Font Name. Fallback chain order and the exact code that builds it are below. |
| FOUND-05 | Every client colour comes from `theme::Colors`; `Color32::from_rgb` appears only in `theme.rs` and the VT100 renderer | Full inventory below: exactly **5** `Color32::from_rgb` sites outside `theme.rs` (2 are deleted by D-13/D-14, 3 stay in `ui_terminal.rs`), plus 21 `TRANSPARENT` and 1 `WHITE`. The source-scan test's allowlist is enumerable today. |
| FOUND-06 | The spacing scale carries all thirteen §2.3 rungs and the rebuilt screens use them | 283 `space::` uses across 30 files; the six old semantic names map 1:1 onto numeric rungs at identical values, so the rename is mechanical and value-preserving (mapping in Existing Code Inventory / Pitfall 10). |
| FOUND-07 | The contrast test covers every text token against every ground it is drawn on, in both themes | The WCAG luminance helper already exists in `theme.rs:518-534` (no new dependency). This research pre-computed the whole matrix and found **four real failures** the new test will surface (§Contrast below) — they must be fixed in the same phase. |
| FOUND-12 | The wasm build installs a panic hook and proves glyph coverage for the bundled faces | `eframe`'s web runner already installs a canvas glyph rasterizer (`eframe/src/web/app_runner.rs:50`), so wasm glyphs do render; `has_glyphs` deliberately ignores that path (`epaint/src/text/fonts.rs:359-371`) — the probe must report both facts. Panic hook needs no new crate; the `#boot` element it must replace is painted **behind** the canvas (`bins/client/index.html:44-74`). |
</phase_requirements>

## Summary

Phase 1 is a **mechanism** phase: it has almost no new dependencies (zero crates, four font files) and almost all of its risk lives in three places the code does not currently reach — the weight axis egui does not have, the body-size value `theme::text()` must resolve without a `Context` argument, and the exact meaning of "glyph coverage" on wasm.

Three findings reframe the plan. First, **egui 0.37 already shapes text with harfrust** (`epaint 0.37.0` depends on `harfrust 0.12.0`, `skrifa 0.44.0`, `vello_cpu 0.2.0`; `ab_glyph` reaches the tree only through `sctk-adwaita`), so §2.2's "cosmic-text or parley integrated with egui" is not just obsolete but *unnecessary* — the correction to record in `docs/decisions.md` is that the requirement is already met, not that it was downgraded. Second, **`has_glyphs` answers a different question than "will the user see tofu"**: `eframe` installs a browser-canvas `GlyphRasterizer` on web unconditionally, and `Fonts::has_glyphs` explicitly does not consult rasterizers — so on wasm the probe will report `false` for CJK and emoji while the browser draws them correctly. Third, **JetBrains Mono NL has 1363 codepoints and misses `↻`/`⟳`**, two glyphs the client already draws; `↻` survives because Hack stays next in the chain, `⟳` does not.

The colour work has a harder edge than the decision list implies: running the WCAG formula over the *actual* hexes shows `Syntax::line_number` fails 4.5:1 in **both** themes on every ground D-17 names (dark 4.19 / 3.64 / 3.90, light 2.60 / 2.56 / 2.72), and the swatch hexes D-02 quotes — `#C9562A` as a dark accent (4.31 on `bg_app`, 4.00 on `bg_panel`, 3.61 on `bg_raised`) and `#F08A4B`/`#C9562A` as light ones (2.21–4.33) — cannot pass D-16's floor. D-15's completeness assertion is designed to catch exactly this, so the phase must ship corrected values, not just a stricter test.

**Primary recommendation:** install the four NL faces as **five** families — Regular leading `Proportional` and `Monospace`, plus `FontFamily::Name` families for medium, bold and italic, each carrying the *full* fallback tail — resolve roles through a `TypeScale` read from the context once per screen (not a global, not a 2-arg function pretending to know the base), carry the accent swatch in `ctx.data_mut`, and treat the wasm probe as "bundled coverage" evidence while the browser observation decides the visual gap.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Colour tokens (`Colors`, `Syntax`, `with_accent`) | Client (egui app, `theme.rs`) | — | Pure data; no server involvement, no persistence beyond the preference value |
| Type scale + role table | Client (`theme.rs`) | egui style map (`Style::text_styles`) | Sizes resolve at paint time from the installed `FontId`s; the style map is where egui expects them |
| Font assets | Client binary (compiled in via `include_bytes!`) | Repository `assets/` for the licence and provenance | Assets are bytes in the wasm/binary; nothing is fetched at runtime |
| Glyph fallback | egui/epaint (bundled chain) | `eframe` native = system provider; `eframe` web = canvas rasterizer | The app only chooses the chain; the fallback machinery is framework-owned |
| Panic surfacing (wasm) | Client entry point (`main.rs`, wasm only) | `index.html` boot splash | The hook owns the DOM write; the CSS lives in the page |
| Contrast verification | Client `#[cfg(test)]` | — | A pure function over `Colors`; no rendering needed |
| Colour discipline (FOUND-05) | Client `#[cfg(test)]` source scan | — | Static analysis over `bins/client/src`; compiler-independent |
| Spacing scale | Client (`theme.rs` + every `ui/` call site) | — | Constants consumed at layout time |
| Browser evidence (probe line, panic `<pre>`) | Browser (served wasm) | Server static hosting | The observation is a manual acceptance artifact, not CI |

## Standard Stack

### Core (all already in `Cargo.lock` — **nothing new is added by this phase**)

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `egui` | 0.37.0 | Widgets, `RichText`, `Style::text_styles`, `Context::fonts_mut` | `[VERIFIED: Cargo.lock:1525-1528]` — `name = "egui"` / `version = "0.37.0"` |
| `eframe` | 0.37.0 | Native + web runner, persistence, font-feature carrier | `[VERIFIED: Cargo.lock:1485-1488]` — `name = "eframe"` / `version = "0.37.0"`; client enables `features = ["persistence", "glow"]` on top of eframe defaults |
| `epaint` (transitive) | 0.37.0 | Shaping (`harfrust`), rasterising (`skrifa`/`vello_cpu`), glyph fallback | `[VERIFIED: Cargo.lock:1715-1739]` — the dependency block lists `"font-types", "harfrust", "skrifa", "vello_cpu", "unicode-properties", "unicode-general-category", "epaint_default_fonts"` |
| `epaint_default_fonts` (transitive) | 0.37.0 | Hack, Ubuntu-Light, egui-icons … the fallback tail we keep | `[VERIFIED: Cargo.lock:1742-1744]` |
| `harfrust` (transitive) | 0.12.0 | The actual shaper | `[VERIFIED: Cargo.lock:2373-2380]` |
| `skrifa` | 0.44.0 | Outline/metrics engine | `[VERIFIED: Cargo.lock]` (`name = "skrifa"`, `version = "0.44.0"`) |
| `fontique` (transitive, native only) | 0.11.1 | System-font discovery behind `egui_system_font_provider` | `[VERIFIED: Cargo.lock]`; `egui_system_font_provider` 0.37.0 depends on `fontique`, `poll-promise`, `sys-locale` |
| `web-sys` | 0.3.x | DOM writes for the panic hook and the console line | `[VERIFIED: Cargo.lock]`; client already lists `Document`, `History`, `HtmlCanvasElement`, `Location`, `Window` at `bins/client/Cargo.toml` |

### Supporting (assets, not crates)

| Asset | Version | Purpose | Provenance |
|-------|---------|---------|------------|
| `JetBrainsMonoNL-Regular.ttf` | JBM **v2.304** | weight 400, leads `Proportional` + `Monospace` | `[VERIFIED: github.com/JetBrains/JetBrainsMono releases]` latest release `v2.304`, published `2023-01-14T15:22:41Z`, asset `JetBrainsMono-2.304.zip` (5,622,857 B) |
| `JetBrainsMonoNL-Medium.ttf` | v2.304 | weight 500 | same archive, `fonts/ttf/` |
| `JetBrainsMonoNL-Bold.ttf` | v2.304 | weight 700 | same archive |
| `JetBrainsMonoNL-Italic.ttf` | v2.304 | italic entry point (D-09) | same archive |
| `OFL.txt` | OFL-1.1 | licence text shipped beside the faces | `[VERIFIED: JetBrainsMono-2.304.zip/OFL.txt]` — `Copyright 2020 The JetBrains Mono Project Authors (https://github.com/JetBrains/JetBrainsMono)` … `This Font Software is licensed under the SIL Open Font License, Version 1.1.`; no Reserved Font Name is declared, so subsetting would be permitted |

**Measured sizes** (`stat -c%s` on the extracted archive — this is the number D-09/D-22 require the phase to record):

| Face | Raw bytes | gzip -9 | brotli -q11 |
|------|-----------|---------|-------------|
| Regular | 208,576 | 100,972 | 83,835 |
| Medium | 208,276 | 101,498 | 84,741 |
| Bold | 210,988 | 102,503 | 85,216 |
| Italic | 211,624 | 105,291 | 88,560 |
| **Total (4)** | **839,464** | **410,264** | **342,352** |

**Baseline wasm size, measured this session** (the "before" half of the cost D-09 must document):

```
mbx build -p smutje-client --target wasm32-unknown-unknown --release
→ Finished `release` profile [optimized] target(s) in 42.22s
target/wasm32-unknown-unknown/release/smutje-client.wasm  15,375,696 B
```

So the four full faces add **+839,464 B (+5.5 %)** to an unstripped release `.wasm`; the *served* delta after compression is ≈ +410 KB (gzip) / ≈ +342 KB (brotli). A four-face subset (Latin + punctuation + arrows + geometric shapes, `--no-hinting --desubroutinize`) measured **53,504 B for Regular** — i.e. ≈ 210 KB raw for four — which is the size the phase can quote *if* it decides to subset (§Open Questions Q6).

### Alternatives Considered (and rejected — do not revisit)

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Four static NL faces | `JetBrainsMono[wght].ttf` variable font + `TextFormat::coords` (`VariationCoords`) | One file, one family, all weights — but epaint's **row height ignores variation coords** (`// TODO(valadaptive): use font variation coords when calculating row height`, `epaint/src/text/fonts.rs` in `family_metrics`), which is exactly the clipping D-08 forbids. Locked out by D-09. |
| Four static NL faces | Subset faces | Permitted (no Reserved Font Name) and ~4× smaller, but adds a pinned generation step, needs a documented command, and the licence obligations change from "ship OFL.txt" to "ship OFL.txt + the subsetting recipe". Legitimate as an optimisation; not a requirement. |
| `harfrust` (already inside epaint) | `cosmic-text`, `parley`, `rustybuzz`, `swash` | A parallel text pipeline: loses `Galley`, AccessKit text, `char_index ↔ x` for carets, and kittest queries. All rejected in `.planning/research/STACK.md`. |
| `egui` `monochrome_emoji_fonts` feature | bundle Noto Emoji | It is a **feature**, not an asset: `egui/monochrome_emoji_fonts` → `epaint/monochrome_emoji_fonts` → adds `NotoEmoji-Regular` (418,804 B) + `emoji-icon-font` (324,132 B) = +742,936 B to both families' fallback tail. Only relevant if the browser observation shows colour emoji failing (see Q3). |
| Adding a contrast crate (`palette`, `colorous`, …) | `theme.rs`'s existing `luminance`/`contrast` helpers | Already written and already exercised by `text_tokens_meet_contrast_floor`; a crate would add a dependency for arithmetic that is nine lines. **No package is recommended, therefore no legitimacy audit is required beyond the asset table above.** |

**Installation:** none. This phase runs **no** `npm install` / `cargo add`. It adds four `.ttf` files and one `OFL.txt` to the repository.

## Package Legitimacy Audit

**No new crate is recommended by this research.** The only new artefacts are the four font files and the OFL text listed above, which are not registry packages. Per the Package Legitimacy Gate: nothing to check → nothing to remove or flag. (`deny.toml` already allows `OFL-1.1` and `Ubuntu-font-1.0` in `[licenses].allow`, so the asset licence family is pre-approved by policy even though binary assets are not scanned by `cargo deny`.)

| Artefact | Source | Verified how | Verdict | Disposition |
|----------|--------|--------------|---------|-------------|
| JetBrains Mono NL v2.304 (4 faces) | `github.com/JetBrains/JetBrainsMono` release `v2.304` | release metadata fetched; archive downloaded, extracted, cmap read with `fontTools` | OK (official upstream, OFL-1.1, no RFN) | Approved |
| OFL.txt | same archive | read | OK | Approved — checked in beside the faces |

## Architecture Patterns

### System Architecture Diagram

```
                       ┌──────────────────────────────────────────────┐
  eframe startup ─────▶│ ClientApp::new  (app.rs:133)                 │
  (native / wasm)      │  • install_fonts(ctx)   ← once, never again   │
                       │  • apply_theme(ctx, force) ← on pref change   │
                       └───────────────┬──────────────────────────────┘
                                       │ set_fonts(FontDefinitions)
                                       ▼
             ┌──────────────────────────────────────────────────────────┐
             │ epaint font model (0.37)                                 │
             │  font_data: {jbm-regular, jbm-medium, jbm-bold,          │
             │              jbm-italic, Hack, Ubuntu-Light, egui-icons} │
             │  families:  Proportional = [jbm-regular, Hack, …]        │
             │             Monospace    = [jbm-regular, Hack, …]        │
             │             Name("jb-medium") = [jbm-medium, jbm-regular…]│
             │             Name("jb-bold")   = [jbm-bold,   jbm-regular…]│
             │             Name("jb-italic") = [jbm-italic, jbm-regular…]│
             └───────────────┬──────────────────────────┬───────────────┘
                             │ text layout              │ missing glyph
                             ▼                          ▼
        ┌───────────────────────────────┐   ┌────────────────────────────────┐
        │ theme::text(Weight, Role)     │   │ native: SystemFontProvider     │
        │  → RichText{font_id,          │   │   (fontique, eframe src/native)│
        │     line_height,              │   │ web:    canvas GlyphRasterizer │
        │     extra_letter_spacing}     │   │   (eframe src/web/, fillText)  │
        └──────────────┬────────────────┘   │ neither: tofu (.notdef)        │
                       │                    └────────────────────────────────┘
                       ▼
        ┌───────────────────────────────┐        ┌──────────────────────────┐
        │ ui/ components  (16 .strong() │        │ first frame: probe       │
        │ call sites to migrate)        │        │ ctx.fonts_mut(has_glyphs)│
        └──────────────┬────────────────┘        │  → console + gallery hdr │
                       │                          └──────────────────────────┘
                       ▼
        ┌───────────────────────────────┐        ┌──────────────────────────┐
        │ theme::colors(ctx)            │◀───────│ ctx.data_mut(accent swatch)│
        │  dark()/light() + with_accent │        │ set by apply()            │
        └──────────────┬────────────────┘        └──────────────────────────┘
                       │
                       ▼
        ┌───────────────────────────────┐
        │ Gallery (proof surface)       │──► 1440×900 + 390×844 layout tests
        │ swatch row, probe line      both themes (gallery.rs:404-449)
        └───────────────────────────────┘
```

Reading the diagram: the preference (`Persisted::font_size`, `theme`, `accent`) enters once through `ClientApp::new`/`apply_theme`; it lands in **two** framework-owned stores (`FontDefinitions` and `ctx.data`), and every later read — `text()`, `colors()`, the probe — is a pure function of those stores plus the active `egui::Theme`. Nothing in `ui/` ever sees the preference.

### Recommended Project Structure

```
bins/client/src/
├── theme.rs              # Colors, Syntax, space, radius, size, apply, install_fonts,
│                         #   with_accent, text(Weight, Role), TypeScale   ← grows, stays one file
├── theme/                # ONLY if theme.rs passes ~800 lines (discretion item):
│   └── fonts.rs          #   font_data/families construction + fixture constant
├── ui/
│   └── gallery.rs        # + swatch row, + probe line in the header, + 1440 test
assets/fonts/             # NEW — mirrors the existing assets/branding precedent
├── JetBrainsMonoNL-Regular.ttf
├── JetBrainsMonoNL-Medium.ttf
├── JetBrainsMonoNL-Bold.ttf
├── JetBrainsMonoNL-Italic.ttf
└── OFL.txt
```

`assets/branding/` is already the precedent for compiled-in binaries (`include_bytes!("../../../assets/branding/smutje-app-icon-256.png")`, `bins/client/src/main.rs:34`), so `assets/fonts/` keeps the invariant "compiled-in assets live under `assets/`" instead of inventing `bins/client/assets/`.

### Pattern 1: Weights are families, not an axis

**What:** egui 0.37 has no weight in `FontId`. `[VERIFIED: epaint/src/text/font_id.rs:5-13]`:
```rust
pub struct FontId {
    /// Height in points.
    pub size: f32,
    /// What font family to use.
    pub family: FontFamily,
    // TODO(emilk): weight (bold), italics, …
}
```
The only carrier of weight is `FontFamily`, which has three variants — `Proportional`, `Monospace`, `Name(Arc<str>)` — where `Name` indexes into `FontDefinitions::families`. So 400/500/700 become **three named families**, and `theme::text(Weight, Role)` picks the family from the weight and the size from the role.

**When to use:** every text call site in `ui/` and every later screen. No screen types a family or a size again.

**Example (the correct construction — see Pitfall 1 for the wrong one):**
```rust
// Source: verified against epaint 0.37.0
//   FontDefinitions.font_data: BTreeMap<String, Arc<FontData>>   (text/font_definitions.rs:50-64)
//   FontData::from_static(&'static [u8])                        (text/font_data.rs:40-42)
//   FontFamily::Name(Arc<str>)                                   (text/font_id.rs:79)
pub const REGULAR: &str = "jbm-nl-regular";
pub const MEDIUM: &str = "jbm-nl-medium";
pub const BOLD: &str = "jbm-nl-bold";
pub const ITALIC: &str = "jbm-nl-italic";
pub const MEDIUM_FAMILY: &str = "jb-mono-medium";
pub const BOLD_FAMILY: &str = "jb-mono-bold";
pub const ITALIC_FAMILY: &str = "jb-mono-italic";

fn face(bytes: &'static [u8]) -> std::sync::Arc<FontData> {
    std::sync::Arc::new(FontData::from_static(bytes))
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default(); // keeps Hack / Ubuntu-Light / egui-icons
    defs.font_data.insert(REGULAR.to_owned(), face(include_bytes!(
        "../../../assets/fonts/JetBrainsMonoNL-Regular.ttf")));
    // … MEDIUM, BOLD, ITALIC the same way …

    // Regular leads both built-in families; the default tail stays behind it.
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        defs.families.entry(family).or_default().insert(0, REGULAR.to_owned());
    }

    // Each weight/italic family starts with its own face and *repeats the whole
    // fallback tail*, so a bold run containing CJK still reaches Hack → Ubuntu →
    // the system provider / browser rasterizer instead of falling to tofu.
    let tail = defs.families[&FontFamily::Proportional].clone(); // [regular, Hack, Ubuntu, egui-icons]
    for (name, lead) in [
        (MEDIUM_FAMILY, MEDIUM),
        (BOLD_FAMILY, BOLD),
        (ITALIC_FAMILY, ITALIC),
    ] {
        let mut chain = tail.clone();
        chain.insert(0, lead.to_owned());
        defs.families.insert(FontFamily::Name(name.into()), chain);
    }

    ctx.set_fonts(defs);
}
```

### Pattern 2: The role table, and where the base size comes from

**What:** D-06 fixes the *call-site* shape (`theme::text(Weight, Role)`) and D-05 fixes the ratios. But a free function with no `Context` cannot know the current base size, and D-08 needs that number at call time (line height = ratio × size, so a `RichText` cannot defer it to the style map).

Three mechanisms exist; only one is parallel-test-safe:

| Mechanism | How | Problem |
|---|---|---|
| Global `AtomicU16` of centi-points written by `apply()` | `text()` reads it | `#[test]` runs in parallel threads in one process; any test that changes the base races every other test that lays out text. **Rejected.** |
| `TextStyle::Name` per (role × weight), installed by `apply()` | `text()` returns `RichText::new(t).text_style(TextStyle::Name("label/bold"))`; egui resolves the `FontId` from `style.text_styles` at layout | Elegant and parallel-safe, but `TextStyle → FontId` carries **no line height**, so D-08 cannot be expressed. **Rejected for line height, viable for size only.** |
| A `TypeScale` value read once per screen | `let t = theme::type_scale(ctx); t.text(Weight::Bold, Role::Wordmark)` | Needs one extra token at each call site (one line per `show`), but stays pure, testable with any base, and carries the line-height ratio. **Recommended.** |

**Recommended shape** (a *mechanism* within D-06, not a reopening of it — see Q1):
```rust
/// One resolved role on the current scale. Returned by `theme::text`, so a call
/// site names a role and a weight, never a number (D-06).
#[derive(Clone, Copy, Debug)]
pub struct Text { font_id: egui::FontId, line_height: f32, letter_spacing: f32 }

#[derive(Clone, Copy, Debug)]
pub struct TypeScale { base: f32 }

impl TypeScale {
    /// Base is the §2.2 ladder value (11..=16), plus 1 on phone widths (D-07).
    pub const fn new(base: f32) -> Self { Self { base } }

    /// `theme::text(Weight, Role)` with the base supplied by the scale.
    pub fn text(&self, weight: Weight, role: Role) -> Text {
        let size = role.size(self.base);
        Text {
            font_id: egui::FontId::new(size, weight.family()),
            line_height: (size * role.line_ratio()).round(),
            letter_spacing: role.letter_spacing(),
        }
    }
}

impl Text {
    /// The `RichText` a label wants; line height and letter spacing ride along.
    pub fn rich(self, text: impl Into<String>) -> egui::RichText {
        egui::RichText::new(text.into())
            .font(self.font_id)
            .line_height(Some(self.line_height))
            .extra_letter_spacing(self.letter_spacing)
    }
    /// For painters, galleys and the terminal grid.
    pub const fn font_id(self) -> egui::FontId { self.font_id }
}

/// §2.2 sizes expressed as ratios of the 13 px default (D-05).
impl Role {
    const fn ratio(self) -> f32 {
        match self {
            Role::Label | Role::Meta => 11.0 / 13.0,
            Role::Code => 12.0 / 13.0,
            Role::Body => 1.0,
            Role::Wordmark => 16.0 / 13.0,
            Role::DialogTitle => 18.0 / 13.0,
            Role::PageTitle => 20.0 / 13.0,
            Role::Hero => 24.0 / 13.0,
        }
    }
    fn size(self, base: f32) -> f32 { (base * self.ratio()).round() }
    /// D-08: prose 1.6, editor 1.85, terminal/diff 1.7 (role decides which).
    const fn line_ratio(self) -> f32 {
        match self {
            Role::Code => 1.7,
            _ => 1.6,
        }
    }
    /// §2.2: section labels are uppercase with 1 px letter-spacing, everything else 0.
    const fn letter_spacing(self) -> f32 {
        match self {
            Role::Label => 1.0,
            _ => 0.0,
        }
    }
}
```
Call site: `ui.label(scale.text(Weight::Medium, Role::Label).rich("PROJECTS"))`.

`RichText::line_height` and `RichText::extra_letter_spacing` both exist and are the supported route (`[VERIFIED: egui/src/widget_text.rs:160-176]` — `pub fn extra_letter_spacing(mut self, extra_letter_spacing: f32)` and `pub fn line_height(mut self, line_height: Option<f32>)`).

### Pattern 3: The accent lives in the context, not in a global

**What:** 25 call sites already do `theme::colors(ctx)` (`ui_main.rs:24,112,238,357,435,515,564,911,927,1007,1103`, `ui_settings.rs:166`, `ui_executor.rs:83`, `app.rs:574,595`, `ui_context.rs:20,311,460,645,893`, `ui_terminal.rs:311`, `ui_login.rs:320,404`, `ui_editor.rs:1035`, `ui_session.rs:86`). Rewriting them all to thread an accent parameter would touch every screen; instead `apply()` records the swatch in `ctx.data_mut` and `colors(ctx)` reads it.

```rust
// Source: egui 0.37 Context::data_mut  (egui/src/context.rs:1294)
//         IdTypeMap::insert_temp / get_temp (egui/src/util/id_type_map.rs:425,448)
fn accent_id() -> egui::Id { egui::Id::new("smutje-accent") }

pub fn apply(ctx: &egui::Context, choice: ThemeChoice, font_size: f32, accent: AccentSwatch) {
    ctx.set_theme(choice.preference());
    ctx.data_mut(|d| d.insert_temp(accent_id(), accent));
    // …visuals + text styles as today…
}

pub fn colors(ctx: &egui::Context) -> Colors {
    let accent = ctx.data_mut(|d| d.get_temp::<AccentSwatch>(accent_id()).unwrap_or_default());
    match ctx.theme() {
        Theme::Dark => dark().with_accent(accent, true),
        Theme::Light => light().with_accent(accent, false),
    }
}
```
`IdTypeMap::insert_temp` requires `T: 'static + Any + Clone + Send + Sync`, which a `#[derive(Clone, Copy)]` enum satisfies. `is_dark()` (compares `bg_app`, `theme.rs:282-284`) and the `const fn dark()/light()` stay untouched — `with_accent` only rewrites `accent`, `accent_tint`, `accent_tint_text`, `accent_on`, which leaves `bg_app` distinct between palettes.

### Pattern 4: The glyph probe reports *bundled coverage*, and says so

**What:** `ctx.fonts_mut(|f| f.has_glyphs(&font_id, s))` is the only supported runtime coverage check, and its own doc comment bounds what it means:

> `/// Do the installed fonts have all the glyphs in this text?`
> `/// See [`Self::has_glyph`] for the caveat about the [`GlyphRasterizer`]s.`
> — `[VERIFIED: epaint/src/text/fonts.rs:367-369]`

> `/// This does not consult the [`GlyphRasterizer`]s, so it can return `false``
> `/// for a character that would still render via a rasterizer (e.g. the browser on web).`
> — `[VERIFIED: epaint/src/text/fonts.rs:359-362]`

Two consequences the plan must encode:
1. On **native** `has_glyphs` is *true* for CJK/emoji once fontique has discovered a face, because `has_glyph` → `resolve_face` → `Family::resolve`, which asks the discovering providers (`[VERIFIED: epaint/src/text/fonts.rs:711-731]`).
2. On **wasm** it is *false* for the same characters — even though `eframe` rasterises them with the browser (`[VERIFIED: eframe/src/web/app_runner.rs:49-50]` `egui_ctx.add_glyph_rasterizer(super::canvas_glyphs::glyph_rasterizer());`, unconditional).

So the probe's one line should read as coverage + mechanism, e.g.
`fonts: letters ok · arrows ok · ticks ok · cjk — · emoji — · (bundled faces only; browser rasterises the gaps)`.
That is honest evidence for D-21/D-22 and does not let a `false` masquerade as "the user sees tofu"; the browser observation at desktop and phone width is what decides.

**Implementation note:** `ctx.fonts_mut` panics before the first pass — `expect("No fonts available until first call to Context::run()")` (`[VERIFIED: egui/src/context.rs:1379-1393]`). The probe must run on the **first `update()`**, not in `ClientApp::new`.

### Pattern 5: Contrast as a declared table + completeness assertion

```rust
// Source shape: docs/ui-design.md §2.1/§2.4 field names ↔ theme.rs Colors fields (1:1)
#[test]
fn every_text_token_clears_4_5_on_its_declared_grounds() {
    for (theme_name, palette, is_dark) in [
        ("dark",  theme::dark(),  true),
        ("light", theme::light(), false),
    ] {
        for swatch in AccentSwatch::ALL {
            let p = palette.with_accent(swatch, is_dark);
            // (label, token, ground) — one row per token that can be drawn as text
            let rows: &[(&str, Color32, Color32)] = &[ /* …see the matrix in §Contrast… */ ];
            for (what, fg, bg) in rows {
                let ratio = contrast(*fg, *bg);
                assert!(ratio >= 4.5,
                    "{theme_name}/{swatch:?}: {what} contrast {ratio:.2} is below 4.5:1");
            }
        }
    }
}
```
plus a `const fn`-friendly completeness assertion: a `const` array of every text-capable `Colors` field accessor (a `fn(&Colors) -> Color32` list) whose length is asserted against the documented count, so adding a token without a row fails the build, not just the test.

### Anti-Patterns to Avoid

- **Prepending every weight to one family.** `for (name, bytes) in [...].iter() { families.get_mut(..).insert(0, name) }` leaves the *last* inserted first; because all four NL faces cover the same 1363 codepoints, the first face in the chain wins for **every** glyph — the UI would render entirely in Bold (or Italic). The `.planning/research/STACK.md` snippet at lines 91-105 does exactly this. Weights must be separate families (Pattern 1).
- **Setting a `size` on `RichText` at call sites.** Defeats D-05/D-06; the ramp stops being one preference.
- **`RichText::italics()` for the italic face.** It is a tessellator shear: `text_layout.rs:1304-1316` offsets the top vertices by `rect.height() * 0.25 * Vec2::X`. Fine for a fallback, but D-09 bundles a real italic face — use `FontFamily::Name("jb-mono-italic")`.
- **`RichText::strong()` anywhere it should be a weight.** `[VERIFIED: egui/src/widget_text.rs:250-254]` `pub fn strong(mut self) -> Self { self.strong = true; self }` — the flag only resolves `visuals.strong_text_color()`.
- **Calling `install_fonts` on every preference change.** `Context::set_fonts` compares `FontDefinitions` and re-builds the atlas; the font *sizes* do not live in it. Once at startup is correct (`app.rs:134` already does this).
- **Measuring the wasm size from a debug build.** `--release` is the only number worth recording.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| WCAG relative luminance | a second contrast helper per new token type | the existing `luminance`/`contrast` in `theme.rs:518-534` | Already correct (`0.04045` threshold, `2.4` exponent, `0.2126/0.7152/0.0722`); duplicating invites a second, subtly different floor |
| Glyph presence detection | parsing cmap tables in the client | `ctx.fonts_mut(|f| f.has_glyphs(&id, s))` | epaint already resolves the whole fallback chain; a cmap parse would ignore discovered/system faces |
| Per-glyph fallback | bundling a symbol font for `↻ ⟳ → ◆ ✓` | keep `Hack`/`Ubuntu-Light` in the tail + `eframe`'s providers/rasterizer | `↻` is covered by Hack, `→ ◆ ✓` by JBM; only `⟳` has no face (§Glyph coverage) |
| Reading fonts off disk at runtime | `FontData::from_owned(std::fs::read(..))` | `include_bytes!` + `FontData::from_static` | Must work on wasm, where there is no filesystem; `main.rs:34` already sets the `include_bytes!` precedent |
| A DOM helper crate | `wasm-bindgen` wrappers for one `<pre>` | `web-sys` (`Document::create_element`, `Element::set_attribute`, `Node::append_child`) | Already a dependency; four extra feature flags, no new crate |
| Panic reporting on wasm | `console_error_panic_hook` (would be a new dep) | one `std::panic::set_hook` + `web_sys::console::error_1` | `PanicHookInfo`'s `Display` already carries message + location; the crate only adds a JS stack (see Q5) |
| Token renaming by regex | search-and-replace across the tree | let the compiler enumerate after deleting the old names | 283 `space::` uses in 30 files; the mapping is 1:1 so a wrong rename is a *value* bug the compiler cannot see |

## Runtime State Inventory

> This phase is a rename (spacing identifiers) *and* a preference-schema change, so runtime state is in scope even though no service is involved.

| Category | Items Found | Action Required |
|----------|-------------|------------------|
| **Stored data** | eframe persistence blob under key `smutje-client` (`state.rs:22` `pub const STORAGE_KEY: &str = "smutje-client";`). Native: file storage keyed by the window/app id (`eframe/src/native/file_storage.rs:17-37`), web: `localStorage`. Affected fields: `font_size` (today 10–22 clamp, `app.rs:147`, `app.rs:236`; becomes the 11–16 ladder), and a **new** `accent` field. | Code edit + tolerant read: `Persisted` is `#[serde(default)]` (`state.rs:26`), so an old blob without `accent` deserialises once `AccentSwatch: Default`. A stored `font_size` of 17–22 must **clamp to 16**, not reset to 13 — clamp in `ClientApp::new` next to the existing clamp, and let `apply()` clamp again. **No data migration is needed**; nothing is rewritten until the user changes a preference. |
| **Live service config** | None — no external service knows any of these names. Verified: no theme/token/font identifier leaves the client (grep for the `Colors` field names under `crates/` returns nothing; the only wire-visible value is `Platform`). | None |
| **OS-registered state** | None — no scheduled task, unit, plist, or registry key embeds a token, spacing or font name. The window title "Smutje" and the app id are unchanged by this phase. | None |
| **Secrets / env vars** | None — the phase reads no env var and writes no secret. The only credential handling in the client (`state.rs` token, `refresh_token`) is untouched. | None |
| **Build artifacts** | `target/` is an mbx-managed symlink; `target/wasm32-unknown-unknown/release/smutje-client.wasm` (15,375,696 B today) grows by the font bytes; `bins/client/dist/` (trunk output) does not exist locally because trunk is not installed. No stale artefact embeds an old name (`space::SM` etc. are identifiers, not runtime data). | Rebuild; record the new `.wasm` size in `docs/decisions.md` (D-09/D-22) |

**Canonical question — after every file in the repo is updated, what runtime systems still hold the old state?** One: a user's persisted `font_size` above 16, and their absent `accent` field. Both are handled by clamp + serde default.

## Existing Code Inventory (the phase's blast radius)

Every number below was counted or read in this session; `file:line` references are the exact call sites.

### `bins/client/src/theme.rs` (595 lines) — the phase's main file

| Item | Today |
|---|---|
| `Colors` | 29 `Color32` fields (`bg_app` … `user_bar`), `[VERIFIED: theme.rs:153-210]` |
| `Syntax` | 8 fields (`keyword`, `type_name`, `function`, `number`, `string`, `comment`, `line_number`, `current_line`), `[VERIFIED: theme.rs:213-231]` |
| Brand constants | `BRAND_NAVY`, `BRAND_CREAM`, `BRAND_RUST` (`theme.rs:142-146`); `PRESENCE` \[6\] and `PRESENCE_CURSOR` \[6\] (`theme.rs:239-258`) |
| `const fn` palettes | `dark()` (`theme.rs:298`), `light()` (`theme.rs:337`), `dark_syntax()` (`theme.rs:372`), `light_syntax()` (`theme.rs:387`), `presence()` is a plain `fn` |
| Lookup helpers | `colors(ctx)` `theme.rs:269`, `is_dark(&Colors)` `theme.rs:282`, `syntax_for(&Colors)` `theme.rs:288` |
| `space` | 6 rungs `XXS 2, XS 4, SM 8, MD 12, LG 16, XL 24` (`theme.rs:24-37`) → D-18 replaces with 13 numeric rungs |
| `radius` | `CHIP 4, CONTROL 6, CARD 8, DIALOG 12` (`theme.rs:40-49`) → D-20 adds `LARGE 16`, `SHEET 20` |
| `size` | `TOP_BAR 48, STATUS_BAR 30, SIDEBAR 232, CONTEXT_PANEL 340, TOUCH_TARGET 44, EMPHASIS_STROKE 2` (`theme.rs:52-65`) → D-20 adds `PHONE_BUTTON 48` |
| Margin helpers | `margin`, `margin_xy`, `margin_ltrb` (`theme.rs:68-88`) — keep (discretion item) |
| `apply` | clamps `10.0..=22.0` (`theme.rs:420`), sets two `Visuals`, then `all_styles_mut` with 5 `TextStyle`s derived from `font_size` (`Heading=+5`, `Body`, `Monospace`, `Button`, `Small=−1.5`) — `theme.rs:431-454` |
| `install_fonts` | inserts the literal name `"Hack"` at index 0 of both families (`theme.rs:405-416`) — Hack is a *default* font name, not one it adds |
| Tests | 3: `text_tokens_meet_contrast_floor` (15 declared pairs × 2 palettes, `theme.rs:541-574`), `presence_never_collides_with_the_agent`, `legacy_theme_names_still_deserialize` |

### Colour literals outside `theme.rs` (FOUND-05's exact scope)

`Color32::from_rgb` — **5** sites in 3 files:
- `ui/task_card.rs:13` `const TASK_MARKER: egui::Color32 = egui::Color32::from_rgb(0xc7, 0x92, 0xea);` → deleted by D-13
- `ui/mode_toggle.rs:9` `const ACTIVE_GROUND: egui::Color32 = egui::Color32::from_rgb(0x2a, 0x1c, 0x17);` → deleted by D-14
- `ui_terminal.rs:561`, `:564`, `:581` — the VT100 renderer (kept; the documented exception)

Other constructors: `Color32::TRANSPARENT` **21** sites, `Color32::WHITE` **1** (`ui/primitives.rs:161`, `on_fill`'s luma branch), `Color32::from_rgba*` **0**, `from_black_alpha`/`from_gray` **0**. `gamma_multiply` is used on tokens (`theme.rs:479`, `ui/message.rs:131`, `ui_editor.rs:1406`) — derived from a token, so it is not a literal.

### Type call sites

| Call | Count | Where |
|---|---|---|
| `.strong()` | **37** total, **16** in `ui/` | `ui/`: primitives 4, shell_block 2, permission_prompt 2, composer 2, top_bar 1, tool_line 1, task_card 1, mode_toggle 1, message 1, executor_option 1. Outside (not this phase): `ui_session` 4, `ui_main` 4, `components` 4, `ui_settings` 3, `app` 2, `ui_context` 2, `ui_editor` 1, `ui_login` 1 |
| `.small()` | 151 | everywhere in `ui/` + screens |
| `.monospace()` | 43 | tool/diff/terminal surfaces |
| `.heading()` | 2 | `ui/gallery.rs:49` and one screen |
| `.italics()` | 3 | `ui/thinking_block.rs:59` (+2 elsewhere) |
| `TextStyle::` direct | 24 | 19 `Monospace`, 2 `Button`, 1 `Heading`, 1 `Body`, 1 `Small` |
| `FontId::` literals | 7 | `ui/progress_steps.rs:45` (`proportional(9.0)`), `ui/primitives.rs:139` (`0.45 × diameter`), `components.rs:503` / `ui_editor.rs:1242` (fallback `monospace(12.0)`), `ui_terminal.rs:432,540` (terminal grid), `components.rs:498` `mono_font(ui)` |
| Wordmark | 1 | `ui/top_bar.rs:141-144` `RichText::new("smutje").monospace().strong().size(16.0)` → `Role::Wordmark` + `Weight::Bold` |
| Section label | 1 helper | `ui/primitives.rs:166-174` `section_label` (`.small().strong().text_muted`) → `Role::Label` + `Weight::Medium`, letter-spacing 1 px |

### Spacing call sites (283 uses, 30 files)

| Old name | Uses | New name (same value) |
|---|---|---|
| `space::SM` | 96 | `space::P8` |
| `space::XS` | 76 | `space::P4` |
| `space::MD` | 62 | `space::P12` |
| `space::XXS` | 24 | `space::P2` |
| `space::XL` | 14 | `space::P24` |
| `space::LG` | 11 | `space::P16` |

Files (all 30): `app.rs`, `components.rs`, `theme.rs`, `ui/{composer, context(ui_context), editor(ui_editor), executor_option, executor(ui_executor), gallery, jj_log_item, login(ui_login), main(ui_main), message, mode_toggle, permission_prompt, primitives, progress_steps, session(ui_session), settings(ui_settings), shell_block, sidebar, status_bar, tabs, task_card, terminal(ui_terminal), thinking_block, todo_list, tool_card, tool_line, top_bar}`. Helper calls: `margin(` 89, `margin_xy(` 10, `margin_ltrb(` 3.

### Other integration points

- `theme::colors(ctx)` — 25 call sites (enumerated in Pattern 3).
- `theme::install_fonts` — 1 call site, `app.rs:133`.
- `theme::apply` — 1 call site, `app.rs:239`; `apply_theme` key at `app.rs:234-237`; clamp at `app.rs:147`.
- `Persisted::font_size` default `13.0` (`state.rs:71`); slider `10.0..=20.0` step `0.5` (`ui_settings.rs:803`); hint text at `ui_settings.rs:810-813` claims "the bundled Hack face is used for both UI and code" — becomes false, must be reworded.
- `terminal_font_size` (untouched, D-11): `ui_settings.rs:849`, `ui_terminal.rs:409-411`, `state.rs:79`.
- Fixed chrome heights that bound the clipping check: `ui_main.rs:28` `.exact_size(size::TOP_BAR)`, `ui_main.rs:40,45` `.exact_size(size::STATUS_BAR)`, `ui_main.rs:36` `.exact_size(size::TOUCH_TARGET + space::XL)`.
- Test surface: **74** `#[test]`s in the client; the only frame test is `ui/gallery.rs:404-449` (`lay_out` + 2 tests at 1280×900 both palettes and 390×844 dark). No test module in `ui_main.rs`, `ui_session.rs`, `ui_settings.rs`, `ui_editor.rs`, `ui_login.rs`, `ui_context.rs`, `ui_terminal.rs`.

## Common Pitfalls

### Pitfall 1: Prepending all weights to one family renders the whole UI in one weight
**What goes wrong:** the natural loop inserts Regular, then Medium, then Bold at index 0. Final order is `[bold, medium, regular, Hack, …]`. All four NL faces have **identical** cmap coverage (1363 codepoints, measured), so Bold wins every character — headings *and* body text become 700 and the three-weight scale is invisible while every test still passes.
**Why it happens:** `Vec::insert(0, ..)` in a loop reverses the intended priority, and a fallback chain only asks the *next* face when the current one lacks the glyph.
**How to avoid:** one family per weight (Pattern 1), Regular alone leading `Proportional`/`Monospace`.
**Warning signs:** `grep` shows three `insert(0` calls in one loop; the wordmark and body text look identical; `theme::text(Weight::Regular, Role::Body)` and `(Weight::Bold, Role::Body)` produce the same family.

### Pitfall 2: A custom family with no fallback tail turns every unsupported glyph into tofu
**What goes wrong:** registering `Name("jb-mono-bold") = ["jbm-nl-bold"]` means a bold run containing `→` or CJK hits the end of the chain immediately: `→` is actually in JBM (fine), but CJK/emoji/`⟳` reach nothing, so even the *browser rasterizer* is bypassed on wasm because the family has no face to fall back through… and on native no provider is asked for a family whose chain is exhausted.
**Why it happens:** `FontFamily::Name` families are independent chains; they do not inherit from `Proportional`.
**How to avoid:** every named family repeats the full tail (`[own face, regular, Hack, Ubuntu-Light, egui-icons]`).
**Warning signs:** tofu only inside bold/italic runs; `has_glyphs` false for a character that renders in Regular.

### Pitfall 3: `has_glyphs` is read as "the user sees tofu"
**What goes wrong:** the wasm probe reports `cjk: missing` and the phase spends the pre-authorised CJK download (D-22) on a gap that is not visual, or conversely reports `ok` on native and assumes wasm matches.
**Why it happens:** `has_glyph` consults configured **and discovered** providers, never `GlyphRasterizer`s (verified doc comments quoted above). Native has fontique; wasm has the canvas rasterizer; the two answer different questions.
**How to avoid:** word the probe line as "bundled coverage", keep the browser observation (both widths) as the acceptance artifact, and only arm D-22 if the *browser* shows boxes.
**Warning signs:** the probe line disagrees with a screenshot; `has_glyphs` returns true on the desktop build for a face that was never bundled.

### Pitfall 4: `⟳` (and any `✓`-family glyph not in JBM) becomes tofu on wasm
**What goes wrong:** six refresh/reconnect affordances exist today: `↻` at `ui_settings.rs:331`, `ui_context.rs:324,466,677`, `ui_session.rs:144`; `⟳` at `ui_session.rs:138`. Measured coverage: JBM NL **lacks both**; Hack has `↻` but **not** `⟳`; Ubuntu-Light and egui-icons have neither. So `↻` keeps working via Hack, and `⟳` is tofu on wasm today and stays tofu after bundling.
**Why it happens:** the design's symbol set was assumed to exist in the bundled face; only `→ ◆ ✓ · − … ─ │ § — × ● ▾ ▸ ⚠ ⌘` do.
**How to avoid:** include `↻`/`⟳` in the fixture constant (so the probe reports them), and either swap `⟳` for a covered glyph (`↻` renders identical at 11 px) or accept a documented gap.
**Warning signs:** the reconnect button in a wasm build shows a box.

### Pitfall 5: The panic `<pre>` is invisible behind the canvas
**What goes wrong:** D-23 says the hook "replaces the boot splash". `#boot` is `position: fixed; inset: 0;` with **no** z-index, while `#smutje-canvas` is `position: fixed; inset: 0; … z-index: 1;` (`bins/client/index.html:44-74`). Writing the panic text into `#boot` puts it *behind* the canvas: a blank screen, which is exactly the failure D-23 exists to prevent.
**Why it happens:** the splash is only ever seen before the canvas paints, so the stacking order was never exercised.
**How to avoid:** create a **new** `<pre id="smutje-panic">` with its own high `z-index` (3), opaque background, `white-space: pre-wrap`, and append it to `document.body()`; optionally remove `#boot`.
**Warning signs:** a deliberate panic on the web build leaves the page unchanged.

### Pitfall 6: Calling the probe or `fonts_mut` before the first pass
**What goes wrong:** panic `No fonts available until first call to Context::run()` (`egui/src/context.rs:1379-1393`).
**How to avoid:** a `probed: bool` on `ClientApp`, run at the top of `update()`.
**Warning signs:** the client panics on startup only in release/wasm.

### Pitfall 7: The accent swatch is read from `ctx.data` before `apply()` wrote it
**What goes wrong:** `colors(ctx)` returns the default accent for the first frame(s) and the gallery's swatch row shows the wrong selection.
**How to avoid:** `apply()` is called from `ClientApp::new` (`app.rs:206` `app.apply_theme(&cc.egui_ctx, true);`) **before** the first frame, so the write always precedes any read; keep that ordering when the signature grows.

### Pitfall 8: Two of the three accent swatches cannot pass D-16 as written
**What goes wrong:** measured with the current formula — dark `#C9562A`: 4.31 on `bg_app`, 4.00 on `bg_panel`, 3.61 on `bg_raised` (all below 4.5); light `#F08A4B`: 2.21/2.49/2.04/2.07, light `#C9562A`: 3.84/4.33/3.55/3.61. The loop D-01 mandates fails on the second and third swatch before a line of UI is written.
**Why it happens:** §2.1's swatch list is a *palette* list (a rust family), not a contrast-checked one.
**How to avoid:** hand-tune the columns now (candidates measured below in §Contrast), record the values in `docs/ui-design.md` §2.1 and `docs/decisions.md`, and note the amendment.
**Warning signs:** the new contrast test is "temporarily" excluded for one swatch.

### Pitfall 9: `Syntax::line_number` fails in both themes
**What goes wrong:** D-17 puts all eight syntax colours on `bg_terminal`, `bg_raised` and `current_line`. Measured: dark `#6F7A93` → 4.19 / 3.64 / 3.90; light `#8A92A3` → 2.60 / 2.56 / 2.72. Seven of eight pass; the gutter does not.
**How to avoid:** darken/lighten the gutter hex as part of this phase (`#8A93A8` dark — measured 5.86/5.08/5.45, i.e. the same value as `comment`; `#5A6275` light — measured 5.09/5.00/5.31), and record the change.
**Warning signs:** the test is written to skip `line_number`.

### Pitfall 10: Renaming `space::SM` by regex silently changes a value
**What goes wrong:** `SM`→`P8` is right, but `XL`→`P24` vs `XL`→`P20` (both plausible "large" rungs) is a layout bug the compiler accepts. The old six are exactly `XXS=2, XS=4, SM=8, MD=12, LG=16, XL=24` (`theme.rs:24-37`), so the only correct mapping is `P2, P4, P8, P12, P16, P24`.
**How to avoid:** delete the six names in one commit and let `mbx build` enumerate all 283 sites; fix each with the mapping above. `margin()`, `margin_xy()`, `margin_ltrb()` stay (they are helpers, not rungs — discretion item).
**Warning signs:** a screen looks 4 px tighter and no test fails.

### Pitfall 11: `set_fonts` called per preference change re-rasterises the atlas every time
**What goes wrong:** the body-size slider writes `font_size`, `apply_theme` runs, and if `install_fonts` is called from `apply` too, the whole atlas is rebuilt per slider step (visible jank on a 15 MB wasm).
**How to avoid:** fonts once (`app.rs:134`), styles per change (`app.rs:239`).

### Pitfall 12: `theme::text` returning a `RichText` with the text pre-set
**What goes wrong:** a `RichText` built as `RichText::new("")` then reused loses the caller's string; conversely `RichText::new` with the caller's string forces `text()` to take the text as an argument and the signature drifts.
**How to avoid:** return a `TextStyle`-shaped value (a small `Tokens`/`Text` struct with `font_id`, `line_height`, `extra_letter_spacing`) and let call sites do `ui.label(t.text(..))`; or return `RichText` and require `theme::text(Weight, Role, text)`. Decide once, in the plan.

## Contrast: the measured matrix

Computed with the exact formula already in `theme.rs:518-534` (sRGB → linear at `0.04045` / `12.92`, exponent `2.4`; luminance `0.2126R + 0.7152G + 0.0722B`; ratio `(Lhi + 0.05)/(Llo + 0.05)`). Values below are this session's measurements, not estimates.

### Text tokens × the grounds they are actually drawn on

| Token | dark `bg_app` | `bg_panel` | `bg_raised` | `bg_terminal` | verdict |
|---|---|---|---|---|---|
| `text` | 15.28 | 14.18 | 12.79 | 14.75 | pass |
| `text_muted` | 9.29 | 8.62 | 7.77 | 8.96 | pass |
| `text_faint` | 6.45 | 5.99 | 5.40 | 6.23 | pass |
| `accent` (`#E06A34`) | 5.59 | 5.19 | 4.68 | 5.40 | pass (`bg_raised` is tight) |
| `accent_tint_text` on `accent_tint` | — | — | — | 10.63 | pass |
| `accent_on` (`bg_app`) on `accent` | — | — | — | 5.59 | pass |
| `success_fg` on `success_bg` | — | — | — | 9.35 | pass |
| `danger_fg` on `danger_bg` | — | — | — | 8.70 | pass |
| `success_button_fg` on `success_button_bg` | — | — | — | 7.90 | pass |
| `info` on `info_bg` | — | — | — | 7.48 | pass |
| `warning` on `bg_panel` | — | 10.38 | — | — | pass |
| `user_bar` on `bg_panel` | — | 7.27 | — | — | pass (bar, not text) |

Same set in **light** (app `#F4F1EA`, panel `#FFFFFF`, raised `#EDE8DD`, terminal `#EFEADF`): `text` 14.16/15.97/13.07/13.31 · `text_muted` 6.82/7.70/6.30/6.42 · `text_faint` 5.03/5.68/**4.65**/4.73 · `accent` (`#B7410E`) 4.93/5.56/**4.55**/4.64 · `accent_tint_text` on tint 6.80 · `success_fg` on `success_bg` 7.93 · `danger_fg` on `danger_bg` 7.68 · `success_button_fg` on `success_button_bg` 6.52 · `info` on `info_bg` 5.84 · `warning` on panel 5.93 · `user_bar` on panel 4.88. Every declared pair passes today, with two tight ones — treat **4.55 as the floor of the design** and do not darken `bg_raised`.

**Pairs that must NOT be declared** (they fail and nothing draws text there): `accent` on `info_bg`/`user_bubble` in dark (4.27), `accent` on `success_bg` (3.98), `danger` on `success_button_bg` (3.97). D-15's completeness assertion needs a rule for *which* grounds a token is declared against — declare the grounds the token is used on, and make the completeness check "every text token appears **at least once**" (D-15's own wording), not "against every ground".

### Syntax × `bg_terminal` / `bg_raised` / `current_line`

| Syntax | dark value | `bg_terminal` | `bg_raised` | `current_line` (`#131D33`) | verdict |
|---|---|---|---|---|---|
| `keyword` | `#C792EA` | 7.50 | 6.50 | 6.98 | pass |
| `type_name` | `#7AA7FF` | 7.56 | 6.55 | 7.03 | pass |
| `function` | `#F2D07A` | 12.09 | 10.49 | 11.25 | pass |
| `number` | `#E9C46A` | 10.80 | 9.36 | 10.05 | pass |
| `string` | `#74C69D` | 8.85 | 7.68 | 8.24 | pass |
| `comment` | `#8A93A8` | 5.86 | 5.08 | 5.45 | pass |
| `line_number` | `#6F7A93` | **4.19** | **3.64** | **3.90** | **FAIL** |
| `current_line` | `#131D33` | ground | — | — | ground |

| Syntax | light value | `bg_terminal` | `bg_raised` | `current_line` (`#F2EFE6`) | verdict |
|---|---|---|---|---|---|
| `keyword` | `#7B3FA0` | 5.72 | 5.62 | 5.97 | pass |
| `type_name` | `#1C5D99` | 5.69 | 5.59 | 5.94 | pass |
| `function` | `#8A5A00` | 4.94 | 4.85 | 5.15 | pass |
| `number` | `#8A5A00` | 4.94 | 4.85 | 5.15 | pass |
| `string` | `#1F6B3A` | 5.43 | 5.33 | 5.67 | pass |
| `comment` | `#5F6778` | 4.73 | 4.65 | 4.94 | pass (tight) |
| `line_number` | `#8A92A3` | **2.60** | **2.56** | **2.72** | **FAIL** |
| `current_line` | `#F2EFE6` | ground | — | — | ground |

**Measured candidate replacements for `line_number`:**
- dark: `#8A93A8` → 5.86 / 5.08 / 5.45 (reuses the comment value; simplest and already contrast-safe); `#8591AC` → 5.71 / 4.95 / 5.31; `#7E8AA6` → 5.22 / 4.52 / 4.85.
- light: `#5A6275` → 5.09 / 5.00 / 5.31; `#5F6778` → 4.73 / 4.65 / 4.94.

### The three accent swatches, measured

| Theme | Swatch | `bg_app` | `bg_panel` | `bg_raised` | `bg_terminal` | `accent_on` rule (bg_app vs white) |
|---|---|---|---|---|---|---|
| dark | `#E06A34` (Rust, default) | 5.59 | 5.19 | 4.68 | 5.40 | bg_app 5.59 beats white 3.34 → `bg_app` |
| dark | `#F08A4B` | 7.51 | 6.97 | 6.29 | 7.25 | bg_app 7.51 beats white 2.49 → `bg_app` |
| dark | `#C9562A` | **4.31** | **4.00** | **3.61** | **4.16** | neither clears 4.5 (4.31 vs 4.33) |
| light | `#B7410E` (Rust, default) | 4.93 | 5.56 | 4.55 | 4.64 | white 5.56 → `white` |
| light | `#F08A4B` | **2.21** | **2.49** | **2.04** | **2.07** | — |
| light | `#C9562A` | **3.84** | **4.33** | **3.55** | **3.61** | — |

**Measured candidate dark replacement for swatch 3:** `#D96A38` → 5.40 / 5.01 / 4.52 / 5.21 (min 4.52); `#E07A45` → 6.26 / 5.81 / 5.24 / 6.05 (min 5.24, comfortable). `#D96A38` is the closest to `#C9562A`.

**Measured candidate light replacements** (need ≥ 4.5 on all four light grounds): `#A0451A` → 5.54 / 6.25 / 5.11 / 5.21 (min 5.11); `#9C4418` → 5.72 / 6.45 / 5.28 / 5.38 (min 5.28); `#A84418` → 5.31 / 5.99 / 4.90 / 4.99 (min 4.90).

The `accent_tint` / `accent_tint_text` pairs for the new swatches must be *chosen*, not derived (D-03): the existing Rust pair (`#E3C3B3` on `#22170F`) measures **10.63**, and the light pair (`#8A3A17` on `#FBEDE4`) measures **6.80** — reuse that shape and re-measure per swatch.

## Glyph coverage: measured, per face

Fixture classes D-21 names, checked against each face's cmap with `fontTools` this session:

| Class | Characters | JBM NL (all 4 faces) | Hack (egui default) | Ubuntu-Light | egui-icons |
|---|---|---|---|---|---|
| letters/digits | `AaZz09` | ✅ | ✅ | ✅ | — |
| arrows | `→ ← ↑ ↓` | ✅ (`→` verified) | ✅ | ❌ | ❌ |
| ticks | `✓` | ✅ | ❌ | ❌ | ❌ |
| marks | `◆ ● ▾ ▸ ⚠ ⌘ × − … § — ·` | ✅ all | partial (`✓ ⚠ ⌘ ⟳` missing) | partial | — |
| refresh | `↻` | ❌ | ✅ | ❌ | ❌ |
| refresh alt | `⟳` | ❌ | ❌ | ❌ | ❌ |
| CJK | `日本語` | ❌ | ❌ | ❌ | ❌ |
| emoji | `🚀` | ❌ | ❌ | ❌ | ❌ (`NotoEmoji-Regular` has it, but only with `monochrome_emoji_fonts`) |

**Consequence for the probe fixture constant:** it must include `↻` and `⟳` (real call sites), and must distinguish "bundled face has it" from "the platform draws it". Bundling JBM actually *fixes* existing wasm tofu — `→ ◆ ✓ ⚠` previously fell through Hack/Ubuntu in the `Proportional` chain (Ubuntu-Light alone lacks all four) and now resolve in JBM.

## Code Examples

### The panic hook (wasm only, no new dependency)

```rust
// Source: web-sys 0.3 signatures verified in the registry:
//   Document::create_element(&self, local_name: &str) -> Result<Element, JsValue>
//   Document::body(&self) -> Option<HtmlElement>            (gen_Document.rs:164, 2081)
//   Node::append_child, Element::set_attribute              (gen_Node.rs / gen_Element.rs:667)
// Requires adding these web-sys features: "Element", "HtmlElement", "Node", "console"
#[cfg(target_arch = "wasm32")]
fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let text = format!("smutje panicked\n\n{info}");
        web_sys::console::error_1(&wasm_bindgen::JsValue::from_str(&text));
        let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return };
        let Ok(pre) = doc.create_element("pre") else { return };
        let _ = pre.set_attribute("id", "smutje-panic");
        // z-index 3: the canvas is z-index 1 and #boot has none (index.html:44-74)
        let _ = pre.set_attribute(
            "style",
            "position:fixed;inset:0;z-index:3;margin:0;padding:24px;overflow:auto;\
             background:#0b0e10;color:#f08a80;white-space:pre-wrap;\
             font:12px/1.5 ui-monospace,SFMono-Regular,Menlo,Consolas,monospace",
        );
        pre.set_text_content(Some(&text));
        if let Some(body) = doc.body() {
            let _ = body.append_child(&pre);
        }
    }));
}
```

### Reading the palette's own numbers in a test (no rendering)

```rust
// Source: epaint 0.37 — Fonts::new / layout_no_wrap / Galley::size
//   (text/fonts.rs:94, text/fonts.rs:460, text/text_layout_types.rs:945)
#[test]
fn a_bold_run_fits_a_fixed_height_row() {
    let fonts = egui::epaint::text::Fonts::new(
        egui::epaint::text::TextOptions::default(),
        crate::theme::font_definitions(),
    );
    for weight in [Weight::Regular, Weight::Bold] {
        let id = egui::FontId::new(13.0, weight.family());
        let height = fonts.layout_no_wrap("smutje".to_owned(), id, egui::Color32::WHITE)
            .size().y;
        // The status bar is 30 px and the top bar 48 px (theme::size).
        assert!(height <= crate::theme::size::STATUS_BAR,
            "{weight:?} row is {height} in a 30 px bar");
    }
}
```
`Fonts::new` needs an owned `Fonts` (mut), so bind `let mut fonts = …` and drop the `#[test]` helper's immutability. `TextOptions` is `epaint::text::TextOptions` (Default verified, `text/mod.rs:72-81`).

### The probe line, first frame only

```rust
// Source: Context::fonts_mut (egui/src/context.rs:1379-1393)
//         FontsView::has_glyphs (epaint/src/text/fonts.rs:370)
if !self.probed {
    self.probed = true;
    let line = ctx.fonts_mut(|f| {
        let id = FontId::new(13.0, FontFamily::Proportional);
        let classes = [("letters", FIXTURE_LETTERS), ("arrows", FIXTURE_ARROWS), /* … */];
        classes.iter()
            .map(|(name, sample)| format!("{name} {}", if f.has_glyphs(&id, sample) { "ok" } else { "—" }))
            .collect::<Vec<_>>()
            .join(" · ")
    });
    log_line(&line);                       // wasm: console::log_1 ; native: eprintln!
    ctx.data_mut(|d| d.insert_temp(probe_id(), line)); // gallery header reads it
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|---|---|---|---|
| Per-face glyph rasterisation inside `epaint` alone | `harfrust` 0.12 shaping + `skrifa` 0.44 metrics + `vello_cpu` 0.2 rasterising, plus `FontProvider`/`GlyphRasterizer` extension points | epaint 0.37.0 (verified in `Cargo.lock` and the dependency block) | §2.2's "cosmic-text or parley integrated with egui" is satisfied by the framework; no integration work, no extra crate |
| One global font atlas, fixed `FontDefinitions` | `FontProvider` (configured + discovered) and `GlyphRasterizer` extension points | 0.37 | Native gets OS fallback for free; web gets browser fonts for free — the "bundle CJK or ship boxes" dilemma is gone |
| `SidePanel` / `TopBottomPanel` | `Panel::left/right/top/bottom` | 0.37 | (Out of scope here; noted so the plan does not copy old snippets) |
| `TextStyle` as the only size carrier | `RichText::size/family/line_height/extra_letter_spacing` + `TextStyle::Name` | long-standing, but underused in-repo | The role table can stay in one function instead of in the style map |

**Deprecated / obsolete in this repo after the phase:**
- `space::{XXS,XS,SM,MD,LG,XL}` — deleted (D-18).
- `TASK_MARKER` (`ui/task_card.rs:13`), `ACTIVE_GROUND` (`ui/mode_toggle.rs:9`) — deleted (D-13/D-14).
- `RichText::strong()` as a weight — replaced by families in `ui/` (FOUND-03).
- The comment in `theme.rs:400-404` ("until that font (and its licence) ships in the repository, egui's built-in Hack carries…") — false after this phase.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | JetBrains Mono v2.304 (2023-01-14) is the right version to pin; no newer release exists upstream | Standard Stack | LOW — verified as GitHub's `releases/latest`; a newer tag would change bytes and sizes, not the mechanism. Re-check the tag at execution time and record whatever is pinned. |
| A2 | `⟳` (U+27F3) in `ui_session.rs:138` should be swapped for a covered glyph rather than bundled | Pitfall 4 | LOW — it is one call site and a copy change; the alternative (bundle a symbols face) contradicts D-09 |
| A3 | The emoji class in the fixture will show `—` under `has_glyphs` but render in the browser; no emoji face is needed | Pattern 4 / Q3 | MEDIUM — if a real browser shows boxes for emoji, D-22's pre-authorised contingency (CJK) does not cover it; the fallback is the `monochrome_emoji_fonts` feature (+742,936 B) |
| A4 | D-02's `#F08A4B` / `#C9562A` are the *dark-column* swatches, and both light values are new | Contrast | MEDIUM — under the other reading the two light hexes are fixed and simply cannot pass D-16; the plan must pick the reading and record it |
| A5 | `Persisted.font_size` values above 16 should clamp to 16, not reset to 13 | Runtime State Inventory | LOW — clamp is the least surprising behaviour and matches today's clamp at `app.rs:147` |
| A6 | A subset font (no hinting) is an acceptable *optional* optimisation, not a requirement | Standard Stack / Q6 | LOW — OFL permits it (no Reserved Font Name); the phase can ship full faces and still meet every criterion |
| A7 | `mbx build -p smutje-client --target wasm32-unknown-unknown --release` produces the size number D-09 asks for, even though trunk is absent | Environment Availability | LOW — the cargo artefact is the honest available figure; a trunk-processed size is smaller (wasm-bindgen + strip) and can be quoted additionally |

## Open Questions (all seven resolved)

> Settled before planning; every answer below is implemented by a plan in this phase.
> Q1–Q5 were settled by the orchestrator, Q6–Q7 by the planner, and none remains open.

| # | Question | Resolved answer | Owner |
|---|---|---|---|
| Q1 | How does `theme::text(Weight, Role)` see the base size? | `theme::type_scale(ctx)` → `TypeScale::text(Weight, Role)`; the scale is written into `ctx.data` by `apply`, no global atomic. Deviation from FOUND-03's literal signature recorded in `docs/decisions.md`. | 01-01 |
| Q2 | Dark accent `#C9562A` fails D-16 on every dark ground | Shipped `#D96A38` (min 4.52) as the nearest passing value; the correction is recorded in `docs/ui-design.md` §2.1 and `docs/decisions.md`. | 01-03 |
| Q3 | Does D-22's contingency cover what actually fails? | No. Plan the browser observation first; bundle no CJK and no emoji face. CJK boxes arm the pre-authorised subset face; emoji-only boxes are a new decision to escalate. | 01-07 |
| Q4 | The two `line_number` hexes must change but D-15/D-17 do not authorise hex edits | In-scope token correction: dark `#8591AC`, light `#5A6275`, recorded with the accent corrections. | 01-03 |
| Q5 | D-07's `LayoutClass::Phone +1` has no `LayoutClass` yet | A width boolean (`viewport_rect().width() < 600.0`) is part of the applied-theme key, so Phase 2 only swaps the boolean for `LayoutClass::Phone`. | 01-03 |
| Q6 | Full faces or subsets? | Full faces (D-09's literal reading); the measured wasm cost is recorded and subsetting stays a later optimisation with its own recipe. | 01-01, 01-08 |
| Q7 | Where does the probe's line live for the gallery header? | A `ctx.data` temp entry read in the gallery header; no new `Gallery` field and no constructor change. | 01-07 |

1. **How does `theme::text(Weight, Role)` see the base size?**
   - What we know: D-06 fixes the call-site shape; D-05/D-08 need the base *number* at call time; 25 existing call sites already take `ctx`.
   - What's unclear: whether a `TypeScale` token per screen counts as a D-06 deviation.
   - Recommendation: implement `theme::type_scale(ctx)` → `t.text(Weight, Role)` (Pattern 2), record the deviation and its reason in `docs/decisions.md`. It preserves "call sites name a role, not a number", stays parallel-test-safe, and carries line height. Avoid the global atomic.

2. **The dark accent swatch `#C9562A` fails D-16 on every dark ground.**
   - What we know: 4.31 / 4.00 / 3.61 / 4.16; `#D96A38` measures 4.52 minimum and `#E07A45` 5.24.
   - What's unclear: whether the user prefers "closest to the design" (`#D96A38`) or "comfortable headroom" (`#E07A45`).
   - Recommendation: `#D96A38`, recorded as a §2.1 amendment in `docs/decisions.md`; the user-visible swatch stays recognisably the same rust.

3. **Does D-22's contingency cover what actually fails?**
   - What we know: the pre-authorised fallback is a *subset CJK* face. The measured gaps are CJK **and** emoji, and the browser rasterizer probably covers both visually.
   - What's unclear: what the real browser shows for emoji (colour glyphs via `Apple Color Emoji` / `Noto Color Emoji` are in the rasterizer's CSS stack: `canvas_glyphs.rs` uses `system-ui, sans-serif, "Apple Color Emoji", "Segoe UI Emoji", "Noto Color Emoji"` for non-`Monospace` families).
   - Recommendation: run the acceptance observation first; if only emoji fail, escalate as a new decision (the CJK contingency does not apply) rather than spending the CJK download.

4. **The two `line_number` hexes must change but D-15/D-17 do not authorise hex edits.**
   - What we know: measured failures in both themes; measured safe replacements above.
   - Recommendation: treat as an in-scope token correction (FOUND-07 cannot be met otherwise) and record it in `docs/decisions.md` under the same entry as the accent corrections. If the user prefers no palette change, the alternative is to declare `line_number` a non-text/decorative token — but D-17 explicitly names it.

5. **D-07's `LayoutClass::Phone +1` has no `LayoutClass` yet.**
   - What we know: FOUND-02/LayoutClass is Phase 2; today screens use ad-hoc width tests (`ui_main.rs:25` `available_width() < 720.0`, `ui_settings.rs:170` `viewport.width() < 640.0`, etc.).
   - What's unclear: whether Phase 1 should introduce a temporary boolean or defer the +1.
   - Recommendation: `apply()` takes the scale base it is given; `ClientApp::apply_theme` computes `phone = ctx.screen_rect().width() < 600.0` (matching §7's "below ~600 px use the phone layout") **and includes it in the applied-theme key**, so Phase 2 only has to swap the boolean for `LayoutClass::Phone`. Note the key change: today's key is `(theme, font_size)` at `app.rs:234-237` — a width-driven +1 needs the boolean in that tuple or it will not re-apply on resize.

6. **Full faces or subsets?**
   - What we know: +839,464 B raw (+410 KB gzip / +342 KB brotli) vs ≈ +210 KB for four subsets; the baseline `.wasm` is 15,375,696 B.
   - Recommendation: ship full faces (D-09's literal reading, simplest provenance, no build step). Record the measured cost. Subsetting is a later optimisation with its own recorded recipe.

7. **Where does the probe's line live for the gallery header?**
   - What we know: `Gallery::show(&mut self, ui, colors)` has `ui`, so `ui.ctx()` is available; `ctx.data_mut` is already the accent's home.
   - Recommendation: `ctx.data_mut` temp entry, read in the gallery header; no new field on `Gallery` and no change to its constructor.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|-------------|-----------|---------|----------|
| `mbx` | every Cargo command (AGENTS.md) | ✓ | 1.30.0 (`/home/caos/.cargo/bin/mbx`) | — (no plain `cargo`; `target/` is an mbx symlink) |
| `rustc` / `cargo` | build/test | ✓ | 1.95.0 | — |
| `wasm32-unknown-unknown` target | FOUND-12, size measurement | ✓ | pinned in `rust-toolchain.toml` (`targets = ["wasm32-unknown-unknown"]`) | — |
| `trunk` | `scripts/web-e2e.sh`, served-size measurement | ✗ | — | `scripts/web-e2e.sh` already **skips with a message** when trunk is absent (lines 17-20); measure with `mbx build … --release` instead |
| `chromium` / `google-chrome` | the D-21 browser observation | ✓ | `/usr/bin/chromium`, `/usr/bin/google-chrome` | `firefox` also present |
| `docker` or `podman` | `scripts/web-e2e.sh` (Postgres) | ✓ | `docker` at `~/.rd/bin/docker`, `podman` at `/usr/bin/podman` | — |
| `python3` + `fontTools` | only the *research* measurements (not the build) | ✓ | fontTools 4.68.0 | — |
| network access to `github.com/JetBrains/JetBrainsMono` | one-time asset download | ✓ (release API 200; archive fetched) | — | vendor the files once and commit them; the phase only needs the bytes |

**Missing dependencies with no fallback:** none — the phase can complete with what is installed. Note the web acceptance *skips* without trunk, so the browser observation and the panic-hook check are manual, which is exactly what D-21/D-23 describe.

**Missing dependencies with fallback:** `trunk` (skip path exists; size measured from the cargo artefact).

## Validation Architecture

> `.planning/config.json`'s `workflow` section does not set `nyquist_validation` → treat as **enabled**.

### Test Framework

| Property | Value |
|----------|-------|
| Framework | built-in `#[test]` — `bins/client` declares only `[[bin]]`, so every test is a `#[cfg(test)]` module inside the crate (74 tests today) |
| Config file | none — no `tests/` directory for the client; tests live beside the code |
| Quick run command | `mbx test -p smutje-client` (verified this session: `--no-run` finished in 3.48 s from the mbx cache) |
| Full suite command | `mbx test --workspace` |
| Wasm check | `mbx build -p smutje-client --target wasm32-unknown-unknown` (CI runs the same, `.github/workflows/ci.yml:92-93`) |
| Lints | `mbx clippy --workspace --all-targets -- -D warnings` · `mbx fmt --all` |
| Licence policy | `mbx deny check` |

### Phase Requirements → Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|--------------|
| FOUND-03 | three weights resolve to three distinct families; no `.strong()` left in `ui/` | unit + source scan | `mbx test -p smutje-client theme::tests` and the scan test | ❌ Wave 0 (`theme::tests::weights_are_distinct_families`, `ui::tests::no_strong_in_ui`) |
| FOUND-03 | a bold run in a fixed-height row does not clip | unit (galley height) | `mbx test -p smutje-client a_bold_run_fits_a_fixed_height_row` | ❌ Wave 0 |
| FOUND-04 | four NL faces installed; regular leads both built-in families; licence file present | unit | `mbx test -p smutje-client font_definitions` | ❌ Wave 0 |
| FOUND-05 | no `Color32::from_rgb` outside `theme.rs`/`ui_terminal.rs` | source scan | `mbx test -p smutje-client colour_literals_live_only_in_theme` | ❌ Wave 0 |
| FOUND-06 | all thirteen rungs exist, the six semantic names are gone, every rung has a call site | unit + source scan | `mbx test -p smutje-client space_` | ❌ Wave 0 |
| FOUND-07 | every text token ≥ 4.5:1 on its declared grounds, 3 swatches × 2 themes | unit | `mbx test -p smutje-client every_text_token_clears` | ⚠️ exists in weaker form: `theme::tests::text_tokens_meet_contrast_floor` (`theme.rs:541-574`) — extend it, don't duplicate it |
| FOUND-12 | the fixture constant is covered by the bundled faces on native | unit (galley layout) | `mbx test -p smutje-client fixture_` | ❌ Wave 0 |
| FOUND-12 | wasm compiles with hook + probe | build | `mbx build -p smutje-client --target wasm32-unknown-unknown` | ✅ CI already runs it |
| criterion 5 | gallery lays out at 1440×900 and 390×844 in both themes | frame test | `mbx test -p smutje-client ui::gallery` | ⚠️ exists at 1280×900 + 390×844 dark (`gallery.rs:438-449`); add 1440 and light-at-390 |
| D-09/D-22 | wasm font cost | measurement | `mbx build -p smutje-client --target wasm32-unknown-unknown --release` then `stat -c%s target/wasm32-unknown-unknown/release/smutje-client.wasm` | ✅ measured this session: 15,375,696 B baseline |

### Sampling Rate

- **Per task commit:** `mbx test -p smutje-client` (fast — the crate rebuilds in seconds from the mbx cache).
- **Per wave merge:** `mbx fmt --all && mbx clippy --workspace --all-targets -- -D warnings && mbx test --workspace`.
- **Phase gate:** the wasm build + `mbx deny check`, plus the manual browser observation (probe line and panic `<pre>`) before `/gsd-verify-work`.

### Wave 0 Gaps

- [ ] `bins/client/src/theme.rs` `#[cfg(test)]` — grow `text_tokens_meet_contrast_floor` into the declared-table + completeness test (FOUND-07), add the three-swatch loop (D-01) and the syntax matrix (D-17).
- [ ] `bins/client/src/theme.rs` — `weights_are_distinct_families` (three `FontFamily::Name` values differ; Regular alone leads `Proportional`/`Monospace`) and `named_families_repeat_the_fallback_tail`.
- [ ] a new source-scan test (D-12) — recursive walk from `env!("CARGO_MANIFEST_DIR")/src`; allowlist `theme.rs` + `ui_terminal.rs`; assert the `Color32::from_rgb` count and that `space::{XXS,XS,SM,MD,LG,XL}` no longer occur.
- [ ] `bins/client/src/ui/gallery.rs` — add the 1440×900 case and light-at-390 to `lay_out` (`gallery.rs:412-432`); it already clears `textures_delta`, which is required or epaint panics.
- [ ] one shared fixture constant, three consumers (native test, wasm probe, gallery header): letters, arrows, ticks, `↻ ⟳`, CJK, emoji.
- [ ] no framework install and no new dev-dependency.

### Manual acceptance artifacts (recorded in the phase evidence, not CI)

1. The probe line as printed in the browser console and as shown in the gallery header, at 1440 and 390 width.
2. A gallery screenshot in both themes at both widths.
3. A deliberate panic on the web build showing the `<pre>` (D-23), then reverted.

## Security Domain

> `security_enforcement` is true. The honest answer for this phase is that it **adds no attack surface**: it changes static client-side constants, compiles four font files into the binary, and writes one DOM node on panic. No input is parsed, no network call is added, no credential is read, no file is written.

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | untouched — `state.rs` token handling is not modified |
| V3 Session Management | no | untouched |
| V4 Access Control | no | untouched |
| V5 Input Validation | no | no new input path. The only string handling added is `format!` over `PanicHookInfo` (a `Display` impl) written via `set_text_content`, which does not parse HTML — no injection into the page is possible; the panic text never reaches `inner_html` |
| V6 Cryptography | no | no crypto added; the contrast helpers are arithmetic |
| V14 Configuration | marginal | `Persisted` gains one enum field behind `#[serde(default)]`; an unknown/invalid value degrades to `Default` |

### Known Threat Patterns for this stack

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| A panic message leaking secrets into a visible `<pre>` on a shared screen | Information disclosure | The payload is whatever the panicking code formatted; `AGENTS.md` already forbids logging secrets. The hook must print `PanicHookInfo` and nothing else — one review line in the plan. |
| Supply-chain substitution in the font download | Tampering | Fetch once from the official release URL, commit the bytes, pin the version (`v2.304`) in `docs/decisions.md`. No runtime fetch, no build-time download. |
| Font-parsing bugs reached from untrusted font data | Elevation of privilege | Bytes are compile-time constants from a pinned upstream release; `deny.toml` already carries `RUSTSEC-2026-0192` (ttf-parser via eframe) with a documented reason. This phase introduces no new parser. |
| Dependency confusion via a "font helper" crate | Tampering | **No new crate** — the largest security decision this phase makes (see Package Legitimacy Audit). |

## Sources

### Primary (HIGH confidence — read or measured in this session)

- `Cargo.lock` (workspace) — `egui` 0.37.0, `eframe` 0.37.0, `epaint` 0.37.0, `epaint_default_fonts` 0.37.0, `harfrust` 0.12.0, `skrifa` 0.44.0, `fontique` 0.11.1, `vello_cpu` 0.2.0.
- `epaint-0.37.0/src/text/`: `font_id.rs`, `font_data.rs`, `font_definitions.rs`, `fonts.rs`, `font_provider.rs`, `text_layout.rs`, `text_layout_types.rs`, `font_tweak.rs` — the weight-is-family model, `has_glyph(s)` semantics, `MissingGlyphPolicy`, the fake-italic shear.
- `egui-0.37.0/src/`: `context.rs` (`fonts`, `fonts_mut`, `set_fonts`, `add_font`, `data_mut`), `widget_text.rs` (`strong`, `line_height`, `extra_letter_spacing`), `style.rs` (`TextStyle`), `util/id_type_map.rs` (`insert_temp`/`get_temp`).
- `eframe-0.37.0/src/`: `native/epi_integration.rs` (system fonts are native-only), `web/app_runner.rs` + `web/canvas_glyphs.rs` (the unconditional browser glyph rasterizer), `Cargo.toml` (default features).
- `web-sys-0.3.107/src/features/`: `gen_Document.rs`, `gen_Element.rs`, `gen_Node.rs`, plus the `Cargo.toml` feature names.
- `https://github.com/JetBrains/JetBrainsMono` release `v2.304` — `JetBrainsMono-2.304.zip`: face sizes, cmaps, `OFL.txt`.
- `epaint_default_fonts-0.37.0/fonts/`: `Hack-Regular.ttf`, `Ubuntu-Light.ttf`, `egui-icons.ttf` + `egui-icons.txt`, `NotoEmoji-Regular.ttf` — cmaps.
- Repository files (full reads or the cited ranges): `bins/client/src/theme.rs` (all 595 lines), `ui/gallery.rs` (all 450), `main.rs` (all 119), `platform.rs` (all 190), `bins/client/index.html` (all 100), `bins/client/Cargo.toml`, `bins/client/Trunk.toml`, `Cargo.toml`, `rust-toolchain.toml`, `deny.toml`, `scripts/web-e2e.sh`, `.github/workflows/ci.yml`, `state.rs:1-80`, `ui/primitives.rs:120-239`, `ui/task_card.rs`, `ui/mode_toggle.rs`, `ui/thinking_block.rs`, `ui/top_bar.rs:134-160`, `ui_settings.rs:780-870`, `components.rs:490-520`, `docs/ui-design.md:21-140,226-249`, `docs/decisions.md:557-585`, `.planning/REQUIREMENTS.md`, `.planning/phases/01-typography-and-design-tokens/01-CONTEXT.md`.
- Measurements run this session: `mbx test -p smutje-client --no-run` (3.48 s), `mbx build -p smutje-client --target wasm32-unknown-unknown --release` (42.22 s → 15,375,696 B), `gzip -9`/`brotli -q11` over the four faces, `fontTools` cmap checks on eight faces, the WCAG arithmetic over both palettes and three swatches.

### Secondary (MEDIUM confidence)

- `.planning/research/STACK.md` — agrees on harfrust and on system fonts being native-only; its font-install snippet **must not be copied verbatim** (prepends all weights to one family → Pitfall 1), and its claim that `FontDefinitions::default()` "keeps egui's fallbacks (emoji, symbols)" is imprecise: emoji faces exist only with the `monochrome_emoji_fonts` feature, which is off.
- `.planning/research/PITFALLS.md` #1 (`.strong()` is a colour), #6, #7, #13 — re-verified in source; the line numbers there are stale, the mechanisms are not.

### Tertiary (LOW confidence)

- None relied on. Every number above was either read from a file or produced by a command in this session.

## Metadata

**Confidence breakdown:**
- Standard stack: **HIGH** — versions from `Cargo.lock`, pipeline read in the vendored source, assets downloaded and measured. No dependency is added, so there is no version-compatibility guess anywhere.
- Architecture: **HIGH** for the font model, probe semantics, panic hook and accent plumbing (all read in source); **MEDIUM** for the `TypeScale` mechanism (Q1), which is a design choice inside D-06 rather than a verified API.
- Pitfalls: **HIGH** — 1-4 and 8-10 rest on measured data (cmap coverage, contrast arithmetic, call-site counts); 5, 6, 11 on source lines; 7 and 12 on this repo's own ordering.
- Palette corrections: **HIGH** on the measurements; **MEDIUM** on which reading of D-02 the user intended (A4) and on the chosen replacement hexes (a discretion item).

**Research date:** 2026-11-16
**Valid until:** 2027-01-15 (framework pinned at 0.37.0; the only time-sensitive input is the JetBrains Mono release, whose latest tag has been stable since 2023-01-14)



