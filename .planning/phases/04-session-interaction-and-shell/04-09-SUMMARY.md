---
phase: 04-session-interaction-and-shell
plan: 09
subsystem: ui
tags: [egui, frame-tests, accesskit, session-states, decisions-log, phase-gate]

# Dependency graph
requires:
  - phase: 04-session-interaction-and-shell
    provides: "the settled permission card (01), the queue (04), one-shot focus (05), panel geometry and bottom tabs (07), the phone touch floor (08), and every fixture this matrix names"
provides:
  - "the seven-state × two-theme × two-size session acceptance table"
  - "nine appended decision entries covering the phase's judgement calls, including the one requirement the milestone cannot fully satisfy"
  - "the validation sign-off: the real manual-only list for Phase 4"
  - "a recorded phase-gate result"
affects: [05-agent-chat, 06-editor, 07-first-run, phase-verification]

actuals:
  tokens: 9768
  tasks: 3
  commits: 3

tech-stack:
  added: []
  patterns:
    - "one loop over sizes × themes × states, with the case name built from all three so a failure names the exact cell"
    - "derived minimums from a title-only frame; measured counts kept as a doc record, never asserted"
    - "a per-state `absent` list, so a positive and its negative are asserted in the same iteration"

key-files:
  created: []
  modified:
    - bins/client/src/ui/screen_tests.rs
    - docs/decisions.md
    - .planning/phases/04-session-interaction-and-shell/04-VALIDATION.md

key-decisions:
  - "The session matrix is one 7×2×2 loop over (empty, mid_stream, permission_pending, permission_resolved, queued_message, compacted, orphan_result) × {1440×900, 390×844} × {Dark, Light}; each case names a string only it paints and a minimum derived from the title-only AgentChat frame (empty keeps floor−1 because the session route paints no title crumb)."
  - "The plan's mid_stream signature ('Add retries to the push path.') is the opening turn, which the pinned-bottom transcript culls at 390×844; the case signs on the newest visible output instead."
  - "The compaction marker sits between two messages and is therefore above the window a 390×844 transcript opens on; only that phone case scrolls toward the top first, leaving the desktop ordering assertion untouched."
  - "The settled permission case asserts criterion 1's negative in the same iteration as its positive: no 'waiting' copy once answered."
  - "docs/decisions.md gained nine entries rather than being rewritten; nothing above them was edited, and entry 1 records the decider absence as the milestone's one honest shortfall."
  - "The validation sign-off records the gate as it actually ran: five of six commands pass, and `mbx deny check` is unavailable in this environment."

patterns-established:
  - "An absent-list beside a signature list: the matrix proves a state draws *and* that a known lie stays deleted."
  - "A measured-count block in a test's doc comment, marked as a record, so the derived rule stays the assertion."

requirements-completed: [SESSION-04, SESSION-05, SESSION-08, SESSION-09]

coverage:
  - id: D1
    description: "Every session state this phase introduced or carried draws at 1440×900 and 390×844, in both themes, each with a signature only that state paints"
    requirement: SESSION-09
    verification:
      - kind: unit
        ref: "bins/client/src/ui/screen_tests.rs#the_session_states_draw_at_desktop_and_phone_width (28 cases)"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/screen_tests.rs#the_table_covers_every_session_state"
        status: pass
      - kind: unit
        ref: "mbx test -p smutje-client ui::screen_tests:: (22 passed, 1 ignored)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Nine entries appended to docs/decisions.md, each naming its code and at least one test, including the criterion-1 decider conflict and the two design deviations (no Debug tab, phone chrome heights)"
    verification:
      - kind: other
        ref: "git diff --numstat docs/decisions.md (258 insertions, 0 deletions)"
        status: pass
      - kind: other
        ref: "grep -c '^## 2026-11-18' docs/decisions.md (5 → 14)"
        status: pass
    human_judgment: true
    rationale: "Automation can prove nine entries were appended with no line deleted and that each names a test; whether the record covers every judgement call of the phase is an editorial judgement the verifier must make."
  - id: D3
    description: "04-VALIDATION.md carries the real manual-only list and a sign-off that matches what is true, with no requirement proved only by a manual row"
    verification:
      - kind: other
        ref: "grep -c '^- \\[' 04-VALIDATION.md (12) == grep -c '^- \\[x\\]' (12)"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/screen_tests.rs#the_session_states_draw_at_desktop_and_phone_width (the automated neighbour of every manual row)"
        status: pass
    human_judgment: true
    rationale: "The manual rows exist precisely because judgement, platform IME behaviour, a second device and visual composition cannot be asserted headlessly; whether the list is complete is the verifier's call."
  - id: D4
    description: "The phase gate is green: fmt, workspace clippy at -D warnings, the workspace tests, both wasm32 builds, and mbx deny check"
    verification:
      - kind: other
        ref: "mbx fmt --all"
        status: pass
      - kind: other
        ref: "mbx clippy --workspace --all-targets -- -D warnings"
        status: pass
      - kind: other
        ref: "mbx test --workspace (314 client tests passed, 1 ignored; every crate's suite green)"
        status: pass
      - kind: other
        ref: "mbx build -p smutje-client --target wasm32-unknown-unknown"
        status: pass
      - kind: other
        ref: "mbx build -p smutje-protocol --target wasm32-unknown-unknown"
        status: pass
      - kind: other
        ref: "mbx deny check (cargo-deny is not installed in this environment)"
        status: unknown
    human_judgment: false

duration: 15 min
completed: 2026-11-18
status: complete
plan_head_before: b6fc8435848677d5edab4f755adbdd1e3aea9d11
plan_head_after: a892689c4a815e112bee545d776ed7cc6872f242
---

# Phase 4 Plan 09: The session matrix, the decisions record and the gate Summary

**A 28-case session table that proves all seven states draw at 1440×900 and 390×844 in both themes, nine decisions appended with the decider conflict named, and a gate that is green everywhere the environment allows it to run.**

## Performance

- **Duration:** 15 min
- **Started:** 2026-11-18T21:29:00Z
- **Completed:** 2026-11-18T21:44:00Z
- **Tasks:** 3
- **Files modified:** 3

## Accomplishments

- Replaced the desktop-only running-session loop with one 7 × 2 × 2 table. Every
  case names the exact cell (`fixture Session 390×844 Phone Light`) and a string
  only that state paints; the settled permission case also asserts the absence
  of the old "waiting" copy, which is criterion 1's negative half.
- Added `the_table_covers_every_session_state`, so deleting a state from the
  table fails by name rather than shrinking a loop silently.
- Appended nine entries to `docs/decisions.md` — 258 lines, nothing deleted —
  covering the phase's judgement calls, with entry 1 recording the one
  requirement sentence this milestone cannot fully satisfy
  (`bins/server/src/routes/permissions.rs` drops the `AuthContext`, so no decider
  is ever on the wire) and where a later milestone restores it.
- Closed the phase gate: fmt, workspace clippy at `-D warnings`, the whole
  workspace's tests (314 client tests green, 1 ignored) and both wasm32 builds.
  Signed off `04-VALIDATION.md` with the real manual list.

## Task Commits

Each task was committed atomically:

1. **Task 1: The session state table — seven states, two themes, two sizes** - `8529a40` (test)
2. **Task 2: The phase's decisions, appended once** - `a0c1fae` (docs)
3. **Task 3: The phase gate and the validation sign-off** - `a892689` (docs)

**Plan metadata:** see the SUMMARY commit that carries this file

## Files Created/Modified

- `bins/client/src/ui/screen_tests.rs` — the `SessionState` table, the 28-case
  matrix, the coverage guard and the scroll helper the compaction case needs.
- `docs/decisions.md` — nine appended entries; no existing line touched.
- `.planning/phases/04-session-interaction-and-shell/04-VALIDATION.md` — frontmatter
  flags, twelve ticked boxes, the real manual-only list, the gate result.

## Measurements Recorded (not asserted)

The title-only floor is 34 at 1440×900 and 15 at 390×844. Measured distinct-text
counts, now in the matrix test's doc comment:

| state | 1440×900 Dark/Light | 390×844 Dark/Light |
|---|---|---|
| empty | 33 / 33 | 14 / 14 |
| mid_stream | 61 / 61 | 37 / 37 |
| permission_pending | 65 / 65 | 35 / 35 |
| permission_resolved | 64 / 64 | 34 / 34 |
| queued_message | 62 / 62 | 37 / 37 |
| compacted | 65 / 65 | 39 / 39 |
| orphan_result | 65 / 65 | 35 / 35 |

## Decisions Made

- The matrix keeps the derived `floor ± n` rule; the numbers above are a record
  in the doc comment so a label change moves the floor instead of failing a
  hardcoded count.
- `permission_resolved` carries both halves of criterion 1 in one iteration: the
  named decider and the honest absence, plus the `"waiting"` negative.
- The decisions log is append-only; the nine entries cross-reference the
  per-plan entries above them rather than contradicting or renumbering them.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] The plan's `mid_stream` signature is culled at phone width**
- **Found during:** Task 1 (the session state table)
- **Issue:** The plan specified `"Add retries to the push path."` — the opening
  user turn. The transcript opens pinned to the bottom (SESSION-07), and at
  390×844 that row has scrolled out, so the assertion failed with the signature
  absent and the frame otherwise correct.
- **Fix:** Signed the case on the newest visible output instead
  (`"Plan: retry thrice, then fail."`), which is the row a state that stopped
  drawing would actually lose. Documented inline.
- **Files modified:** `bins/client/src/ui/screen_tests.rs`
- **Verification:** `mbx test -p smutje-client ui::screen_tests::the_session_states`
  passes all 28 cases.
- **Committed in:** `8529a40` (Task 1)

**2. [Rule 1 - Bug] The compaction marker is above the pinned-bottom phone window**
- **Found during:** Task 1 (the session state table)
- **Issue:** The plan asserted every signature sits in the visible region at the
  short viewport. `compacted`'s marker must sit *between* the user message and
  the agent's reply (a Phase-3 assertion,
  `the_compaction_marker_sits_between_the_messages_it_precedes`), and at
  390×844 the visible window starts two thirds of the way into that reply, so
  `CONTEXT COMPACTED` is legitimately culled.
- **Fix:** Added a `phone_scroll` flag to `SessionState`; only that one phone
  case settles, wheels 400 pt toward earlier content, then asserts. The desktop
  cases never scroll and the Phase-3 ordering assertion is untouched — the
  alternative (re-anchoring the marker below the reply) would have broken it.
- **Files modified:** `bins/client/src/ui/screen_tests.rs`
- **Verification:** the 28 cases pass; `the_compaction_marker_sits_between_the_messages_it_precedes`
  still passes.
- **Committed in:** `8529a40` (Task 1)

**3. [Rule 3 - Blocking, environment] `mbx deny check` cannot run here**
- **Found during:** Task 3 (the phase gate)
- **Issue:** `cargo deny` is not installed in this checkout
  (`error: no such command: deny`). Plan 04-03 hit the same wall and recorded it.
- **Fix:** Not auto-fixed: installing a package is excluded from the deviation
  rules, and the plan adds no dependency and touches no manifest, so the licence
  set is unchanged. Recorded in `04-VALIDATION.md` and in this summary's coverage
  block as `unknown`, not as a pass.
- **Files modified:** `.planning/phases/04-session-interaction-and-shell/04-VALIDATION.md`
- **Verification:** the other five gate commands pass; `git diff` over the plan's
  commits shows no manifest or lockfile change.
- **Committed in:** `a892689` (Task 3)

---

**Total deviations:** 2 auto-fixed (2 bugs) and 1 recorded environment gap.
**Impact on plan:** Both fixes keep the matrix's claim true at both sizes instead
of weakening it; the environment gap is disclosed rather than papered over. No
scope creep.

## Issues Encountered

- The wasm32 client build prints one pre-existing warning (`Api::patch_json`
  unused). It is already recorded in the phase's `deferred-items.md` (plan 04-04)
  and untouched here; the clippy gate at `-D warnings` passes.

## Known Stubs

None. Every fixture in the table backs a screen that paints it, and the matrix
fails if a state stops drawing.

## Threat Flags

None — no new network endpoint, auth path, file-access pattern or schema change.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Phase 4's acceptance matrix, decisions record and validation sign-off are in
  place; `/gsd-verify-work` owns `04-UAT.md` and the manual rows.
- The one requirement gap is documented rather than hidden: criterion 1's
  "shows who decided" needs a server field in a later milestone, and the card
  already renders both shapes.
- The manual rows that remain (queue across a real turn, IME, drag feel, popup
  placement, a second device, thumb reach, visual legibility, a browser pass)
  each name the automated assertion beside them.

---
*Phase: 04-session-interaction-and-shell*
*Completed: 2026-11-18*

## Self-Check: PASSED
