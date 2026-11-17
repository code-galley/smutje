---
phase: 03-session-transcript
plan: 04
subsystem: ui
tags: [rust, egui, transcript, compaction-marker, orphan-result, frame-test]

requires:
  - phase: 03-session-transcript
    provides: "plan 01's chat_stream::items and the wildcard-free paint_item"
  - phase: 03-session-transcript
    provides: "plan 03's CompactionMarker.before anchor and the compacted/orphan_result/diff_card fixtures"
  - phase: 03-session-transcript
    provides: "plan 02's ui::markdown::show_text wired into the prose arms"
  - phase: 03-session-transcript
    provides: "plan 06's ContextTab::Todo, which makes the transcript's todo copy duplication"
provides:
  - "ItemKey::Compaction(usize) and StreamItem::CompactionMarker, declared with their paint arm so no wave is non-exhaustive"
  - "items() emits each marker before the message the reducer anchored it to, and unanchored markers last, in arrival order"
  - "a one-line compaction row in place of the deleted banner; the summary paints verbatim"
  - "an orphan card whose only claim is RESULT WITHOUT A CALL — no call id, no collapsing header"
  - "six frame facts: marker between neighbours, orphan in place, prompt above the composer, shell block above the orphan, prose rendered not echoed, edit card fed by its live diff"
  - "five session states in the running-state matrix"
affects: [phase-05-compact-focus-mode, plan-05-header, plan-07-scroll]

actuals:
  tokens: 7712
  tasks: 3
  commits: 3

tech-stack:
  added: []
  patterns:
    - "Anchor table: a positionless history event is emitted by looking up its stamped anchor once, never by searching for it while painting"
    - "Variant and paint arm land in one task: the compiler's E0004 is what keeps a model and its painter in step, so no wave carries a wildcard arm"
    - "Frame geometry over sorted strings: label_center y-values decide order, a presence set cannot"
    - "A no-message item is a transcript row, not chrome: the marker starts no message header and the prompt never enters the stream"

key-files:
  created: []
  modified:
    - bins/client/src/chat_stream.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/ui/screen_tests.rs
    - bins/client/src/reducer.rs

key-decisions:
  - "The compaction variant is declared in the task that paints it; plan 03 deliberately left it out so E0004 could never sit between two waves"
  - "Anchors are collected into a HashMap<MessageId, Vec<usize>> before the emit loop: a Vec keeps two markers on one message in arrival order, and building it once avoids a per-message search"
  - "A marker with no anchor paints at the end rather than disappearing — 'compacted, then nothing happened' is a fact about the log"
  - "The orphan card names the tool in a chip and its output in muted monospace (danger when is_error), and prints no call id: the call is absent, not merely late"
  - "permissions_ui stays before Panel::bottom and outside the ScrollArea, with a D-41 comment; the composer heading it is compared against paints MESSAGE because section_label uppercases"
  - "reducer::TodoItem::glyph and is_closed are deleted with their only reader (todos_ui); the reducer keeps the status strings, ui::todo_list keeps the glyphs"

patterns-established:
  - "Model-plus-painter in one commit: a new StreamItem variant and its match arm arrive together so exhaustive matching is the invariant at every commit"
  - "Geometry assertions name the exact painted label and expect() with it, so a clipped or missing row fails with the label it could not find"
  - "Mutation-check the ordering test: emitting the marker after its message fails with the two centres printed"

requirements-completed: [SESSION-01, SESSION-02]

coverage:
  - id: D1
    description: "A compaction marker is an item with a stable key, emitted immediately before the message it preceded (or last when nothing followed), and painted once, in place — the banner above the stream is gone"
    requirement: "SESSION-02"
    verification:
      - kind: unit
        ref: "bins/client/src/chat_stream.rs#a_compaction_marker_lands_immediately_before_its_message"
        status: pass
      - kind: unit
        ref: "bins/client/src/chat_stream.rs#a_marker_with_nothing_after_it_lands_at_the_end"
        status: pass
      - kind: unit
        ref: "bins/client/src/chat_stream.rs#two_markers_on_one_message_keep_their_arrival_order"
        status: pass
      - kind: unit
        ref: "bins/client/src/chat_stream.rs#a_compaction_marker_has_no_message"
        status: pass
      - kind: automated_ui
        ref: "bins/client/src/ui_session.rs#the_compaction_marker_sits_between_the_messages_it_precedes"
        status: pass
      - kind: other
        ref: "grep: fn compaction_ui in ui_session.rs is 0, with no call site"
        status: pass
    human_judgment: false
  - id: D2
    description: "A tool result whose call is absent paints as its own row at its arrival position, labelled RESULT WITHOUT A CALL, and never exposes a call id"
    requirement: "SESSION-02"
    verification:
      - kind: unit
        ref: "bins/client/src/chat_stream.rs#an_orphan_result_keeps_its_position_between_its_neighbours"
        status: pass
      - kind: automated_ui
        ref: "bins/client/src/ui_session.rs#an_orphan_result_paints_where_it_arrived"
        status: pass
    human_judgment: false
  - id: D3
    description: "The todo list is no longer drawn above the transcript, and a pending permission prompt still paints above the composer, outside the scroll area"
    requirement: "SESSION-01"
    verification:
      - kind: other
        ref: "grep: fn todos_ui in ui_session.rs is 0, with no call site; permissions_ui is 2 (definition + call) and the call precedes Panel::bottom"
        status: pass
      - kind: automated_ui
        ref: "bins/client/src/ui_session.rs#a_pending_permission_stays_out_of_the_scroll_area"
        status: pass
    human_judgment: false
  - id: D4
    description: "Agent prose in the real mid-stream transcript is rendered, not echoed: Plan: paints and no asterisks survive a frame, while the user's prose still paints"
    requirement: "SESSION-01"
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui_session.rs#the_agent_prose_in_mid_stream_is_rendered_not_echoed"
        status: pass
    human_judgment: false
  - id: D5
    description: "A resolved bash call is a shell block in place, and an edit call is a tool card fed by its live diff (chip, exact +4/−1 counts, the fixture's unique added line)"
    requirement: "SESSION-02"
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui_session.rs#a_resolved_bash_call_paints_a_shell_block_in_place"
        status: pass
      - kind: automated_ui
        ref: "bins/client/src/ui_session.rs#an_edit_call_paints_a_tool_card_from_its_live_diff"
        status: pass
    human_judgment: false
  - id: D6
    description: "The running-state matrix renders five session states, each with a signature only that state paints, and keeps one case per screen"
    requirement: "SESSION-01"
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/screen_tests.rs#the_running_session_states_all_draw"
        status: pass
      - kind: automated_ui
        ref: "bins/client/src/ui/screen_tests.rs#the_matrix_covers_every_screen"
        status: pass
    human_judgment: false

duration: 6 min
completed: 2026-11-17
status: complete
plan_head_before: e4800c5179aafaae746a4aa4f7f8e96b56e3c6ab
plan_head_after: a5dcd421333b0ea7611c5ffc5eab296bc0563073
---

# Phase 3 Plan 04: The Marker and the Orphan in Their Real Places Summary

**The compaction marker and the orphan result are transcript rows at their own positions, painted from a stream model that never guesses an anchor — and the banner, the transcript's todo list, and the empty-card claims they replaced are gone**

## Performance

- **Duration:** 6 min
- **Started:** 2026-11-17T22:35:55Z
- **Completed:** 2026-11-17T22:42:16Z
- **Tasks:** 3
- **Files modified:** 4

## Accomplishments

- `StreamItem::CompactionMarker` and `ItemKey::Compaction` exist, are constructed in `items`, and are painted — the variant and its arm land in one commit, so `paint_item` matches all six variants with **no `_` arm** at every commit (E0004 never sits between waves).
- `items()` builds one anchor table from `CompactionMarker.before` and emits each marker **before** the message it preceded; a marker with nothing after it is emitted last, in arrival order. Four model tests pin the position by index and variant, not by presence.
- The marker paints as one line (`CONTEXT COMPACTED · N older messages`) with the summary verbatim and untruncated; `compaction_ui` and its banner call are deleted, so the toast is the only out-of-stream notice (D-41, T-03-12).
- The orphan paints as a card whose first word is `RESULT WITHOUT A CALL` and the tool name, with no call id and no collapsing header; `todos_ui` is deleted so the context panel is the list's only home (D-41, T-03-13).
- `permissions_ui` did not move: it is still called before `Panel::bottom` and outside the `ScrollArea`, now with a comment naming D-41.
- Six frame facts are asserted from real frames at 1440×900: the marker between its neighbours (both themes), the orphan below the item before it, the prompt above the composer, the shell block above the later orphan, the transcript's prose rendered rather than echoed (both themes, `**` absent), and the edit card carrying its chip, `+4`/`−1` and the live patch's unique line.
- The running-state matrix now renders five session states, `CONTEXT COMPACTED` and `RESULT WITHOUT A CALL` among them, while `CASES` still holds one case per screen.

## Task Commits

Each task was committed atomically:

1. **Task 1: The marker as an item, its paint arm, and the two chrome deletions** - `643e429` (feat)
2. **Task 2: Six frame facts** - `02ddbd4` (test)
3. **Task 3: The two fixtures join the running-state matrix** - `a5dcd42` (test)

**Plan metadata:** committed separately (this SUMMARY); `gsd_run` is not installed in this checkout, so it is a plain `git commit` of the SUMMARY only. STATE.md/ROADMAP.md are the orchestrator's writes.

## Files Created/Modified

- `bins/client/src/chat_stream.rs` — `ItemKey::Compaction(usize)`, `StreamItem::CompactionMarker`, the `key()`/`message()` arms, the anchor table and both emission sites in `items`, and four ordering tests.
- `bins/client/src/ui_session.rs` — the `CompactionMarker` paint arm and `compaction_marker_ui`; the orphan card now uses a tool chip and an error-dependent output colour; `compaction_ui` and `todos_ui` deleted with their calls; a D-41 comment on the prompt; six frame tests.
- `bins/client/src/ui/screen_tests.rs` — `compacted()` and `orphan_result()` join `the_running_session_states_all_draw` (now five states), and the recorded text counts are refreshed from the reporting pass.
- `bins/client/src/reducer.rs` — `TodoItem::glyph`/`is_closed` deleted with their only reader; the derived-status test asserts the statuses instead of the glyphs.

## Decisions Made

- **The variant is declared where it is painted.** Plan 03's `CompactionMarker` row was deliberately left out of `chat_stream` so the model and painter could never disagree across a wave; this plan adds both in one commit.
- **The anchor table is built once and holds a `Vec`.** `HashMap<MessageId, Vec<usize>>` preserves `compacted` order for two markers on one message and avoids a per-message search in the emit loop.
- **An unanchored marker paints last.** "Compacted, then nothing happened" is a fact about the log; hiding it would be the silent loss the phase's honesty rule forbids.
- **The orphan is a card, not a call block.** Its chips are the fact (`RESULT WITHOUT A CALL`, the tool) and its output is muted monospace, danger on error; printing a call id would dress an orphan up as a call.
- **The prompt stays chrome.** It is painted before the composer panel claims the bottom and outside the scroll area, which is what makes D-41's "cannot scroll away" true; a comment now says so at the call site.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Deleting `todos_ui` orphaned `reducer::TodoItem::glyph` and `is_closed`**
- **Found during:** Task 1 (`mbx clippy -p smutje-client --all-targets -- -D warnings`)
- **Issue:** The transcript's todo list was the only production reader of both helpers; after the deletion they were used only by `reducer`'s own test, so `-D dead-code` failed the build. The plan said to let clippy name any remainder rather than guess.
- **Fix:** Deleted both helpers — the reducer owns the status strings and `ui::todo_list` owns the glyphs and the done predicate (plan 06's split) — and rewrote the test's two assertions to assert `todos[0].status == "completed"` / `todos[1].status == "in_progress"`, which is what derivation actually produces.
- **Files modified:** `bins/client/src/reducer.rs`
- **Verification:** `mbx clippy -p smutje-client --all-targets -- -D warnings` and `mbx test -p smutje-client` pass; the reducer test still reads the same two-part todo write.
- **Committed in:** `643e429` (Task 1 commit)

---

**Total deviations:** 1 auto-fixed (1 blocking)
**Impact on plan:** Required to keep `-D warnings` green after the planned deletion; it removes duplication rather than adding scope, and no design decision changes.

## Issues Encountered

- **The plan's prompt test named `"Message"`, but the composer heading paints `"MESSAGE"`.** `primitives::section_label` uppercases its argument, so the test addresses the string the frame really carries; the plan's literal would have failed on a correct frame. No production change.
- **The recorded text-count table had drifted from reality.** A reporting pass measured 36/60/49/34 at 1440×900 where the comment said 35/53/48/33; the drift arrived with plan 06's TODO tab and plan 03's reasoning/markdown parts, not with this plan. The task told the executor to paste measured numbers when they move materially, so the table is refreshed from `report_screen_text_counts` and no assertion changed.
- **Non-vacuity was verified by mutation, then reverted:** emitting the anchored marker *after* its message made `the_compaction_marker_sits_between_the_messages_it_precedes` fail with `the marker painted below the message it preceded ([399.7 388.0] then [482.5 280.0])`. The file was restored from a saved copy before the test commit.
- **The trailing-marker paint path has no frame test.** The model test covers "nothing followed"; the fixture's marker is anchored (plan 03's guard asserts that), so no fixture puts a marker at the end. A later fixture that does would be the place to assert it in pixels.
- The wasm32 build emits the pre-existing `Api::patch_json` dead-code warning; `api.rs` is untouched by this plan and the warning is already logged in `.planning/phases/03-session-transcript/deferred-items.md`. The build succeeds and every file this plan touched is warning-free under `-D warnings`.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Plan 05 can rewrite the header without touching the item model: the marker is an item and carries no message header (`message()` is `None`), so a header change cannot reorder it.
- Plan 07 owns the scroll area; the marker's paint arm is a plain labelled row and needs no scroll-specific state.
- Phase 5 reuses `chat_stream::items` unchanged; the two new variants are exhaustive arms any new painter must handle.
- One deliberate limit: the transcript paints the marker's summary untruncated (it is a server-generated compaction summary, not model tool output), which is T-03-14's recorded disposition.

## Self-Check: PASSED

- `bins/client/src/chat_stream.rs`, `bins/client/src/ui_session.rs`, `bins/client/src/ui/screen_tests.rs` and `bins/client/src/reducer.rs` exist with the claimed changes.
- Commits `643e429`, `02ddbd4`, `a5dcd42` are ancestors of HEAD (3 commits measured from `e4800c5`).
- `mbx fmt --all` clean; `mbx clippy --workspace --all-targets -- -D warnings` clean; `mbx test -p smutje-client` → 222 passed, 0 failed, 1 ignored; `mbx test --workspace` → no failures; `mbx build -p smutje-client --target wasm32-unknown-unknown` → succeeds (one pre-existing `api.rs` warning).

---
*Phase: 03-session-transcript*
*Completed: 2026-11-17*
