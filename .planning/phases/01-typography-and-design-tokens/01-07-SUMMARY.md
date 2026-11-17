---
phase: 01-typography-and-design-tokens
plan: 07
subsystem: ui
tags: [egui, wasm, glyph-coverage, panic-hook, fonts, web-sys]

# Dependency graph
requires:
  - phase: 01-typography-and-design-tokens
    plan: 01-01
    provides: "theme::fonts font_definitions and the four-face fallback chains; theme::{Role, Weight, TypeScale}"
  - phase: 01-typography-and-design-tokens
    plan: 01-03
    provides: "accent_id()/scale_id() precedent for context slots (Id::unique in egui 0.37)"
  - phase: 01-typography-and-design-tokens
    plan: 01-06
    provides: "the closed spacing/radius table and the gallery groups the probe header sits above"
provides:
  - "theme::fonts::GLYPH_CLASSES — eight code-point classes, the one fixture"
  - "theme::fonts::{probe_line, log_probe_line}, re-exported as theme::{probe_line, log_probe_line}"
  - "theme::probe_id — the context slot the first-frame probe line is published in"
  - "ClientApp::probed and the single first-frame probe at the top of eframe::App::ui"
  - "the gallery header line at Role::Meta, quoting bundled coverage"
  - "main.rs::install_panic_hook — a full-page <pre id=smutje-panic> at z-index 3"
  - "web-sys features console, Element, HtmlElement, Node"
  - "ui_session.rs draws U+21BB (↻) on the narrow reconnect button, not U+27F3 (⟳)"
affects: [phase acceptance (browser observation), 01-08 (decisions + skeleton), 03…09 (every screen draws only covered glyphs)]

# Actuals (#2632) — same scale as the plan's estimate: chars/4 over the realized diff.
actuals:
  tokens: 2871
  tasks: 3
  commits: 3
  plan_head_before: 264b8e0d3d58db8b583e06e226465d3735b5da0c
  plan_head_after: 406b34e1390e8b5eeead9c65a7f950ff964529e5

tech-stack:
  added: []            # no crate: four feature flags on the existing web-sys dependency
  patterns:
    - "prove glyph coverage with a runtime probe, not a wasm test harness: one fixture constant, one line, three consumers"
    - "the probe reports bundled coverage and names the mechanism, so a `—` can never be read as user-visible tofu"
    - "a diagnostic that changes the page writes to its own high-z node, never into a container painted behind the canvas"

key-files:
  created: []
  modified:
    - bins/client/src/theme/fonts.rs
    - bins/client/src/theme.rs
    - bins/client/src/app.rs
    - bins/client/src/ui/gallery.rs
    - bins/client/src/main.rs
    - bins/client/src/ui_session.rs
    - bins/client/Cargo.toml

key-decisions:
  - "The probe runs at the top of eframe::App::ui, never in ClientApp::new: ctx.fonts_mut panics before the first Context::run."
  - "probe_id uses Id::unique; Id::new is deprecated in egui 0.37 and would fail the -D warnings gate (the 01-01/01-03 precedent)."
  - "GLYPH_CLASSES stays in theme::fonts and is not re-exported from theme: a `pub use` with no non-test consumer is an unused_imports error in a bin crate (the 01-01 precedent)."
  - "The panic hook removes #boot and appends its own <pre>, because #boot has no z-index and sits behind the z-index 1 canvas."
  - "The reconnect button takes the same glyph the reload button uses; hover text distinguishes them, rather than inventing a second uncovered glyph."

patterns-established:
  - "A closed fixture reports itself: GLYPH_CLASSES is iterated by probe_line and asserted by bare-Fonts tests, so the line cannot drift from the classes."
  - "Tests probe a bare epaint::text::Fonts (no provider, no rasterizer), which is exactly the wasm chain has_glyphs sees."

requirements-completed: [FOUND-12]

coverage:
  - id: D1
    description: "One fixture constant (eight code-point classes) generates the probe line and is asserted by two native tests"
    requirement: FOUND-12
    verification:
      - kind: unit
        ref: "bins/client/src/theme/fonts.rs#the_glyph_fixture_reports_each_bundled_class"
        status: pass
      - kind: unit
        ref: "bins/client/src/theme/fonts.rs#the_glyph_fixture_names_the_unbundled_classes"
        status: pass
    human_judgment: false
  - id: D2
    description: "The first frame logs one glyph-coverage line to the browser console and stores it in the context"
    requirement: FOUND-12
    verification:
      - kind: integration
        ref: "mbx build -p smutje-client --target wasm32-unknown-unknown"
        status: pass
    human_judgment: true
    rationale: "A wasm frame cannot be run from libtest; the console line is quoted from a real browser at the phase's end-of-phase human check."
  - id: D3
    description: "The gallery header shows the same line, so a browser observation can quote it without a console"
    requirement: FOUND-12
    verification:
      - kind: unit
        ref: "bins/client/src/ui/gallery.rs#the_gallery_lays_out_in_both_themes (header path renders with no stored line)"
        status: pass
    human_judgment: true
    rationale: "The layout test proves the absent case; whether the line is present and legible in the header at 1440 and 390 is a visual check."
  - id: D4
    description: "A wasm panic paints a full-page, copyable message with its location above the canvas"
    requirement: FOUND-12
    verification:
      - kind: integration
        ref: "mbx build -p smutje-client --target wasm32-unknown-unknown"
        status: pass
    human_judgment: true
    rationale: "Triggering a deliberate wasm panic and viewing the <pre> needs a browser; the hook cannot be exercised by libtest."
  - id: D5
    description: "No affordance draws a glyph no bundled or fallback face carries; the reconnect and reload affordances stay distinct"
    requirement: FOUND-12
    verification:
      - kind: other
        ref: "rg -n '⟳' bins/client/src -g '!**/theme/fonts.rs' (empty) + git diff HEAD -U0 -- bins/client/src/ui_session.rs (one glyph line)"
        status: pass
      - kind: unit
        ref: "mbx test -p smutje-client (108 passed)"
        status: pass
    human_judgment: false

duration: 4min
completed: 2026-11-17
status: complete
---

# Phase 1 Plan 7: Bundled-coverage glyph probe and a wasm panic that shows itself

**One eight-class glyph fixture drives a first-frame probe line (`letters ok … emoji —`, with the bundled-coverage caveat), the gallery header and two native tests; a wasm panic now paints its message and location into a full-page `<pre>` above the canvas; and the last drawn glyph no bundled face carried (`⟳`) is now `↻`.**

## Performance

- **Duration:** 4 min
- **Started:** 2026-11-17T09:15:29Z
- **Completed:** 2026-11-17T09:19:08Z
- **Tasks:** 3
- **Files modified:** 7

## The probe line (verbatim)

Produced by `theme::probe_line` over `GLYPH_CLASSES`, in fixture order:

```
letters ok · arrows ok · ticks ok · marks ok · refresh ok · refresh-alt — · cjk — · emoji — (bundled faces only; browser rasterises the gaps)
```

This is the exact string the wasm build produces: `has_glyphs` is asked of the bundled chain only, and `eframe`'s wasm build installs no font provider, so the browser's rasterizer is (by design) not consulted. `the_glyph_fixture_*` assert every `ok` and every `—` in a bare `epaint::text::Fonts`, which is the same chain.

## Browser observation at 1440 and 390 (end-of-phase human-check — PENDING)

Not captured in this session: `trunk` is not installed (`scripts/web-e2e.sh` exits 0 with "trunk is not installed; skipping"), and D-21 explicitly rules out headless Chrome. To record it:

1. `cargo install trunk` (or use a machine that has it), then `(cd bins/client && trunk serve --dist dist)`.
2. Open the page at 1440 and at 390 width.
3. Quote the line from the browser console **and** from the gallery header (command palette → gallery); expect the verbatim line above at both widths.
4. **Record what the page actually shows for CJK and emoji** — that, not the line, answers the visual question. If CJK boxes appear, D-22's pre-authorised subset CJK face is armed as a new plan; if only emoji fail, that is a new decision to escalate. A `—` in the line is not by itself evidence of a visual gap.

## Panic `<pre>` evidence

`main.rs::install_panic_hook()` is the first call in the wasm `main`, before the canvas lookup. On panic it:

- formats `smutje panicked\n\n{info}` from `PanicHookInfo` only — no environment, no argv, no token or request data;
- writes the same string to the console with `web_sys::console::error_1`;
- removes `#boot` (which has no `z-index` and is painted behind the canvas);
- creates `<pre id="smutje-panic">` with `position:fixed;inset:0;z-index:3;…background:#0b0e10;color:#f08a80;white-space:pre-wrap` and a monospace stack, fills it with `set_text_content` (never `innerHTML`), and appends it to `body`.

It compiles for `wasm32-unknown-unknown` and the native build contains no reference to it (the whole function is `#[cfg(target_arch = "wasm32")]`). Confirming the painted overlay needs a deliberately panicking browser build — pending as part of the same end-of-phase human check:

1. Add a temporary `panic!("probe")` in `ClientApp::new`, `trunk serve`.
2. Confirm the `<pre>` covers the page with the message and a `file:line` location.
3. Revert the temporary panic and re-record the clean build.

No temporary panic was introduced while executing this plan, so there is nothing left to revert in the tree.

## Accomplishments

- `theme::fonts::GLYPH_CLASSES` is the single fixture — eight `(name, sample)` classes, code points rather than grapheme clusters (documented above the constant), because `has_glyphs` iterates `char`s and a ZWJ sequence would be checked point by point.
- `probe_line` joins `class ok|—` with ` · ` and always ends with ` (bundled faces only; browser rasterises the gaps)`, so a `—` cannot be mistaken for user-visible tofu.
- `log_probe_line` is cfg-split: the browser console on wasm (`console::log_1`), `eprintln!` elsewhere — `web-sys` gains the `console` feature.
- `ClientApp::probed` gates exactly one probe, at the top of `eframe::App::ui`; the line is logged and stored under `theme::probe_id()`, which the gallery header reads at `Role::Meta` in `text_muted`. Absent (a bare test context) renders nothing.
- `main.rs::install_panic_hook()` writes a visible, copyable `<pre>` above the canvas, with `Element`, `HtmlElement` and `Node` added to the wasm `web-sys` features.
- `ui_session.rs`'s narrow reconnect button no longer draws `⟳` (no bundled face carries it); it draws `↻` like its neighbour, and hover text keeps "Reconnect" distinct from "Reload messages". The `refresh-alt` fixture entry stays, so the probe still reports that gap.
- `mbx test -p smutje-client`: 108 passed; `mbx clippy --workspace --all-targets -- -D warnings` clean; native and `wasm32-unknown-unknown` builds succeed.

## Task Commits

Each task was committed atomically:

1. **Task 1: One fixture, one probe line, three consumers** — `a026721` (feat)
2. **Task 2: A wasm panic that leaves something readable** — `ba837de` (feat)
3. **Task 3: Draw only glyphs a face carries** — `406b34e` (fix)

**Plan metadata:** the docs commit that adds this SUMMARY (no STATE/ROADMAP writes — the orchestrator owns those).

## Files Created/Modified

- `bins/client/src/theme/fonts.rs` — `GLYPH_CLASSES`, `probe_line`, `log_probe_line`, and two bare-`Fonts` tests.
- `bins/client/src/theme.rs` — `probe_id()` (`pub(crate)`, `Id::unique`), re-export of `probe_line`/`log_probe_line`.
- `bins/client/src/app.rs` — the `probed` field and the single first-frame probe.
- `bins/client/src/ui/gallery.rs` — the header line, rendered only when the context holds one.
- `bins/client/src/main.rs` — `install_panic_hook()`, called first in the wasm `main`.
- `bins/client/src/ui_session.rs` — `⟳` → `↻` on the narrow reconnect button (one line).
- `bins/client/Cargo.toml` — wasm `web-sys` features `console`, `Element`, `HtmlElement`, `Node`; no dependency line changed.

## Decisions Made

- **Probe placement.** Top of `eframe::App::ui`, before `apply_theme` and every screen; a `probed` flag makes it once-per-process. `ClientApp::new` is impossible — `fonts_mut` panics before the first `Context::run`.
- **`Id::unique` over the plan's `Id::new`.** `Id::new` is deprecated in egui 0.37 and deprecation warnings are errors here (deviation 2).
- **`GLYPH_CLASSES` is not re-exported.** The plan's action listed it in the `pub use`; in a bin crate a re-export with no non-test consumer is an `unused_imports` error, which 01-01 already recorded (deviation 1). It remains `theme::fonts::GLYPH_CLASSES`.
- **The panic node owns its z-index.** `#boot` has none and `#smutje-canvas` is `z-index: 1`, so writing into `#boot` would reproduce the blank screen D-23 exists to prevent. The hook removes `#boot` and appends `#smutje-panic` at `z-index: 3`.
- **Same glyph, different words.** Both session buttons draw `↻`; "Reconnect" vs "Reload messages" keeps them apart without inventing a second uncovered glyph.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `GLYPH_CLASSES` could not be re-exported from `theme`**
- **Found during:** Task 1 (build of the tests)
- **Issue:** `pub use fonts::{GLYPH_CLASSES, …}` produced `warning: unused import: GLYPH_CLASSES`. In a bin crate a re-export needs a non-test consumer, and the constant is consumed inside `fonts.rs` (`probe_line`) and by its tests.
- **Fix:** the re-export now carries only `font_definitions`, `log_probe_line`, `probe_line`; `GLYPH_CLASSES` stays `pub` in `theme::fonts`. The acceptance criterion ("defined once, consumed by the tests and `probe_line`") still holds.
- **Files modified:** `bins/client/src/theme.rs`
- **Verification:** `mbx clippy --workspace --all-targets -- -D warnings` clean; `rg -c GLYPH_CLASSES bins/client/src` → `theme/fonts.rs:3` (one definition, one use in `probe_line`, one in a test).
- **Committed in:** `a026721`

**2. [Rule 3 - Blocking] `Id::new` is deprecated in egui 0.37**
- **Found during:** Task 1 (`probe_id`)
- **Issue:** the plan specifies `Id::new("smutje-glyph-probe")`; egui 0.37 marks `Id::new` deprecated in favour of `Id::unique`, and this workspace denies warnings.
- **Fix:** `pub(crate) fn probe_id() -> egui::Id { egui::Id::unique("smutje-glyph-probe") }`, matching `scale_id()`/`accent_id()`.
- **Files modified:** `bins/client/src/theme.rs`
- **Verification:** clippy clean; the gallery reads the same slot.
- **Committed in:** `a026721`

**3. [Rule 3 - Blocking] The `rg "env::var|args\(\)"` criterion matches pre-existing native code**
- **Found during:** Task 2 (acceptance check)
- **Issue:** the criterion `rg -n "env::var|args\(\)" bins/client/src/main.rs` returns nothing was written for the hook, but the file already parses `std::env::args()` in the *native* `main` for `--executor` (line 59). The literal gate cannot pass without deleting working native functionality.
- **Fix:** none applied to the pre-existing code (scope boundary). The criterion is satisfied as intended when scoped to the hook: `sed -n '/fn install_panic_hook/,/^}/p' bins/client/src/main.rs | rg "env::var|args\(\)"` is empty.
- **Files modified:** none
- **Verification:** the hook-scoped scan is empty and the wasm build compiles.
- **Committed in:** `ba837de` (hook added)

---

**Total deviations:** 3 auto-fixed (3 blocking), 1 criterion clarified.
**Impact on plan:** no behaviour, scope or file-set change. Two are egui 0.37 / bin-crate realities the 01-01 and 01-03 summaries had already hit; the third is a plan-gate wording defect that would demand deleting the `--executor` argument parser.

## Issues Encountered

- **The wasm build carries one pre-existing warning.** `api.rs::patch_json` is dead code in the wasm32 view; it was already recorded in `deferred-items.md` by plan 01-06 and is untouched here. Because of it, the combined verify line's literal "output contains `warning:`" clause is red on the *build* step only; `mbx clippy --workspace --all-targets -- -D warnings` is clean and the build contains no `error[E`.
- **Browser evidence is not automatable in this environment.** `trunk` is absent and D-21 forbids a headless-browser substitute, so the probe-line quote and the deliberate panic are recorded above as end-of-phase human checks with exact steps.

## Known Stubs

None. No placeholder text, no unwired data source, no `todo!()`. The two browser artifacts are human-check evidence, not stubs: the code paths they exercise compile and are reached on the first wasm frame.

## Threat Surface Scan

T-01-09 and T-01-10 are mitigated exactly as planned: the hook formats `PanicHookInfo` and nothing else, the text reaches the page through `set_text_content` (never `innerHTML`), the node id and style string are fixed. T-01-SC holds: no crate was added and no dependency line changed — `web-sys` gained four features on an existing dependency. No new network, auth or file-access surface.

## User Setup Required

None - no external service configuration required. (`trunk` is only needed to *observe* the browser evidence; it is not a runtime dependency.)

## Next Phase Readiness

- Plan 01-08 can record D-21/D-23 in `docs/decisions.md` and quote the verbatim probe line from this SUMMARY.
- Phase acceptance still needs one real-browser observation at 1440 and 390 (probe line + what CJK/emoji actually show) and one deliberate-panic screenshot; both are listed with steps above.
- The `⟳` affordance is gone from drawn labels; the `refresh-alt` fixture keeps the probe honest about the gap until a face carries it.

---
*Phase: 01-typography-and-design-tokens*
*Completed: 2026-11-17*

## Self-Check: PASSED

- Files on disk: all seven modified paths plus this SUMMARY exist.
- Commits: `a026721`, `ba837de`, `406b34e` are ancestors of `HEAD`; the plan ledger measures 3 commits from `264b8e0`.
- Gates: `mbx test -p smutje-client` 108 passed; `mbx clippy --workspace --all-targets -- -D warnings` clean; wasm32 build succeeds (one pre-existing `api.rs` warning, recorded in `deferred-items.md`).

