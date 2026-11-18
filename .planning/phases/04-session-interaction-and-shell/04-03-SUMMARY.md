---
phase: 04-session-interaction-and-shell
plan: 03
subsystem: ui
tags: [egui, completion-popup, composer, keyboard, mentions, slash-commands, palette]

requires:
  - phase: 04-02
    provides: "the frame harness (settle/click/type_text/press_with) and the reduced-motion/theme seams the composer's frame tests drive"
provides:
  - "composer::Submit, classify, composer_id, slash_of, trailing_word"
  - "Composer::show under egui::CompletionPopup with @ and / suggestions"
  - "editor_util::project_paths and editor_util::mention_paths"
  - "ui_main::slash_commands as the single / table, with slash_kind as its dispatcher map"
affects: [04-04, 04-08]

actuals:
  tokens: 12637
  tasks: 3
  commits: 3
  plan_head_before: 7a02ac94dc3b7a93e803b75b91e1f7ef5e83a738
  plan_head_after: 73a96ed36c883988ec3c6872cb354f57350a4c2f

tech-stack:
  added: []
  patterns:
    - "One exact-match key decision before the widget, mutating the real InputState"
    - "Per-composer egui temp-memory key derived from composer_id(session)"
    - "A single projection table (slash_commands) with a totality test, instead of parallel lists"

key-files:
  created: []
  modified:
    - bins/client/src/ui/composer.rs
    - bins/client/src/editor_util.rs
    - bins/client/src/ui_editor.rs
    - bins/client/src/ui_main.rs

key-decisions:
  - "Enter's meaning is decided by one `classify(&mut InputState, popup_was_open)` using exact modifier tests; nothing calls consume_key/consume_shortcut, because both match logically and would eat Shift+Enter (the shipped bug)"
  - "The submit event is removed from `input.events`, not intercepted after the fact: the TextEdit reads a clone of the filtered events, so removal is the only thing it cannot undo"
  - "The popup gate reads last frame's `is_open` from temp memory keyed by `composer_id(session).with(\"mention_open\")`, so two mounted composers cannot share it and the Enter that opens the popup still belongs to the field"
  - "`egui::CompletionPopup` is used as shipped rather than hand-rolled; `TextEdit::interactive(enabled)` replaces `ui.add_enabled` because the popup takes a TextEdit, not a widget response"
  - "`trailing_word` returns None when the buffer ends with whitespace, so the empty-mention hint never describes a word the caret has left"
  - "`slash_commands()` is the one table and `slash_kind` the one map to PaletteActionKind; palette_actions derives its command rows from the table and SLASH_LABELS rather than repeating them"
  - "`project_paths` is the only tree walk (finder + mention list); `mention_paths` adds live-diff keys and read/edit/write tool-call paths so an unexpanded directory is still mentionable"

requirements-completed: [SESSION-05]

coverage:
  - id: D1
    description: "Enter submits, Shift+Enter inserts a newline, Cmd/Ctrl+Enter submits, and each is decided by an exact modifier test in one function"
    requirement: SESSION-05
    verification:
      - kind: unit
        ref: "bins/client/src/ui/composer.rs#enter_submits_and_removes_the_key"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/composer.rs#shift_enter_is_a_newline_and_stays_for_the_widget"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/composer.rs#cmd_enter_and_ctrl_enter_submit"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/composer.rs#alt_enter_is_not_a_submit"
        status: pass
      - kind: unit
        ref: "mbx test -p smutje-client ui::composer::"
        status: pass
    human_judgment: false
  - id: D2
    description: "An open popup or an IME composition owns Enter, so accepting a suggestion never also submits the draft"
    requirement: SESSION-05
    verification:
      - kind: unit
        ref: "bins/client/src/ui/composer.rs#an_open_popup_owns_enter"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/composer.rs#an_ime_composition_owns_enter"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/composer.rs#typing_a_mention_and_pressing_enter_accepts_it"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/composer.rs#shift_enter_does_not_accept_the_mention"
        status: pass
    human_judgment: false
  - id: D3
    description: "`@` completes file paths from the client's loaded set and `/` completes client-local command names, both through one CompletionPopup, with the accepted text replacing the word in place"
    requirement: SESSION-05
    verification:
      - kind: unit
        ref: "bins/client/src/ui/composer.rs#the_slash_popup_lists_only_the_commands_it_was_given"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/composer.rs#trailing_word_reads_the_last_token"
        status: pass
    human_judgment: false
  - id: D4
    description: "An unmatched `@word` says it matched no loaded file instead of showing nothing"
    requirement: SESSION-05
    verification:
      - kind: unit
        ref: "bins/client/src/ui/composer.rs#an_unmatched_mention_says_what_it_searched"
        status: pass
    human_judgment: false
  - id: D5
    description: "`editor_util::project_paths` is the single tree walk shared by the editor finder and the mention list, and `mention_paths` merges the session's touched paths into it"
    requirement: SESSION-05
    verification:
      - kind: unit
        ref: "bins/client/src/editor_util.rs#project_paths_walks_the_loaded_tree_once"
        status: pass
      - kind: unit
        ref: "bins/client/src/editor_util.rs#mention_paths_adds_what_the_session_touched"
        status: pass
      - kind: unit
        ref: "mbx test -p smutje-client ui:: (the editor finder still resolves)"
        status: pass
    human_judgment: false
  - id: D6
    description: "Every `/` name resolves to a PaletteActionKind that run_palette dispatches, and no name maps to a project/session entry"
    requirement: SESSION-05
    verification:
      - kind: unit
        ref: "bins/client/src/ui_main.rs#every_slash_command_has_a_dispatched_action"
        status: pass
      - kind: unit
        ref: "mbx test -p smutje-client ui_main::"
        status: pass
    human_judgment: false
  - id: D7
    description: "The popup renders above the composer field, reads legibly, and does not cover the field or the transcript at each layout size"
    verification: []
    human_judgment: true
    rationale: "No test asserts the popup's geometry or legibility — the frame tests assert the observable consequence (accepted text, send flag) by design. Placement above a bottom-of-screen composer with a flip when there is no room is egui's RectAlign::TOP_START behaviour and needs a human to look at it once."

duration: 9 min
completed: 2026-11-18
status: complete
---

# Phase 4 Plan 3: Composer Keys and Completions Summary

**Enter submits, Shift+Enter newlines and Cmd/Ctrl+Enter submits by one exact-match decision, with `@` file and `/` command completion from the paths and the palette the client already owns**

## Performance

- **Duration:** 9 min
- **Started:** 2026-11-18T15:17:29Z
- **Completed:** 2026-11-18T15:25:32Z
- **Tasks:** 3
- **Files modified:** 4 (1,035 insertions, 119 deletions)

## Accomplishments

- `ui/composer.rs::classify` replaces `consume_key(Modifiers::NONE, Key::Enter)`. It is the only place Enter's meaning is decided, uses exact modifier tests, removes only the submit events from the real `InputState`, and leaves Shift+Enter in place for the `TextEdit`'s own `return_key`. Fifteen composer tests assert both the returned variant and the surviving event count.
- The composer's `TextEdit` now runs under `egui::CompletionPopup` with `composer_id(session)` as its id. One popup serves both sigils: `@` ranks the client's loaded paths, `/` filters the given command table and only at the start of the buffer, and an accepted suggestion replaces the word with its sigil intact.
- The popup's open state is written to temp memory under the composer id and read back before the widget, so the accept key never also submits and two mounted composers never share the state.
- `editor_util::project_paths` lifts the tree walk out of `ui_editor` so the file finder and the mention list share one rule; `mention_paths` adds the session's live diffs and the paths of its read/edit/write tool calls, so a file the agent just touched is mentionable before its directory is expanded.
- `ui_main::slash_commands()` is the single `/` table. `palette_actions()` derives its command rows from it, `slash_kind` is the one map to `PaletteActionKind`, and a totality test fails if a name is advertised with nothing to run, if the table drops below eight entries, or if a representative `ToggleLeft` dispatch stops flipping `left_open`.

## Task Commits

Each task was committed atomically:

1. **Task 1: The key decision as four pure functions** - `75a36c4` (feat)
2. **Task 2: The popup in the widget, and the honest empty mention** - `bd4e41e` (feat)
3. **Task 3: The two real sources — loaded paths and the palette's own commands** - `73a96ed` (feat)

## Verification

| Command | Result |
|---|---|
| `mbx test -p smutje-client ui::composer::` | 15 passed, 0 failed |
| `mbx test -p smutje-client ui_main::` | 11 passed, 0 failed |
| `mbx test -p smutje-client editor_util::` | 10 passed, 0 failed |
| `mbx test -p smutje-client ui::` | 134 passed, 1 ignored, 0 failed |
| `mbx test -p smutje-client` | 269 passed, 1 ignored, 0 failed |
| `mbx test --workspace` | 54 suites, all ok |
| `mbx clippy -p smutje-client --all-targets -- -D warnings` | clean |
| `mbx clippy --workspace --all-targets -- -D warnings` | clean |
| `mbx fmt --all` | clean |
| `mbx build -p smutje-client --target wasm32-unknown-unknown` | ok (one pre-existing `api.rs::patch_json` dead-code warning, untouched by this plan) |
| `mbx build -p smutje-protocol --target wasm32-unknown-unknown` | ok |

## Files Created/Modified

- `bins/client/src/ui/composer.rs` - `Submit`/`classify`/`composer_id`/`slash_of`/`trailing_word`, the `SlashCommand` type, the `suggestions`/`slash`/`session` props, the `CompletionPopup` wiring, the empty-mention hint, and seventeen tests (pure plus five frame tests)
- `bins/client/src/editor_util.rs` - `project_paths` (the lifted walk) and `mention_paths` (tree plus session-touched paths), with two unit tests
- `bins/client/src/ui_editor.rs` - `open_finder` points at `editor_util::project_paths`; the private `collect_project_paths` is deleted
- `bins/client/src/ui_main.rs` - `slash_commands()`, `SLASH_LABELS`, `slash_kind()`, `palette_actions` deriving its command rows from the table, `PaletteActionKind`/`run_palette` widened to `pub(crate)`, and the totality test

## Decisions Made

- **Exact match, event removal, no `consume_key`.** `consume_key` matches logically, so a prior `consume_key(NONE, Enter)` swallows Shift+Enter — the shipped bug. `classify` tests `modifiers.is_none()` and removes only the submit events, because the `TextEdit` reads a *clone* of the filtered events and nothing else can stop it.
- **The popup gate is one frame behind on purpose.** `popup_was_open` comes from temp memory, so the Enter that opens the popup still belongs to the field and only the next Enter is the popup's. This is egui's documented behaviour, not a workaround.
- **`interactive(enabled)` rather than `add_enabled`.** `CompletionPopup::show` takes a `TextEdit`, so the disabled state is expressed on the builder; the AccessKit label `"Message"` moved onto `out.text_edit.response`.
- **The popup id is the session, not a counter.** A counter would make popup state depend on paint order and let two composers (session and agent chat) share a focus slot.
- **`trailing_word` stops at trailing whitespace.** The plan said "the last whitespace-delimited token"; without the guard the empty-mention hint describes a word the caret has already left, and would paint while the popup is closed.
- **`slash_of` rejects a `/` inside the name.** `//` must be prose, and `/a/b` is a path; a command name is one bare word.
- **The palette copies no list.** `palette_actions` zips `slash_commands()` with `SLASH_LABELS`, so adding a command is one table edit plus one label; the totality test is what keeps `slash_kind` in step.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Items whose production caller lands in plan 04 need a documented `dead_code` allow**
- **Found during:** Task 1 (and again in Task 2/3 as the wiring moved forward)
- **Issue:** `smutje-client` is a binary target, and the plan splits the composer's pure logic (Task 1) from its wiring (Task 2) and its data sources (Task 3) from the *screen* that supplies them (plan 04). Between those points `classify`, `composer_id`, `slash_of`, `trailing_word`, `mention_paths`, and the `session`/`suggestions`/`slash` props are reached only by tests, so the task's own gate — `clippy --all-targets -- -D warnings` — fails with `dead_code`.
- **Fix:** `#[allow(dead_code)]` with a comment naming the next plan, applied per item. Task 2 removed the seven that its wiring made live; the five still waiting on plan 04 (`Composer::session`, `Composer::suggestions`, `Composer::slash`, `slash_of`, `mention_paths`) keep theirs. Plan 04 should delete them with the wiring.
- **Files modified:** `bins/client/src/ui/composer.rs`, `bins/client/src/editor_util.rs`
- **Verification:** `mbx clippy -p smutje-client --all-targets -- -D warnings` is clean, and `mbx clippy --workspace --all-targets -- -D warnings` is clean.
- **Committed in:** `75a36c4` (introduced), `bd4e41e` (seven removed), `73a96ed` (`mention_paths` added)

**2. [Rule 2 - Missing Critical] Added a composer-id divergence test for T-04-08**
- **Found during:** Task 2 review
- **Issue:** The plan's threat register rates "the popup gate is keyed by the composer id, so two composers cannot share it" as *high*, but the listed tests never assert that two sessions (or a session and the agent chat) actually get different ids.
- **Fix:** `two_sessions_get_two_composer_ids` asserts `composer_id` is stable for one session and distinct across two sessions and across `None`.
- **Files modified:** `bins/client/src/ui/composer.rs`
- **Verification:** `mbx test -p smutje-client ui::composer::` — 15 passed.
- **Committed in:** `bd4e41e`

**3. [Rule 1 - Bug] `trailing_word` had to ignore a completed word**
- **Found during:** Task 1
- **Issue:** Read literally ("the last whitespace-delimited token of the buffer"), `trailing_word("@zzz ")` returns `"@zzz"`, so the empty-mention hint would paint after the viewer had already moved past the word — a hint about text the caret has left.
- **Fix:** return `None` when the buffer ends with whitespace, with the reason in the doc comment and a test case.
- **Files modified:** `bins/client/src/ui/composer.rs`
- **Verification:** `trailing_word_reads_the_last_token`.
- **Committed in:** `75a36c4`

**4. [Rule 3 - Blocking] `ui.available_width()` cannot be called inside `CompletionPopup::show`'s argument list**
- **Found during:** Task 2
- **Issue:** `show(ui, …)` takes `&mut Ui` as an ordinary argument, and two-phase borrows only cover an autoref receiver. Inlining `.desired_width(ui.available_width())` as the plan wrote it is a borrow error.
- **Fix:** hoist `let width = ui.available_width();` above the frame and pass `width`.
- **Files modified:** `bins/client/src/ui/composer.rs`
- **Verification:** `mbx build -p smutje-client` and the wasm32 build.
- **Committed in:** `bd4e41e`

**5. [Rule 3 - Blocking] The popup state has to be captured into a local inside the frame closure**
- **Found during:** Task 2
- **Issue:** `out.is_open` only exists inside the frame's `show` closure, and reading it into the composer's own state needs a mutable binding that outlives the closure.
- **Fix:** `let mut mention_open = false;` before the frame, set inside, written to temp memory after. No behaviour differs from the plan.
- **Files modified:** `bins/client/src/ui/composer.rs`
- **Verification:** the accept test proves the gate works across the `press` pass boundary.
- **Committed in:** `bd4e41e`

---

**Total deviations:** 5 auto-fixed (2 missing critical/blocking split as above; 3 blocking, 1 bug, 1 missing-critical)
**Impact on plan:** All five are mechanical or correctness-driven; none changes a deliverable. The `dead_code` allows are the one piece of scaffolding the plan's task split forces, and they are named so plan 04 removes them rather than inheriting them silently.

## Issues Encountered

- `mbx deny check` is unavailable in this environment (`error: no such command: deny`). The AGENTS.md gate could not be run; this plan adds no dependency and touches no manifest, so the licence set is unchanged.
- `mbx build -p smutje-client --target wasm32-unknown-unknown` reports one pre-existing `dead_code` warning for `Api::patch_json` (`bins/client/src/api.rs:702`). It predates this plan and is out of scope.

## Auth Gates

None.

## Known Stubs

None. The composer's `@` list is empty until a screen passes `mention_paths` (plan 04) — that is the documented `dead_code` carry-over, not a stub: the widget paints no suggestion it cannot source, and the empty mention says so.

## Next Phase Readiness

- Plan 04 can wire `ui_session.rs` to `Composer` with `composer_id(session)`, `mention_paths(&files, &session)` and `slash_commands()`, resolve a submitted `/name` through `slash_of` + `slash_kind` + `run_palette`, and delete the five `#[allow(dead_code)]` attributes.
- Plan 08's phone tests address the composer by the AccessKit name `"Message"`, which is unchanged and still on `out.text_edit.response`.
- No blockers.

---
*Phase: 04-session-interaction-and-shell*
*Completed: 2026-11-18*

## Self-Check: PASSED

- All four modified files exist on disk.
- All three task commits (`75a36c4`, `bd4e41e`, `73a96ed`) are ancestors of HEAD.
- Every plan-level `<verification>` command was re-run and passed (table above).
- `commits: 3` is measured from the plan ledger base `7a02ac94`, not narrated.
