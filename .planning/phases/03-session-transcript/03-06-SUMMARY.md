---
phase: 03-session-transcript
plan: 06
subsystem: ui
tags: [rust, egui, context-panel, todo-list, tab-strip, frame-test]

requires:
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "ContextTab + context panel, ui/todo_list.rs, the frame harness and the mid_stream fixture"
  - phase: 03-session-transcript
    provides: "03-01's derived stream model (the todo row is chrome, not a stream item — D-41)"
provides:
  - "ContextTab::Todo with its 'TODO' label and the strip entry that makes it clickable"
  - "ContextClient::todo_panel: SessionState.todos drawn as a panel with an honest empty state and an N of M done line"
  - "TodoItem::from_status: the one tested reducer-status → TodoState mapping (cancelled → Done)"
affects: [plan-04-remove-todos_ui, plan-10-tall-capture-gate, phase-05-compact-focus-mode]

actuals:
  tokens: 2556
  tasks: 2
  commits: 2

tech-stack:
  added: []
  patterns:
    - "Status mapping beside the component: a #[must_use] fn on the component type, tested without a render pass (ui/mod.rs:7-12)"
    - "Non-exhaustive-site test: the tab strip's literal array is the one ContextTab site the compiler cannot protect, so a frame test names the label"
    - "Must-fail seam driven: the strip test was proven red by deleting the array entry before restoring it"

key-files:
  created: []
  modified:
    - bins/client/src/state.rs
    - bins/client/src/ui_context.rs
    - bins/client/src/ui/todo_list.rs

key-decisions:
  - "from_status lives on TodoItem, not inline in the panel: both the reducer's and the component's type are named TodoItem, so the mapping is named and tested once"
  - "A cancelled item is Done — the component has three states by design, and painting it as pending would ask the user to do abandoned work; the reducer keeps the distinction for a later fourth state"
  - "An unknown status degrades to Pending, never Done, so a reducer typo cannot silently mark work finished (T-03-19)"
  - "The mapping and its only consumer land in one commit: a binary crate cannot compile a public-but-unused helper under clippy -D warnings, so splitting the plan's two tasks into two green commits is not possible"
  - "todos_ui stays in ui_session.rs: plan 04 removes it once this panel's frame test proves the list still paints"

requirements-completed: [SESSION-01]

coverage:
  - id: D1
    description: "One tested mapping from a reducer status string to a component TodoState, with cancelled reading as done and an unknown status never reading as done"
    requirement: "SESSION-01"
    verification:
      - kind: unit
        ref: "bins/client/src/ui/todo_list.rs#every_reducer_status_maps_to_one_state"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/todo_list.rs#a_cancelled_item_counts_as_done"
        status: pass
    human_judgment: false
  - id: D2
    description: "The context panel offers the Todo tab on the strip, and its dispatch arm draws the panel (the strip array is a literal, so only a frame test can catch its omission)"
    requirement: "SESSION-01"
    verification:
      - kind: unit
        ref: "bins/client/src/ui_context.rs#the_todo_tab_is_on_the_strip"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui_context.rs#a_populated_panel_draws_the_list"
        status: pass
    human_judgment: false
  - id: D3
    description: "The panel draws the agent's list from SessionState, says it has nothing when the list is empty, and reports N of M done"
    requirement: "SESSION-01"
    verification:
      - kind: unit
        ref: "bins/client/src/ui_context.rs#the_empty_panel_says_it_has_nothing"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui_context.rs#a_populated_panel_draws_the_list"
        status: pass
    human_judgment: false
  - id: D4
    description: "The Todo panel reads like the rest of the context panel at Desktop and Compact — spacing, scroll behaviour, and the struck-through finished rows"
    verification: []
    human_judgment: true
    rationale: "A frame test proves the strings are painted, not that the panel matches docs/ui-design.md §4.1 visually; the design's spacing and the compact overlay's behaviour need a human look."

duration: 3 min
completed: 2026-11-17
started: 2026-11-17T22:24:01Z
ended: 2026-11-17T22:27:24Z
status: complete
plan_head_before: cf5d18c5c618b9a78c9e87f4dccf76bf7365af83
plan_head_after: 4b36e28ff927df4547818016568a136c11a01f8c
---

# Phase 3 Plan 06: Todo Panel in the Context Tab Strip Summary

**`ContextTab::Todo` with the mapping `TodoItem::from_status` and a `todo_panel` that draws `SessionState.todos`, says "No todos reported yet." when empty, and reports `N of M done`**

## Performance

- **Duration:** 3 min
- **Started:** 2026-11-17T22:24:01Z
- **Completed:** 2026-11-17T22:27:24Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments

- `TodoItem::from_status` is the single reducer-status → `TodoState` mapping, tested over all four statuses plus `""` and `"bogus"`, with cancelled collapsing to `Done` and an unknown status degrading to `Pending`.
- `ContextTab::Todo` exists, labels `"TODO"`, and is reachable: the strip array (the one non-exhaustive `ContextTab` site), the `select_context_tab` arm and the `context_panel` dispatch all name it.
- `todo_panel` draws the list from `SessionState.todos` through that mapping inside a `ScrollArea` salted `context-todos`, with an honest empty state and a muted `N of M done` line — and no edit affordance.
- Three frame tests pin the strip label, the empty sentence (and the absence of a `[ ]` marker), and a populated list's text plus its progress line.

## Task Commits

Each task was committed atomically:

1. **Task 1 (RED): pin the reducer-status to component-state mapping** — `225ee04` (test)
2. **Tasks 1 (GREEN) + 2: give the todo list its own context-panel tab** — `4b36e28` (feat)

_Note: the RED commit fails to compile (`E0599: no function from_status`) by design. The GREEN and Task 2 share one commit — see deviation 1._

## Files Created/Modified

- `bins/client/src/ui/todo_list.rs` — `TodoItem::from_status` plus two tests (`every_reducer_status_maps_to_one_state`, `a_cancelled_item_counts_as_done`); `TodoState`, `TodoList::show` and the marker glyphs untouched.
- `bins/client/src/state.rs` — `ContextTab::Todo` and its `"TODO"` label.
- `bins/client/src/ui_context.rs` — the strip entry (comment now says five tabs), the `select_context_tab` arm, the dispatch arm, `todo_panel`, and a `#[cfg(test)] mod tests` with the three frame tests.

## Decisions Made

- **`from_status` is an inherent method, not a free function.** The PATTERNS note suggested a free fn; the plan says `impl TodoItem`, and the method reads better at the one call site. Either way the mapping is one `#[must_use]` fn tested without a render pass.
- **Unknown status → `Pending`.** Degrading to `Done` would let a reducer typo close real work (T-03-19); `Pending` is the harmless direction.
- **No palette command for the new tab.** `ui_main.rs:1459-1472` has commands for Files/Diff/JJ, but adding one is not this plan's scope; the tab is reachable by click and by Tab.
- **`todos_ui` left in place** in `ui_session.rs` — plan 04 deletes it once this panel's frame test can prove the list still paints.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The mapping and its consumer are one commit, not two**
- **Found during:** Task 1's clippy gate
- **Issue:** `mbx clippy -p smutje-client --all-targets -- -D warnings` fails on `TodoItem::from_status` with `dead_code`: the only non-test consumer is `todo_panel`, which is Task 2's work. A binary crate has no public surface, so `pub` does not exempt the helper. Task 1's stated verify gate therefore cannot pass on a commit that contains only Task 1.
- **Fix:** Task 1's GREEN landed together with Task 2's enum, strip, dispatch and panel in one `feat(03-06)` commit, so every commit on this branch compiles and passes clippy. The tests-first commit (`225ee04`) preserves the TDD boundary, and the RED was verified failing before the implementation.
- **Files modified:** `bins/client/src/ui/todo_list.rs`, `bins/client/src/state.rs`, `bins/client/src/ui_context.rs`
- **Verification:** `mbx clippy --workspace --all-targets -- -D warnings` passes; `mbx test --workspace` passes; both task verify suites pass.
- **Committed in:** `4b36e28` (feat commit)

---

**Total deviations:** 1 auto-fixed (1 blocking)
**Impact on plan:** No scope change. The plan's two-task split survives in the code and tests; only the commit boundary moved, because a Rust binary crate cannot carry an unused helper across a green commit.

## Verification

| Gate | Result |
|------|--------|
| `mbx fmt --all` | clean (no diff after run) |
| `mbx clippy --workspace --all-targets -- -D warnings` | pass |
| `mbx test -p smutje-client ui::todo_list::` | 4 passed |
| `mbx test -p smutje-client ui_context::` | 3 passed |
| `mbx test -p smutje-client ui::screen_tests::` | 6 passed, 1 ignored (pre-existing) |
| `mbx test --workspace` | all suites pass |
| `mbx build -p smutje-client --target wasm32-unknown-unknown` | succeeds; the one `dead_code` warning is the pre-existing `Api::patch_json` already logged in `deferred-items.md` |

Must-fail seam: deleting `ContextTab::Todo` from the strip array made `the_todo_tab_is_on_the_strip` fail (0 passed; 1 failed) while the crate still compiled, then the entry was restored — the test really is the guard for the one site the compiler cannot see.

## Issues Encountered

None beyond deviation 1. The pre-existing wasm32 `Api::patch_json` warning is untouched and remains in `deferred-items.md`.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Plan 04 can now delete `todos_ui` from `ui_session.rs`: the panel's populated frame test proves the list paints from state without it.
- The strip comment and array are in sync at five tabs; a sixth tab will fail `the_todo_tab_is_on_the_strip`-style coverage only if a similar label test is written, so the array remains the site to remember.
- D-41 is now visible end to end for the todo half; the permission half (pinned above the composer) is untouched and still Phase 3's.

---

*Phase: 03-session-transcript*
*Completed: 2026-11-17*

## Self-Check: PASSED

- `bins/client/src/state.rs` — modified, `ContextTab::Todo` present
- `bins/client/src/ui_context.rs` — modified, three production sites + three frame tests
- `bins/client/src/ui/todo_list.rs` — modified, `from_status` + two tests
- Commits `225ee04` and `4b36e28` are ancestors of HEAD (2 commits, matching the ledger `cf5d18c..HEAD`)
