---
phase: 02-routing-layout-class-and-frame-test-harness
plan: 02
subsystem: ui
tags: [egui, routing, breadcrumb, escape, frame-test, accesskit, state-survival]

# Dependency graph
requires:
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "Screen (five routes), Router, Harness/Capture/assert_drew, fixtures::empty/projects, ClientApp::frame_ui"
provides:
  - "Five route bodies in ui_main.rs (projects, session, settings, agent chat, first run) dispatched by one Screen value under one id salt"
  - "Router::crumb_target — the pure D-25 breadcrumb rule, table-tested over the four paths the shell produces"
  - "ClientApp::crumb_labels — the breadcrumb path that drops empty scopes instead of painting placeholders"
  - "Palette rows for Agent chat and First run that navigate to their screen"
  - "Esc that consumes the key and dismisses only the topmost overlay (D-27)"
affects: [02-03, 02-05, 02-07, 02-09, 03, 05, 06]

# Actuals (#2632) — chars/4 over the realized diff (28,806 chars / 4).
actuals:
  tokens: 7202
  tasks: 3
  commits: 3
  plan_head_before: f2a2f106ef8b16106a0dd30138ffa16e239bd42d
  plan_head_after: d400f35933a382b3223daa837bda7dd5697fcb4b

tech-stack:
  added: []
  patterns:
    - "A route body is a private method that takes &mut Ui and reads the destination from no one — central() owns the match"
    - "Navigation is a Router::go call at the control's action site; select_session/select_project never navigate by themselves"
    - "A back path is one pure rule (crumb_target) plus one label builder (crumb_labels), never a second navigation vocabulary"
    - "Esc is read with input_mut/consume_key so one press has exactly one owner"

key-files:
  created: []
  modified:
    - bins/client/src/ui_main.rs
    - bins/client/src/router.rs
    - bins/client/src/ui/top_bar.rs
    - bins/client/src/app.rs
    - docs/decisions.md

key-decisions:
  - "Projects route ignores an open session: a selected session no longer decides the body, the route does (D-24)"
  - "Agent chat and First run are title-only bodies; their content belongs to Phase 5 and Phase 7, and the palette is the honest entry point (FOUND-01)"
  - "The Phone tab bar keeps deciding which tab is drawn and never assigns Screen, so a fixture, crumb or palette row's destination is never rewritten"
  - "top_bar's fixed-arity crumbs helper is retired rather than kept: once crumb_labels owns the flattening it is dead code under -D warnings"
  - "The Crumb action sets left_open and mobile_tab only for the Projects target — panel and tab state, never the destination"
  - "egui::Modal adoption is deferred to the phase that gives the dialogs a shared shell; the one-slot Dialog already makes 'topmost' unambiguous"

patterns-established:
  - "Every route body is reached through the shipped shell and asserted by a Capture: a distinctive string plus zero Window/Dialog nodes outside the accesskit root"
  - "A route transition is proven state-preserving by rendering the round trip and comparing messages, composer and session id"
  - "A control's navigation is proven at its action site: the test drives the same two calls the sidebar arm performs"

requirements-completed: [FOUND-01, FOUND-10]

coverage:
  - id: D1
    description: "All five destinations are Screen arms that replace the whole frame, none floating as a Window or Dialog"
    requirement: FOUND-01
    verification:
      - kind: integration
        ref: "bins/client/src/ui_main.rs#every_route_replaces_the_frame"
        status: pass
    human_judgment: false
  - id: D2
    description: "Selecting a project or session from the sidebar navigates, and Agent chat / First run are reachable from palette rows that navigate to their screen"
    requirement: FOUND-01
    verification:
      - kind: integration
        ref: "bins/client/src/ui_main.rs#selecting_a_session_opens_the_session_screen"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui_main.rs#the_palette_lists_every_destination"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui_main.rs#the_palette_navigates_to_its_screen"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui_main.rs#every_route_replaces_the_frame (AGENT CHAT / FIRST RUN signatures)"
        status: pass
    human_judgment: false
  - id: D3
    description: "A session message and a composer draft survive Session -> Settings -> Session unchanged (D-24)"
    verification:
      - kind: integration
        ref: "bins/client/src/ui_main.rs#the_session_route_keeps_the_stream_alive"
        status: pass
    human_judgment: false
  - id: D4
    description: "The breadcrumb is the only back path: its rule is pure, table-tested, and the last crumb opens nothing (D-25)"
    requirement: FOUND-01
    verification:
      - kind: unit
        ref: "bins/client/src/router.rs#clicking_a_crumb_returns_to_that_destination"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui_main.rs#the_crumb_path_omits_empty_scopes"
        status: pass
    human_judgment: false
  - id: D5
    description: "Esc consumes the key, dismisses the palette then the single open Dialog, and changes nothing else (D-27)"
    verification:
      - kind: integration
        ref: "bins/client/src/app.rs#escape_dismisses_the_open_dialog_and_does_not_navigate"
        status: pass
      - kind: integration
        ref: "bins/client/src/app.rs#escape_closes_the_palette_before_the_dialog"
        status: pass
      - kind: integration
        ref: "bins/client/src/app.rs#a_session_id_is_untouched_by_escape"
        status: pass
    human_judgment: false
  - id: D6
    description: "docs/decisions.md records that Escape has one job and that egui::Modal adoption is deferred"
    verification:
      - kind: manual_procedural
        ref: "docs/decisions.md#2026-11-17 — Escape has one job"
        status: pass
    human_judgment: true
    rationale: "A prose decision record is not assertable by a test; a human confirms the entry names the choice and the deferred migration."

# Metrics
duration: 5min
completed: 2026-11-17
status: complete
---

# Phase 2 Plan 2: Routes, breadcrumb and Escape Summary

**Five real `Screen` route bodies behind one router, a breadcrumb that is the only back path, and an Esc key that consumes itself and dismisses exactly one overlay — with the session, its stream and the composer draft surviving every move.**

## Performance

- **Duration:** 5 min
- **Started:** 2026-11-17T15:42:41Z
- **Completed:** 2026-11-17T15:47:49Z
- **Tasks:** 3
- **Files modified:** 5

## Accomplishments

- `central()` now has five arms — `Projects`, `Session`, `Settings`, `AgentChat`, `FirstRun` — all inside the single `ui.push_id(screen, …)` route salt. The transitional fallback that decided the body from "is a session selected?" is gone: the route decides (D-24, D-26).
- `projects_route` keeps today's project-overview-or-welcome body; `session_route` draws the session or the fact that none is open; `agent_chat_route` and `first_run_route` are title-only bodies their phases will fill in.
- Reachability is real, not a fixture: the sidebar's `SelectProject`/`SelectSession` arms navigate, and the command palette gains `Agent chat` and `First run` rows that call `Router::go`. The Phone tab bar still only chooses a tab and never assigns `Screen`.
- `Router::crumb_target(index, crumb_count, has_session)` is the pure D-25 rule — last crumb opens nothing, the crumb before a full-screen destination is the session, everything else is the project level — table-tested over all four shell paths.
- `ClientApp::crumb_labels()` builds the path and drops empty scopes, so a bar with nothing selected reads `smutje / Settings`, never `smutje / no project / Settings`; the `Crumb` action navigates instead of merely opening the sidebar.
- `handle_shortcuts` reads Escape with `input_mut/consume_key`, so a focused widget no longer also reacts; it closes the palette first, then the single `Dialog`, and touches nothing else (D-27).
- `top_bar`'s fixed-arity `crumbs([Option<&str>; 3])` helper and its two tests are retired; `crumb_labels` owns the flattening and `the_crumb_path_omits_empty_scopes` asserts the rule.

## Task Commits

1. **Task 1: Four route bodies and one dispatch** — `db2a982` (feat)
2. **Task 2: The breadcrumb navigates** — `fcc7e01` (feat)
3. **Task 3: Esc dismisses the modal and never navigates** — `d400f35` (fix)

**Plan metadata:** committed separately with this summary.

## Files Created/Modified

- `bins/client/src/ui_main.rs` — five route bodies, sidebar navigation, palette rows and dispatch, `crumb_labels`, the crumb action, five route/palette tests and the crumb-path test.
- `bins/client/src/router.rs` — `Router::crumb_target` plus `clicking_a_crumb_returns_to_that_destination`.
- `bins/client/src/ui/top_bar.rs` — the fixed-arity `crumbs` helper and its two tests deleted; the bar is unchanged because `TopBar::new` already takes a slice.
- `bins/client/src/app.rs` — the Escape branch consumes the key and carries the D-27 doc comment; three Esc tests.
- `docs/decisions.md` — the dated "Escape has one job" entry.

## Decisions Made

- The Projects route ignores `selected_session`; a selected session is a sidebar selection, not a destination (D-24). `session_view` is only reached through `Screen::Session`.
- `select_session` and `select_project` do **not** navigate by themselves: they are also the restore and cache-switch paths, and D-24 keeps state ownership out of navigation. The sidebar arm — the user path — does the `Router::go`.
- `AgentChat` and `FirstRun` ships as title-only bodies, entered from palette rows. Inventing controls would be a lying affordance; a palette row whose destination paints its own name is an honest one.
- In `selecting_a_session_opens_the_session_screen`, the Projects half clears `selected_project` first because `select_project` early-returns on an already-selected project. The test still drives the same call a click drives.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Clippy rejected the crumb table's inferred type**
- **Found during:** Task 2
- **Issue:** `let cases: &[(Screen, usize, bool, &[(usize, Option<Screen>)])]` tripped `clippy::type_complexity` under `-D warnings`, the task's own gate.
- **Fix:** Factored the two nested shapes into local `type Expectation` / `type CrumbCase` aliases inside the test; behaviour and table are unchanged.
- **Files modified:** `bins/client/src/router.rs`
- **Verification:** `mbx clippy --workspace --all-targets -- -D warnings` green; `clicking_a_crumb_returns_to_that_destination` passes.
- **Committed in:** `fcc7e01` (Task 2 commit)

**2. [Rule 3 - Blocking] The plan's harness call signature differs from the shipped one**
- **Found during:** Task 1
- **Issue:** The plan wrote `test_harness::render(&fixtures::empty(), …)`; plan 01 shipped it as the associated function `Harness::render(fixtures, screen, size, theme)`, and the state-survival test needs one `Harness` reused across three renders rather than a fresh one per capture.
- **Fix:** The route test calls `Harness::render(...)`; the round-trip test builds one `Harness::new(...)` and calls `settle` three times around `router.go`, which is the only way to observe state surviving between routes.
- **Files modified:** `bins/client/src/ui_main.rs`
- **Verification:** `mbx test -p smutje-client` — 126 passed.
- **Committed in:** `db2a982` (Task 1 commit)

**3. [Rule 2 - Missing Critical] `every_route_replaces_the_frame` also proves the palette entry points navigate**
- **Found during:** Task 1
- **Issue:** The plan's four tests prove the rows exist and the route bodies draw, but nothing asserted that `run_palette` actually moves the destination for the two new kinds — a row that lists but does not navigate would pass the letter of the task while failing FOUND-01.
- **Fix:** Added `the_palette_navigates_to_its_screen`, which drives `run_palette` for `AgentChat`, `FirstRun` and `Settings` and asserts both the destination and `Dialog::None`.
- **Files modified:** `bins/client/src/ui_main.rs`
- **Verification:** the test passes and is counted in the 126.
- **Committed in:** `db2a982` (Task 1 commit)

---

**Total deviations:** 3 auto-fixed (1 bug, 1 blocking, 1 missing critical).
**Impact on plan:** No scope creep. The aliases are a lint requirement, the harness calls follow the shipped seam, and the extra test closes the one gap between "the palette lists the row" and "the row goes there".

## Issues Encountered

- `mbx deny check` cannot run here: `cargo-deny` is not installed (`no such command: deny`), the same environment limitation plan 01 recorded. The plan adds no dependency, so the licence gate has nothing new to check.
- The wasm32 client build emits the pre-existing `Api::patch_json` dead-code warning recorded in Phase 1's deferred items. No new warning joined it.
- `mbx test --workspace` was green in full.

## User Setup Required

None — no external service configuration required.

## Known Stubs

None. `AgentChat` and `FirstRun` are deliberately title-only route bodies whose content is Phase 5's and Phase 7's (D-26 lands the route now); the SUMMARY's coverage records them as reachable destinations, not placeholder UI. `Agent chat`/`First run` paint their own name and invite no interaction they cannot honour.

## Threat Flags

None. No network, auth, file-access or schema surface changed; the tests and the harness are `#[cfg(test)]`.

## Next Phase Readiness

- All five destinations exist, so plan 03 can derive the panel mount from `LayoutClass` and retire the remaining 640/720 width thresholds without touching route dispatch.
- `crumb_target` is the single rule any later route adds a crumb to; `crumb_labels` is the single place a path grows a scope.
- Escape has one owner; a later modal surface (Phase 4's permission prompt) can replace the `Dialog` slot without changing the key contract.
- `smutje-client` test count: 118 → **126** net +8 (10 added: 5 route/palette, 1 crumb path, 1 crumb rule, 3 Esc; 2 retired `top_bar` helper tests).

---
*Phase: 02-routing-layout-class-and-frame-test-harness*
*Completed: 2026-11-17*

## Self-Check: PASSED

- All five modified/created files exist on disk.
- All three task commits (`db2a982`, `fcc7e01`, `d400f35`) are ancestors of HEAD.
- `mbx test -p smutje-client`: 126 passed, 0 failed.
- `mbx test --workspace`: green across every suite.
- `mbx clippy --workspace --all-targets -- -D warnings`: green.
- `mbx build -p smutje-client --target wasm32-unknown-unknown`: succeeds (only the pre-existing `Api::patch_json` warning).
