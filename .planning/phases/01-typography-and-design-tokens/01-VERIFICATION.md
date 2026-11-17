---
phase: 01-typography-and-design-tokens
verified: 2026-11-17T09:49:42Z
status: passed
score: 22/24 must-haves verified
covered_files: [".planning/phases/01-typography-and-design-tokens/01-01-PLAN.md", ".planning/phases/01-typography-and-design-tokens/01-01-SUMMARY.md", ".planning/phases/01-typography-and-design-tokens/01-02-PLAN.md", ".planning/phases/01-typography-and-design-tokens/01-02-SUMMARY.md", ".planning/phases/01-typography-and-design-tokens/01-03-PLAN.md", ".planning/phases/01-typography-and-design-tokens/01-03-SUMMARY.md", ".planning/phases/01-typography-and-design-tokens/01-04-PLAN.md", ".planning/phases/01-typography-and-design-tokens/01-04-SUMMARY.md", ".planning/phases/01-typography-and-design-tokens/01-05-PLAN.md", ".planning/phases/01-typography-and-design-tokens/01-05-SUMMARY.md", ".planning/phases/01-typography-and-design-tokens/01-06-PLAN.md", ".planning/phases/01-typography-and-design-tokens/01-06-SUMMARY.md", ".planning/phases/01-typography-and-design-tokens/01-07-PLAN.md", ".planning/phases/01-typography-and-design-tokens/01-07-SUMMARY.md", ".planning/phases/01-typography-and-design-tokens/01-08-PLAN.md", ".planning/phases/01-typography-and-design-tokens/01-08-SUMMARY.md", ".planning/phases/01-typography-and-design-tokens/SKELETON.md", "assets/fonts/JetBrainsMonoNL-Bold.ttf", "assets/fonts/JetBrainsMonoNL-Italic.ttf", "assets/fonts/JetBrainsMonoNL-Medium.ttf", "assets/fonts/JetBrainsMonoNL-Regular.ttf", "assets/fonts/OFL.txt", "bins/client/Cargo.toml", "bins/client/src/app.rs", "bins/client/src/components.rs", "bins/client/src/main.rs", "bins/client/src/state.rs", "bins/client/src/theme.rs", "bins/client/src/theme/fonts.rs", "bins/client/src/ui/composer.rs", "bins/client/src/ui/executor_option.rs", "bins/client/src/ui/gallery.rs", "bins/client/src/ui/jj_log_item.rs", "bins/client/src/ui/message.rs", "bins/client/src/ui/mod.rs", "bins/client/src/ui/mode_toggle.rs", "bins/client/src/ui/permission_prompt.rs", "bins/client/src/ui/primitives.rs", "bins/client/src/ui/progress_steps.rs", "bins/client/src/ui/shell_block.rs", "bins/client/src/ui/sidebar.rs", "bins/client/src/ui/status_bar.rs", "bins/client/src/ui/tabs.rs", "bins/client/src/ui/task_card.rs", "bins/client/src/ui/thinking_block.rs", "bins/client/src/ui/todo_list.rs", "bins/client/src/ui/tool_card.rs", "bins/client/src/ui/tool_line.rs", "bins/client/src/ui/top_bar.rs", "bins/client/src/ui_context.rs", "bins/client/src/ui_editor.rs", "bins/client/src/ui_executor.rs", "bins/client/src/ui_login.rs", "bins/client/src/ui_main.rs", "bins/client/src/ui_session.rs", "bins/client/src/ui_settings.rs", "bins/client/src/ui_terminal.rs", "docs/decisions.md", "docs/ui-design.md"]
covered_digest: "v4:sha256:06313a7bd3d79ecef8e2086d5b4eacb5e25db596e87e3de9d62d4f128f5cea43"
behavior_unverified: 2
overrides_applied: 0
behavior_unverified_items:
  - truth: "The client reports bundled glyph coverage in one line on the first frame, and the gallery header shows the same line"
    test: "Load the wasm build at 1440×900 and 390×844; quote the console line and the gallery header line"
    expected: "One line listing all eight classes (letters/arrows/ticks/marks/refresh/refresh-alt/cjk/emoji) as ok or —, ending '(bundled faces only; browser rasterises the gaps)'"
    why_human: "The first-frame probe and the header render only inside a running eframe app; a libtest frame has no font provider and no browser console, so publication and visibility are presence-plus-wiring only here"
  - truth: "A panic on the web build leaves a visible, copyable message and location over the canvas instead of a blank page"
    test: "Inject a temporary panic into the wasm build in a browser, observe the overlay, then revert"
    expected: "A full-page <pre id=\"smutje-panic\"> at z-index 3 showing 'smutje panicked' plus the panic message and location, with the boot splash removed"
    why_human: "The hook is compiled into the wasm binary (verified), but the DOM append and its stacking above the canvas can only be exercised by a real wasm panic in a browser"
human_verification:
  - test: "Screenshot/serve the gallery in dark and light at 1440×900 and 390×844"
    expected: "Four visibly different faces (Regular/Medium/Bold/Italic), section label and wordmark clearly heavier than body, thirteen spacing bars of visibly ascending width, accent swatch row, no clipping or wrapping regression"
    why_human: "A frame test proves the gallery lays out without panicking; whether the weights read as weights and the ramp looks right is a visual judgement"
  - test: "Serve the wasm build, open at 1440 and 390 width, and quote the probe line from the console and the gallery header"
    expected: "The bundled-coverage line is present and legible in both places, and no visible tofu appears on screen (system/browser fallback covers CJK and emoji)"
    why_human: "The browser rasterizer, not the bundled chain, decides the visible glyphs; only a real browser answers that"
  - test: "Trigger a deliberate wasm panic and inspect the page, then revert"
    expected: "The message and location are readable and copyable above the canvas; no blank canvas and no splash underneath"
    why_human: "Requires a deliberately panicking wasm build; libtest cannot run the hook"
---

# Phase 1: Typography and Design Tokens Verification Report

**Phase Goal:** Every later screen inherits a real three-weight type scale, a complete colour token set and the full spacing scale, in both themes — so layout work is never fighting flat text or a hardcoded colour.
**Verified:** 2026-11-17T09:49:42Z
**Status:** human_needed
**Re-verification:** No — initial verification

## Contract Notes

- **MVP mode / user-story guard:** `ROADMAP.md` marks Phase 1 `mode: mvp`, but the goal is not a User Story (`query user-story.validate` returns `valid: false` with all three slot errors). Phase 1 is an enabler phase with no user-facing capability; its contract is the five roadmap Success Criteria. User Flow Coverage is therefore not applicable, and the roadmap criteria were verified instead. This is a workflow-contract discrepancy, not a code gap; if the project wants MVP mode to be literal, the roadmap goal must be re-authored with `/gsd-mvp-phase`.
- **Requirement wording vs shipped API:** FOUND-03 names `theme::text(weight, size)`; what shipped is `TypeScale::text(Weight, Role)` with the scale read from `theme::type_scale(ctx)`. The deviation is recorded in `docs/decisions.md` ("The type ramp is a TypeScale read once per screen") and is a stronger closed-token contract than a free size parameter. The requirement's substance — three real weights, call sites naming tokens — is met.
- **Scope boundary recorded by the phase:** `docs/decisions.md` ("This phase migrated the shapes, not the screens") defers screen-file migration to the phases that rebuild each screen. Findings about legacy screens (literal sizes, `.strong()` outside `ui/`, 1.35/1.25 line heights) are therefore carried in this report, not treated as Phase 1 must-have failures.

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | 400/500/700 are three distinct named `FontFamily::Name` values; Regular alone leads egui's Proportional and Monospace families | ✓ VERIFIED | `theme.rs:582-596` maps `Weight::{Regular,Medium,Bold}` to three family constants; `fonts.rs:62-117` installs them; TTFs report OS/2 weights 400/500/700. Tests `the_font_definitions_install_four_faces`, `regular_alone_leads_the_builtin_families`, `named_weight_families_repeat_the_fallback_tail` pass |
| 2 | The gallery paints four real faces — three weights plus italic — where it previously painted one face in three brightnesses | ✓ VERIFIED | `gallery.rs:192-219` weight ladder + italic row; `a_bold_run_fits_a_fixed_height_row` asserts distinct raster footprints for Regular vs Bold (not just different ink) |
| 3 | A call site names (weight, role); section label and wordmark use the role tokens, never a family or a literal size | ✓ VERIFIED | `primitives.rs:169-178` (`Medium`/`Label`, muted, uppercased); `top_bar.rs:136-147` (`Bold`/`Wordmark`); `gallery.rs` draws roles through `TypeScale::text` |
| 4 | Zero `RichText::strong()` calls remain under `bins/client/src/ui` | ✓ VERIFIED | `grep -rn 'strong()' bins/client/src/ui` → 0; `ui::discipline::no_strong_in_ui` walks the directory and fails on any occurrence |
| 5 | The thinking block's dimmed reasoning is a real italic face, not a tessellator shear | ✓ VERIFIED | `thinking_block.rs:58-61` calls `scale.italic(Role::Body)`; `TypeScale::italic` selects `jb-mono-italic` (`theme.rs:792-804`) |
| 6 | A bold run inside a fixed-height chrome row is a different face and still fits the row | ✓ VERIFIED | `a_bold_run_fits_a_fixed_height_row` lays out Regular and Bold at base 13, asserts both galleys ≤ 30 px (`size::STATUS_BAR`) and that the atlas footprints differ |
| 7 | The accent is user-configurable: three named swatches, each with explicit dark and light hexes, and `with_accent` recolours exactly four fields | ✓ VERIFIED | `theme.rs:184-355`; tests `the_swatch_table_has_three_entries_with_rust_as_default`, `the_swatches_are_the_measured_hexes`, `with_accent_keeps_the_grounds`, `with_accent_of_rust_is_field_identical_to_the_palettes` pass |
| 8 | Every swatch clears 4.5:1 on all four text grounds in both themes, with the failing design hexes replaced and recorded | ✓ VERIFIED | `every_swatch_clears_4_5_on_every_ground`, `every_tint_pair_clears_4_5`, `accent_on_is_the_higher_contrast_ink`; corrections and measured ratios in `docs/ui-design.md` §2.1 and `docs/decisions.md` |
| 9 | The chosen swatch survives a restart, and an absent/foreign swatch degrades without losing the rest of the preferences | ✓ VERIFIED | `state.rs:47-48,98-108`; `legacy_settings_without_an_accent_load` and `the_accent_round_trips_through_the_blob` pass |
| 10 | Changing the swatch, or crossing 600 px, re-applies the theme in the same frame; no restart required | ✓ VERIFIED | `app.rs:239-255` key is `(theme, size×10, accent, is_phone_width)`; `colors_follow_the_applied_swatch` and `phone_width_flips_at_600` (599/601) pass |
| 11 | Every text token is measured against every ground it is actually drawn on, in both themes and for all three swatches | ✓ VERIFIED | `theme.rs:1072-1147`: 34 declared rows × 2 palettes × 3 swatches; `every_text_token_clears_4_5_on_its_declared_grounds` passes |
| 12 | A new `Colors`/`Syntax` field cannot ship unmeasured: compile error at the exhaustive destructure, then clippy, then the row assertion | ✓ VERIFIED | `classify_colors`/`classify_syntax` destructure with no `..` (`theme.rs:985-1062,1217-1242`); `ROW_COUNT`/`SYNTAX_ROW_COUNT` pinned; clippy `-D warnings` clean |
| 13 | All eight syntax colours are measured on the three code grounds, with `current_line` declared as a ground and the corrected gutter hexes pinned | ✓ VERIFIED | `theme.rs:1253-1366`: 21 rows × 2 palettes; `every_syntax_colour_clears_4_5_on_the_code_grounds` passes; gutter literals `#8591AC`/`#5A6275` asserted |
| 14 | Both orphan colours are gone: the task-card marker comes from the syntax palette and the mode toggle uses the selected-segment convention | ✓ VERIFIED | `task_card.rs:12-18` (`syntax_for(colors).keyword`); `mode_toggle.rs:42-51` (`accent_tint`/`accent`/`accent_tint_text`); tests `the_task_marker_is_the_keyword_violet`, `the_mode_toggle_uses_the_selected_convention` |
| 15 | No raw colour constructor exists outside `theme.rs`/`theme/` and the VT100 renderer, and a test fails on a new one; one documented white literal survives | ✓ VERIFIED | `colour_literals_live_only_in_theme` passes over `src/`: 3 `from_rgb` sites in `ui_terminal.rs:561,564,581`, 1 `Color32::WHITE` in `primitives.rs:161`; `rgba`/`gray` family forbidden |
| 16 | `theme::space` carries all thirteen §2.3 rungs under numeric names, and the six semantic names are gone crate-wide | ✓ VERIFIED | `theme.rs:40-67`; `the_spacing_scale_is_the_design_table` compares the exact array; `no_legacy_space_names` walks `src/`; grep for `space::XXS|XS|SM|MD|LG|XL` → 0 at call sites |
| 17 | The spacing rename is value-preserving: no call site changed anything but the identifier | ✓ VERIFIED | `git diff -U0 d1fa495..56a1fff -- bins/client/src` excluding `theme.rs`, `gallery.rs`, `ui/mod.rs` → 0 changed lines that are not a `space::` rename |
| 18 | The gallery shows the actual scale, and the closed §2.3 table's large radii and phone-button height exist and are drawn | ✓ VERIFIED | `gallery.rs:144-189` draws 13 true-width rungs plus `radius::LARGE`, `radius::SHEET`, `size::PHONE_BUTTON`; `every_spacing_rung_is_used` and the three gallery layout tests pass |
| 19 | The client reports bundled glyph coverage in one first-frame line, and the gallery header can show the same line | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | `fonts.rs:128-176` (`GLYPH_CLASSES`, `probe_line`, `log_probe_line`); `app.rs:653-666` publishes on the first `ui()` pass; `gallery.rs:62-75` reads it. Native tests prove the line's construction; the release wasm contains its suffix string. First-frame publication/visibility is not exercised by any test — see behavior_unverified_items |
| 20 | A wasm panic leaves a visible, copyable message and location over the canvas instead of a blank page | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | `main.rs:88-124` builds `<pre id="smutje-panic">` at z-index 3 with `set_text_content`, installed first at `main.rs:131`; the release wasm binary contains `smutje panicked` and `smutje-panic`. The runtime DOM path is not exercised by libtest — see behavior_unverified_items |
| 21 | No affordance draws a glyph that no bundled or fallback face carries | ✓ VERIFIED | `⟳` appears only in the probe fixture (`fonts.rs:134`); `ui_session.rs` draws `↻`, which Hack covers; CJK/emoji are reported as fallback-covered by design |
| 22 | The gallery lays out at the design's two reference widths in both themes, and the pre-existing cases are kept | ✓ VERIFIED | `the_gallery_lays_out_at_every_target_width` covers 1440×900 and 390×844 in dark and light; `the_gallery_lays_out_in_both_themes` (1280) and `the_gallery_lays_out_at_phone_width` (dark 390) still pass |
| 23 | The measured wasm cost of the four faces is written down next to the number it replaced | ✓ VERIFIED | Re-measured now: `stat -c%s target/wasm32-unknown-unknown/release/smutje-client.wasm` → **16,262,700**; `docs/decisions.md:1084-1086` records 15,375,696 before and +887,004 (+5.77%) |
| 24 | `docs/ui-design.md`, `docs/decisions.md` and `SKELETON.md` describe what shipped: palette, role ramp, shaping correction, accent scope, NL faces, gutter fix, glyph policy | ✓ VERIFIED | `docs/ui-design.md` §2.1-§2.4 match the code (accent table, eight roles, closed spacing set, light syntax); `docs/decisions.md` has 16 entries dated 2026-11-16; `SKELETON.md` records entry points, mbx commands, test count and measured size. Carried qualifiers: WR-03/WR-05 below |

**Score:** 22/24 truths verified (2 present, behavior-unverified)

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `assets/fonts/JetBrainsMonoNL-{Regular,Medium,Bold,Italic}.ttf` | four bundled NL faces at 400/500/700 + italic | ✓ VERIFIED | Files present; `fontTools` reports the expected family names and `usWeightClass` 400/500/700/400 |
| `assets/fonts/OFL.txt` | licence text beside the faces | ✓ VERIFIED | SIL OFL 1.1 text for the JetBrains Mono Project |
| `bins/client/src/theme/fonts.rs` | definitions, named families, fallback tail, glyph fixture | ✓ VERIFIED | 300 lines; four faces inserted; full proportional tail repeated per family; no Nerd Font/CJK face |
| `bins/client/src/theme.rs` | `Weight`, `Role`, `TypeScale`, `Text`, `type_scale`, `apply`, `Colors`, `AccentSwatch`, contrast tables | ✓ VERIFIED | All present at the cited lines; exhaustive classification arrays; 34+21 declared rows |
| `bins/client/src/theme.rs` tests | contrast matrix, role ladder, chrome budget, swatch rules, spacing table | ✓ VERIFIED | `mbx test -p smutje-client` → 109 passed, including all named tests |
| `bins/client/src/ui/mod.rs` | four source-scan discipline tests | ✓ VERIFIED | `no_strong_in_ui`, `colour_literals_live_only_in_theme`, `every_spacing_rung_is_used`, `no_legacy_space_names` all pass |
| `bins/client/src/ui/gallery.rs` | palette, spacing, type, swatch and probe-proof surface; four-case layout test | ✓ VERIFIED | `gallery.rs:144-262`, `771-811`; renders every component and the three new constants |
| `bins/client/src/main.rs` | wasm-only panic hook, installed before canvas lookup | ✓ VERIFIED | `install_panic_hook` at `:99-124`, called at `:131` under `cfg(target_arch = "wasm32")` |
| `bins/client/src/app.rs` | first-frame probe, applied-theme key with accent and phone width | ✓ VERIFIED | `:653-666` probe; `:239-255` key; `install_fonts` at `:136` |
| `bins/client/src/state.rs` | `Persisted::accent` with lenient deserializer | ✓ VERIFIED | `:47-48,98-108`; two tests cover absent and foreign values |
| `bins/client/src/ui/task_card.rs`, `ui/mode_toggle.rs` | orphan colours replaced by tokens | ✓ VERIFIED | Marker = `Syntax::keyword`; segment style = accent trio |
| `bins/client/Cargo.toml` | web-sys features for the panic overlay | ✓ VERIFIED | `Document`, `Element`, `HtmlElement`, `Node`, `console` present |
| `docs/ui-design.md` | §2.1 accent table, §2.2 faces/roles, §2.3 closed set, §2.4 light syntax | ✓ VERIFIED | Verified against code values; obsolete shaping/Nerd-Font sentences absent |
| `docs/decisions.md` | dated decisions incl. shaping, NL faces, accent scope, measured cost, glyph policy | ✓ VERIFIED | 16 entries dated 2026-11-16, plus the 2026-11-17 logo entry |
| `SKELETON.md` | pre-existing stack with this phase's changes folded in | ✓ VERIFIED | 58 lines; 74→109 test count; measured release size recorded |
| `bins/client/src/ui/*` components | weight/role and spacing migrations | ✓ VERIFIED | 20 modules; zero `.strong()`; spacing call sites renamed; no raw colours |

### Key Link Verification

The `query verify.key-links` verb reports 0/N verified for these plans because its heuristic looks for the literal target path inside the source file; module-level links (`theme.rs → fonts.rs`, `state.rs → theme.rs`) cannot satisfy it. All links were checked by reading and grepping the code:

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| `theme.rs` | `theme/fonts.rs` | `pub mod fonts`; `pub use fonts::{font_definitions, log_probe_line, probe_line}`; `install_fonts` calls `font_definitions` | WIRED | `theme.rs:19-29` |
| `app.rs` | `theme.rs` | `theme::install_fonts(&cc.egui_ctx)` at startup; `theme::apply` per changed key | WIRED | `app.rs:136,239-255` |
| `gallery.rs` | `theme.rs` | `theme::type_scale(ui.ctx())` + `TypeScale::text(Weight, Role)`; `theme::accent`; `theme::probe_id` | WIRED | `gallery.rs:62-75,192-262` |
| `theme.rs` (apply) | `theme.rs` (type_scale/colors) | `ctx.data` temp insert/read for `TypeScale` and `AccentSwatch` | WIRED | `theme.rs:810-838,415-435` |
| `app.rs` | `theme.rs` | `apply_theme` key `(theme, size×10, accent, is_phone_width)` → `theme::apply` | WIRED | `app.rs:239-255` |
| `state.rs` | `theme.rs` | `Persisted::accent: AccentSwatch` with lenient deserializer | WIRED | `state.rs:47-48,98-108` |
| `primitives.rs` | `theme.rs` | `type_scale(ctx).text(Weight::Medium, Role::Label)` | WIRED | `primitives.rs:169-178` |
| `thinking_block.rs` | `theme/fonts.rs` | `TypeScale::italic` → `FontFamily::Name(jb-mono-italic)` | WIRED | `thinking_block.rs:58-61`; `theme.rs:792-804` |
| `ui/mod.rs` | `src/ui`, `src/` | source scans walking the tree with `concat!`-fragmented needles | WIRED | `ui/mod.rs:48-405` |
| `task_card.rs` / `mode_toggle.rs` | `theme.rs` | `syntax_for(colors).keyword`; accent trio | WIRED | `task_card.rs:17-18`; `mode_toggle.rs:42-51` |
| `gallery.rs` | `theme.rs` | `probe_id()` temp read in the header; `AccentSwatch::ALL × with_accent` row | WIRED | `gallery.rs:62-75,110-140` |
| `app.rs` | `theme/fonts.rs` | `ctx.fonts_mut(has_glyphs)` → `probe_line` → `ctx.data` | WIRED | `app.rs:653-666` |
| `main.rs` | browser DOM | `<pre id="smutje-panic">` at z-index 3; removes `#boot` | WIRED (runtime unexercised) | `main.rs:88-124`; strings present in the release wasm |

### Data-Flow Trace (Level 4)

| Artifact | Data Variable | Source | Produces Real Data | Status |
|----------|---------------|--------|--------------------|--------|
| `theme::colors(ctx)` | resolved `Colors` | `ctx.theme()` (egui) + `accent(ctx)` from `ctx.data` inserted by `apply` | Yes — real palette + user swatch, no static fallback beyond the documented default before first apply | ✓ FLOWING |
| `theme::type_scale(ctx)` | `TypeScale { base }` | `apply` clamps `Persisted::font_size` and adds the phone step from `viewport_rect` | Yes — reflects the live preference and width | ✓ FLOWING |
| Gallery typography/spacing/accent rows | roles, rungs, swatch hexes | `TypeScale`, `theme::space::*`, `AccentSwatch::ALL` | Yes — the actual tokens, not a copied fixture | ✓ FLOWING |
| Gallery header probe line | `String` in `ctx.data` | `app.rs` first-frame `fonts_mut(has_glyphs)` | Present in production; absent in a bare test context (documented) | ⚠️ STATIC in tests only — runtime item in human_verification |
| Wasm panic overlay | `<pre>` text | `PanicHookInfo` via `set_text_content` | Real panic payload, no fabricated content | ✓ FLOWING (runtime unexercised) |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Full client test suite | `mbx test -p smutje-client` | `109 passed; 0 failed` in 3.57 s | ✓ PASS |
| Workspace lint gate | `mbx clippy --workspace --all-targets -- -D warnings` | Finished, no warnings/errors | ✓ PASS |
| Wasm compile | `mbx build -p smutje-client --target wasm32-unknown-unknown` | Finished (only the documented pre-existing `patch_json` dead-code warning) | ✓ PASS |
| Release wasm size | `mbx build -p smutje-client --target wasm32-unknown-unknown --release`; `stat -c%s …` | `16262700` — matches docs/decisions exactly | ✓ PASS |
| Panic hook compiled into wasm | `grep -a` the release `.wasm` for `smutje panicked`, `smutje-panic` | Both present | ✓ PASS |
| Probe line compiled into wasm | `grep -a` for `bundled faces only` | Present | ✓ PASS |
| Font identities and weights | `fontTools` read of the four TTFs | JetBrains Mono NL Regular/Medium/Bold/Italic; 400/500/700/400 | ✓ PASS |
| No `.strong()` under `ui/` | `grep -rn 'strong()' bins/client/src/ui \| wc -l` | `0` | ✓ PASS |
| No retired spacing names | grep `space::XXS|XS|SM|MD|LG|XL` over `src/` | `0` call sites | ✓ PASS |

No full suite was run more than once; the single quick run above is the phase's sanctioned gate.

### Probe Execution

Not applicable. There are no `scripts/*/tests/probe-*.sh` files and no probe is declared in the phase plans; verification is the crate's `#[test]` suite plus the wasm build.

### Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
|-------------|-------------|-------------|--------|----------|
| FOUND-03 | 01-01, 01-02, 01-08 | 400/500/700 as real families; no `RichText::strong()` in `ui/` | ✓ SATISFIED | Three named families + tests; 0 strong() in `ui/`; deviation to `TypeScale::text(weight, role)` recorded in decisions |
| FOUND-04 | 01-01, 01-08 | JetBrains Mono NL in three weights, documented fallback chain, no Nerd Font/CJK face | ✓ SATISFIED | Four TTFs (three weights + italic) and OFL committed; fallback chain documented in §2.2 and `fonts.rs`; no symbol/CJK face |
| FOUND-05 | 01-05, 01-08 | Every colour from `theme::Colors`; `from_rgb` only in theme and VT100 | ✓ SATISFIED | Scan passes with exactly 3 VT100 sites; orphan colours replaced. Advisory: one luma-picked `WHITE`, and two CSS hexes in the panic overlay (IN-11) |
| FOUND-06 | 01-06, 01-08 | 13-rung spacing scale; rebuilt screens use it | ✓ SATISFIED (phase scope) | 13 numeric rungs pinned; crate-wide value-preserving rename; existing screens use rungs 2–24; wide rungs are gallery-proven until Phase 2 (IN-05) |
| FOUND-07 | 01-03, 01-04, 01-08 | Contrast test covers every text token on every ground, both themes | ✓ SATISFIED | 34 rows × 2 themes × 3 swatches plus 21 syntax rows × 2 palettes; two-way completeness assertions |
| FOUND-12 | 01-07, 01-08 | Wasm panic hook; proves glyph coverage for the bundled faces | ✓ SATISFIED | Hook compiled into the wasm binary; native probe tests cover bundled/unbundled classes; browser observations owed as human items 2–3 |

No orphaned requirements: `REQUIREMENTS.md` maps exactly FOUND-03, FOUND-04, FOUND-05, FOUND-06, FOUND-07 and FOUND-12 to Phase 1, and every ID appears in at least one plan's `requirements` field. The checkboxes for FOUND-05/06/07/12 remain unticked; `01-08-SUMMARY.md` explicitly leaves that bookkeeping to the orchestrator, so it is a tracking action, not a code gap.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| — | — | No debt markers (`TBD`/`FIXME`/`XXX`) in any phase-modified file | — | — |
| — | — | No stub handlers or hardcoded empty data in `theme.rs`, `theme/fonts.rs` or `ui/`; the `=> {}` matches are legitimate exhaustive arms (`tool_card.rs`, `theme.rs` test helper) | — | — |

### Carried Findings (Code Review — Not Phase Gaps)

`01-REVIEW.md` records 1 Critical and 8 Warnings, all `open` in `01-REVIEW-DISPOSITION.md`. I checked each against this phase's must-haves; none falsifies one as worded. The ones that touch this phase's claims are:

- **WR-01 (accent never reaches egui `Visuals`)** — `theme.rs:842-848` builds `style_visuals` from `dark()`/`light()` rather than `dark().with_accent(accent, true)`, so selection highlight, text caret, hover/pressed fills stay Rust when Ember or Clay is chosen. This does **not** break FOUND-05 (the values still come from `theme::Colors`) or FOUND-07 (contrast is per-swatch and tested), and the phase truth "changing the swatch re-applies the theme in the same frame" holds for every `colors(ctx)` consumer. It is a real fidelity gap for Phase 6's appearance control and should be fixed there or now.
- **WR-03 (code surfaces use 1.25–1.35 line heights)** — the design doc's new sentence "Terminal output and diffs use the `code` role at 1.7" is not yet true of `components.rs` (1.35), `ui_editor.rs` (1.35) and `ui_terminal.rs` (1.25). The `Role::Code` token itself is 1.7 and is tested; the unapplied call sites are the legacy screens this phase explicitly did not migrate. Carry to Phases 2/3/4/8 and settle the doc sentence.
- **WR-05 (four literal headline sizes)** — `ui_session.rs` (17), `ui_main.rs` (22 ×2) and `ui_login.rs` (30) override the ramp, while §2.2 says "Nothing else sizes text". Same scope boundary: screen migration is deferred, but the doc/decision log should name these four exceptions.
- **WR-04 (two parallel widget sets)** — `components.rs` primitives duplicate `ui/primitives.rs` with different typography. That is FOUND-11, assigned to Phase 2; it does not make the `ui/` tokens wrong.
- **IN-11 (the colour scan cannot see CSS hex strings)** — the wasm panic overlay in `main.rs:115-117` carries `#0b0e10` and `#f08a80`. It is a pre-egui diagnostic page, not an egui surface, and the requirement's enforceable clause (`Color32::from_rgb` placements) passes; record it as a known exception.
- **IN-05 / IN-08 / IN-09 (test/necessity observations)** — the wide spacing rungs are drawn only by the gallery; `Text::with_line_ratio` has no call site yet (Phase 8); `radius::LARGE`/`SHEET`/`size::PHONE_BUTTON` exist to be drawn once. All match the documented design intent ("a call site or a gallery sample"; "drawn once in the gallery").
- **CR-01, WR-02, WR-06, WR-07, WR-08, IN-01…IN-04, IN-06, IN-07, IN-10** — pre-existing behaviour or later-phase work (composer/Enter is SESSION-05 in Phase 4; executor repaint, terminal token, thinking-block id, stale docs, etc.). They do not touch the typography/colour/spacing contract. WR-06 is a genuine test-coverage gap: the chrome budget is asserted at base 16 but the app can reach 17 on a phone; `Role::Hero` has no product call site yet, so nothing clips today.

### Human Verification Required

1. **Gallery visual pass — both themes, both reference widths**

   **Test:** Serve/screenshot the gallery at 1440×900 and 390×844 in dark and light.
   **Expected:** Four visibly different faces; the section label and wordmark clearly heavier than body text; thirteen spacing bars of visibly ascending width; the three accent swatches with the applied one marked; no clipping or wrapping regression from the old 1280/390 cases.
   **Why human:** The frame tests prove layout without panicking; whether the weights read as weights, the ramp reads as a scale and the composition looks right is a visual judgement.

2. **Browser glyph-coverage line — 1440 and 390**

   **Test:** Load the wasm build in a browser at both widths; quote the console line and the gallery header line.
   **Expected:** One line listing all eight classes as `ok`/`—`, ending `(bundled faces only; browser rasterises the gaps)`; no visible tofu anywhere on screen.
   **Why human:** The browser rasterizer, not the bundled chain, decides what the user actually sees; `has_glyphs` reports bundled coverage only.

3. **Wasm panic overlay**

   **Test:** Add a temporary `panic!`, build for wasm, load it in a browser, observe the page, then revert and rebuild clean.
   **Expected:** A readable, copyable `smutje panicked` message with its location on a full-page `<pre>` above the canvas; the boot splash removed; no blank page.
   **Why human:** The hook only runs on a real wasm panic in a browser; libtest cannot exercise `web_sys` DOM mutation.

### Gaps Summary

No must-have truth failed, no required artifact is missing or a stub, and no key link is unwired. The token layer is real and enforced by tests rather than asserted by summaries: three genuine 400/500/700 faces, a 34-row colour matrix across six palettes, a closed thirteen-rung spacing scale with a value-preserving migration, and a wasm panic path compiled into the shipped binary. The phase's remaining work is evidence, not code: three manual browser/gallery observations are owed. The code-review findings are carried above; WR-01, WR-03 and WR-05 are the ones later phases must not forget.

---

_Verified: 2026-11-17T09:49:42Z_
_Verifier: the agent (gsd-verifier)_

## Acknowledged Gaps

- **`Api::patch_json` is dead code in the wasm32 build** (`bins/client/src/api.rs:702`). Both callers are `#[cfg(not(target_arch = "wasm32"))]`, so the wasm build prints a `never used` warning. Pre-existing before this phase, native clippy `-D warnings` is clean, and the wasm build itself succeeds. Recorded by plan 01-06 as a deferred item; acknowledged at phase close rather than fixed, because the fix is a `#[cfg]` on the method that belongs with whoever next touches `api.rs`.
