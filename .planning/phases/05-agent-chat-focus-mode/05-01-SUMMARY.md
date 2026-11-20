---
phase: 05-agent-chat-focus-mode
plan: 01
subsystem: ui
tags: [egui, density, route, frame-tests, in-flight, source-scan]

# Dependency graph
requires:
  - phase: 03-session-transcript
    provides: "chat_stream::items as the only part→row mapping, the item painter, the permission/composer chrome"
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "Screen::AgentChat, LayoutClass, Harness/Capture, fixtures, the breadcrumb back path"
provides:
  - "ui_session::Density (Roomy/Compact), collapsed_detail, collapses_in_compact, the parameterised chat_items_ui/paint_item/tool_run_ui"
  - "ui_agent_chat::agent_chat_route: 44 px header band, clamped 880 px centred column, shared composer/prompt chrome, per-route scroll salt"
  - "ui_agent_chat::activity_label/activity_line/call_target, painted from chat_stream::in_flight"
  - "chat_stream::{InFlight, in_flight}: the newest unanswered call, silenced by later prose and by a non-Active session"
  - "ui_main: the shell-panel drop on Screen::AgentChat and the LEFT/RIGHT/TERM, mobile-tab and context-strip suppression"
  - "the session header's FOCUS control (44 px floor at phone width)"
affects: [05-02 sidebar, 05-03 thinking auto-collapse, 05-04 fixtures and the FOUND-10 floor, 05-05 phone floor walk, 05-06 phase gate]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "One painter, two densities: the item walk takes a Density and both routes call it (D-47)"
    - "Collapsed-row state in egui temp memory keyed by an absolute Id::unique(ItemKey) (D-50)"
    - "A source scan that reads the production half of a module to forbid a second part walk"

key-files:
  created:
    - bins/client/src/ui_agent_chat.rs
  modified:
    - bins/client/src/ui_session.rs
    - bins/client/src/ui_main.rs
    - bins/client/src/main.rs
    - bins/client/src/chat_stream.rs

key-decisions:
  - "Density threads as a plain Copy enum argument; Roomy is the default, so the session screen's pixels do not move (D-30)"
  - "The collapsed row's open state is stored under Id::unique((\"focus-row-open\", ItemKey)) — Id::new is deprecated in egui 0.37"
  - "The focus header body uses horizontal_centered, not horizontal: egui 0.37's horizontal allocates only interact_size.y"
  - "The D-47 scan reads the production half of ui_agent_chat.rs, because Task 4's frame tests must construct Parts to reach a frame"
  - "The focus route's live status line is chrome in the column's bottom panel, never a StreamItem"

requirements-completed: [CHAT-01, CHAT-04]

# Metrics
duration: 40min
completed: 2026-11-20
---

# Phase 5 Plan 01: Agent chat focus mode — the tracer Summary

**`Screen::AgentChat` now paints the open session's transcript through the session screen's own item painter at a second density, inside an 880 px clamped column under a measured 44 px header, with the shell's panels and their toggles dropped and §4.2's live status line sourced from the one call actually in flight.**

## Performance

- **Duration:** ~40 min
- **Started:** 2026-11-20T22:30Z (first read pass)
- **Completed:** 2026-11-20T23:07Z
- **Tasks:** 4/4
- **Files modified:** 5 (1 created)

## Accomplishments

- `ui_session::Density` (`Roomy` default, `Compact`) threaded through `chat_items_ui` → `paint_item` → `tool_run_ui`, with the expanded body factored into `expanded_tool_run_ui` so it exists once. The session route passes `Density::Roomy` and its pixels are unchanged (`the_session_route_keeps_its_roomy_card`).
- Compact density collapses a `Shell`/`Card` row to one clickable line (`collapsed_detail`, `collapses_in_compact`) that expands the existing component in place, with the open state in egui temp memory keyed by `ItemKey`; `task` cards stay open by name.
- `ui_agent_chat.rs`: the 44 px header band, the computed 880 px clamp + centring pad, the shared `composer_ui`/`permissions_ui` chrome above a distinct transcript salt, and no jump-to-latest overlay.
- `ui_main.rs` drops the left/right/terminal panels, the phone tab bar and the compact context strip/drawer on `Screen::AgentChat`, and `top_bar_buttons` returns `SET`+`REFRESH` only there. The `agent_chat_route` placeholder is deleted (whole method).
- The session header gains a `FOCUS` control with the 44 px phone floor and the accessible name "Focus mode"; Escape leaves the route; the session crumb is the only exit.
- `chat_stream::in_flight` returns the newest unanswered call only while no `Text`/`Reasoning` follows it and the session is `Active`; todo calls are never named. `activity_line` paints it through `ui::message::live_status` at a constant phase.

## Task Commits

1. **Task 1: `Density`, the parameterised painter, and the one-line summary of a box** — `1640f12` (feat)
2. **Task 2: the focus route — header band, clamped centred column, shared composer and prompt chrome** — `d588207` (feat)
3. **Task 3: the session-header control, the exit pair, and the scan that forbids a second painter** — `cd110d9` (feat)
4. **Task 4: the live status line — the tool in flight, named by its own input** — `21dc9ca` (feat)

## Files Created/Modified

- `bins/client/src/chat_stream.rs` — `InFlight`, `in_flight`, and its unit table test.
- `bins/client/src/ui_session.rs` — `Density`, `collapsed_detail`, `collapses_in_compact`, the `pub(crate)` painter, `pub(crate)` `composer_ui`/`permissions_ui`/`selected_model_row`, the `FOCUS` control, three unit tests.
- `bins/client/src/ui_agent_chat.rs` (new) — the route, header, column, `call_target`, `activity_label`, `activity_line`, and 12 tests.
- `bins/client/src/ui_main.rs` — panel-drop guard, control suppression, the deleted placeholder, `every_route_replaces_the_frame` signature.
- `bins/client/src/main.rs` — `mod ui_agent_chat;`.

## Decisions Made

- See frontmatter `key-decisions`; each is also argued in the code it governs.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Deprecated API] `egui::Id::new` cannot compile under `-D warnings`**
- **Found during:** Task 1
- **Issue:** The plan's collapsed-row snippet uses `egui::Id::new(("focus-row-open", key))`; `Id::new` is `#[deprecated]` in egui 0.37 (`id.rs:101`) and the repo already documents this (`router.rs` test comment).
- **Fix:** `egui::Id::unique(("focus-row-open", key))`. `Id::new` delegates to `Id::unique`, so the id value and the behaviour are identical.
- **Files modified:** `bins/client/src/ui_session.rs`
- **Committed in:** `1640f12`

**2. [Rule 1 - Bug] `ui.horizontal` does not centre in the band, so the header measured 13 pt off a 44 px band**
- **Found during:** Task 2 (`the_focus_header_is_exactly_44_px` measured 73 against an expected 82)
- **Issue:** egui 0.37's `Ui::horizontal` allocates a row of `spacing.interact_size.y` (24 pt) at the *top* of its parent (`ui.rs:2500-2505`), so the plan's claim that "(which centres vertically in the band)" is false for this version. The plan's own intent — the title's centre *is* the band's centre — needs the helper that fills the band.
- **Fix:** `ui.horizontal_centered(...)`, which allocates the band's full height and centres its items (`ui.rs:2444-2459`). The 44 px assertion now passes at 81.5 vs 82.0; switching to `horizontal_top` still fails, which is the guard the plan wanted.
- **Files modified:** `bins/client/src/ui_agent_chat.rs`
- **Committed in:** `d588207`

**3. [Rule 1 - Bug] The column height was read inside `ui.horizontal`, giving the transcript 24 pt**
- **Found during:** Task 2 (the AgentChat frame painted exactly one transcript row)
- **Issue:** For the same reason as deviation 2, `ui.available_height()` *inside* the closure returns the 24 pt row, so `allocate_ui_with_layout(vec2(column, ui.available_height()))` gave the column 24 pt and the scroll area showed only the last row.
- **Fix:** Read `available` width and height before the `ui.horizontal` call and pass the captured height.
- **Files modified:** `bins/client/src/ui_agent_chat.rs`
- **Committed in:** `d588207`

**4. [Rule 3 - Blocking] `Density::Compact` had no constructor after Task 1**
- **Found during:** Task 1 clippy (dead_code under `-D warnings`)
- **Issue:** The focus route that constructs `Compact` lands in Task 2, so the bin target had no constructor between the two commits.
- **Fix:** A temporary `#[allow(dead_code, reason = ...)]` on the variant, removed in Task 2 when `focus_column` constructs it. (The same shape `main.rs` already carries for `mod router`.)
- **Files modified:** `bins/client/src/ui_session.rs`
- **Committed in:** `1640f12` (added) / `d588207` (removed)

**5. [Rule 2 - Falsifiability] The plan's `rect_of("LEFT")` assertion can never fail**
- **Found during:** Task 2
- **Issue:** The plan's `the_focus_route_paints_no_panel_toggles` asserts `rect_of("LEFT"/"RIGHT"/"TERM")` is `None`. The top bar's view buttons register their *hint* as the accessible name (`top_bar.rs:118-124` calls `response.widget_info(... button.hint)`), so those nodes have no label equal to "LEFT" on **any** route — the assertion would pass even with the toggles still painted.
- **Fix:** Kept the plan's `rect_of` assertions (they still hold) and added painted-text assertions (`texts` contains no `"LEFT"`), which is the half that fails when the control is drawn. The test's doc comment names the reason. The mobile-tab half (`Sessions`/`Chat`/`Files`) is genuinely falsifiable through `rect_of` because those buttons keep their own text as the accessible name, and it is asserted both ways.
- **Files modified:** `bins/client/src/ui_agent_chat.rs`
- **Committed in:** `d588207`

**6. [Blocking - plan internally inconsistent] The Task 3 scan forbids `Part::` in the whole file, but Task 4's own tests must construct a `Part`**
- **Found during:** Task 4 (the scan failed on its own file: `found "Part::"`)
- **Issue:** Task 3 requires `ui_agent_chat.rs` to contain no `Part::`; Task 4 requires two frame tests *in that file* to fold `Part::ToolResult`/`Part::ToolCall` into the app to reach a specific frame. There is no form of the fold that avoids naming a `Part` variant, so the two instructions cannot both hold for the whole file.
- **Fix:** The scan now reads the **production half** (everything before `#[cfg(test)]`) and asserts as a premise that it actually read the route (`fn agent_chat_route`). The needles stay fragment-built. This keeps the must-have — the *painter* names no row — without weakening it: a second walk would live in the production half.
- **Files modified:** `bins/client/src/ui_agent_chat.rs`
- **Committed in:** `21dc9ca`

**7. [Rule 2 - Falsifiability] The 44 px test derived its expectation from the value under test**
- **Found during:** Task 2
- **Issue:** `band_top + HEADER_HEIGHT / 2.0` follows `HEADER_HEIGHT` wherever it goes, so changing the constant to 60 would keep the test green — the plan's stated failure mode ("a 60 px header fails by 8 pt") only holds when the 60 comes from somewhere other than the constant.
- **Fix:** One added assertion restates §4.2's literal in the test (`assert_eq!(HEADER_HEIGHT, 44.0)`), with a comment saying why; the measured-centre assertion is otherwise exactly as planned.
- **Files modified:** `bins/client/src/ui_agent_chat.rs`
- **Committed in:** `d588207`

### Plan prose that did not match the tree

- The plan says "Replace the **two** `ui.add_space(space::P8)` calls in `chat_items_ui`" but keeps the empty-state `P8`. There is exactly **one** row-gap `P8` in that function (the other is the empty-state block); only it became `density.row_gap()`.
- The plan names `a_tone_less_sidebar_paints_no_dot` as the precedent for the measured-baseline shape delta. **No such test exists in this tree** (`grep` finds nothing). The pattern was implemented directly; I verified it is falsifiable by temporarily replacing `live_status` with `ui.label("●"); ui.label(label);` — the delta became 0 and the test failed naming both counts (`with 38 (95 shapes, 57 texts) against 38 (93 shapes, 55 texts)`).
- The plan's `context` block lists `bins/client/src/ui_agent_chat.rs` as an existing source of truth; it did not exist. Task 2's own text ("new file") is the accurate one, and nothing beyond `ui_main::agent_chat_route` was deleted.

## Issues Encountered

- **The FOUND-10 floor moved (expected, resolved by 05-04).** `ui/screen_tests.rs` measures its floor from `fixtures::empty()` on `Screen::AgentChat`; dropping the shell panels takes that frame from 34 texts to 15, so the floor is now much weaker (not stronger) even though the matrix is still green (Projects 36 ≥ 17). Plan 05-04 Task 2 re-bases `floor()` to `FirstRun` and removes `AgentChat` from `is_title_only`; until then the matrix passes for a weaker reason than it used to.
- `ui/screen_tests.rs` still needs no edit for this plan: its `AgentChat` signature `"AGENT CHAT"` is satisfied by the no-session focus body, which paints `primitives::section_label(ui, "Agent chat", ...)` (uppercased) followed by `"No session is open."`.
- An untracked `animation-sample/` directory exists in the worktree and predates this plan; it was left untouched.

## Verification

Every command ran through `mbx`, from `/Users/scheffel.m/workspace/smutje`.

| Command | Result |
|---|---|
| `mbx test -p smutje-client ui_session::` (after Task 1) | 18 passed, 0 failed |
| `mbx test -p smutje-client ui_agent_chat::` (after Task 2) | 7 passed, 0 failed |
| `mbx test -p smutje-client ui_main::tests::every_route_replaces_the_frame` (after Task 2) | 1 passed, 0 failed |
| `mbx test -p smutje-client ui_agent_chat::` (after Task 3) | 9 passed, 0 failed |
| `mbx test -p smutje-client ui_session::` (after Task 3) | 18 passed, 0 failed |
| `mbx test -p smutje-client chat_stream::` (after Task 4) | 15 passed, 0 failed |
| `mbx test -p smutje-client ui_agent_chat::` (after Task 4) | 12 passed, 0 failed |
| `mbx clippy -p smutje-client --all-targets -- -D warnings` | clean |
| `mbx test -p smutje-client` (full) | 344 passed, 0 failed, 1 ignored |
| `mbx build -p smutje-client --target wasm32-unknown-unknown` | clean |
| `mbx fmt --all` then `mbx fmt --all -- --check` | clean |

Must-fail checks performed (temporarily broken, observed failing, reverted):

- A hand-rolled `"●"` + label instead of `live_status` → `the_activity_line_names_the_tool_in_flight` failed with the one-shape delta assertion.
- Dropping the `prose_after` clause → both `in_flight_is_only_a_call_no_result_answers_on_an_active_session` (Text-after row) and the first sub-case of `an_idle_or_prose_only_frame_paints_no_activity_line` failed.
- The D-47 scan failed on its own file the moment the test half legitimately named `Part::` — which is how deviation 6 was found.

## New test names and what they assert

- `ui_session::tests::a_compact_row_gap_is_tighter_than_the_roomy_one` — Compact < Roomy, both rungs of `theme::space`, `Density::default() == Roomy`.
- `ui_session::tests::a_collapsed_detail_prefers_counts_then_the_outcome` — counts beat output; `failed` for an error; first line for a success; `None` with no result; `ok` for a blank success.
- `ui_session::tests::a_task_card_keeps_its_card_shape_in_compact_density` — the six-row `collapses_in_compact` table including `task → false`.
- `ui_agent_chat::tests::the_focus_route_paints_the_same_prose_and_tool_rows` — both routes paint the user line, the agent paragraph and the `read` target.
- `ui_agent_chat::tests::the_focus_column_is_clamped_and_centred` — composer ≤ 881 px, ≥ 0.85 × 880, centre within 40 pt of 720.
- `ui_agent_chat::tests::the_session_route_keeps_its_roomy_card` — the session route paints `retry_forever();` with no click.
- `ui_agent_chat::tests::a_click_on_a_collapsed_row_expands_the_full_component` — body absent, `+4 −1` present, "Expand edit …" clickable, click paints the patch, second click removes it, on one `Harness`.
- `ui_agent_chat::tests::the_focus_route_paints_no_panel_toggles` — no LEFT/RIGHT/TERM text or node at 1440 (SET stays); no Sessions/Chat/Files text or node at 390.
- `ui_agent_chat::tests::a_permission_prompt_paints_above_the_composer_in_focus_mode` — title and `bash` chip painted, `Allow once`.bottom ≤ `Message`.top.
- `ui_agent_chat::tests::the_focus_header_is_exactly_44_px` — `HEADER_HEIGHT == 44.0` and the title's centre within 4 pt of `TOP_BAR + P12 + 22`.
- `ui_agent_chat::tests::the_focus_route_matches_no_stream_item_variant` — production half names no `StreamItem::`/`Part::` and does contain `chat_items_ui(`.
- `ui_agent_chat::tests::focus_mode_opens_from_the_session_header_and_escape_does_not_close_it` — the header control opens the route at 1440 and 390, Escape leaves it, the session crumb returns to `Screen::Session`.
- `ui_agent_chat::tests::an_activity_label_uses_the_tools_own_target_and_never_a_guess` — the seven-row label table.
- `ui_agent_chat::tests::the_activity_line_names_the_tool_in_flight` — `Reading crates/sync/src/push.rs…` painted; result folded → sentence gone and exactly one non-text shape fewer; newer `edit` call → `Writing crates/sync/src/push.rs…`.
- `ui_agent_chat::tests::an_idle_or_prose_only_frame_paints_no_activity_line` — four silent frames (prose after the call, completed, idle with a lost result, waiting for permission), with shape deltas on the first three.
- `chat_stream::tests::in_flight_is_only_a_call_no_result_answers_on_an_active_session` — one positive, one prose-before positive, and seven negatives.

## Known Stubs

None. The header paints only what resolves (no Share control at all, per D-45); the context figure is plan 05-02's and is not painted yet rather than painted as a placeholder.

## Self-Check: PASSED

- Created `bins/client/src/ui_agent_chat.rs` — FOUND.
- `git log` contains `1640f12`, `d588207`, `cd110d9`, `21dc9ca` — FOUND.
- `mbx test -p smutje-client` 344/0 after the last commit — PASSED.
