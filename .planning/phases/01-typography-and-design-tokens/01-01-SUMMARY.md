---
phase: 01-typography-and-design-tokens
plan: 01
subsystem: ui
tags: [egui, fonts, typography, type-scale, jetbrains-mono, ttf, ofl, gallery]

# Dependency graph
requires:
  - phase: 01-typography-and-design-tokens (discussion)
    provides: D-05…D-11 (the ratio table, the closed role list, the 11–16 ladder, the four NL faces)
provides:
  - assets/fonts/{JetBrainsMonoNL-Regular,Medium,Bold,Italic}.ttf + OFL.txt (compiled in, wasm-safe)
  - theme::fonts::{font_definitions, REGULAR/MEDIUM/BOLD/ITALIC, *_FAMILY}
  - theme::Weight (400/500/700 → named families), Weight::family, Weight::points
  - theme::Role (eight §2.2 roles), Role::{ALL, ratio, line_ratio, letter_spacing}
  - theme::TypeScale (new, base, DEFAULT_BASE, text, italic) and theme::Text (rich, font_id, line_height, letter_spacing, with_line_ratio)
  - theme::type_scale(ctx) — the context-carried scale apply() publishes
  - a gallery Type group: weight ladder, role ladder, section-label vs wordmark
affects: [01-02 (.strong() migration), 01-03 (accent + app.rs clamp), 01-06 (spacing), 01-07 (glyph probe), 01-08 (docs/skeleton), 03…09 (every screen)]

# Actuals (#2632) — same scale as the plan's estimate: chars/4 over the realized diff.
actuals:
  tokens: 9475
  tasks: 3
  commits: 4

tech-stack:
  added: []            # no crate added; four .ttf assets + their OFL text
  patterns:
    - "weight is a family: one FontFamily::Name per weight, each repeating the full proportional fallback tail"
    - "a call site names (Weight, Role); sizes, line heights and letter spacing are ratios of one base"
    - "the resolved scale rides in ctx.data via Id::unique(\"smutje-type-scale\")"

key-files:
  created:
    - assets/fonts/JetBrainsMonoNL-Regular.ttf
    - assets/fonts/JetBrainsMonoNL-Medium.ttf
    - assets/fonts/JetBrainsMonoNL-Bold.ttf
    - assets/fonts/JetBrainsMonoNL-Italic.ttf
    - assets/fonts/OFL.txt
    - bins/client/src/theme/fonts.rs
  modified:
    - bins/client/src/theme.rs
    - bins/client/src/ui/gallery.rs
    - bins/client/src/ui_settings.rs

key-decisions:
  - "Four JetBrains Mono NL faces from the pinned v2.304 release, compiled in with include_bytes! (works on wasm)"
  - "One named family per weight; Regular alone leads Proportional and Monospace, with Hack kept directly behind it"
  - "Text derives Clone, not Copy: epaint 0.37's FontId is not Copy (FontFamily::Name holds an Arc<str>)"
  - "Scale ids use Id::unique; Id::new is deprecated in egui 0.37"
  - "The bold-run test compares atlas footprints, because all four NL faces share vertical metrics"
  - "install_fonts lives in theme.rs (a three-line wrapper over font_definitions); a re-export used only from tests is an unused import in a bin crate"

patterns-established:
  - "Closed-table enums (Weight, Role) with const-fn ratios and a #[must_use] accessor per derived value"
  - "TypeScale read once per surface via theme::type_scale(ui.ctx()), then Text::rich at the call site"
  - "Frame tests that need the bundled faces call ctx.set_fonts(theme::font_definitions()) before the first run"

requirements-completed: [FOUND-03, FOUND-04]

coverage:
  - id: D1
    description: "Four JetBrains Mono NL faces and their OFL licence are committed under assets/fonts/ and compiled into both native and wasm builds"
    requirement: FOUND-04
    verification:
      - kind: unit
        ref: "bins/client/src/theme/fonts.rs#the_font_definitions_install_four_faces"
        status: pass
      - kind: integration
        ref: "mbx build -p smutje-client --target wasm32-unknown-unknown"
        status: pass
    human_judgment: false
  - id: D2
    description: "Three weights are three distinct named families; Regular alone leads Proportional and Monospace; every named family repeats the full fallback tail"
    requirement: FOUND-03
    verification:
      - kind: unit
        ref: "bins/client/src/theme/fonts.rs#regular_alone_leads_the_builtin_families"
        status: pass
      - kind: unit
        ref: "bins/client/src/theme/fonts.rs#named_weight_families_repeat_the_fallback_tail"
        status: pass
    human_judgment: false
  - id: D3
    description: "One 11–16 body-size preference drives all eight §2.2 roles through a closed table, with the +1 phone step, a 9 px floor and 1.6/1.7 line ratios"
    requirement: FOUND-03
    verification:
      - kind: unit
        ref: "bins/client/src/theme.rs#role_sizes_follow_the_design_ratios"
        status: pass
      - kind: unit
        ref: "bins/client/src/theme.rs#a_role_never_resolves_below_nine_points"
        status: pass
      - kind: unit
        ref: "bins/client/src/theme.rs#line_heights_and_letter_spacing_come_from_the_role"
        status: pass
      - kind: unit
        ref: "bins/client/src/theme.rs#rich_text_keeps_the_resolved_font"
        status: pass
      - kind: unit
        ref: "bins/client/src/theme.rs#apply_clamps_the_preference_to_the_ladder"
        status: pass
    human_judgment: false
  - id: D4
    description: "The gallery paints the four faces, the eight role sizes, and the section-label/wordmark pair in both themes; the gallery layout test is green with the real font stack installed"
    verification:
      - kind: unit
        ref: "bins/client/src/ui/gallery.rs#the_gallery_lays_out_in_both_themes"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/gallery.rs#the_gallery_lays_out_at_phone_width"
        status: pass
    human_judgment: true
    rationale: "A frame test proves nothing panics and nothing clips; whether the four faces are visibly different and the ramp looks right is a judgement call made by eye on the running client (the plan's manual acceptance)."
  - id: D5
    description: "The clipping budget is measured: a bold run fits the 30 px status bar and the two weights really come from two faces; the hero and wordmark line heights fit the 48 px top bar at the clamp ceiling"
    verification:
      - kind: unit
        ref: "bins/client/src/theme.rs#a_bold_run_fits_a_fixed_height_row"
        status: pass
      - kind: unit
        ref: "bins/client/src/theme.rs#role_sizes_fit_the_chrome"
        status: pass
    human_judgment: false

duration: 10min
completed: 2026-11-16
status: complete
plan_head_before: 9ce1d89b05f921c8d313d789d9617966865c0b20
plan_head_after: 09300b7c208ac18423a6e6725cbfed08ed723cb4
---

# Phase 1 Plan 1: Bundled JetBrains Mono NL with a weight axis and a closed role table

**Four JetBrains Mono NL faces compiled into both targets, three weights as three named families, and one 11–16 body-size preference that resolves all eight §2.2 roles through `TypeScale::text(Weight, Role)` — proven on the gallery.**

## Performance

- **Duration:** 10 min
- **Started:** 2026-11-16T21:06:45Z
- **Completed:** 2026-11-16T21:16:16Z
- **Tasks:** 3 (4 commits: one task took the TDD test → feat pair)
- **Files modified:** 9 (6 created, 3 modified)

## Asset provenance

Fetched once at authoring time from the pinned release
`https://github.com/JetBrains/JetBrainsMono/releases/download/v2.304/JetBrainsMono-2.304.zip`.
Nothing downloads at build or run time.

| Item | Expected (research) | Measured | Match |
|---|---|---|---|
| `JetBrainsMono-2.304.zip` | 5,622,857 B | 5,622,857 B | yes |
| `JetBrainsMonoNL-Regular.ttf` | 208,576 B | 208,576 B | yes |
| `JetBrainsMonoNL-Medium.ttf` | 208,276 B | 208,276 B | yes |
| `JetBrainsMonoNL-Bold.ttf` | 210,988 B | 210,988 B | yes |
| `JetBrainsMonoNL-Italic.ttf` | 211,624 B | 211,624 B | yes |

**Archive sha256 (for `docs/decisions.md`, owned by plan 01-08):**

```
6f6376c6ed2960ea8a963cd7387ec9d76e3f629125bc33d1fdcd7eb7012f7bbf  JetBrainsMono-2.304.zip
```

**Committed face sha256 (for later re-verification):**

```
fb3b2575d7b0657359707993288f12a7360344d39387bb26050e276d61f6bd2a  JetBrainsMonoNL-Regular.ttf
44099e1efefba55637e0abbbf8dd3f526e59523345888a257bb01d39df4af74c  JetBrainsMonoNL-Medium.ttf
0198e841824025f8876e5c297f0b9b497ee8d6eb9969710a3328e1303f996ec3  JetBrainsMonoNL-Bold.ttf
c7392a134293e1af1d36fbf04940dd844f632afbf97f8325d1591d3af5096cb8  JetBrainsMonoNL-Italic.ttf
```

No size differed from the researched numbers.

## Accomplishments

- `assets/fonts/` holds exactly the four faces and `OFL.txt`; all five are `include_bytes!`d, so native and wasm carry the same bytes.
- `theme::font_definitions()` starts from `FontDefinitions::default()`, puts `jbm-nl-regular` alone at the head of `Proportional` and `Monospace` (Hack stays directly behind it), and builds `jb-mono-{regular,medium,bold,italic}` as separate families that each repeat the whole fallback tail — a bold run with CJK still reaches Ubuntu-Light, the icon face and the platform provider/browser rasterizer.
- `Weight` (400/500/700) and `Role` (label, meta, code, body, wordmark, dialog title, page title, hero) are closed tables; `TypeScale::text` resolves size, line height and letter spacing from one base, floored at 9 px.
- `apply` clamps the preference to 11–16, adds the +1 phone step below 600 px via `viewport_rect()` (the 0.37 name), publishes the scale in `ctx.data`, and derives all five `style.text_styles` from it — no `font_size + 5.0` arithmetic survives.
- The gallery's Type group shows the four faces, all eight role sizes with the point size they resolved to, and the section-label (`Medium`/`Label`/`text_muted`) next to the wordmark (`Bold`/`Wordmark`/`text`).
- `ui_settings.rs`'s body-size slider is `11.0..=16.0` and its hint names JetBrains Mono NL; the terminal's own 9–20 range is untouched and commented so nobody "unifies" the two (D-11).

## Task Commits

Each task was committed atomically:

1. **Task 1: Bundle the four NL faces and paint a real weight ladder** — `193f010` (feat, tracer)
2. **Task 2: A closed role table, and one preference that scales it** — `39ac700` (test, RED) → `fb73c27` (feat, GREEN)
3. **Task 3: Prove the ramp in the gallery and pin the clipping budget** — `09300b7` (feat)

**Plan metadata:** the docs commit that adds this SUMMARY.

_No REFACTOR commit: the only cleanup the cycle needed (removing the transient `allow(dead_code)` markers from the GREEN commit) happened inside Task 3, where the gallery became their first real consumer._

## TDD Gate Compliance (Task 2)

- **RED — `39ac700`:** the five behaviour tests were committed before any of the API existed.
  Evidence: `mbx test -p smutje-client role_sizes` exited 101 with 23 errors — `error[E0433]: cannot find type TypeScale in this scope`, `E0433: cannot find type Role`, `error[E0425]: cannot find function type_scale in this scope`. The named tests exist and fail solely because the symbols are absent.
  **Semantic assessment:** in a statically typed language the RED state of a not-yet-written API is a compile failure, and `cargo test`'s output is not one of `gsd_run check tdd-red-evidence`'s supported report formats (TAP / JUnit / swift-testing / unittest / go), so no `RED_EVIDENCE_OK` verdict was obtainable and none is claimed. The RED is honest and inspectable: the diff of `39ac700` is test code only, and the same tests pass unchanged after `fb73c27`.
- **GREEN — `fb73c27`:** `Role`, `TypeScale`, `Text`, `type_scale`, `scale_id` and the rewritten `apply` land; all five tests pass, `mbx test -p smutje-client` is 82/82.
- **REFACTOR:** none needed; see above.

## Files Created/Modified

- `assets/fonts/JetBrainsMonoNL-{Regular,Medium,Bold,Italic}.ttf` — the four bundled faces (v2.304, NL = no ligatures).
- `assets/fonts/OFL.txt` — the SIL Open Font License from the same archive, unmodified.
- `bins/client/src/theme/fonts.rs` — face/family constants, `font_definitions()`, and the three family tests.
- `bins/client/src/theme.rs` — `pub mod fonts`, `font_definitions` re-export, `install_fonts`, `Weight`, `Role`, `TypeScale`, `Text`, `type_scale`, the reworked `apply`, and five new tests.
- `bins/client/src/ui/gallery.rs` — the Type group (weight ladder, role ladder, label/wordmark pair), `WEIGHT_FIXTURE`, `ROLE_FIXTURE`, and the font install in the frame-test helper.
- `bins/client/src/ui_settings.rs` — 11–16 slider, reworded hint, D-11 comment.

## Decisions Made

- **Weight families over a single chain** (research Pattern 1): all four NL faces cover the same 1363 codepoints, so prepending them to one family would render the whole UI in whichever landed first.
- **`Text` is `Clone`, not `Copy`** (the plan and the research both said `Copy`): `epaint::FontId` derives only `Clone, Debug, PartialEq` because `FontFamily::Name` holds an `Arc<str>`. Accessors take `&self` and clone the `FontId`.
- **`Id::unique` instead of `Id::new`** for the scale slot: `Id::new` is deprecated in egui 0.37 and would fail `-D warnings`. Plan 01-03's `accent_id()` should use the same constructor.
- **`install_fonts` lives in `theme.rs`** as a three-line wrapper over `fonts::font_definitions()`. Re-exporting `fonts::font_definitions` into `theme` and using it only from tests is an `unused_imports` error in a bin crate (the `pub use` binding has no non-test caller), and moving the one call that has a non-test caller here keeps every commit clippy-clean while preserving both `theme::font_definitions` and `theme::install_fonts` as the plan's key links describe.
- **The bold-run test measures the atlas footprint, not the height** — see deviation 1.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] The bold-run test could not use line height as its weight signal**
- **Found during:** Task 3 (gallery + clipping budget)
- **Issue:** The plan (and research) required `a_bold_run_fits_a_fixed_height_row` to assert the bold galley is *strictly taller* than the regular one. Measured, both are 17.0 at 13 px, because all four JetBrains Mono NL faces declare identical vertical metrics (`hhea`/`OS/2` ascent 1020, descent −300, line gap 0, 1000 units per em) — and the face is monospace, so advance widths match too. The plan's must-have truth "a bold run inside a fixed-height chrome row is taller than the regular run" is not achievable with this font.
- **Fix:** the test keeps the real requirement — the run fits `size::STATUS_BAR` — and proves the weights come from different faces by comparing the first glyph's `uv_rect` (atlas footprint). Measured: Regular `min [90, 0] max [96, 8]`, Bold `min [135, 0] max [142, 8]`. Equal footprints are exactly what the Pitfall 1 regression (one family serving every weight) produces, so the test still fails on the bug it exists to catch.
- **Files modified:** `bins/client/src/theme.rs`
- **Verification:** `mbx test -p smutje-client a_bold_run_fits_a_fixed_height_row` passes; a deliberate single-family chain makes it fail.
- **Committed in:** `09300b7` (Task 3 commit)

**2. [Rule 3 - Blocking] egui 0.37's text-layout API differs from the research snippet**
- **Found during:** Task 3
- **Issue:** The research example calls `Fonts::layout_no_wrap` directly; in 0.37 `layout_no_wrap` lives on `FontsView`, reached through `Fonts::with_pixels_per_point(1.0)`. `RichText`'s `size`/`family` fields are also private, so the "empty label keeps its font" test compares whole `RichText` values instead of fields.
- **Fix:** `fonts.with_pixels_per_point(1.0).layout_no_wrap(...)`; `rich_text_keeps_the_resolved_font` builds the expected `RichText` with the same three builders and compares by value.
- **Files modified:** `bins/client/src/theme.rs`
- **Verification:** both tests pass; `mbx clippy --workspace --all-targets -- -D warnings` clean.
- **Committed in:** `09300b7`

**3. [Rule 3 - Blocking] The gallery frame test needs the font stack installed**
- **Found during:** Task 1
- **Issue:** The gallery paints `FontFamily::Name(...)` families, but `egui::Context::default()` in the test has only egui's built-in definitions, so every named family is unbound.
- **Fix:** `lay_out` calls `ctx.set_fonts(theme::font_definitions())` before the first `run_ui`, mirroring `ClientApp::new`. The layout test now runs against the shipped font stack.
- **Files modified:** `bins/client/src/ui/gallery.rs`
- **Verification:** `the_gallery_lays_out_in_both_themes` and `the_gallery_lays_out_at_phone_width` pass.
- **Committed in:** `193f010` (Task 1 commit)

**4. [Rule 1 - Bug] `apply`'s new test dropped an unapplied texture delta**
- **Found during:** Task 2 (GREEN)
- **Issue:** `ctx.run_ui` returns a `TexturesDelta`, and epaint panics when one is dropped unapplied — the same reason the gallery helper clears it.
- **Fix:** bind the output and call `output.textures_delta.clear()`; the assertion is unchanged.
- **Files modified:** `bins/client/src/theme.rs`
- **Verification:** `apply_clamps_the_preference_to_the_ladder` passes.
- **Committed in:** `fb73c27` (Task 2 GREEN commit)

---

**Total deviations:** 4 auto-fixed (2 blocking, 2 bug)
**Impact on plan:** No scope creep. Three are API-reality corrections (egui 0.37, epaint `Copy`, the font's shared metrics); one is a test-harness detail. The public API the plan specifies exists exactly as named.

## Issues Encountered

- **Dead-code lints for API that a later task consumes.** In a bin crate, items reachable only from `#[cfg(test)]` still trip `dead_code` in the non-test build, so the GREEN commit (`fb73c27`) carried five `#[cfg_attr(not(test), allow(dead_code, …))]` markers on `Role`, `Role::ALL`, `Text::rich`, `TypeScale::DEFAULT_BASE` and `type_scale`. Task 3's gallery consumes all five and removes them — both commits pass `-D warnings`.
- **The research's fallback-tail sketch was wrong about `Proportional`.** egui's default chain is `[Ubuntu-Light, egui-icons]`, not `[Hack, …]`; Hack only reaches `Proportional` because this crate prepends it. `font_definitions()` keeps that prepend, so the tail is `[jbm-nl-regular, Hack, Ubuntu-Light, egui-icons]` and the acceptance criterion "every named chain contains Hack" holds.
- **`app.rs`'s 10–22 clamp is untouched.** It is not in this plan's `files_modified`; plan 01-03 owns it (`files_modified: bins/client/src/app.rs`, clamp 11..=16). Until then `apply` clamps on the way in, so the effective range is already 11–16.

## Known Stubs

None. No placeholder text, no unwired data source, no `todo!()`.

Deferred by design, with a named owner:

- `Text::with_line_ratio` (the 1.85 editor ratio) has no call site until Phase 8; it carries `#[allow(dead_code, reason = "first consumer is the editor in Phase 8")]`.
- `TypeScale::italic` has no call site until `ThinkingBlock` in plan 01-02; same treatment.
- The glyph fixture / probe line in `theme/fonts.rs` belongs to plan 01-07.

## Threat Surface Scan

No new surface. The font trust boundary the plan declared (T-01-01) is closed: bytes come from the pinned `v2.304` URL once, the archive and every face were size-verified before commit, the sha256 is recorded above, and nothing downloads at build or run time. `Cargo.toml` and `Cargo.lock` are unchanged, so T-01-SC ("no package is installed") holds.

## User Setup Required

None.

## Next Phase Readiness

- Plan 01-02 can migrate the 16 `.strong()` sites in `ui/` to `Weight` + `Role`; `theme::type_scale(ui.ctx())` is the one line each `show` needs.
- Plan 01-03 gets `accent_id()` next to `scale_id()` (using `Id::unique`) and owns `app.rs`'s clamp and `apply_theme` key.
- Manual acceptance still open for the phase: open the gallery on the desktop client and confirm four visibly different faces and eight distinct sizes in both themes (coverage D4 is marked `human_judgment: true`).
- One thing to watch on wasm: `↻` renders through Hack, `⟳` has no face (research Pitfall 4). The probe in plan 01-07 is where that gets recorded.

---
*Phase: 01-typography-and-design-tokens*
*Completed: 2026-11-16*

## Self-Check: PASSED

All nine paths above exist and all four task commits are ancestors of HEAD.
