---
phase: 04-session-interaction-and-shell
plan: 10
subsystem: ui
tags: [egui, router, navigation, frame-tests, uat-gap-closure]

# Dependency graph
requires:
  - phase: 02-routing-and-harness
    provides: "the five-route `Screen`, `Router::go` as the only writer of the route, and the headless frame harness with AccessKit label lookup and synthetic clicks"
  - phase: 03-transcript
    provides: "the session route body and the project overview's CONVERSATIONS card that carries the Open control"
provides:
  - "`ClientApp::select_session` writes `Screen::Session` before its already-selected guard, so every session affordance navigates from one place"
  - "the palette's `Project` arm routes to `Screen::Projects` at its call site"
  - "two frame tests that click and dispatch the real controls: `the_conversation_open_button_opens_the_session` and `opening_a_session_from_the_palette_navigates`"
affects: [04-11, 04-12, 04-13, 04-14, session-view, agent-chat]

# Tech tracking
tech-stack:
  added: []
  patterns:
  - "Route inside the method that owns the state change when several call sites share it; keep a per-call-site route only where the method's own early return would swallow it"
  - "A frame test drives the real control (click / palette dispatch) and asserts `Router::screen`; it never performs the half it is testing"

key-files:
  created: []
  modified:
  - bins/client/src/app.rs
  - bins/client/src/ui_main.rs

key-decisions:
  - "`select_session` writes the route as its first statement, before the already-selected early return — a route after the guard would keep UAT test 12's repro (Open on an already-selected session) dead"
  - "The palette's Project arm routes at the call site rather than inside `select_project`: `select_project` is also the reconcile path, and moving its route would change which screen a fresh start opens"
  - "A startup restore that selects the last session now lands on the session screen instead of the project screen — accepted, and recorded for `04-14-PLAN.md` task 1"

requirements-completed: [FOUND-01]

# Metrics
duration: 2min
completed: 2026-11-20
---

# Phase 4 Plan 10: Open a conversation from the project screen Summary

**Clicking Open on a conversation row now shows the session screen — including the reported already-selected repro — because `select_session` owns the route again, and the palette's project row gained the same missing half**

## Performance

- **Duration:** 2 min
- **Started:** 2026-11-20T17:26:11Z
- **Completed:** 2026-11-20T17:28:07Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments

- `select_session` writes `self.router.go(Screen::Session)` as its first executable statement, ahead of the already-selected guard. One writer now serves all five session affordances: the CONVERSATIONS card's Open button (`ui_main.rs:1049-1058`), the sidebar row (already complete), session creation (`:1224`), startup restore (`:1262`) and the palette's "Open session · …" row (`:1627`).
- UAT test 12's exact repro is fixed, not just described: routing back to Projects keeps `selected_session` (D-24), so pressing Open again used to change no field at all. It now routes, and a frame test reproduces that click sequence.
- The palette's `Project` arm gained `self.router.go(Screen::Projects)`, the project-shaped twin of the same omission; `select_project` itself is untouched because it is also the reconcile path.
- Two frame tests drive the real controls and pin the behaviour: cold selection, the already-selected repro, and both palette rows.

## Task Commits

Each task was committed atomically:

1. **Task 1: The two failing tests — click the real Open control, and drive the palette rows** - `1248948` (test)
2. **Task 2: Route inside `select_session`, and route the palette's project arm** - `2380985` (fix)

**Plan metadata:** committed with this SUMMARY (docs: complete plan)

## Red-state evidence

Both tests were run against the unfixed tree and failed at a **route** assertion, not at a missing control:

| Test | Failure | Message | Left / right |
|------|---------|---------|--------------|
| `the_conversation_open_button_opens_the_session` | `ui_main.rs:2107` | `Open must open the session screen` | `Projects` / `Session` |
| `opening_a_session_from_the_palette_navigates` | `ui_main.rs:2147` | `the palette's session row must open the session screen` | `Projects` / `Session` |

The project-arm half was isolated separately: after routing `select_session` but before the palette arm's route, the same test advanced past the session assertion and failed at

```
ui_main.rs:2157  assertion `left == right` failed: the palette's project row must open the project screen
  left: Session
 right: Projects
```

so both halves of that test are load-bearing rather than shadowed by the first.

## Files Created/Modified

- `bins/client/src/app.rs` — imports `router::{Router, Screen}`; `select_session`'s doc comment now states why the route precedes the guard and why the sidebar's own `router.go` beside it is harmless; the route call is the method's first statement.
- `bins/client/src/ui_main.rs` — added `the_conversation_open_button_opens_the_session` (settle → `label_center("Open")` → `click`, then `router.go(Screen::Projects)` → settle → `label_center("Open")` → `click`) and `opening_a_session_from_the_palette_navigates` (both palette arms through `run_palette`); the palette's `Project` arm now calls `self.router.go(Screen::Projects)` after `select_project`.

## Decisions Made

- **Route before the guard.** The route is written inside `select_session` and before its early return. The plan named both traps — after the guard leaves the reported repro dead; at one call site leaves the other four silently dead. Placing it first fixes all four incomplete call sites with no edit to any of them, matching the shipped precedent in `open_settings`.
- **The palette's project row routes at the dispatch, not inside `select_project`.** `select_project` early-returns on the already-selected project and is also the reconcile path, so moving its route would change which screen a fresh start opens.
- **Accepted consequence: startup restore lands on the session screen.** A restart that restores the last session now shows that session rather than its project. No `router` is persisted, so nothing contradicts it; `04-14-PLAN.md` task 1 records the decision entry.

## Deviations from Plan

None — plan executed exactly as written. No auto-fixes were needed, no blocking issue was found, and no pre-existing client test asserted a screen that the new route moved.

## Issues Encountered

None. `mbx fmt -p smutje-client` made no changes; `mbx clippy -p smutje-client --all-targets -- -D warnings` was clean on the first run, so the new `Screen` import is used and no binding is redundant.

## Verification

| Command | Result |
|---------|--------|
| `mbx test -p smutje-client ui_main::tests::the_conversation_open_button_opens_the_session` | red before task 2 (`Open must open the session screen`, route `Projects`), **1 passed** after |
| `mbx test -p smutje-client ui_main::tests::opening_a_session_from_the_palette_navigates` | red before task 2 (`the palette's session row must open the session screen`), **1 passed** after |
| `mbx test -p smutje-client ui_main::tests::` | **19 passed**, 0 failed, 301 filtered out |
| `mbx test -p smutje-client` | **319 passed**, 0 failed, 1 ignored |
| `mbx clippy -p smutje-client --all-targets -- -D warnings` | clean, no warnings |
| `mbx fmt -p smutje-client` | no changes (scope-limited to avoid the parallel executor's files; the full `mbx fmt --all` gate belongs to plan 04-14) |

No pre-existing client test regressed: `selecting_a_session_opens_the_session_screen`, `a_crumb_stays_clickable_at_compact_width`, `every_route_replaces_the_frame`, `the_session_route_keeps_the_stream_alive` and the cache/restore tests all pass, and none of them asserts a screen that the moved route contradicts.

## User Setup Required

None — no external service configuration required.

## Next Phase Readiness

- UAT test 12's gap is closed in code and pinned by tests; the manual re-run of test 12 belongs to the phase's UAT pass.
- The other reported blocker (UAT test 13, first message queued forever) is plan 04-11/04-12's scope, untouched here.
- `04-14` still owes the decision entry about the startup-restore screen change and the full workspace gate.

---
*Phase: 04-session-interaction-and-shell*
*Completed: 2026-11-20*

## Self-Check: PASSED

- `bins/client/src/app.rs` — FOUND (task 2 commit `2380985`)
- `bins/client/src/ui_main.rs` — FOUND (task 1 `1248948`, task 2 `2380985`)
- `.planning/phases/04-session-interaction-and-shell/04-10-SUMMARY.md` — FOUND
- commit `1248948` — FOUND
- commit `2380985` — FOUND
- `mbx test -p smutje-client` — 319 passed, 0 failed, 1 ignored
- `mbx clippy -p smutje-client --all-targets -- -D warnings` — clean
