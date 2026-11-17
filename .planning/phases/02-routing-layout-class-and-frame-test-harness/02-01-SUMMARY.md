---
phase: 02-routing-layout-class-and-frame-test-harness
plan: 01
subsystem: ui
tags: [egui, eframe, accesskit, routing, layout-class, frame-test, headless-render]

# Dependency graph
requires:
  - phase: 01-typography-and-design-tokens
    provides: theme tokens, type scale, bundled faces, the gallery's headless two-frame loop
provides:
  - "Screen (five routes), LayoutClass::from_width (600/900), Router — the route seam every later screen hangs on"
  - "Harness/Capture/render/render_with/assert_drew — a headless frame capture that fails a blank frame, a low text count and a missing signature"
  - "fixtures::empty/settings/projects — the named states every screen test renders (D-36)"
  - "ClientApp::frame_ui + ClientApp::from_persisted — one visible-frame entry and one constructible shell"
  - "Settings as a routed screen with Dialog::Settings deleted (D-26)"
affects: [02-02, 02-03, 02-04, 02-07, 02-09, 02-10, 03, 05, 06, 09]

# Actuals (#2632) — chars/4 over the realized diff (44,739 bytes / 4).
actuals:
  tokens: 11185
  tasks: 3
  commits: 3
  plan_head_before: d3b7e4ca03dcc093a81c4e2186c25d6950b1f318
  plan_head_after: 4263a4791dfa37899182858f04d8f68c55738a85

tech-stack:
  added: []
  patterns:
    - "Route root id salt: ui.push_id(screen, …) once per route, never per component"
    - "One frame entry: eframe::App::ui and every frame test call ClientApp::frame_ui"
    - "Capture from pre-tessellation FullOutput.shapes; never call ctx.tessellate"
    - "Test modules carry a documented #![allow(dead_code)] while later plans consume their seams"

key-files:
  created:
    - bins/client/src/router.rs
    - bins/client/src/ui/test_harness.rs
    - bins/client/src/ui/fixtures.rs
  modified:
    - bins/client/src/main.rs
    - bins/client/src/app.rs
    - bins/client/src/state.rs
    - bins/client/src/ui/mod.rs
    - bins/client/src/ui_main.rs
    - bins/client/src/ui_settings.rs

key-decisions:
  - "LayoutClass lives in router.rs beside Screen, not theme.rs; theme::is_phone_width keeps its own literal until plan 03 folds the two together"
  - "The harness applies the theme after one priming pass, because theme::apply reads viewport_rect() and that only settles once a pass has run"
  - "assert_drew matches signatures by substring, not equality, because diff rows are one LayoutJob per row and labels are often wrapped in a sentence"
  - "The Settings route keeps its 640 px nav branch and reads the width from ui.ctx(); plan 03 replaces that threshold with the layout class"
  - "The category nav's bottom_up Close row is gone with the dialog; the hint follows the list instead, since bottom_up inside an infinite-height scroll area would push it out of view"

patterns-established:
  - "A screen test names a fixture, a size and a theme, and asserts against Capture::assert_drew"
  - "A route body takes &mut Ui and never owns session state (D-24)"

requirements-completed: [FOUND-01, FOUND-02, FOUND-10]

coverage:
  - id: D1
    description: "Screen carries all five destinations and Router round-trips them without touching anything else"
    requirement: FOUND-01
    verification:
      - kind: unit
        ref: "bins/client/src/router.rs#the_router_round_trips_a_destination"
        status: pass
    human_judgment: false
  - id: D2
    description: "LayoutClass resolves 599/600 and 899/900 to exactly one class each, 900 being Desktop"
    requirement: FOUND-02
    verification:
      - kind: unit
        ref: "bins/client/src/router.rs#layout_class_splits_at_600_and_900"
        status: pass
    human_judgment: false
  - id: D3
    description: "The harness captures shapes, texts, widgets and the accesskit tree from real egui passes"
    requirement: FOUND-10
    verification:
      - kind: unit
        ref: "bins/client/src/ui/test_harness.rs#the_harness_captures_text_and_widgets"
        status: pass
    human_judgment: false
  - id: D4
    description: "The harness fails an empty screen, a missing signature and a below-minimum text count"
    requirement: FOUND-10
    verification:
      - kind: unit
        ref: "bins/client/src/ui/test_harness.rs#the_harness_fails_an_empty_screen"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/test_harness.rs#the_harness_fails_a_missing_signature"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/test_harness.rs#the_harness_fails_below_its_text_minimum"
        status: pass
    human_judgment: false
  - id: D5
    description: "The Settings destination draws through the shipped shell at 1440x900 dark, 48 distinct texts, no Window/Dialog node outside the accesskit root"
    requirement: FOUND-01
    verification:
      - kind: integration
        ref: "bins/client/src/ui_settings.rs#the_settings_screen_draws_inside_the_frame"
        status: pass
    human_judgment: false
  - id: D6
    description: "Opening Settings moves the destination and opens no dialog; Dialog::Settings no longer exists"
    requirement: FOUND-01
    verification:
      - kind: unit
        ref: "bins/client/src/ui_settings.rs#the_settings_route_is_reachable_from_the_top_bar"
        status: pass
    human_judgment: false

# Metrics
duration: 7min
completed: 2026-11-17
status: complete
---

# Phase 2 Plan 1: Routing, layout class and frame-test harness Summary

**A five-route `Screen` value, a pure 600/900 `LayoutClass`, and a headless capture that renders the shipped shell and fails on an empty, low-text or signature-less frame — proven by drawing Settings as a route.**

## Performance

- **Duration:** 7 min
- **Started:** 2026-11-17T15:31:13Z
- **Completed:** 2026-11-17T15:38:05Z
- **Tasks:** 3
- **Files modified:** 9 (3 created, 6 changed)

## Accomplishments

- `bins/client/src/router.rs` lands `Screen` (five destinations, `Hash + Debug` for `AsIdSalt`), `LayoutClass::from_width` with `600`/`900` as the only literals in the module, and a `Router` that holds nothing but the destination — the seam plans 02–10 hang on.
- `ClientApp::frame_ui` is now the one function that composes a visible frame; `eframe::App::ui` and the harness both call it, so a screen test cannot pass on a shell the client no longer draws.
- `Capture` walks pre-tessellation `FullOutput.shapes` for shapes, text shapes, sorted de-duplicated galley texts and the accesskit node count, and `assert_drew` fails on zero shapes, fewer than the declared minimum distinct texts, or a missing substring signature; three `#[should_panic]` tests prove each half can fail.
- Settings is a routed screen drawn by `central()` inside `ui.push_id(screen, …)`; `Dialog::Settings` is deleted, so the destination has one vocabulary (D-26).
- Its headless frame at 1440×900 dark draws **48 distinct texts** (floor set to 45) including `SETTINGS` and `Account & devices`, with no `Window`/`Dialog` accesskit node outside egui's root.

## Task Commits

1. **Task 1: The router module — Screen, LayoutClass, Router** — `2567314` (feat)
2. **Task 2: The harness and fixtures — a capture that can fail a blank frame** — `f13d050` (feat)
3. **Task 3: Settings becomes a routed screen, and its frame test lands** — `4263a47` (feat)

**Plan metadata:** committed separately with this summary.

## Files Created/Modified

- `bins/client/src/router.rs` — `Screen`, `LayoutClass` (private `PHONE_WIDTH`/`COMPACT_WIDTH`, `is_phone`, `is_compact_or_narrower`), `Router`; 3 unit tests.
- `bins/client/src/ui/test_harness.rs` — `Harness` (`new`/`settle`/`press`/`focus_label`/`render`/`render_with`/`sizes`), `Capture` + `assert_drew`, the shape walk, 4 tests.
- `bins/client/src/ui/fixtures.rs` — `Fixture` plus the `empty`, `settings` and `projects` states.
- `bins/client/src/app.rs` — `frame_ui`, `probe_glyphs`, `from_persisted`, `pub(crate) handle_shortcuts`, `pub router`.
- `bins/client/src/ui_main.rs` — `central()` dispatches on `Router::screen()` under one id salt; the `Dialog::Settings` arm is gone.
- `bins/client/src/ui_settings.rs` — `open_settings` navigates; `settings_ui` → `settings_route(&mut self, ui)` with no `Window`; `SETTINGS_CATEGORIES`; the frame and reachability tests.
- `bins/client/src/state.rs` — `Dialog::Settings` deleted.
- `bins/client/src/ui/mod.rs` — `#[cfg(test)]` declarations of `fixtures` and `test_harness`.
- `bins/client/src/main.rs` — `mod router;`.

## Decisions Made

- `LayoutClass` lives beside `Screen` in `router.rs` (RESEARCH §8.2 recommendation); `theme::is_phone_width` keeps its own `600.0` until plan 03 folds the two together, so this plan adds no second exported constant.
- Text signatures match by **substring**: `ui::diff::show` composes one `LayoutJob` per row and screens wrap labels in sentences, so equality would be unusable. The rule is written into `assert_drew`'s doc comment for plans 04, 07 and 10.
- The harness runs one priming pass before `theme::apply`, because `apply` adds the phone step from `is_phone_width(ctx)`, which reads `viewport_rect()` and is only correct after a pass.
- The Settings route wraps its whole body in `ScrollArea::vertical().id_salt("settings-route")` and keeps the category nav as an inner `Panel::left`; at 1440 px this renders correctly (verified by the frame test). The nav's `bottom_up` Close row is replaced by the hint, since the Close button is deleted and `bottom_up` inside an infinite-height scroll area would push the hint out of view.
- The minimum text count is **45**, the measured 48 rounded down; the measured strings are listed in the task commit message and the assertion's failure message prints them on any regression.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `#[allow(dead_code)]` on `mod router`**
- **Found during:** Task 1
- **Issue:** A binary crate treats a route seam with no producer or consumer yet as dead code, and every item in `router.rs` (plus `Screen::AgentChat`/`FirstRun`, which only plans 02–03 construct) failed `clippy --all-targets -D warnings`, the task's own gate.
- **Fix:** Module-scoped allowance in `main.rs` with an inline comment naming the wave's later tasks as the consumers. `Router`/`Screen`/`LayoutClass::from_width`/`is_phone` are genuinely used after Task 3; the allowance remains only for the variants no plan constructs yet.
- **Files modified:** `bins/client/src/main.rs`
- **Verification:** `mbx clippy -p smutje-client --all-targets -- -D warnings` green.
- **Committed in:** `2567314`

**2. [Rule 3 - Blocking] `pub router` field and `from_persisted` landed in Task 2**
- **Found during:** Task 2
- **Issue:** `Harness::render` sets the destination (`app.router.go(screen)`) and builds the app through `ClientApp::from_persisted`; both are Task 3's bullets, but Task 2 cannot compile without them.
- **Fix:** Added the one struct field, its initialiser and the constructor in Task 2; Task 3 then only wired the dispatch and the Settings route. Same net change, one commit earlier.
- **Files modified:** `bins/client/src/app.rs`
- **Verification:** Task 2 and Task 3 gates both green.
- **Committed in:** `f13d050`

**3. [Rule 3 - Blocking] `probe_glyphs` takes `&Context`**
- **Found during:** Task 2
- **Issue:** The plan wrote `pub(crate) fn probe_glyphs(&mut self)`; the probe calls `ctx.fonts_mut`, `ctx.data_mut` and `theme::log_probe_line`, so it needs the context.
- **Fix:** `pub(crate) fn probe_glyphs(&mut self, ctx: &Context)`; `App::ui` clones the context it already holds and passes it.
- **Files modified:** `bins/client/src/app.rs`
- **Verification:** Glyph probe still runs on the first frame; gallery tests unaffected.
- **Committed in:** `f13d050`

**4. [Rule 2 - Missing Critical] `#![allow(dead_code)]` inside the two `#[cfg(test)]` modules**
- **Found during:** Task 2
- **Issue:** `Harness::press`, `Harness::focus_label` and `Harness::sizes` have no consumer until plans 03–09, and `Fixture::name`/`projects()` until plans 02 and 09; in a bin crate every one of them is a `dead_code` error under `-D warnings`, and clippy flags the attribute as duplicated if it is repeated on the module declaration as well.
- **Fix:** One module-level allowance per file with a doc comment explaining that the consumers arrive with the screens. The `ui/mod.rs` declarations stay attribute-free.
- **Files modified:** `bins/client/src/ui/test_harness.rs`, `bins/client/src/ui/fixtures.rs`
- **Verification:** `mbx clippy -p smutje-client --all-targets -- -D warnings` green; all four harness tests still run.
- **Committed in:** `f13d050`

---

**Total deviations:** 4 auto-fixed (3 blocking, 1 missing critical).
**Impact on plan:** No scope creep — each fix is either a compiler requirement for a seam that lands ahead of its consumer, or a signature the plan could not express as written. The behavioral contract (three must-fail tests, substring matching, one frame entry) is unchanged.

## Issues Encountered

- `mbx deny check` cannot run in this environment: `cargo-deny` is not installed (`no such command: deny`). The plan adds no dependency, so the licence gate has nothing to check; recorded here rather than treated as a pass.
- The wasm build emits the pre-existing `Api::patch_json` dead-code warning recorded in Phase 1's deferred items. Untouched, and no new warning joined it.

## Known Stubs

None. The empty fixture states are deliberate test data, not placeholders wired to a real source.

## Threat Flags

None. The plan introduces no network, auth, file-access or schema surface; the harness and fixtures are `#[cfg(test)]` and absent from the wasm build.

## Next Phase Readiness

- The route seam, the layout class and the capture are in place, so plan 02 can replace `central()`'s four-route fallback with real bodies and plan 03 can derive the panel mount from `LayoutClass` and retire the 640/720 thresholds.
- `Harness::sizes()` already publishes the four FOUND-10 sizes with their class names, and `press`/`focus_label` are ready for the accessibility cases in plans 04, 07 and 09.
- Test count for `smutje-client`: 109 → **118** (+9: 3 router, 4 harness, 2 Settings); `mbx test --workspace` green.

---
*Phase: 02-routing-layout-class-and-frame-test-harness*
*Completed: 2026-11-17*

## Self-Check: PASSED
