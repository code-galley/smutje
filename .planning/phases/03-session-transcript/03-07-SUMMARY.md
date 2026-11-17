---
phase: 03-session-transcript
plan: 07
subsystem: ui
tags: [rust, egui, scroll-area, stick-to-bottom, frame-test, session-id-salt]

requires:
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "the frame harness, its shared fixtures, and the route-root id salt (D-35/D-36)"
  - phase: 03-session-transcript
    provides: "03-01's chat_stream item list and per-item push_id — the rows the scroll area wraps"
provides:
  - "ClientApp.transcript: TranscriptView (at_bottom, jump_to_latest, offset), recorded from the shipped scroll area and never persisted"
  - "the transcript ScrollArea salted as (\"transcript\", session_id), sticky, with its at-bottom verdict measured from ScrollAreaOutput"
  - "a ↓ latest Button overlay that appears only while the view is up and lands the view at the true end so sticking re-arms"
  - "Harness::wheel(pos, delta, draw) — synthetic wheel input that reaches the scroll area and is applied unsmoothed"
affects: [phase-05-compact-focus-mode, plan-10-tall-capture-gate]

actuals:
  tokens: 5612    # chars/4 over the realized diff (22 450 chars)
  tasks: 3
  commits: 1      # measured: git rev-list --count 68d39d9..3315dac
  plan_head_before: 68d39d972859d03a668758d8201e3c290de7d644
  plan_head_after: 3315dac0a6534a80b2069ba1b2ed063b84a37674

tech-stack:
  added: []
  patterns:
    - "Measure, never assume, an egui verdict: the screen records what ScrollAreaOutput reported (content_size, inner_rect, clamped_offset) because State's own fields are private and there is no is_at_bottom()"
    - "Salt every mounted view by the identity it displays: ((\"transcript\", session_id)) one level below the route root's screen salt, with the reason in a comment because the harness suppresses id-clash warnings"
    - "Request a scroll, never assign one: scroll_to_rect sets a target the area animates, clamps and re-arms sticking from; an assigned offset lays out one frame unbounded"
    - "Synthetic input carries its own preconditions: the wheel helper sends PointerMoved and TouchPhase::Start before the delta, and the doc comment says why each is load-bearing"

key-files:
  created: []
  modified:
    - bins/client/src/app.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/ui/test_harness.rs

key-decisions:
  - "The jump target includes the transcript's 12 pt trailing gap: a rect that stopped at the last row lands the view short of the end, where the offset never equals the maximum, so sticking never re-arms and the control never disappears"
  - "The jump is a real Button drawn as an overlay after show, not a painted rect: it must not scroll away with the content it leaves, and AccessKit then carries a role and a label for free"
  - "Tasks 1-3 ship as one commit: a field read only by the new tests is a dead_code error under -D warnings in the test target, so no intermediate split is green (the constraint plan 03-06 recorded)"
  - "Wheel input is one frame of three events plus three plain settles (not one event per pass): the Start phase only puts the wheel InTouch for the pass that carries the delta"
  - "The at-bottom epsilon is half a point — smaller than any row, larger than a scrollbar's rounding"

requirements-completed: [SESSION-07]

coverage:
  - id: D1
    description: "A long transcript opens at the newest message, not at the top"
    requirement: "SESSION-07"
    verification:
      - kind: unit
        ref: "bins/client/src/ui_session.rs#a_long_transcript_opens_at_the_bottom"
        status: pass
    human_judgment: false
  - id: D2
    description: "A wheel up un-sticks the follow, and appended output does not move a scrolled-up view"
    requirement: "SESSION-07"
    verification:
      - kind: unit
        ref: "bins/client/src/ui_session.rs#scrolling_up_stops_the_follow_and_new_output_does_not_move_the_view"
        status: pass
    human_judgment: false
  - id: D3
    description: "A ↓ latest control exists only while the view is up; using it lands at the bottom without yanking, and it then disappears"
    requirement: "SESSION-07"
    verification:
      - kind: unit
        ref: "bins/client/src/ui_session.rs#the_jump_control_returns_to_the_bottom"
        status: pass
    human_judgment: false
  - id: D4
    description: "Two transcripts keyed by different session ids keep independent scroll offsets"
    requirement: "SESSION-07"
    verification:
      - kind: unit
        ref: "bins/client/src/ui_session.rs#two_sessions_keep_different_offsets"
        status: pass
    human_judgment: false

# Metrics
duration: 5 min
completed: 2026-11-17
status: complete
---

# Phase 3 Plan 7: Bottom-Pinned Transcript Scroll Summary

**A session-id-salted sticky transcript that measures its own at-bottom verdict from `ScrollAreaOutput` and offers a `↓ latest` overlay which lands the view on the true end**

## Performance

- **Duration:** 5 min (measured from the plan's start marker; mbx reused its build cache throughout)
- **Started:** 2026-11-17T22:58:39Z
- **Completed:** 2026-11-17T23:03:37Z
- **Tasks:** 3 (shipped as 1 commit — see Deviations)
- **Files modified:** 3

## Accomplishments

- `ClientApp.transcript: TranscriptView { at_bottom, jump_to_latest, offset }` records what the shipped scroll area reported last frame and is deliberately not persisted — a scroll position belongs to the mounted view, not the device's preferences.
- The transcript's `ScrollArea` is salted `("transcript", session_id)` and stays `stick_to_bottom(true)`, so sticking, un-sticking on a consumed scroll and re-arming on the way back are egui's, while two mounted transcripts can no longer share one offset.
- The at-bottom verdict is derived exactly as research specified — `content_size.y - inner_rect.height() - clamped_offset().y <= 0.5` — because `State::offset`/`max_offset` are private and there is no `is_at_bottom()`.
- The jump is a real `Button` labelled `↓ latest` painted as an overlay only when `!at_bottom`; it requests `scroll_to_rect(.., Align::BOTTOM)`, which the area clamps and animates, so the control disappears once the view arrives.
- `Harness::wheel` sends `PointerMoved` + a zero-delta `TouchPhase::Start` + the real delta in one frame, then settles: the pointer move selects the area, the `Start` phase makes the delta unsmoothed.
- Four frame tests drive the shipped area through synthetic input, and each was proven non-vacuous by mutation: restoring the constant salt fails the two-session test, dropping `PointerMoved` fails the un-stick test, dropping `TouchPhase::Start` fails it too, and disabling the jump consumption makes the jump test report 120 passes without arrival.

## Task Commits

Each task was committed atomically — the three tasks share one green commit (see Deviations):

1. **Tasks 1-3: view state, salted sticky area with the jump overlay, wheel helper and four tests** - `3315dac` (feat)

**Plan metadata:** the SUMMARY commit below (docs)

## Files Created/Modified

- `bins/client/src/app.rs` - `ClientApp.transcript` field plus its `TranscriptView::default()` initialisation in `from_persisted`.
- `bins/client/src/ui_session.rs` - `TranscriptView`; the salted sticky scroll block with the measured verdict and the `↓ latest` overlay; `chat_ui` folded into `chat_items_ui` (one `chat_stream::items` call, `last_rect` captured for the jump); `long_session`, `settle`, `settle_until_at_bottom` helpers and four tests.
- `bins/client/src/ui/test_harness.rs` - `Harness::wheel(pos, delta, draw)` beside `press`/`click`, with the two load-bearing properties in its doc comment.

## Decisions Made

- The jump target re-captures `ui.min_rect()` **after** the 12 pt trailing gap. Taken literally, "rect of the last painted row" leaves the view short of the end, `offset != max_offset`, `scroll_stuck_to_end` stays false, and the control never disappears — contradicting the plan's own test 3.
- The overlay placement mirrors the plan's `inner_rect.right() - 132`, `bottom() - 40`, `120×28` box, so it sits inside the viewport the area reported rather than the outer rect that includes the scroll bar.
- The comment explaining the banned API states the reason without spelling the identifier, because acceptance criterion 2 greps for a zero count of it.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Tasks 1-3 committed as one commit**
- **Found during:** Task 1's clippy gate
- **Issue:** With only tasks 1-2, `TranscriptView::offset` (and `ClientApp.transcript` before task 2) is written but never read, which is a `dead_code` error under `-D warnings`; the `cfg_attr(not(test), allow(...))` the plan prescribes only covers the non-test target, and the field's reader is the task-3 tests. No intermediate state is green on both targets.
- **Fix:** The whole plan ships in one commit, with the reason in the commit body and here. Precedent: plan 03-06 recorded the same constraint.
- **Files modified:** all three
- **Verification:** `mbx clippy --workspace --all-targets -- -D warnings` and `mbx test --workspace` pass at the committed state.
- **Committed in:** 3315dac

**2. [Rule 2 - Missing Critical] The jump target includes the trailing gap**
- **Found during:** Task 2 (reasoning through `scroll_to_rect`'s arithmetic before running it)
- **Issue:** `Align::BOTTOM` on the last row's rect targets `item_bottom + spacing - viewport`, which is ~12 pt short of `max_offset`. The offset would never equal the available offset, so `scroll_stuck_to_end` would stay false, the area would not resume following, and `↓ latest` would stay on screen forever — failing the plan's own acceptance for test 3.
- **Fix:** After `ui.add_space(space::P12)` the closure re-captures `ui.min_rect()` into `last_rect`, so the requested target is the content's true end; the overshoot is clamped and the stuck flag re-arms on arrival. A comment states why.
- **Files modified:** `bins/client/src/ui_session.rs`
- **Verification:** `the_jump_control_returns_to_the_bottom` reaches the bottom and the control is gone; deleting the jump block makes the same test fail after 120 passes (driven).
- **Committed in:** 3315dac

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 missing critical)
**Impact on plan:** No scope creep. The first is a packaging constraint of `-D warnings`; the second is required for the plan's own stated behaviour.

## Issues Encountered

- Test vacuity was the plan's named threat (T-03-24), so every new assertion was mutation-checked before the commit: constant salt → `two_sessions_keep_different_offsets` fails; no `PointerMoved` → the un-stick test fails; no `TouchPhase::Start` → the un-stick test fails (smoothed delta); no jump consumption → the jump test exhausts its 120-pass bound instead of hanging.
- The pre-existing wasm32-only `Api::patch_json` dead-code warning still shows under `mbx build -p smutje-client --target wasm32-unknown-unknown`; it is already recorded in `deferred-items.md` and is untouched by this plan. The build succeeds.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- SESSION-07 is implemented and proven at the frame level; the manual "does it feel right" pass remains in `03-VALIDATION.md` for the phase verifier.
- Phase 5's focus mode can mount a second transcript: the area's identity is the session, not a constant, so the two will not share an offset. `chat_items_ui` now takes the item slice, so a second mount costs one call and no state.
- `Harness::wheel` is available to any later scroll test.

## Self-Check: PASSED

- `ClientApp.transcript` exists (`bins/client/src/app.rs`) and is absent from `Persisted`.
- `bins/client/src/ui_session.rs` and `bins/client/src/ui/test_harness.rs` contain the changes described; commit `3315dac` is an ancestor of HEAD.
- `mbx test --workspace` and `mbx clippy --workspace --all-targets -- -D warnings` pass; the four new tests are green.

---
*Phase: 03-session-transcript*
*Completed: 2026-11-17*
