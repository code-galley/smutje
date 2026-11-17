---
phase: 03-session-transcript
plan: 05
subsystem: ui
tags: [rust, egui, transcript, header, checkpoint, streaming, frame-test]

requires:
  - phase: 03-session-transcript
    provides: "plan 04's header-adjacent transcript painter and its frame-test conventions"
  - phase: 03-session-transcript
    provides: "plan 03's fixture guard pattern and the reducer's apply/upsert arms"
provides:
  - "SessionState.checkpoints: the count of folded SyncCheckpoint events, the header's turn N"
  - "SessionState.streaming: set by PartDelta, cleared by MessageUpdated and SyncCheckpoint"
  - "is_streaming() = streaming && status Active — the inverted empty-parts predicate is gone"
  - "ui::text::short_change(id, width): the one change-id truncation (4 in the header, 10 in the jj log)"
  - "the header's turn N · jj <change> label, painted only when a checkpoint exists"
  - "checkpointed() and idle_finished() fixtures, guarded by the facts the frame tests read"
  - "a thinking block that opens only while it is the last item and the server is mid-message"
affects: [plan-07-scroll, plan-08-phase-gate, phase-05-compact-focus-mode]

actuals:
  tokens: 6705
  tasks: 3
  commits: 5

tech-stack:
  added: []
  patterns:
    - "Two facts, one predicate: liveness is the delta-set flag AND the server's status, so neither alone can claim activity"
    - "Precomputed label, borrowed read: the header composes the turn string before the right-to-left closure so the closure can still borrow self mutably for the reconnect buttons"
    - "Fixture builder for a protocol shape: one checkpoint() helper feeds both turn fixtures, so only the id differs between them"
    - "Mutation-checked default_open: replacing the streaming rule with false makes the new thinking test fail with the collapsed text list"

key-files:
  created: []
  modified:
    - bins/client/src/reducer.rs
    - bins/client/src/ui/text.rs
    - bins/client/src/ui_context.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/ui/fixtures.rs
    - bins/client/src/ui/screen_tests.rs

key-decisions:
  - "streaming is written in exactly three reducer arms and read only through is_streaming(); the flag alone is not published as activity"
  - "is_streaming() keeps the status check: a delta arriving while the session is idle must not make the header claim the server is working"
  - "The header's turn label is composed before the layout closure, so the closure can still mutate self for RECONNECT/REFRESH without a borrow split"
  - "short_change carries no ellipsis: a change id is an opaque handle, and the jj log's old trailing … read as 'there is more sentence'"
  - "The checkpointed and idle_finished fixtures share one checkpoint() builder, so the only difference between them is the change id and the count"
  - "The thinking block's default open is is_last_item && is_streaming(), because default_open only applies the first time the header exists"

patterns-established:
  - "A header fact that must not be invented is asserted twice: the exact composed string when present, and the absence of the leading token when absent"
  - "An idle-state frame test asserts both the painted status (IDLE) and the absence of every activity word, so a deleted suffix cannot be replaced by a new one unnoticed"

requirements-completed: [SESSION-06]

coverage:
  - id: D1
    description: "The reducer exposes a truthful turn count (one per SyncCheckpoint) and an honest streaming flag with a predicate that means 'the server is mid-message'"
    requirement: "SESSION-06"
    verification:
      - kind: unit
        ref: "bins/client/src/reducer.rs#a_part_delta_marks_the_session_streaming"
        status: pass
      - kind: unit
        ref: "bins/client/src/reducer.rs#a_committed_message_clears_streaming"
        status: pass
      - kind: unit
        ref: "bins/client/src/reducer.rs#a_checkpoint_ends_the_stream"
        status: pass
      - kind: unit
        ref: "bins/client/src/reducer.rs#an_idle_finished_turn_is_not_streaming"
        status: pass
      - kind: unit
        ref: "bins/client/src/reducer.rs#checkpoints_count_every_checkpoint"
        status: pass
    human_judgment: false
  - id: D2
    description: "The header paints turn N · jj <4 chars> from the last checkpoint, and paints no turn text at all when no checkpoint exists"
    requirement: "SESSION-06"
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/screen_tests.rs#the_header_reports_the_last_checkpoint"
        status: pass
      - kind: automated_ui
        ref: "bins/client/src/ui/screen_tests.rs#a_session_without_a_checkpoint_paints_no_turn_label"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/fixtures.rs#the_checkpointed_fixture_has_one_turn"
        status: pass
    human_judgment: false
  - id: D3
    description: "An idle session that finished a turn paints its turn and IDLE, and no invented activity word"
    requirement: "SESSION-06"
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/screen_tests.rs#an_idle_finished_turn_paints_no_activity"
        status: pass
    human_judgment: false
  - id: D4
    description: "A thinking block that is still being written opens; a finished block starts collapsed"
    requirement: "SESSION-06"
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui_session.rs#a_streaming_thinking_block_opens_and_a_finished_one_does_not"
        status: pass
    human_judgment: false
  - id: D5
    description: "One tested helper truncates change ids at an explicit width for both the header (4) and the jj log (10)"
    verification:
      - kind: unit
        ref: "bins/client/src/ui/text.rs#a_short_change_counts_characters"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/text.rs#the_jj_log_and_the_header_agree_on_the_prefix"
        status: pass
      - kind: other
        ref: "grep: fn short_change exists exactly once in bins/client/src, in ui/text.rs; the two jj call sites pass width 10"
        status: pass
    human_judgment: false

duration: 5 min
completed: 2026-11-17
status: complete
plan_head_before: 112c54c4bf54b4479c1798bff9240779c864cdc2
plan_head_after: ae8e087717c109ff1668ccfdfa8542b09aa0ce82
---

# Phase 3 Plan 05: The Honest Header Summary

**The chat header now prints the real `turn N · jj <change>` from the folded checkpoint count, prints nothing without a checkpoint, invents no activity — and the streaming predicate underneath it is finally honest**

## Performance

- **Duration:** 5 min
- **Started:** 2026-11-17T22:46:57Z
- **Completed:** 2026-11-17T22:51:36Z
- **Tasks:** 3
- **Files modified:** 6

## Accomplishments

- `SessionState` gains `checkpoints: u32` (one per folded `SyncCheckpoint`, saturated, never decremented) and `streaming: bool` (set by `PartDelta` before the delta is placed, cleared by `MessageUpdated` and `SyncCheckpoint`), with five reducer tests.
- `is_streaming()` is replaced, not reused: `self.streaming && self.status() == SessionStatus::Active`. The old body required every part to be empty text or reasoning, so it was true before the first token and false for the whole of the time text was arriving (Pitfall 1).
- The header's invented ` · streaming` suffix is gone; the meta line is `{agent} · {model} · {event_count} events`, and a comment at the site names the server-reported status chip as the only activity signal.
- The header paints `turn {checkpoints} · jj {short_change(change_id, 4)}` from `last_checkpoint`, first in the right-to-left layout so it takes the right edge, and paints nothing when no checkpoint exists — both facts are asserted from frames.
- `ui::text::short_change(change_id, width)` is the only change-id truncation in the crate: the jj panel's private copy (with its trailing `…`) is deleted and both of its call sites pass width 10; the header passes 4.
- A thinking block opens only when it is the last item and the server is mid-message; a finished block starts collapsed, so the user's own expansion is never overridden.
- `checkpointed()` and `idle_finished()` fixtures carry a guarded checkpoint, and three frame tests plus one session test pin the present, absent and idle cases and the thinking default.

## Task Commits

Each task was committed atomically (Task 1 is TDD, so it carries its RED commit first):

1. **Task 1 (RED): pin an honest turn counter and streaming flag** - `93f1a2d` (test)
2. **Task 1 (GREEN): add a real turn counter and an honest streaming flag** - `1a28885` (feat)
3. **Task 2: lift change-id truncation into ui::text::short_change** - `2bcfeda` (feat)
4. **Task 3: report the real turn in the header and invent no activity** - `e321188` (feat)
5. **Task 3 (extra): pin the thinking block's streaming default** - `ae8e087` (test)

**Plan metadata:** committed separately (this SUMMARY). STATE.md and ROADMAP.md are the orchestrator's writes.

_Note: Task 1's RED commit does not compile (`E0609: no field checkpoints/streaming`) — the Rust TDD convention where the `#[test]` lives beside the implementation; `mbx test -p smutje-client reducer::` reported eight `E0609`s before the GREEN commit._

## Files Created/Modified

- `bins/client/src/reducer.rs` — `checkpoints`/`streaming` fields; three write arms; the replaced `is_streaming` body with its Pitfall-1 doc; `active_state()`/`checkpoint()` test helpers and five tests.
- `bins/client/src/ui/text.rs` — `short_change(id, width)` with the opaque-handle doc, and two tests (character boundary, prefix agreement).
- `bins/client/src/ui_context.rs` — the private `short_change` deleted; both jj call sites repointed to `text::short_change(.., 10)`.
- `bins/client/src/ui_session.rs` — the honest meta line and the precomputed turn label; `is_last_item` threaded into `paint_item`; the thinking `default_open` rule; one frame test for the thinking default.
- `bins/client/src/ui/fixtures.rs` — `checkpointed()`, `idle_finished()`, a shared `checkpoint()` builder, both new fixtures in the two guard lists, and `the_checkpointed_fixture_has_one_turn`.
- `bins/client/src/ui/screen_tests.rs` — `the_header_reports_the_last_checkpoint`, `a_session_without_a_checkpoint_paints_no_turn_label`, `an_idle_finished_turn_paints_no_activity`.

## Decisions Made

- **Liveness needs both facts.** The flag says a delta arrived; the status says the session is active. Requiring both means a late delta on an idle session cannot make the header claim the server is working, and the test asserts the status and the flag in its failure message.
- **The turn label is composed before the layout closure.** The right-to-left closure already mutates `self` for RECONNECT/REFRESH, so holding a borrow of `last_checkpoint` inside it would split the borrow; one `Option<String>` computed above is simpler than a clone inside.
- **No ellipsis on a change id.** The jj log's old trailing `…` is dropped in the lift: an id is an opaque handle, and the marker implied a truncated sentence. Plan 08 records this with the header's four-character choice.
- **`default_open` is a first-paint fact.** The thinking rule is `is_last_item && is_streaming()`; because `CollapsingHeader` only applies `default_open` the first time the header exists, a user's later collapse or expand is never overridden.
- **One checkpoint builder for two fixtures.** `checkpointed()` and `idle_finished()` differ only in change id, count and session status, so sharing the builder keeps the frame tests' expectations about the shape honest.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Added a frame test for the thinking block's streaming default**
- **Found during:** Task 3 (verification of the plan-level `<verification>` list)
- **Issue:** The plan's success criteria say "Thinking opens only while streaming", but no task test asserted it. The behaviour is a one-line `default_open(...)` call that a later edit can silently invert — exactly the kind of criterion that rots without an assertion.
- **Fix:** Added `a_streaming_thinking_block_opens_and_a_finished_one_does_not` in `ui_session`'s tests: one reasoning-only message, rendered once with `streaming = true` (body painted) and once with it false (body absent). Mutation-checked by replacing the rule with `.default_open(false)`, which failed with the collapsed text list, then restored.
- **Files modified:** `bins/client/src/ui_session.rs`
- **Verification:** `mbx test -p smutje-client ui_session::` → 10 passed; the mutation run failed as intended.
- **Committed in:** `ae8e087` (separate test commit; the plan did not name it)

**2. [Rule 1 - Bug] The plan's regression-test wording contradicted the predicate it specified**
- **Found during:** Task 1 (writing `an_idle_finished_turn_is_not_streaming`)
- **Issue:** Task 1 says "build a state whose last message is assistant with non-empty text and status `Idle`, assert `!is_streaming()`, and assert the same state with a `PartDelta` applied first is streaming." Under the same task's specified body (`self.streaming && self.status() == SessionStatus::Active`), a delta cannot make an **Idle** session stream, so the literal three-part instruction is unsatisfiable.
- **Fix:** Kept the specified predicate and split the two facts it conflates: the idle finished state asserts `!is_streaming()` with status and flag in the message; a copy of that state promoted to `Active` (the same last message, same parts) receives the `PartDelta` and asserts streaming. Both facts the plan wanted are asserted; neither weakens the regression guard.
- **Files modified:** `bins/client/src/reducer.rs`
- **Verification:** `mbx test -p smutje-client reducer::` → 18 passed, including the named regression test.
- **Committed in:** `1a28885` (Task 1 GREEN commit; the test itself landed in `93f1a2d`)

---

**Total deviations:** 2 auto-fixed (1 missing critical test, 1 plan-text correction)
**Impact on plan:** No scope creep and no production behaviour beyond the plan. Deviation 1 adds the assertion the success criteria implied; deviation 2 resolves an internal contradiction in the plan's own test recipe in favour of the explicitly specified predicate.

## Issues Encountered

- None beyond the two deviations above. `gsd_run` is present in this worktree (unlike plans 03/04), and `mbx fmt`, `mbx clippy --workspace --all-targets -- -D warnings`, `mbx test -p smutje-client` (234 passed, 1 ignored) and the wasm32 client build all pass; the wasm build's single warning is the pre-existing `Api::patch_json` dead-code note already recorded in `deferred-items.md`.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- The header reads only `SessionState` fields that the event log reconstructs, so a cold open shows the same turn number as a live session without a protocol change.
- `short_change` is the one truncation helper; any later screen that names a change id passes its own width instead of copying the rule.
- Plan 07's scroll work is untouched: the transcript painter, `push_id(item.key())` and the scroll area are unchanged except for the `is_last_item` parameter.
- Phase 5 reuses the same header facts; nothing in this plan is session-screen-specific except the layout call.

## Self-Check: PASSED

- Files exist with the claimed changes: `bins/client/src/reducer.rs`, `bins/client/src/ui/text.rs`, `bins/client/src/ui_context.rs`, `bins/client/src/ui_session.rs`, `bins/client/src/ui/fixtures.rs`, `bins/client/src/ui/screen_tests.rs`.
- Commits `93f1a2d`, `1a28885`, `2bcfeda`, `e321188`, `ae8e087` are ancestors of HEAD (5 commits measured from `112c54c`).
- `mbx fmt --all` clean; `mbx clippy --workspace --all-targets -- -D warnings` clean; `mbx test -p smutje-client` → 234 passed, 0 failed, 1 ignored; wasm32 client build succeeds with only the pre-existing `api.rs` warning.

---

*Phase: 03-session-transcript*
*Completed: 2026-11-17*
