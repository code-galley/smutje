---
phase: 02-routing-layout-class-and-frame-test-harness
plan: 03
subsystem: ui
tags: [egui, layout-class, breakpoints, panel-mounting, overlay, breadcrumb, frame-test, accesskit]

# Dependency graph
requires:
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "Screen/Router/LayoutClass::from_width with 600/900 (plan 01); five route bodies, crumb_target and crumb_labels (plan 02); Harness/Capture/fixtures"
provides:
  - "main_ui mounts panels from one LayoutClass; 600 and 900 are the only width facts the shell knows"
  - "context_tabs plus context_overlay_open — the Compact strip and the overlay that reopens the panel (D-29, D-31)"
  - "theme::is_phone_width delegating to LayoutClass, so the 600 boundary has exactly one owner"
  - "Harness::click (real move/press/release/settle) and Capture::label_center (topmost match)"
  - "five tests: the class scan, the crumb click at 800 px, and three per-class frame assertions including both sides of 600"
affects: [02-04, 02-05, 02-06, 02-07, 02-09, 02-10, 03, 05, 09]

# Actuals (#2632) — chars/4 over the realized diff (37,280 chars / 4).
actuals:
  tokens: 9320
  tasks: 3
  commits: 3
  plan_head_before: b9e8cd5af38adb08d18bcfde689c69b6f3ffa153
  plan_head_after: 8a05b26795217f1801a95c4e353d42c490644b8f

tech-stack:
  added: []
  patterns:
    - "One width fact: the shell derives LayoutClass from ctx.viewport_rect().width() and branches on nothing else for what it mounts"
    - "A collapsed panel keeps its strip: the tab row is a public function the expanded panel and the compact shell both call"
    - "A collapsed panel needs its own open flag, because reusing the expanded panel's defaults floats it on frame one"
    - "A component's threshold measures the space it is drawn in (ui.available_width), the window's threshold measures the viewport"
    - "A pointer test asserts on the topmost labelled node, so a same-named widget elsewhere cannot make it pass"

key-files:
  created: []
  modified:
    - bins/client/src/ui_main.rs
    - bins/client/src/ui_context.rs
    - bins/client/src/ui/top_bar.rs
    - bins/client/src/ui/test_harness.rs
    - bins/client/src/ui/mod.rs
    - bins/client/src/theme.rs
    - bins/client/src/app.rs
    - bins/client/src/ui_login.rs
    - bins/client/src/ui_settings.rs
    - docs/decisions.md

key-decisions:
  - "Compact drops exactly one thing — the inline context panel — and keeps the terminal panel plus all five view buttons; only Phone drops panels, because the mobile tab bar already offers each of them (D-29)"
  - "context_overlay_open is a second flag starting false: right_open defaults to true, so reusing it would float the overlay over the main column on the first compact frame (D-31)"
  - "Activating a strip tab goes through the same select_context_tab the panel's own tabs use, so the file tree / diff / jj loads fire at Compact too"
  - "The breadcrumb never skips to the last crumb at any class: D-25 makes the leading crumbs the back path, so an overflowing path clips from the right instead"
  - "ui_settings keeps 640 but measures ui.available_width() — the route draws in the central column, so the viewport would choose the wide nav in a narrow column"
  - "ui_session's 540/520 and the clamp-derived widths stay content-local by design, recorded in docs/decisions.md rather than silently kept"

patterns-established:
  - "A per-class frame test names a string only that class can paint and asserts its absence in the other classes"
  - "A shell boundary is proved twice: once on the pure function and once on a rendered frame at width-1 / width"
  - "A pointer click is a four-pass sequence (move+press, release, settle, settle) and release-on-the-widget is what makes it a click"

requirements-completed: [FOUND-02, FOUND-10]

coverage:
  - id: D1
    description: "The shell mounts panels from one LayoutClass at 600/900, with no 720 px comparison anywhere in ui_main.rs"
    requirement: FOUND-02
    verification:
      - kind: unit
        ref: "bins/client/src/ui/mod.rs#the_shell_has_one_width_breakpoint"
        status: pass
      - kind: unit
        ref: "bins/client/src/router.rs#layout_class_splits_at_600_and_900"
        status: pass
      - kind: integration
        ref: "bins/client/src/ui_main.rs#layout_class_drives_the_shell_at_each_breakpoint"
        status: pass
      - kind: integration
        ref: "bins/client/src/ui_main.rs#a_phone_frame_is_not_a_desktop_frame"
        status: pass
    human_judgment: false
  - id: D2
    description: "At Compact the context panel is a tab strip that mounts closed and opens as a Foreground overlay; nothing is unreachable between 720 and 900 px"
    requirement: FOUND-02
    verification:
      - kind: integration
        ref: "bins/client/src/ui_main.rs#the_compact_strip_opens_the_panel_as_an_overlay"
        status: pass
      - kind: integration
        ref: "bins/client/src/ui_main.rs#layout_class_drives_the_shell_at_each_breakpoint (899×900 keeps FILES and drops the mobile bar)"
        status: pass
    human_judgment: false
  - id: D3
    description: "At Phone the sidebar and context panel are not mounted and the mobile tab bar plus status sheet remain"
    requirement: FOUND-02
    verification:
      - kind: integration
        ref: "bins/client/src/ui_main.rs#layout_class_drives_the_shell_at_each_breakpoint (390×844)"
        status: pass
      - kind: integration
        ref: "bins/client/src/ui_main.rs#a_phone_frame_is_not_a_desktop_frame"
        status: pass
    human_judgment: false
  - id: D4
    description: "The breadcrumb is still the back path at Compact: a real pointer click on the topmost project crumb at 800 px lands on Projects (D-25)"
    requirement: FOUND-10
    verification:
      - kind: integration
        ref: "bins/client/src/ui_main.rs#a_crumb_stays_clickable_at_compact_width"
        status: pass
    human_judgment: false
  - id: D5
    description: "The user-visible 720→900 move is acceptable: a manual resize pass at 900 → 860 → 800 → 760 → 700 → 690 px clips nothing and keeps the strip, the breadcrumb and every panel reachable"
    verification: []
    human_judgment: true
    rationale: "Whether panel content is clipped or a float reads as the same surface is a visual judgement no frame assertion in this phase covers; D-31 named this pass as the roadmap's manual check and docs/decisions.md records it as the acceptance step."
  - id: D6
    description: "docs/decisions.md records the two breakpoints, the strip+overlay choice over Panel::show_collapsible, the continued deferral of egui::Modal, and every content-local column breakpoint"
    verification:
      - kind: manual_procedural
        ref: "docs/decisions.md#2026-11-17 — One layout class, two breakpoints"
        status: pass
    human_judgment: true
    rationale: "A prose decision record is not assertable by a test; a human confirms the entry names the choice, the rejection and the deferred migration."

# Metrics
duration: 7min
completed: 2026-11-17
status: complete
---

# Phase 2 Plan 3: Layout class, panel mounting and the compact overlay Summary

**One `LayoutClass` decides what the shell mounts at 600 and 900 — Compact keeps its context tab strip and reopens the panel as a foreground overlay, so the retired 720 px boundary leaves nothing unreachable and the breadcrumb still clicks back.**

## Performance

- **Duration:** 7 min
- **Started:** 2026-11-17T15:52:51Z
- **Completed:** 2026-11-17T16:00:12Z
- **Tasks:** 3
- **Files modified:** 10

## Accomplishments

- `main_ui` derives `LayoutClass::from_width(ctx.viewport_rect().width())` and branches on nothing else for panel mounting. The 720 px literal is gone, and `the_shell_has_one_width_breakpoint` fails the tree if the comparison comes back — while deliberately allowing the bare `720.0` that sizes the gallery window.
- Compact drops exactly one thing: the inline right panel. The four-tab strip is always mounted (drawn from the same `ui_context::context_tabs` the expanded panel uses), and activating a tab sets `right_tab`, opens `context_overlay_open`, and draws the panel in an `egui::Area` anchored `RIGHT_TOP` at `Order::Foreground`, with `radius::LARGE` keeping the card reading as the same surface.
- `theme::is_phone_width` now delegates to `LayoutClass`, so the phone type step and the panel mount cannot disagree about 600. `phone_width_flips_at_600` passes unchanged against the delegated implementation.
- Phone keeps today's branch verbatim (mobile tab bar + status sheet, no side panels); Compact keeps the terminal panel and all five view buttons, because dropping the terminal there would leave `TERM` toggling nothing.
- The top-bar breadcrumb no longer skips to its last crumb at any width, and `RIGHT` toggles the overlay at Compact instead of the (unmounted) desktop panel. A real pointer click on the project crumb at 800 px returns to Projects.
- The harness gained the two primitives the rest of the phase needs: `Capture::label_center` (topmost labelled node, so the sidebar's same-named project row cannot make a click test pass by accident) and `Harness::click` (move+press, release, settle).
- **The four FOUND-10 sizes resolved to:** 1440×900 → **Desktop**, 1280×720 → **Desktop**, 900×900 → **Desktop** (900 is not `< 900`), 390×844 → **Phone**. Compact coverage comes from the 899×900 and 800 px cases, not from FOUND-10's own four sizes.

## Task Commits

1. **Task 1: The shell mounts panels by class** — `f6a819e` (feat)
2. **Task 2: Re-anchor the two whole-window thresholds and record the count** — `ad3f340` (feat)
3. **Task 3: Frame tests that name the class** — `8a05b26` (test)

**Plan metadata:** committed separately with this summary.

## Files Created/Modified

- `bins/client/src/ui_main.rs` — class-driven `main_ui`, the Compact strip and overlay, `top_bar`/`top_bar_buttons`/`run_top_bar_button` taking the class, four new tests.
- `bins/client/src/ui_context.rs` — `pub context_tabs`, `pub(crate) select_context_tab`, `context_panel(ui, compact)`.
- `bins/client/src/ui/top_bar.rs` — `breadcrumb` no longer takes `compact` and never skips leading crumbs.
- `bins/client/src/ui/test_harness.rs` — `Capture::label_center`, `Harness::click`.
- `bins/client/src/ui/mod.rs` — `the_shell_has_one_width_breakpoint`.
- `bins/client/src/theme.rs` — `PHONE_WIDTH` deleted; `is_phone_width` delegates.
- `bins/client/src/app.rs` — `context_overlay_open`, initialised `false` in `from_persisted`.
- `bins/client/src/ui_login.rs` — the 620 branch resolves through the class.
- `bins/client/src/ui_settings.rs` — 640 measured on `ui.available_width()`, with the reason in a comment.
- `docs/decisions.md` — the "One layout class, two breakpoints" entry.

## Decisions Made

- **Compact keeps the terminal panel and all five view buttons.** D-29's second drop is Phone's, and the `TERM` button is retained at Compact, so dropping the panel would leave a control that toggles nothing.
- **`context_overlay_open` is a separate flag from `right_open`.** `right_open` defaults to `true`; reuse would float the overlay on the very first compact frame, which D-29/D-31 do not describe. `right_open` is left untouched at Compact so returning to Desktop restores the user's panel choice.
- **Strip activation reuses the panel's own tab switch.** `select_context_tab` was extracted from `context_panel` so clicking `FILES` at Compact actually loads the tree, exactly as the docked panel's tabs do (see deviation 1).
- **The breadcrumb never truncates from the left.** D-25 makes the leading crumbs the back path; an overflowing path clips from the right so the links survive.
- **`ui_settings` keeps 640 but changes its source.** The route is drawn in the central column, so `viewport_rect()` would pick the wide nav inside a narrow column; 640 stays a content breakpoint, not a panel breakpoint.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Activating a strip tab must load that tab's data**
- **Found during:** Task 1
- **Issue:** The plan said activating a strip tab sets `right_tab` and opens the overlay. Taking that literally sets the tab *without* the switch in `context_panel` that calls `load_tree_root` / `load_sync_diff` / `load_sync`, so at Compact `FILES` would paint a spinner forever and `DIFF`/`JJ` would sit empty — D-31's "still opens" would be true of the frame and false of the panel.
- **Fix:** Extracted the switch into `pub(crate) fn select_context_tab(&mut self, ctx, tab)`; `context_panel` calls it and so does the compact strip path.
- **Files modified:** `bins/client/src/ui_context.rs`, `bins/client/src/ui_main.rs`
- **Verification:** `mbx test -p smutje-client` green; `the_compact_strip_opens_the_panel_as_an_overlay` opens `DIFF` and paints the panel body.
- **Committed in:** `f6a819e` (Task 1 commit)

**2. [Rule 3 - Blocking] `select_context_tab` had to be `pub(crate)`**
- **Found during:** Task 1
- **Issue:** An inherent method's privacy is module-scoped, and `ui_main.rs` is a different module from `ui_context.rs`, so the compact strip could not call the extracted switch (`E0624`).
- **Fix:** `pub(crate) fn select_context_tab`, matching `context_panel`'s existing `pub` seam.
- **Files modified:** `bins/client/src/ui_context.rs`
- **Verification:** compiled and all Task 1 gates green.
- **Committed in:** `f6a819e` (Task 1 commit)

**3. [Rule 3 - Blocking] `egui::Id::new` is deprecated in 0.37**
- **Found during:** Task 1
- **Issue:** The plan's overlay snippet wrote `egui::Area::new(egui::Id::new("smutje-context-overlay"))`; in egui 0.37 `Id::new` is `#[deprecated]`, and `-D warnings` is the task's own gate.
- **Fix:** `egui::Id::unique("smutje-context-overlay")` — the non-deprecated spelling of a globally unique id, which is what a single top-level area wants.
- **Files modified:** `bins/client/src/ui_main.rs`
- **Verification:** `mbx clippy --workspace --all-targets -- -D warnings` green.
- **Committed in:** `f6a819e` (Task 1 commit)

**4. [Rule 3 - Blocking] `Capture::label_center` cannot use `accesskit::Rect::center()`**
- **Found during:** Task 1
- **Issue:** accesskit 0.25.2's `Rect` has no `center()`; only `origin()`/`size()`/`min_*`/`max_*`. The plan's "return the centre of `node.bounds()`" needs arithmetic.
- **Fix:** Computed the centre from `x0/x1/y0/y1` into an `egui::Pos2`, keeping the smallest-`y` (topmost) rule and `total_cmp` so no float comparison panics.
- **Files modified:** `bins/client/src/ui/test_harness.rs`
- **Verification:** `a_crumb_stays_clickable_at_compact_width` clicks the returned position and lands on Projects.
- **Committed in:** `f6a819e` (Task 1 commit)

---

**Total deviations:** 4 auto-fixed (3 blocking, 1 missing critical).
**Impact on plan:** No scope creep. Two fixes keep the compact panel genuinely usable rather than merely drawn, one is a compiler-visibility requirement, and two are API spellings that the plan could not express against egui 0.37 / accesskit 0.25 as written. The behavioural contract — one class, two breakpoints, strip + overlay, crumb clickable — is unchanged.

## Issues Encountered

- `router.rs` is listed in the plan's `files_modified` but needed no edit: plan 01 already shipped `LayoutClass::from_width` with 600/900, so task 1 only had to delegate `theme::is_phone_width` to it.
- `mbx deny check` cannot run here: `cargo-deny` is not installed (`no such command: deny`), the same environment limitation plans 01 and 02 recorded. This plan adds no dependency, so the licence gate has nothing new to check.
- The wasm32 client build emits the pre-existing `Api::patch_json` dead-code warning recorded in Phase 1's deferred items. No new warning joined it.
- `mbx test --workspace` was green in full (26 suites, 0 failures); `mbx test -p smutje-client` 126 → **131**.

## User Setup Required

None — no external service configuration required.

## Known Stubs

None. `AgentChat` and `FirstRun` remain title-only route bodies owned by Phases 5 and 7 (plan 02's record), unchanged here.

## Threat Flags

None. T-02-05 and T-02-06 are mitigated as planned: the class comes from `ctx.viewport_rect().width()` (never the inset `available_width`), the strip is always mounted at Compact, and each per-class frame test asserts a string only its class can paint. No network, auth, file-access or schema surface changed.

## Next Phase Readiness

- The shell now mounts from one class, so plans 04–10 can add screens and components without touching width logic; any new panel belongs behind an `LayoutClass` arm.
- `Capture::label_center` + `Harness::click` are the pointer primitives later plans use for the accessibility and interaction cases (plan 09's keyboard sweep keeps `press`/`focus_label`).
- The compact overlay is one `Area` with one owner (`context_overlay_open`); Phase 4's panel persistence can extend it without a second vocabulary.
- One manual pass remains and is recorded in `docs/decisions.md`: resize 900 → 860 → 800 → 760 → 700 → 690 px with a session open and confirm nothing is clipped.

---
*Phase: 02-routing-layout-class-and-frame-test-harness*
*Completed: 2026-11-17*

## Self-Check: PASSED

- All ten modified files and this SUMMARY exist on disk.
- All three task commits (`f6a819e`, `ad3f340`, `8a05b26`) are ancestors of HEAD.
- `mbx test -p smutje-client`: 131 passed, 0 failed.
- `mbx test --workspace`: green across every suite.
- `mbx clippy --workspace --all-targets -- -D warnings`: green.
- `mbx build -p smutje-client --target wasm32-unknown-unknown`: succeeds (only the pre-existing `Api::patch_json` warning).
