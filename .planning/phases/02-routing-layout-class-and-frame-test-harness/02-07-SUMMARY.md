---
phase: 02-routing-layout-class-and-frame-test-harness
plan: 07
subsystem: testing
tags: [egui, frame-test, found-10, d-35, d-36, fixtures, screen-matrix]

# Dependency graph
requires:
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "the frame harness, Fixture type and four FOUND-10 sizes (plan 01); the five routes and LayoutClass (plans 02–03); route bodies that draw (plans 03–04)"
provides:
  - "five named fixtures: empty, mid_stream, permission_pending, settings, projects"
  - "the 40-case matrix: five screens × four sizes × two themes, each with a route-specific signature"
  - "the shell-floor guard: every content route must beat the title-only AgentChat count plus two"
  - "the_matrix_covers_every_screen, which fails if a route leaves CASES"
  - "report_screen_text_counts, the opt-in measurement pass, and its 40 recorded counts"
affects: [02-08, 02-09, 02-10, 03, 04, 05, 06, 07, 08, 09]

# Actuals (#2632) — chars/4 over the realized diff (18,044 chars / 4).
actuals:
  tokens: 4511
  tasks: 3
  commits: 3
  plan_head_before: e97540e490ba30f1624daa4fa6b5967420819599
  plan_head_after: 7128538d49eae74e6e57b3d38d831c12ddf97d47

tech-stack:
  added: []
  patterns:
    - "The floor is measured, not guessed: the title-only AgentChat frame's text count is the shell's contribution at that size and theme"
    - "A matrix case is a struct literal naming its fixture function, its screen and its route-only signature strings"
    - "Title-only routes are exempt from the floor they help define but keep a route-specific signature and the non-zero-shape check"
    - "Counts are recorded in a doc comment and never become assertions; the derived rule is what fails a blank screen"
    - "The report test is #[ignore]d, so humans opt in and neither gate tier pays for it"

key-files:
  created:
    - bins/client/src/ui/screen_tests.rs
  modified:
    - bins/client/src/ui/fixtures.rs
    - bins/client/src/ui/mod.rs

key-decisions:
  - "FirstRun is exempt from the floor-plus-two minimum alongside AgentChat: `first_run_route` is a single section label until Phase 7, and it measures exactly the AgentChat floor at every size"
  - "The empty-session state's minimum is floor minus one, because the title-only route paints both a crumb and a body while the session route paints two body strings and no title crumb; a blank route still falls to the bare shell and fails"
  - "The fixture's tool call is a `read` of crates/sync/src/push.rs and its FileDiff carries a real one-hunk patch, so the diff rows the session paints are parsed rows rather than placeholder text"
  - "mid_stream and permission_pending reuse seed_projects' session id and title, so a failing case's session title means the same string in every state"

patterns-established:
  - "Screen matrix: one const array of Case structs, one loop over sizes × themes, a per-case minimum derived from the title-only frame"
  - "Failure messages carry fixture, screen, width×height, resolved class and theme, in that order"
  - "A matrix self-check (`the_matrix_covers_every_screen`) counts each Screen variant and rejects an empty signature list"

requirements-completed: [FOUND-10]

# Coverage metadata (#1602).
coverage:
  - id: D1
    description: "Five named fixtures build authed shells from plain protocol data, and the two running states carry a selected session with messages"
    requirement: FOUND-10
    verification:
      - kind: unit
        ref: "bins/client/src/ui/fixtures.rs#every_fixture_is_authed"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/fixtures.rs#the_running_fixtures_have_a_session"
        status: pass
    human_judgment: false
  - id: D2
    description: "All five destinations render at 1440×900, 1280×720, 900×900 and 390×844 in both themes, each case requiring strings only its route paints"
    requirement: FOUND-10
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/screen_tests.rs#every_screen_draws_at_every_size_in_both_themes"
        status: pass
    human_judgment: false
  - id: D3
    description: "Every content route's minimum is the title-only AgentChat count at the same size plus two, so shared chrome alone cannot satisfy it; the class named in each failure comes from LayoutClass::from_width"
    requirement: FOUND-10
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/screen_tests.rs#every_screen_draws_at_every_size_in_both_themes"
        status: pass
    human_judgment: false
  - id: D4
    description: "A screen removed from CASES, or a case with no signature, fails the matrix self-check"
    requirement: FOUND-10
    verification:
      - kind: unit
        ref: "bins/client/src/ui/screen_tests.rs#the_matrix_covers_every_screen"
        status: pass
    human_judgment: false
  - id: D5
    description: "The empty, mid-stream and permission-pending session states all render at desktop width, each with its own visible signature"
    requirement: FOUND-10
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/screen_tests.rs#the_running_session_states_all_draw"
        status: pass
    human_judgment: false
  - id: D6
    description: "The forty measured counts are reported by an opt-in test and recorded above floor(); 900×900 reports Desktop in every line and the phone column is not dominated by the tab bar"
    requirement: FOUND-10
    verification:
      - kind: manual_procedural
        ref: "cargo test -p smutje-client -- --ignored --nocapture report_screen_text_counts (40 lines; counts recorded in screen_tests.rs)"
        status: pass
    human_judgment: false

# Metrics
duration: 5min
completed: 2026-11-17
status: complete
---

# Phase 2 Plan 7: The 40-case screen matrix Summary

**Forty rendered cases prove all five destinations draw at FOUND-10's four sizes in both themes, with each content route forced past a measured shell floor and every case naming its fixture, size, class and theme.**

## Performance

- **Duration:** 5 min
- **Started:** 2026-11-17T16:26:29Z
- **Completed:** 2026-11-17T16:32:02Z
- **Tasks:** 3
- **Files modified:** 3 (1 created, 2 modified)

## Accomplishments

- `fixtures::mid_stream` and `fixtures::permission_pending` join `empty`, `settings` and `projects`: a user message, a reply with a `read` tool call, and a real one-hunk `FileDiff`, then one unanswered prompt with a waiting session. Both reuse the projects fixture's session id and title.
- `ui/screen_tests.rs` runs the 40-case matrix (5 screens × 4 sizes × 2 themes). Each case names its fixture, size, resolved `LayoutClass` and theme, and requires strings only that route paints — `NO PROJECT SELECTED`, a message body plus the session title, `Account & devices`, `AGENT CHAT`, `FIRST RUN`.
- Every content route must beat the title-only AgentChat frame's distinct-text count by two, measured once per size and theme, so the shared shell's chrome can never satisfy the minimum.
- `the_matrix_covers_every_screen` counts each `Screen` variant and rejects an empty signature list; `report_screen_text_counts` is `#[ignore]`d and prints a count per case without asserting.
- The forty measured counts are recorded above `floor()`. Five counts at 1440×900 dark: **Projects 35, Session 53, Settings 48, AgentChat 33, FirstRun 33**.

## Task Commits

Each task was committed atomically:

1. **Task 1: Five fixtures and a running session** — `59e9c83` (feat)
2. **Task 2: The 40-case matrix** — `820ed63` (feat)
3. **Task 3: Pin the minima and report the delta** — `7128538` (test)

**Plan metadata:** committed separately after this file (docs).

## Files Created/Modified

- `bins/client/src/ui/screen_tests.rs` — `Case`, `CASES`, `floor`, `is_title_only`, the 40-case matrix, the coverage self-check, the running-state test and the opt-in report; 40 counted lines above `floor`.
- `bins/client/src/ui/fixtures.rs` — `SAMPLE_PATCH_TEXT`, `mid_stream`, `permission_pending`, and the two fixture unit tests.
- `bins/client/src/ui/mod.rs` — declares `#[cfg(test)] pub(crate) mod screen_tests;` beside `test_harness`.

## Decisions Made

- **Both title-only routes are exempt from the floor-plus-two rule.** `AgentChat` and `FirstRun` each paint one section label until Phases 5 and 7; their route signature and the non-zero-shape check are the guard. Every route with content keeps `floor + 2`.
- **The empty-session state's minimum is `floor - 1`.** The title-only frame paints a crumb (`Agent chat`) *and* a body (`AGENT CHAT`); the session route paints two body strings (`SESSION`, `No session is open.`) and no title crumb, measuring 32 against a floor of 33. `mid_stream` and `permission_pending` keep `floor + 2` (53 and 59 measured).
- **The counts are a record, not assertions.** The derived rule survives a label change; a hard-coded count would not.
- **The fixture's diff is a real parsed patch**, so the session's diff rows are `ui::diff` rows rather than an unparseable placeholder.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] `FirstRun` is also title-only, so `floor + 2` could never pass for it**
- **Found during:** Task 2 (first run of the matrix)
- **Issue:** The plan exempted only `AgentChat` from the plus-two minimum, but `ui_main.rs::first_run_route` is a single section label until Phase 7. `FirstRun` measured exactly the AgentChat floor (33 texts at 1440×900), so the matrix failed with `empty FirstRun 1440×900 Desktop Dark: the frame drew 33 distinct texts, expected at least 35`.
- **Fix:** Added `is_title_only(screen)`, covering `AgentChat` and `FirstRun`; both cases keep a route-specific signature and the non-zero-shape assertion, while every content route still requires `floor + 2`. The module doc and the function doc state the exemption and why.
- **Files modified:** `bins/client/src/ui/screen_tests.rs`
- **Verification:** the 40-case matrix passes; the recorded counts show `FirstRun` at the floor at every size and theme. No route content was invented outside its owning phase.
- **Committed in:** `820ed63`

**2. [Rule 1 - Bug] The empty-session state cannot clear `floor + 2`**
- **Found during:** Task 2 (first run of `the_running_session_states_all_draw`)
- **Issue:** The plan set every running-state minimum to `floor_mid + 2` (35 at 1440×900 dark). The empty `Screen::Session` frame draws 32: `SESSION` and `No session is open.` replace the title-only route's crumb-plus-body rather than adding two over it. The arithmetic assumed the session route also paints its crumb, which it does not (`crumb_labels` gives `Screen::Session` no title).
- **Fix:** the empty state uses `floor - 1` (32); `mid_stream` and `permission_pending` keep `floor + 2` (53 and 59 measured). A session route that stopped drawing falls to the bare shell (30) and still fails.
- **Files modified:** `bins/client/src/ui/screen_tests.rs`
- **Verification:** `the_running_session_states_all_draw` passes; the per-state counts are in the test's doc comment and in `floor`'s recorded table.
- **Committed in:** `820ed63`

---

**Total deviations:** 2 auto-fixed (2 bugs)
**Impact on plan:** No scope creep and no route content added. Both fixes correct the plan's arithmetic for routes that are deliberately body-less in this phase; every screen that has content still must beat the measured shell floor by two.

## Issues Encountered

None. The wasm32 client build emits one pre-existing `dead_code` warning for the native-only `Api::patch_json` helper; it predates this plan and does not fail the build.

## User Setup Required

None - no external service configuration required.

## Verification

Ran the plan-level gate after the last task:

- `mbx fmt --all` — clean, no changes.
- `mbx clippy --workspace --all-targets -- -D warnings` — exit 0.
- `mbx test -p smutje-client` — **155 passed, 0 failed, 1 ignored**.
- `mbx test -p smutje-client -- --ignored --nocapture report_screen_text_counts` — 40 lines, five screens at every size and theme.
- `mbx test --workspace` — exit 0, **547 passed**, no `FAILED` line.
- `mbx build -p smutje-client --target wasm32-unknown-unknown` — exit 0 (one pre-existing warning).

### Measured deltas

- **Test count:** 155 passing + 1 ignored (156 collected) against Phase 1's 106 → **+49 passing tests**, or +50 including the ignored report test. This plan adds four test functions (two fixture checks, the matrix, the coverage check, the running states) and one ignored report.
- **Matrix runtime:** **~7.5 s** for `every_screen_draws_at_every_size_in_both_themes` measured alone (48 renders × 3 passes: 40 cases plus 8 floor frames); the whole client suite finishes in ~7.9 s. The research estimate was 1–4 s, so the matrix costs roughly twice the top of that estimate; it is still well inside the ≤ 120 s task feedback target.
- **Five counts at 1440×900 dark:** Projects 35, Session 53, Settings 48, AgentChat 33, FirstRun 33.
- **Phone column (390×844):** AgentChat 15, Projects 18, Settings 23, Session 33 — every screen with content is at least three texts above the title-only route, so the tab bar does not dominate any of them and no signature needed strengthening.
- **900×900:** reports **Desktop** in all eight lines (five screens × two themes); the report test asserts the class against `LayoutClass::from_width`, so a misread width fails the measurement pass itself.

## Next Phase Readiness

- FOUND-10's acceptance gate is executable: any route that stops drawing fails at one of 40 cases, and a route dropped from the matrix fails the coverage check.
- `screen_tests.rs` is the seam later phases reuse: plan 03's Compact sizes and plan 10's tall-gallery sweep can add cases without changing the harness.
- The report test is opt-in, so neither the per-task nor the per-wave gate pays for its eight extra floor frames.
- Manual items remain end-of-phase: the 700–900 px reflow read and the gallery's visual weight (02-VALIDATION.md).

---
*Phase: 02-routing-layout-class-and-frame-test-harness*
*Completed: 2026-11-17*

## Self-Check: PASSED

- `bins/client/src/ui/screen_tests.rs`, `bins/client/src/ui/fixtures.rs` and `bins/client/src/ui/mod.rs` exist on disk.
- Commits `59e9c83`, `820ed63` and `7128538` are ancestors of HEAD.
- Every file created or modified by this plan was re-read after its commit; the 40 recorded count lines sit above `floor`.
- All three task verify commands, the four plan-level gate commands and the wasm32 client build pass with exit 0.

