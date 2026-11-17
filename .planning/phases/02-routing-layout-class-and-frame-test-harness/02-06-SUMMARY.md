---
phase: 02-routing-layout-class-and-frame-test-harness
plan: 06
subsystem: ui
tags: [egui, accesskit, accessibility, roles, labels, keyboard, frame-test, d-37, found-09]

# Dependency graph
requires:
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "the frame harness, fixtures and the gallery as one paint surface (plans 01–04)"
provides:
  - "a role and an accessible name declared in the constructor of every custom-painted control"
  - "the icon-only sidebar '+' is named \"New project\" and Enter-activatable"
  - "the tab strip is Role::Tab with selection state and Enter-activatable"
  - "Capture::assert_controls_are_labelled, gated on is_input(role) || role == Role::Unknown"
  - "Harness::render_gallery, the gallery from fixtures at one size and either theme"
  - "tab_until_focused, the Tab-traversal helper the later accessibility sweep can reuse"
affects: [02-10, 03, 04, 05, 06, 07, 08, 09]

# Actuals (#2632) — chars/4 over the realized code diff (22,263 chars / 4).
actuals:
  tokens: 5565
  tasks: 3
  commits: 4
  plan_head_before: b02c47545b89d058cd16a664d0374eb92714e505
  plan_head_after: e3149362a736e6b90cd21daf27bc4c7b0da1930c

tech-stack:
  added: []
  patterns:
    - "Metadata at the constructor (D-37): widget_info is called on the Response before it is returned, never from a screen"
    - "The label gate is `is_input(role) || role == Role::Unknown`: egui's unlabelled ScrollBar stays out, an anonymous custom-painted rect is caught"
    - "A label may come from `label()` or `value()`; a Role::Label stores its text in value()"
    - "An accesskit assertion expects the tree and never skips; a dropped enable_accesskit is a loud failure"
    - "Tab traversal is driven three passes per press and focus is read from tree.focus resolved against nodes"
    - "A keyboard test proves it can fail before its positive assertion counts"

key-files:
  created: []
  modified:
    - bins/client/src/ui/primitives.rs
    - bins/client/src/ui/sidebar.rs
    - bins/client/src/ui/top_bar.rs
    - bins/client/src/ui/executor_option.rs
    - bins/client/src/ui/tabs.rs
    - bins/client/src/ui/composer.rs
    - bins/client/src/ui/test_harness.rs

key-decisions:
  - "The label gate includes Role::Unknown as well as is_input, because that is the only half that sees a custom-painted rect; is_input alone would skip exactly the defect FOUND-09 fixes"
  - "The icon-only '+' takes its purpose as its name (\"New project\"), not its glyph; the hover text stays"
  - "Sidebar rows take a label parameter and sessions pass the title, not the status word, so the announced name matches what the row says"
  - "The gallery test asserts it saw at least one interactive node before trusting a clean label sweep, and calls the gate first so a dropped enable_accesskit fails with the message that names it"

patterns-established:
  - "A component declares its own accessible name where it is built; no screen-level allowlist and no post-hoc naming"
  - "The keyboard helper returns Option and the test states the failure, so 'unreachable' is an assertion and not a hang"
  - "Frame-test coverage is scoped honestly: a ScrollArea culls nodes, so the tall capture is the full sweep"

requirements-completed: [FOUND-09]

# Coverage metadata (#1602).
coverage:
  - id: D1
    description: "Every custom-painted interactive control carries an AccessKit role and a non-empty accessible name in both themes"
    requirement: FOUND-09
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/test_harness.rs#every_gallery_control_is_labelled"
        status: pass
    human_judgment: false
  - id: D2
    description: "The label assertion cannot pass vacuously: an anonymous clickable rect fails it, and a missing accesskit tree panics naming enable_accesskit"
    requirement: FOUND-09
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/test_harness.rs#an_anonymous_control_fails_the_label_assertion"
        status: pass
    human_judgment: false
  - id: D3
    description: "The icon-only new-project control is Tab-reachable as \"New project\" and Enter activates it"
    requirement: FOUND-09
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/test_harness.rs#the_icon_only_button_activates_from_the_keyboard"
        status: pass
    human_judgment: false
  - id: D4
    description: "The tab strip reports Role::Tab with selection state; the unselected tab is Tab-reachable and Enter reports its index"
    requirement: FOUND-09
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/test_harness.rs#the_selected_tab_activates_from_the_keyboard"
        status: pass
    human_judgment: false
  - id: D5
    description: "The traversal helper can fail, so the two positive keyboard tests are not tautologies"
    requirement: FOUND-09
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/test_harness.rs#an_unreachable_control_never_gains_focus"
        status: pass
    human_judgment: false

# Metrics
duration: 6min
completed: 2026-11-17
status: complete
---

# Phase 2 Plan 6: AccessKit roles, labels and keyboard activation Summary

**Ten constructor-level `widget_info` calls give every custom-painted control a role and a name, and the gallery's tree is asserted in both themes with the icon-only `+` and the unselected tab proven Tab-reachable and Enter-activatable.**

## Performance

- **Duration:** 6 min
- **Started:** 2026-11-17T16:15:41Z
- **Completed:** 2026-11-17T16:21:47Z
- **Tasks:** 3
- **Files modified:** 7

## Accomplishments

- `Avatar`, `pill`, the sidebar `+`/project rows/session rows/`+ New session`, the palette button, the top-bar view buttons, the executor row, the tab strip and the composer's `TextEdit` all declare their role and accessible name where they are built (D-37).
- The icon-only sidebar control announces `"New project"` instead of `"+"`; the selected state of rows, executor rows and tabs rides on `WidgetInfo::selected`.
- `Capture::assert_controls_are_labelled` walks the frame's AccessKit tree with the exact predicate `is_input(role) || role == Role::Unknown`, expects the tree, and reports every offending node id. The gallery passes in both themes: **49 interactive nodes checked out of 521 total in each theme at 1440×900**.
- `Harness::render_gallery` renders every §3 component from fixtures, with the `ScrollArea` coverage limit stated in its doc comment.
- `tab_until_focused` drives Tab traversal from `tree.focus` and returns `None` on an unreachable name; Enter on `"New project"` yields `SidebarAction::NewProject` and Enter on `"Diff"` yields index 1.

## Task Commits

Each task was committed atomically:

1. **Task 1: Roles and labels at the constructors** - `a270c8f` (feat)
2. **Task 2: assert_controls_are_labelled and the gallery pass** - `7c469df` (test)
3. **Task 3: The icon-only button and the selected tab work from the keyboard** - `9a74d27` (test)
4. **Test-message ordering fix** - `e314936` (test)

**Plan metadata:** committed separately after this file (docs).

## Files Created/Modified

- `bins/client/src/ui/primitives.rs` - `Avatar` gains a `label` (initials fallback, `"Smutje"` for the agent) and declares `Role::Button`; `pill` declares its text.
- `bins/client/src/ui/sidebar.rs` - the `+` is named "New project"; `row` takes a label and reports selection; `dashed_button` reports its own label and enabled state.
- `bins/client/src/ui/top_bar.rs` - the palette button is "Command palette"; view buttons use their hint as the name; the presence stack passes `Participant.label` to each avatar.
- `bins/client/src/ui/executor_option.rs` - the row reports name, selection and selectability; the offline branch keeps the same labelled, inert node.
- `bins/client/src/ui/tabs.rs` - `WidgetInfo::selected(Role::Tab, true, active, label)` on every tab.
- `bins/client/src/ui/composer.rs` - the `TextEdit` reports `Role::TextInput` and "Message", with `enabled` read before the frame closure.
- `bins/client/src/ui/test_harness.rs` - `assert_controls_are_labelled`, `render_gallery`, `tab_until_focused` and five tests.

## Decisions Made

- The gate's `Role::Unknown` half is load-bearing and documented in the assertion: `is_input` alone omits `Unknown`, which is exactly how a custom-painted rect hides.
- Accessible names describe purpose, not glyphs: `"New project"`, `"Command palette"`, and the view button's hint.
- Sessions pass the title (not "running on desktop") as the row's name; the second line remains visible text.
- The positive gallery test calls the gate first and asserts it checked at least one interactive node, so neither a dropped `enable_accesskit` nor an empty tree can pass silently.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] A dropped `enable_accesskit` failed with the wrong message**
- **Found during:** Plan-level verification (Task 2's "must be an error, not a skip" criterion)
- **Issue:** The non-vacuity guard added alongside the gallery test ran before the label gate, so disabling `enable_accesskit` panicked with "no interactive nodes were visible" instead of the message naming `Context::enable_accesskit()`.
- **Fix:** Call `assert_controls_are_labelled` first, then the interactive-node count guard; the drop now fails with the accesskit message while the vacuity guard still runs for a present-but-empty tree.
- **Files modified:** `bins/client/src/ui/test_harness.rs`
- **Verification:** Temporarily commented out `enable_accesskit()`, observed the expected panic message, restored it, and re-ran `mbx test -p smutje-client ui::` (63 passed).
- **Committed in:** `e314936` (follow-up test commit; the guard itself landed in `7c469df`)

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** No scope creep; the fix only reorders two assertions so the failure message names the actual cause.

## Issues Encountered

None. The wasm32 client build emits one pre-existing `dead_code` warning for the native-only `Api::patch_json` helper; it is out of scope for this plan and does not fail the build command.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- FOUND-09's constructor metadata and tree assertion are in place for every later screen that reuses these components.
- The full keyboard-only sweep, focus order and streamed-output live regions remain Phase 9's; plan 10's tall gallery capture completes the node sweep this plan's 900 px viewport cannot.
- `tab_until_focused` is the reusable seam for the later keyboard sweep.

---
*Phase: 02-routing-layout-class-and-frame-test-harness*
*Completed: 2026-11-17*

## Self-Check: PASSED

- All seven source files exist on disk.
- Commits `a270c8f`, `7c469df`, `9a74d27`, `e314936` are ancestors of HEAD.
- `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings`, `mbx test -p smutje-client` (147 passed), `mbx test --workspace` (exit 0, 54 suites ok) and `mbx build -p smutje-client --target wasm32-unknown-unknown` all pass.
- The five plan acceptance commands pass; dropping `enable_accesskit()` was observed to panic with the message that names it.
