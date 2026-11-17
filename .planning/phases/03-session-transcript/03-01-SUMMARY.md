---
phase: 03-session-transcript
plan: 01
subsystem: ui
tags: [rust, egui, transcript, stream-model, tool-pairing]

requires:
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "ui/ components (tool_line, tool_card, shell_block, thinking_block, message, diff), the frame harness and the mid_stream fixture"
provides:
  - "chat_stream::items(&SessionState) -> Vec<StreamItem>: the one pure mapping from protocol parts to transcript rows"
  - "chat_stream::presentation(tool, resolved) -> Presentation: the pure row-to-component choice Phase 5 reuses"
  - "ItemKey/MessageRef/ToolRef/ToolResultRef: egui-free row identity and header facts"
  - "a transcript painter that walks items() once with one ui.push_id(item.key()) per row"
affects: [phase-05-compact-focus-mode, plan-04-compaction-marker, plan-02-markdown]

actuals:
  tokens: 14738
  tasks: 3
  commits: 3

tech-stack:
  added: []
  patterns:
    - "Derived display model: a crate-root module maps state to rows and the painter never re-walks the state (D-38)"
    - "Index-then-emit: one pass pairs tool calls and results by call id (first wins), a second emits rows in part order (D-40)"
    - "One egui id per derived item via ui.push_id(item.key()) so per-item state survives a commit"

key-files:
  created:
    - bins/client/src/chat_stream.rs
  modified:
    - bins/client/src/main.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/ui/test_harness.rs
    - bins/client/src/theme.rs
    - .planning/phases/03-session-transcript/deferred-items.md

key-decisions:
  - "items() is two passes with no special cases: index results/call ids first-wins, then emit in message and part order"
  - "An orphan result is emitted at its own index, never appended, and todo calls/results emit nothing (D-41)"
  - "ItemKey declares exactly one variant (Part(PartId)); plan 04 adds Compaction together with its constructor"
  - "ToolLine detail is the first non-empty output line shortened to 60 chars; no grep/glob counts are synthesised from an unparsed output"
  - "ShellBlock carries no meta line: the result has no reliable duration, so no invented 'host · 0.0s'"

requirements-completed: [SESSION-01, SESSION-02]

coverage:
  - id: D1
    description: "chat_stream::items is a pure, egui-free mapping from SessionState to ordered rows, keyed by the parts' own ids"
    requirement: "SESSION-01"
    verification:
      - kind: unit
        ref: "bins/client/src/chat_stream.rs#items_follow_the_order_of_the_parts"
        status: pass
      - kind: unit
        ref: "bins/client/src/chat_stream.rs#every_part_variant_reaches_an_item"
        status: pass
    human_judgment: false
  - id: D2
    description: "One ToolRun per call: the result attaches in a later Tool message, the row keeps its key, an orphan sits at its own position and a duplicate call id takes the first result"
    requirement: "SESSION-02"
    verification:
      - kind: unit
        ref: "bins/client/src/chat_stream.rs#a_result_attaches_to_its_call_in_a_later_message"
        status: pass
      - kind: unit
        ref: "bins/client/src/chat_stream.rs#a_tool_run_keeps_its_key_when_its_result_lands"
        status: pass
      - kind: unit
        ref: "bins/client/src/chat_stream.rs#an_orphan_result_keeps_its_position_between_its_neighbours"
        status: pass
      - kind: unit
        ref: "bins/client/src/chat_stream.rs#the_first_result_wins_for_a_duplicate_call_id"
        status: pass
      - kind: unit
        ref: "bins/client/src/chat_stream.rs#todo_tools_emit_no_row_and_their_result_is_not_an_orphan"
        status: pass
    human_judgment: false
  - id: D3
    description: "The mid-stream transcript paints the user prose, the read tool line and the diff row, in item order, in both themes"
    requirement: "SESSION-01"
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui_session.rs#the_mid_stream_transcript_paints_its_items_in_order"
        status: pass
    human_judgment: false
  - id: D4
    description: "A session whose messages hold nothing paintable draws the empty hint rather than an empty body"
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui_session.rs#a_session_with_nothing_paintable_draws_the_nothing_yet_hint"
        status: pass
    human_judgment: false
  - id: D5
    description: "presentation() maps bash to Line while running and Shell once resolved, the edit family and task to Card, everything else to Line"
    verification:
      - kind: unit
        ref: "bins/client/src/chat_stream.rs#presentation_resolves_by_tool_and_result"
        status: pass
    human_judgment: false
  - id: D6
    description: "Two reasoning items keep independent collapsed state and a committed part keeps its row's per-item state (D-39, Pitfall 2)"
    verification: []
    human_judgment: true
    rationale: "One ui.push_id(item.key()) per item is structural and unit-proven for key stability, but no frame test this plan expands one of two reasoning blocks and asserts the other stays collapsed; that visual/state check is part of the phase's manual pass."

duration: 6 min
completed: 2026-11-17
status: complete
plan_head_before: b128b89774950f563f761f9bbe6d2d6f56ebd784
plan_head_after: 5ee391031122d3e235fe0a054eacb3b9d2add38a
---

# Phase 3 Plan 01: The derived stream, painted end to end Summary

**Protocol parts fold into one egui-free item list that the transcript paints through the shipped components, proven by nine model tests and two frame tests**

## Performance

- **Duration:** 6 min
- **Started:** 2026-11-17T22:12:17Z
- **Completed:** 2026-11-17T22:18:18Z
- **Tasks:** 3
- **Files modified:** 6 (4 source, 1 new module, 1 deferred-items note)

## Accomplishments

- `bins/client/src/chat_stream.rs` is the phase's real deliverable: `items(&SessionState)` is one egui-free function that pairs every `ToolCall`/`ToolResult` by call id (first wins), emits `Prose`, `Thinking`, `ToolRun`, `OrphanResult` and `FileDiff` in part order, and keys each row by its own `PartId` (D-38, D-39, D-40, D-43).
- `ui_session.rs` now paints exactly that list, one `ui.push_id(item.key())` per row, through the shipped `ui/` components; the `results`/`call_ids`/`unmatched` set membership, `ToolResultView`, and the whole per-part match are deleted, not shadowed.
- Tool rows resolve in place: `bash` is a `ToolLine` while running and a `ShellBlock` once resolved; the edit family and `task` are `ToolCard`s fed by `live_diffs`; an orphan paints at its own position bearing no call id.
- Two frame tests prove the pixels: the mid-stream transcript paints user prose → tool line → diff row in y-order in both themes, and an unpaintable session draws the empty hint.
- The whole client suite is green (176 passed, 1 ignored reporter) and the wasm32 client build succeeds.

## Task Commits

Each task was committed atomically:

1. **Task 1: The derived stream, painted end to end** - `715349d` (feat)
2. **Task 2: The model's own tests** - `0ee162a` (test)
3. **Task 3: The frame test that would catch an empty or reordered item list** - `5ee3910` (test)

**Plan metadata:** committed separately (this SUMMARY) — `gsd_run` is not installed in this checkout, so the metadata commit is a plain `git commit` of the SUMMARY only; STATE.md/ROADMAP.md are the orchestrator's writes.

_Note: TDD tasks may have multiple commits (test → feat → refactor)._

## Files Created/Modified

- `bins/client/src/chat_stream.rs` (new) — `ItemKey`, `MessageRef`, `ToolRef`, `ToolResultRef`, `StreamItem`, `Presentation`, `presentation()`, `items()`, and nine unit tests
- `bins/client/src/main.rs` — registers `mod chat_stream;` in the crate-root list
- `bins/client/src/ui_session.rs` — `chat_ui`/`paint_item` over `items()`, `tool_target`, `tool_run_ui`, `orphan_result_ui`, `agent_header`, `message_meta`, `prose_label`; deletes `message_ui`, `part_ui`, `tool_call_ui`, `tool_result_ui`, `tool_result_body`, `ToolResultView`, `short_id`; three tests
- `bins/client/src/ui/test_harness.rs` — `Capture::label_center` matches a node's accessible name from `label` **or** `value`
- `bins/client/src/theme.rs` — documents and allows the now-readerless `user_bubble` token
- `.planning/phases/03-session-transcript/deferred-items.md` (new) — the pre-existing wasm32 `dead_code` warning in `api.rs`

## Decisions Made

- `items()` is two passes and no special cases after them; the orphan rule falls out of ordering instead of a painter-side set.
- `ItemKey` declares exactly one variant (`Part(PartId)`) so every declared variant is constructed and matched here; plan 04 adds `Compaction` together with its constructor.
- `ToolLine` detail is the first non-empty output line shortened to 60 characters; grep/glob counts are not synthesised from an unparsed output.
- `ShellBlock` gets no `.meta(..)`: the result carries no reliable duration, and `sandbox_meta(false, 0.0)` would print an invented "host · 0.0s".
- A tool with no recognisable input key falls back to its own name, so a row label is never empty.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `Colors::user_bubble` became a dead field after the old painter was deleted**
- **Found during:** Task 1 (`mbx clippy -p smutje-client --all-targets -- -D warnings`)
- **Issue:** `message_ui`'s user frame was the token's only reader; the plan replaces it with `ui::message::user_block`, which paints `bg_panel` (its documented "panel block with a coloured inset bar"), so `-D dead-code` failed the build.
- **Fix:** kept the token and documented it with `#[allow(dead_code)]`: the design contract still names it and the theme's contrast table measures text on it. Removing it is a palette decision, not a side effect of the transcript rewrite.
- **Files modified:** `bins/client/src/theme.rs`
- **Verification:** `mbx clippy -p smutje-client --all-targets -- -D warnings` passes; the theme tests still classify and measure the token.
- **Committed in:** `715349d`

**2. [Rule 3 - Blocking] `Capture::label_center` could not address a `Role::Label`'s text**
- **Found during:** Task 3 (the order test's `label_center` lookups)
- **Issue:** egui files a `Role::Label`'s text under the accesskit node's `value`, not `label` (`response.rs::fill_accesskit_node_from_widget_info`). The plan's order test addresses the transcript's prose and the tool verb, both plain labels, so every lookup returned `None`.
- **Fix:** `label_center` now matches the node's accessible name from `label()` **or** `value()`, which is also how `has_accessible_name` already treated a label. Existing callers (buttons, tabs, the crumb) are unaffected.
- **Files modified:** `bins/client/src/ui/test_harness.rs`
- **Verification:** the order test's three lookups resolve; every harness, gallery and screen test still passes.
- **Committed in:** `5ee3910`

---

**Total deviations:** 2 auto-fixed (2 blocking)
**Impact on plan:** Both were required to compile and to test what the plan asked for; neither changes the transcript's design or adds scope.

## Issues Encountered

- **Task 2 carried `tdd="true"` but is itself the test-writing task.** The plan lands the model in Task 1 and pins it in Task 2, so the nine tests were green on their first run; no artificial RED commit was manufactured. The plan is `type: execute`, so the plan-level TDD gate does not apply. This is the plan's own structure, recorded here so a reviewer does not read it as a skipped gate.
- **The wasm32 build emits one warning, pre-existing and out of scope:** `Api::patch_json` is only called from `#[cfg(not(target_arch = "wasm32"))]` methods, so it is dead on wasm. `api.rs` is untouched by this plan. Logged to `.planning/phases/03-session-transcript/deferred-items.md`; the build itself succeeds and every file this plan touched is warning-free under `-D warnings`.
- **Non-vacuity of the frame tests was verified by mutation, then reverted:** painting `items.iter().rev()` failed the order test with the user prose below the tool line, and restoring `messages.is_empty()` as the guard failed the empty-hint test. Both files were restored from a saved copy before commit.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Plan 02 (markdown) can replace `prose_label`'s plain `Label` with `ui::markdown::show` inside the same `paint_item` arms; nothing else in the painter needs to move.
- Plan 04 adds `ItemKey::Compaction` and `StreamItem::CompactionMarker`; `message()`'s `Option` return is already the place that returns `None`.
- Phase 5 consumes `chat_stream::items` unchanged; `presentation()` is public for its row-to-component choice.
- One known follow-up is outside this plan: the session header still prints `· streaming` from the inverted `SessionState::is_streaming()` (plan 05 owns it).

## Self-Check: PASSED

- `bins/client/src/chat_stream.rs` exists, starts with the SPDX line, and imports no egui type.
- Commits `715349d`, `0ee162a`, `5ee3910` are ancestors of HEAD (3 commits measured from `b128b89`).
- `mbx test -p smutje-client` → 176 passed, 0 failed, 1 ignored; `mbx clippy --workspace --all-targets -- -D warnings` → clean; `mbx build -p smutje-client --target wasm32-unknown-unknown` → succeeds (one pre-existing `api.rs` warning, logged out of scope).

---
*Phase: 03-session-transcript*
*Completed: 2026-11-17*
