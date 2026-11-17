---
phase: 03-session-transcript
verified: 2026-11-17T23:23:18Z
status: human_needed
score: 20/21 must-haves verified
covered_files:
  - .planning/phases/03-session-transcript/03-01-PLAN.md
  - .planning/phases/03-session-transcript/03-01-SUMMARY.md
  - .planning/phases/03-session-transcript/03-02-PLAN.md
  - .planning/phases/03-session-transcript/03-02-SUMMARY.md
  - .planning/phases/03-session-transcript/03-03-PLAN.md
  - .planning/phases/03-session-transcript/03-03-SUMMARY.md
  - .planning/phases/03-session-transcript/03-04-PLAN.md
  - .planning/phases/03-session-transcript/03-04-SUMMARY.md
  - .planning/phases/03-session-transcript/03-05-PLAN.md
  - .planning/phases/03-session-transcript/03-05-SUMMARY.md
  - .planning/phases/03-session-transcript/03-06-PLAN.md
  - .planning/phases/03-session-transcript/03-06-SUMMARY.md
  - .planning/phases/03-session-transcript/03-07-PLAN.md
  - .planning/phases/03-session-transcript/03-07-SUMMARY.md
  - .planning/phases/03-session-transcript/03-08-PLAN.md
  - .planning/phases/03-session-transcript/03-08-SUMMARY.md
  - bins/client/src/app.rs
  - bins/client/src/chat_stream.rs
  - bins/client/src/main.rs
  - bins/client/src/reducer.rs
  - bins/client/src/state.rs
  - bins/client/src/theme.rs
  - bins/client/src/ui/composer.rs
  - bins/client/src/ui/fixtures.rs
  - bins/client/src/ui/markdown.rs
  - bins/client/src/ui/mod.rs
  - bins/client/src/ui/screen_tests.rs
  - bins/client/src/ui/test_harness.rs
  - bins/client/src/ui/text.rs
  - bins/client/src/ui/todo_list.rs
  - bins/client/src/ui_context.rs
  - bins/client/src/ui_editor.rs
  - bins/client/src/ui_session.rs
  - docs/decisions.md
covered_digest: "v4:sha256:8fbea1b6d67e2c75f6e0c58335643b7bb1a90cccebe817d7f2b2f6f4b2657bf0"
behavior_unverified: 0
overrides_applied: 0
human_verification:
  - test: "Open a long session mid-stream, scroll up two screens, let a turn run, then press `↓ latest`"
    expected: "The view does not move while output arrives; the control appears only while scrolled up; pressing it lands at the true bottom and the follow re-arms for subsequent output"
    why_human: "The harness can inject a wheel event and assert an offset delta < 1 pt, which it does; whether the follow *feels* pinned, and whether it re-arms after the animated jump, is a judgement no frame test makes"
  - test: "Read a message containing prose, a heading, a list, a quote and a fenced block at 1440×900 and 390×844 in both themes"
    expected: "Contrast, spacing and the code fence read correctly against docs/ui-design.md §3; the unsupported `Pre` block is legible rather than clipped into nothing"
    why_human: "Tokens are contrast-gated and the frame tests prove the text is present, but a blockquote's tint and a fence's ground need an eye at both sizes"
  - test: "Resize 900 → 690 px with a permission prompt pending"
    expected: "The prompt stays pinned above the composer and remains reachable in the Compact overlay band"
    why_human: "A frame test proves the prompt is above the composer at 1440; the 700–900 px overlay is a layout judgement with the panel floating over the column"
  - test: "Serve the wasm build, open a session and watch a turn stream"
    expected: "The transcript paints the same rows, markdown and scroll behaviour in a browser as on desktop (the roadmap's desktop **and** browser acceptance pattern)"
    why_human: "Only a real browser exercises the wasm build, the socket and the rasteriser"
  - test: "Open a session mid-turn; let the turn finish; reload the client"
    expected: "The header shows the last *completed* turn (never a number the checkpoint log cannot support), increments by exactly one when the turn finishes, and reads the same `turn N · jj <change>` after the reload"
    why_human: "The automated tests pin the absence case, the present case and the counter, but not the off-by-one reading or the replay path across a real reload (A2's recorded risk)"
  - test: "On a machine with cargo-deny installed, run `mbx deny check`"
    expected: "The AGPL-compatible dependency policy passes; Cargo.lock is unchanged (this phase adds no dependency)"
    why_human: "cargo-deny is not installed in this environment, so the one phase-gate command that could not run needs a developer machine"
---

# Phase 3: Session transcript Verification Report

**Phase Goal:** A user watching a turn sees the conversation as it happens — streamed prose, tools pairing with their results, and a header that reports the real turn instead of inventing activity.
**Verified:** 2026-11-17T23:23:18Z
**Status:** human_needed
**Re-verification:** No — initial verification

> **Mode note.** ROADMAP.md marks this phase `Mode: mvp`, but its goal is an outcome statement rather than a User Story (`query user-story.validate` rejects it). Following the precedent of `01-VERIFICATION.md` and `02-VERIFICATION.md` (both `mode: mvp`, both verified as outcomes), this report verifies the goal's three clauses explicitly below, then the five roadmap success criteria and the 8 plans' must-haves.

## Goal Achievement

### Outcome Coverage (the goal's own clauses)

| Clause | What must be observable | Status | Evidence |
| ------ | ----------------------- | ------ | -------- |
| "streamed prose" | A `PartDelta` grows the part the transcript is already painting, at the same key, with no reload | ✓ VERIFIED | `reducer::apply_delta` appends to the part (`reducer.rs:263-315`); `items` re-derived every frame (`ui_session.rs:275`); `a_streamed_part_and_its_commit_share_an_item_key` passes; `PartDelta` never replaces the message, so `upsert`'s sort cannot move it |
| "tools pairing with their results" | One row per call, resolving in place when the result lands, and an orphan at its arrival position | ✓ VERIFIED | `results`/`calls` index pass (`chat_stream.rs:235-249`); `ToolRun`/`OrphanResult` emission (`:319-341`); `a_tool_run_keeps_its_key_when_its_result_lands`, `an_orphan_result_keeps_its_position_between_its_neighbours`, `an_orphan_result_paints_where_it_arrived` all pass |
| "a header that reports the real turn instead of inventing activity" | `turn N · jj <change>` only from a checkpoint, and no inferred activity suffix | ✓ VERIFIED | `ui_session.rs:140-151`; the `· streaming` suffix is gone (`:165-175`); `the_header_reports_the_last_checkpoint`, `a_session_without_a_checkpoint_paints_no_turn_label`, `an_idle_finished_turn_paints_no_activity` pass |

### Observable Truths

| # | Truth | Status | Evidence |
| --- | ----- | ------ | -------- |
| 1 | `chat_stream::items` is one pure, egui-free mapping from `SessionState` to ordered rows; the screen paints only what it returns and never scans `messages` for tool results (D-38; plan 01 t1) | ✓ VERIFIED | `chat_stream.rs` imports only `std`, `chrono`, `smutje_protocol`, `crate::reducer` (`:24-29`); `items` at `:231-376`; the only call is `ui_session.rs:275`; `grep self.session.messages ui_session.rs` finds tests/comments only; `items_follow_the_order_of_the_parts` and `every_part_variant_reaches_an_item` pass |
| 2 | A streamed part and the committed part it becomes are the same item keyed the same, and the commit does not reorder the client's parts (D-39; plan 01 t2, plan 03 t1) | ✓ VERIFIED | `ItemKey::Part(PartId)` (`chat_stream.rs:38-43`); commit merges by id instead of replacing the vector (`reducer.rs:345-360`); `a_streamed_part_and_its_commit_share_an_item_key` and `a_commit_preserves_the_client_order_and_keeps_every_id` pass (the accepted kind flip Prose→Thinking is asserted, not hidden) |
| 3 | Each tool call is one item, and the compact row resolves in place into a `ToolLine`, `ShellBlock` or `ToolCard` carrying its result (ROADMAP SC1; D-40; plan 01 t2) | ✓ VERIFIED | `StreamItem::ToolRun { result: Option<…> }` (`:110-119`); `presentation(tool, resolved)` (`:217-223`); painter at `ui_session.rs:733-783`; `the_mid_stream_transcript_paints_its_items_in_order`, `a_resolved_bash_call_paints_a_shell_block_in_place`, `an_edit_call_paints_a_tool_card_from_its_live_diff` pass. Read/grep staying a `Line` with a result detail is the design's own form (`docs/ui-design.md:128,258`) |
| 4 | A result whose call is absent paints as its own orphan row at its arrival position, never on another call's row (ROADMAP SC2; D-40; plan 01 t3) | ✓ VERIFIED | `calls.contains` suppresses paired results and promotes the rest (`:328-341`); `an_orphan_result_keeps_its_position_between_its_neighbours` asserts the **index**; `an_orphan_result_paints_where_it_arrived` asserts geometry and that no call id leaks |
| 5 | A frame test renders the mid-turn session in both themes and fails on nothing painted, a lost item string, or misordered rows (plan 01 t4) | ✓ VERIFIED | `the_mid_stream_transcript_paints_its_items_in_order` asserts three route-specific strings then `user.y < tool.y < diff.y`; `assert_drew` refuses an empty signature list and a below-minimum count (`test_harness.rs:262-281`); passes in Dark and Light |
| 6 | A compaction marker is an item emitted immediately before its anchored message (or at the end when nothing followed), live and on cold open, and drawn once in the transcript with no chrome banner (ROADMAP SC2; D-41; plans 03 t2, 04 t1/t2) | ✓ VERIFIED | `CompactionMarker::before` stamped by the next `MessageCreated` (`reducer.rs:111-125`); anchor table + emission (`chat_stream.rs:257-283,366-374`); `a_compaction_marker_lands_immediately_before_its_message`, `a_marker_with_nothing_after_it_lands_at_the_end`, `the_anchor_survives_a_replayed_message_created`, and the geometry test `the_compaction_marker_sits_between_the_messages_it_precedes` (both themes, lower bound proves the banner is gone) all pass; `compaction_ui` exists only as a comment |
| 7 | The three new fixtures exist and are guarded so a frame test cannot pass on a fixture that paints the wrong thing (plan 03 t3) | ✓ VERIFIED | `compacted()` (`fixtures.rs:118`), `orphan_result()` (`:130`), `diff_card()` (`:138`), plus `checkpointed()` (`:146`); guards `the_compacted_fixture_anchors_its_marker`, `the_orphan_fixture_has_a_result_with_no_call`, `the_orphan_fixture_also_carries_a_paired_call`, `the_diff_card_fixture_has_a_live_diff_for_its_edit` pass |
| 8 | Agent prose renders as markdown for the documented subset — paragraphs, lists, inline code, fenced code with syntax colour, links, blockquotes — and a rendered paragraph shows `bold`, not `**bold**` (ROADMAP SC3; plan 02 t1/t3, plan 04 t6) | ✓ VERIFIED | `parse` (`markdown.rs:109-233`); `show_text`/`build_job` (`:754-924`); `blank_separated_lines…`, `dash_star_and_ordered_lines…`, `inline_code_strong_emphasis_and_links…`, `consecutive_quote_lines…`, `a_rendered_paragraph_drops_its_markup`, and the wiring test `the_agent_prose_in_mid_stream_is_rendered_not_echoed` (asserts `Plan:` painted and `**` absent in both themes) all pass |
| 9 | An unsupported construct still paints its source text as preformatted, and no input line is lost (ROADMAP SC3 second half; plan 02 t1) | ✓ VERIFIED | `is_pre_start` covers tables/images/HTML/footnotes/rules/reference links (`:285-292`) and `Pre` is the parser's default arm; `a_table_image_html_footnote_rule_and_reference_definition_all_become_pre`, `an_unsupported_block_keeps_its_pipes`, and `no_input_line_is_lost` pass. Paint-time caps (2000 lines / 4000 chars per line) are the T-03-06 guard, far above ordinary agent output |
| 10 | A fenced block paints at least two distinct syntax colours from the one `HighlightKind → Color32` table, which `ui_editor` also reads (plan 02 t2/t5) | ✓ VERIFIED | `theme::syntax_color` (`theme.rs:488-500`) is the only table; `fence_job` maps each span (`markdown.rs:561-623`); `ui_editor.rs:1929` calls the same function and its private copy is gone; `a_fence_paints_at_least_two_colours` reads the job's sections and passes |
| 11 | Layout jobs are cached per item, text length/content, width, type scale and theme; the parse is re-derived each frame and counters prove the cache is read (plan 02 t4) | ✓ VERIFIED | `Key` at `markdown.rs:678-686` includes `text_len`, `text_hash`, `width`, `scale`, `dark`; `show_text` reads/writes it (`:754-798`); `show_text_reads_the_cache_on_the_second_call`, `a_grown_text_misses_the_cache`, `a_theme_change_misses_the_cache` pass. **CR-01/CR-02 independently re-checked fixed** (see below) |
| 12 | The header reports `turn N · jj <change>` from the last checkpoint, where N is the checkpoints the client folded (ROADMAP SC4; plan 05 t1) | ✓ VERIFIED | `ui_session.rs:140-151` reads `checkpoints` + `last_checkpoint`; `text::short_change(…, 4)` (`ui/text.rs:78-80`); `checkpoints_count_every_checkpoint` and `the_header_reports_the_last_checkpoint` (exact string `turn 1 · jj kxqz`, both themes) pass. Cold-open replay is real: the socket sends from event 0 when no cursor (`bins/server/src/routes/ws.rs:96`) and the reducer counts every `SyncCheckpoint` (`reducer.rs:206-215`) |
| 13 | A session with no checkpoint paints nothing on the right — no `turn 0`, no `jj —` (ROADMAP SC4; plan 05 t2) | ✓ VERIFIED | `turn_label` is `Option`, painted only inside `if let Some` (`:177-183`); `a_session_without_a_checkpoint_paints_no_turn_label` asserts `turn ` appears nowhere in the mid-stream frame |
| 14 | An idle session that finished a turn shows no invented activity; the only activity signal is the server status chip, and `is_streaming()` means "the server is mid-message" (ROADMAP SC4; plan 05 t3) | ✓ VERIFIED | No inferred suffix (`:165-175`); `is_streaming` = `streaming && status == Active` (`reducer.rs:252-261`); `PartDelta` sets / `MessageUpdated` + `SyncCheckpoint` clear (`:126-144,202-216`); `an_idle_finished_turn_paints_no_activity` asserts `turn 2 · jj rtwv` + `IDLE` and no "streaming"/"working"; `a_part_delta_marks_the_session_streaming`, `a_committed_message_clears_streaming`, `a_checkpoint_ends_the_stream`, `an_idle_finished_turn_is_not_streaming` pass |
| 15 | A thinking block the model is still writing opens by default; a finished one starts collapsed (plan 05 t4) | ✓ VERIFIED | `default_open(is_last_item && self.session.is_streaming())` (`ui_session.rs:630-632`); `a_streaming_thinking_block_opens_and_a_finished_one_does_not` renders both states and passes |
| 16 | The todo list is a panel, not a row: `ContextTab::Todo` draws it from `SessionState`, an empty list says so, a cancelled item reads closed, and the strip and dispatch both name it (plan 06 t1–t3, plan 04 t4) | ✓ VERIFIED | `ContextTab::Todo` (`state.rs:176,188`); strip array and dispatch (`ui_context.rs:39,126`); `todo_panel` reads `self.session.todos` and maps through `TodoItem::from_status` (`:133-170`; `ui/todo_list.rs:43-60`); `the_todo_tab_is_on_the_strip`, `a_populated_panel_draws_the_list`, `the_empty_panel_says_it_has_nothing`, `a_cancelled_item_counts_as_done` pass; no `TodoList` remains in `ui_session.rs`/`ui_main.rs` (grep) |
| 17 | A pending permission prompt is drawn outside the scroll area, above the composer, so it cannot scroll away (D-41; plan 04 t5) | ✓ VERIFIED | `self.permissions_ui(ui, &colors)` at `ui_session.rs:244`, before the composer `Panel::bottom` (`:246-254`) and before the `ScrollArea` (`:270`); `a_pending_permission_stays_out_of_the_scroll_area` asserts the prompt's y < the composer heading's y |
| 18 | The transcript follows only at the bottom; a long transcript opens at the newest message; a visible jump control appears only while scrolled up and lands at the bottom; two session ids keep different offsets (ROADMAP SC5; plan 07 t1–t4) | ✓ VERIFIED | `stick_to_bottom(true)` + session salt (`:270-273`); at-bottom measured from `content_size`/`inner_rect`/`clamped_offset` (`:301-302`); the overlay is `scroll_to_rect(…, Align::BOTTOM)` (`:286-294,306-327`); `a_long_transcript_opens_at_the_bottom`, `scrolling_up_stops_the_follow_and_new_output_does_not_move_the_view` (offset delta < 1 pt after appends), `the_jump_control_returns_to_the_bottom` (settles until `at_bottom`, then asserts the control is gone), `two_sessions_keep_different_offsets` all pass |
| 19 | The composer advertises no `esc interrupt` hint and no `!` shell escape, and the unit test asserts their absence rather than their presence (plan 08 t1) | ✓ VERIFIED | `placeholder` branches (`composer.rs:167-174`); `esc`/`!` appear nowhere in `bins/client/src` (grep); `the_agent_chat_prompt_advertises_no_shell_escape_or_interrupt` passes and would fail on a reintroduction. **Carried caveat WR-06:** the gallery-only prompt variant still draws `tab switch agent` and `ctrl+p commands`, which nothing implements — outside the named copy fix but on a lying-control path Phase 5 will consume |
| 20 | Every non-obvious decision this phase made is in `docs/decisions.md` with its reason, including both design deviations and the accepted streamed-part kind flip (plan 08 t2) | ✓ VERIFIED | Eight appended entries (`docs/decisions.md:1283-1470`): item list, markdown, todo panel, absent ModeToggle, four-character change id, activity signal, composer copy, subagent-as-card; the kind flip and both deviations (design hints, link hover) are explicitly argued. IN-05: two cited line numbers are stale (`ui_editor.rs:1325` vs actual `:1929`; `reducer.rs:294-296` vs actual `:301-303`) |
| 21 | The whole phase passes its gate: fmt, workspace clippy at `-D warnings`, the workspace suite, both wasm32 builds, and `mbx deny check` (plan 08 t3) | ⚠️ UNCERTAIN | Independently run: `mbx fmt --all -- --check` clean; `mbx clippy --workspace --all-targets -- -D warnings` clean; `mbx test -p smutje-client` 239 passed / 1 ignored; `mbx test --workspace` 631 passed / 0 failed across 54 suites; `mbx build -p smutje-client --target wasm32-unknown-unknown` and `… -p smutje-protocol …` both succeed (client emits the pre-existing `Api::patch_json` wasm dead-code warning, `deferred-items.md`). `mbx deny check` **cannot run**: `cargo-deny` is absent. Environment gap, not code — routed to human verification item 6 |

**Score:** 20/21 truths verified (0 present, behavior-unverified; 1 uncertain — the licence gate)

### Required Artifacts

`gsd-tools query verify.artifacts` returned `all_passed: true` for all eight plans (25/25 declared artifacts exist with no issues). Substantiveness and wiring were then checked by reading each one:

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `bins/client/src/chat_stream.rs` | `StreamItem` (six variants), `ItemKey`, `MessageRef`, `ToolRef`/`ToolResultRef`, `items()`, `presentation()` | ✓ VERIFIED | 929 lines; 14 tests; no egui import; the one item mapping |
| `bins/client/src/ui/markdown.rs` | `Block`/`Span`/`ListMarker`, `parse`, `show_text`, `show_cached`, `fence_job`, `Cache` | ✓ VERIFIED | 1551 lines; 20 tests; total parser; bounded cache with all dimensions in the key |
| `bins/client/src/ui_session.rs` | one transcript painter over `items()`, `push_id(key)`, header, scroll area, jump overlay | ✓ VERIFIED | 1639 lines; 14 tests; no second walk over `messages` |
| `bins/client/src/reducer.rs` | `CompactionMarker.before`, merge-by-id commit, `checkpoints`, `streaming`/`is_streaming()` | ✓ VERIFIED | 475-line diff; 18 tests; anchor, order and predicate all pinned |
| `bins/client/src/ui/fixtures.rs` | `compacted()`, `orphan_result()`, `diff_card()`, `checkpointed()`, `idle_finished()`, extended `mid_stream` | ✓ VERIFIED | 644 lines; 7 guard tests; every fixture authed and carries messages |
| `bins/client/src/ui/screen_tests.rs` | header present/absent, idle-no-activity, new states in the running-state matrix | ✓ VERIFIED | 447 lines; 9 tests + 1 opt-in report; 40-case matrix still passes |
| `bins/client/src/ui/text.rs` | `short_change(id, width)` | ✓ VERIFIED | `:78-80`; character-counted; header/log prefix test |
| `bins/client/src/ui_context.rs` + `ui/todo_list.rs` + `state.rs` | Todo tab, dispatch, `todo_panel`, `TodoItem::from_status` | ✓ VERIFIED | Strip + panel + mapping; 3 + 4 tests |
| `bins/client/src/app.rs` | `ClientApp.transcript: TranscriptView` | ✓ VERIFIED | `app.rs:81,222`; written by the scroll area each frame |
| `bins/client/src/ui/test_harness.rs` | `Harness::wheel(pos, delta, draw)` reaching the real `ScrollArea` | ✓ VERIFIED | `:160-192`; pointer-move + Start + Move batches |
| `bins/client/src/theme.rs` | `syntax_color`, scale accessor the cache key uses | ✓ VERIFIED | `:488-500`, `:862-874`; single table |
| `bins/client/src/ui/composer.rs` | two copy fixes + absence test | ✓ VERIFIED | `:130-136,167-191` |
| `docs/decisions.md` | eight appended entries | ✓ VERIFIED | `:1283-1470`; 179 added lines, append-only |

### Key Link Verification

`verify.key-links` resolves a link target as a literal file path and therefore reports "Target not referenced in source" for **every** link here; Rust reaches a module by `crate::…`/`use`, not by path. (Same false negative recorded in `02-VERIFICATION.md`.) Each link was verified by inspection at the named seam:

| From | To | Via | Status | Details |
| ---- | -- | --- | ------ | ------- |
| `ui_session.rs` | `chat_stream.rs` | `items(&self.session)` once per frame, painting only what it returns | ✓ WIRED | `ui_session.rs:275`; `crate::chat_stream::presentation` at `:741`; types imported `:9` |
| `chat_stream.rs` | `crates/protocol/src/model.rs` | matches `Part`; pairs `ToolCall`↔`ToolResult` by `call_id` in one pass | ✓ WIRED | `use smutje_protocol::{…, Part, PartId}` (`:27`); two-pass index (`:235-249`) |
| `chat_stream.rs` | `reducer.rs` | reads `SessionState` only; no egui | ✓ WIRED | `use crate::reducer::SessionState` (`:29`); imports at `:24-29` |
| `ui_session.rs` | `ui/markdown.rs` | Prose arms call `markdown::show_text(ui, item.key(), text, colors)` | ✓ WIRED | `:566` (user), `:573` (agent); frame proof `the_agent_prose_in_mid_stream_is_rendered_not_echoed` |
| `ui/markdown.rs` | `crates/editor/src/language.rs` | `fence_job` maps the info string and calls `highlight_line` per line, carrying block-comment state | ✓ WIRED | `use smutje_editor::{Language, highlight_line}` (`:23`); `:568-578` |
| `ui_editor.rs` | `theme.rs` | `append_highlighted` calls `theme::syntax_color`; private copy deleted | ✓ WIRED | `ui_editor.rs:1929`; no `fn highlight_color` remains |
| `reducer.rs` | `chat_stream.rs` | `MessageCreated` stamps `CompactionMarker.before`; `items` orders by it | ✓ WIRED | Stamped before upsert (`reducer.rs:117-123`); consumed at `chat_stream.rs:257-283` |
| `ui/fixtures.rs` | `reducer.rs` | `compacted()` names the assistant message it precedes | ✓ WIRED | `fixtures.rs:312-316`; guard test resolves it |
| `ui/screen_tests.rs` | `ui/fixtures.rs` | `compacted`/`orphan_result` render on `Screen::Session` with distinguishing strings | ✓ WIRED | `screen_tests.rs:281-286`; pass |
| `ui_session.rs` | `reducer.rs` | header reads `checkpoints`/`last_checkpoint`/`is_streaming()` | ✓ WIRED | `:140-151,618-632` |
| `ui_session.rs` / `ui_context.rs` | `ui/text.rs` | `short_change` at widths 4 and 10 | ✓ WIRED | `ui_session.rs:149`; `ui_context.rs:817,931` |
| `ui_context.rs` | `reducer.rs` | `todo_panel` maps `session.todos` through `TodoItem::from_status` | ✓ WIRED | `:139-146` |
| `state.rs` | `ui_context.rs` | `ContextTab::Todo` in the non-exhaustive strip array and the dispatch | ✓ WIRED | `ui_context.rs:39,126` |
| `ui_session.rs` | `app.rs` | scroll output stored in `ClientApp.transcript` | ✓ WIRED | `:303-305`; field `app.rs:81` |
| `ui/test_harness.rs` | `ui_session.rs` | wheel helper drives the real area via `frame_ui` | ✓ WIRED | `test_harness.rs:160-192`; used by the scroll tests |
| `ui/composer.rs` | `docs/decisions.md` | copy removal is a recorded deviation from `docs/ui-design.md:135` | ✓ WIRED | Decisions entry 7 |
| `docs/decisions.md` | `chat_stream.rs` | each entry names the code and test that makes it true | ✓ WIRED | All eight entries cite symbols/tests (two line numbers stale, IN-05) |

### Data-Flow Trace (Level 4)

| Artifact | Data Variable | Source | Produces Real Data | Status |
| -------- | ------------- | ------ | ------------------ | ------ |
| Transcript prose (user + agent) | `Part::Text.text` → `StreamItem::Prose.text` | Reducer `messages` ← WS events + REST history | `markdown::show_text` | ✓ FLOWING |
| Thinking row | `Part::Reasoning.text` | Reducer `messages` | `ThinkingBlock` | ✓ FLOWING |
| Tool row / shell block / card | `Part::ToolCall` + paired `Part::ToolResult`; card body from `live_diffs` | Reducer `messages` + `EventPayload::FileDiff` | `ToolLine` / `ShellBlock` / `ToolCard` | ✓ FLOWING |
| Orphan row | `Part::ToolResult.output` whose `call_id` is absent | Reducer `messages` | `orphan_result_ui` | ✓ FLOWING |
| Compaction marker | `CompactionMarker.summary`/`removed_messages` at `before` | `EventPayload::SessionCompacted` + `MessageCreated` anchor | `compaction_marker_ui` | ✓ FLOWING |
| Header turn label | `checkpoints`, `last_checkpoint.change.change_id` | `EventPayload::SyncCheckpoint` | `turn N · jj <change>` | ✓ FLOWING |
| Status / activity | `Session.status` | `EventPayload::SessionUpdated` | `primitives::status_chip` | ✓ FLOWING |
| Todo panel | `SessionState.todos` | `rebuild_todos` over `todowrite` calls / `todoread` results | `TodoList` | ✓ FLOWING |
| Jump control | `ScrollAreaOutput.state.clamped_offset()` | Measured from the same frame's area | `↓ latest` overlay | ✓ FLOWING |
| Fixtures | Plain protocol data | `fixtures.rs` seeds | `frame_ui` | ✓ FLOWING (fixture by design) |

No rendered value ends in a static return, a hardcoded literal or a mock. The only `String::new()`/`Vec::new()` instances are accumulators.

### Behavioral Spot-Checks

One full `smutje-client` run and one workspace run, both with every phase-linked test named:

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| Client suite (chat_stream, markdown, transcript frames, scroll, header, todo, composer) | `mbx test -p smutje-client` | 239 passed; 0 failed; 1 ignored (`report_screen_text_counts`, opt-in measurement) | ✓ PASS |
| Workspace suite | `mbx test --workspace` | exit 0; 631 passed; 0 failed across 54 suites | ✓ PASS |
| Lint gate | `mbx clippy --workspace --all-targets -- -D warnings` | clean | ✓ PASS |
| Format gate | `mbx fmt --all -- --check` | clean | ✓ PASS |
| Client wasm build | `mbx build -p smutje-client --target wasm32-unknown-unknown` | exit 0; one pre-existing `api.rs:702` dead-code warning | ✓ PASS |
| Protocol wasm build | `mbx build -p smutje-protocol --target wasm32-unknown-unknown` | exit 0 | ✓ PASS |
| Streaming key stability | `chat_stream::tests::a_streamed_part_and_its_commit_share_an_item_key` | passed in the run | ✓ PASS |
| Orphan placement index | `chat_stream::tests::an_orphan_result_keeps_its_position_between_its_neighbours` | passed | ✓ PASS |
| Compaction anchor (live + replay) | `reducer::tests::a_compaction_is_anchored_to_the_next_message`, `the_anchor_survives_a_replayed_message_created` | passed | ✓ PASS |
| Transcript no-yank + jump | `ui_session::tests::scrolling_up_stops_the_follow_and_new_output_does_not_move_the_view`, `the_jump_control_returns_to_the_bottom` | passed | ✓ PASS |
| Header present/absent/idle | `ui::screen_tests::the_header_reports_the_last_checkpoint`, `a_session_without_a_checkpoint_paints_no_turn_label`, `an_idle_finished_turn_paints_no_activity` | passed | ✓ PASS |
| Rendered vs echoed | `ui_session::tests::the_agent_prose_in_mid_stream_is_rendered_not_echoed` | passed (Dark + Light) | ✓ PASS |
| Licence gate | `mbx deny check` | `no such command: 'deny'` — `cargo-deny` absent | ? SKIP (environment) |

### Probe Execution

N/A — this phase declares no probe-based verification and the repository has no `scripts/*/tests/probe-*.sh`. The phase gate is the test suite and the frame harness, both run above.

### Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
| ----------- | ----------- | ----------- | ------ | -------- |
| SESSION-01 | 03-01, 03-03, 03-04, 03-06 | Live streaming text, tool rows/cards, shell blocks, thinking blocks, todo list and permission prompts, driven by the event stream | ✓ SATISFIED | `items` derived every frame; `PartDelta` grows the same part; ToolRun/ShellBlock/ToolCard; thinking block; Todo panel; pinned prompt. Tests: `items_follow_the_order_of_the_parts`, `a_streamed_part_and_its_commit_share_an_item_key`, `a_resolved_bash_call_paints_a_shell_block_in_place`, `an_edit_call_paints_a_tool_card_from_its_live_diff`, `a_streaming_thinking_block_opens_and_a_finished_one_does_not`, `the_todo_tab_is_on_the_strip`, `a_populated_panel_draws_the_list`, `a_pending_permission_stays_out_of_the_scroll_area` |
| SESSION-02 | 03-01, 03-03, 03-04 | Tool calls pair with their results in one derived stream model, including orphan results and compaction placement | ✓ SATISFIED (carried caveat WR-07) | Pairing index + one row per call; orphan at its index; compaction anchor live/replay/both-themes. Tests: `a_result_attaches_to_its_call_in_a_later_message`, `a_tool_run_keeps_its_key_when_its_result_lands`, `an_orphan_result_keeps_its_position_between_its_neighbours`, `the_compaction_marker_sits_between_the_messages_it_precedes`. A reused `call_id` would attach one result to two rows (WR-07) — a protocol-undefined edge, not the normal pairing path |
| SESSION-03 | 03-02 | Agent prose renders as markdown for the documented subset | ✓ SATISFIED (carried caveat WR-05) | `parse`/`show_text`; subset tests; `a_rendered_paragraph_drops_its_markup`; `an_unsupported_block_keeps_its_pipes`; `no_input_line_is_lost`; `the_agent_prose_in_mid_stream_is_rendered_not_echoed`; `a_fence_paints_at_least_two_colours`. A nested `***x***` mangles two markers (WR-05) — outside the enumerated subset, not a block that disappears |
| SESSION-06 | 03-05, 03-08 | The chat header reports real state (`turn N · jj <change>` from the last checkpoint) and never invents activity | ✓ SATISFIED | Header test (exact string, both themes), absence test, idle-no-activity test; inferred suffix gone; `is_streaming` honest; composer copy fix + absence test |
| SESSION-07 | 03-07 | The stream sticks to the bottom only when already at the bottom, with a jump-to-latest affordance | ✓ SATISFIED | `stick_to_bottom(true)` + measured verdict + overlay jump; opens at bottom; no-yank offset test; jump test; per-session salt test |

**Orphaned requirements:** none. `REQUIREMENTS.md:141-147` maps exactly these five IDs to Phase 3, and all five appear in at least one plan's `requirements:` (SESSION-01: 03-01/03/04/06; SESSION-02: 03-01/03/04; SESSION-03: 03-02; SESSION-06: 03-05/08; SESSION-07: 03-07). SESSION-04/05/08/09 are correctly Phase 4's.

### Decision Coverage

All six CONTEXT decisions are honored by shipped artifacts (6/6). `check.decision-coverage-verify` was **skipped** in this runtime (`"reason": "CONTEXT.md missing"` even with `--cwd`), so this was checked by reading each decision against the code:

- **D-38** — `chat_stream` is a crate-root module (declared `main.rs:8`), imports no egui, and `items` is the only mapping.
- **D-39** — items are keyed by `PartId`; `reducer::upsert` merges by id at commit; the key is byte-identical across the delta/commit boundary (tested).
- **D-40** — one `ToolRun` per call with `Option<ToolResultRef>`; an unpaired result is `OrphanResult` at its arrival index (tested).
- **D-41** — history is items (six variants); the todo list is a context-panel snapshot; the permission prompt is chrome pinned above the composer.
- **D-42** — markdown is hand-rolled in `ui/markdown.rs`; no dependency was added (`Cargo.toml` is absent from the phase diff); the default arm is `Pre`.
- **D-43** — `StreamItem::Prose` carries `MessageRef.role`; the user and agent blocks share one markdown painter.

### Test Quality Audit

| Test File | Linked Req | Active | Skipped | Circular | Assertion Level | Verdict |
| --------- | ---------- | ------ | ------- | -------- | --------------- | ------- |
| `chat_stream.rs` | SESSION-01/02 | 14 | 0 | No | Value (item sequence, keys, indices) | ✓ Sound |
| `ui/markdown.rs` | SESSION-03 | 20 | 0 | No | Value (block model) + Behavioral (rendered frame, job sections, cache counters) | ✓ Sound |
| `ui_session.rs` | SESSION-01/02/06/07 | 14 | 0 | No | Behavioral (frame geometry, wheel, scroll settle) | ✓ Sound |
| `reducer.rs` | SESSION-01/02/06 | 18 | 0 | No | Value (state transitions, replay) | ✓ Sound |
| `ui/screen_tests.rs` | SESSION-06 (+ FOUND-10) | 9 | 1 (opt-in measurement report, not the proof) | No | Behavioral (40 rendered cases + exact header strings) | ✓ Sound |
| `ui/fixtures.rs` | SESSION-01/02/06 | 7 | 0 | No | Value (fixture non-vacuity guards) | ✓ Sound |
| `ui_context.rs` / `ui/todo_list.rs` | SESSION-01 | 3 / 4 | 0 | No | Behavioral (panel draws) + Value (status mapping) | ✓ Sound |
| `ui/composer.rs` | SESSION-06 | 1 | 0 | No | Value (absence + survival) | ✓ Sound |
| `theme.rs` | SESSION-03 | 25 | 0 | No | Value (colour separation, both themes) | ✓ Sound |
| `ui/text.rs` | SESSION-06 | 4 | 0 | No | Value (char counting, prefix relation) | ✓ Sound |

**Disabled tests on requirements:** only `report_screen_text_counts`, an opt-in measurement report explicitly not an assertion.
**Circular patterns detected:** 0 — expected strings are hand-written fixture text and exact composed labels, never captured from the system under test.
**Insufficient assertions:** 0 — the phase-linked tests assert indices, geometry (y-order), offset deltas, exact strings or counts; no requirement rests on mere existence.
**Debt markers:** 0 `TBD`/`FIXME`/`XXX` in every phase-modified file (grep over all 17 source files + `docs/decisions.md`).

### Anti-Patterns Found

No debt markers, no stub returns, no hardcoded empty rendering in a production path, and no `todo!()`/`unimplemented!()` in the phase's files. The carried review findings are below; none was found to falsify a must-have, and the two criticals are closed in code.

| File | Line | Pattern | Severity | Impact |
| ---- | ---- | ------- | -------- | ------ |
| `ui/markdown.rs` | 903-922 | WR-01: the `Pre` fallback now applies the same line/char caps as `fence_job` | ℹ️ Info | The review disposition still lists WR-01 "open", but commit `a529d2e` fixed it on both paths; no pinning test was added for the `Pre` cap. Stale disposition, not a live gap |
| `ui/markdown.rs` | 720-727 | WR-02: clear-all eviction at 512 entries thrashes once a transcript exceeds the cap | ⚠️ Warning | Perf only: a long session re-shapes every visible prose job each frame. The transcript paints all items (no culling). Does not falsify the markdown must-have |
| `chat_stream.rs` / `ui/markdown.rs` | 37-43 / 734-736 | WR-03: `ItemKey` is a process-global cache salt; only `Part` is unique across sessions | ⚠️ Warning | Unreachable today (`show_text` is called only with `Prose`/`Part` keys). Becomes real if a later painter passes `Compaction(usize)`. Does not falsify SESSION-03 |
| `ui_session.rs` | 267-273 | WR-04: the scroll salt names the session, not the mount | ⚠️ Warning | SESSION-07's truth is different **session** ids, which is satisfied and tested. Two mounts of the *same* session would share an offset — a Phase 5 concern |
| `ui/markdown.rs` | 379-419 | WR-05: empty inline bodies paint nothing; `***x***` renders `*x**` and a line of two backticks vanishes | ⚠️ Warning | Bold+italic nesting is outside the enumerated subset (one inline level by design), but the mangling is real and `no_input_line_is_lost` checks the block model, not the painted text. Does not falsify "unsupported blocks never disappear" |
| `ui/composer.rs` | 130-136 | WR-06: the gallery-only prompt variant still advertises `tab switch agent` and `ctrl+p commands`, which nothing implements | ⚠️ Warning | The session composer (this phase's screen) advertises only implemented keys; the prompt variant is reached only from `ui/gallery.rs:517`, which Phase 5 will turn into the real focus-mode composer. Contradicts the decisions entry's heading; should close before Phase 5 |
| `chat_stream.rs` | 235-249, 319-341 | WR-07: a reused `call_id` attaches the first result to every call with that id and drops later results | ⚠️ Warning | Protocol-undefined edge (ids are provider-assigned); the normal pairing path is correct and tested. It also makes `03-SECURITY.md` T-03-02's "attaches once and is surfaced, never duplicated" an overstatement |
| `ui_session.rs` | 140-151 | WR-08: `checkpoints > 0` is unreachable-false, and its comment claims an interleaving the reducer cannot produce | ℹ️ Info | No behavioral effect; the absence test still holds. Misleading comment only |
| `chat_stream.rs` | 257-283 | IN-01: a marker anchored to a message absent from `messages` is dropped | ℹ️ Info | Not reachable from today's reducer (messages are never removed); matters if Phase 5 consumes `items` over a filtered list |
| `ui_session.rs` | 546-553 | IN-02: `starts_message` is computed for the compaction marker and discarded | ℹ️ Info | Dead value in an arm that reads as if it starts a header |
| `ui/markdown.rs` | 571-621 | IN-03: `fence_job` appends a trailing newline per line and truncates silently at the caps | ℹ️ Info | A blank line under code blocks and no "truncated" marker; the frame still renders |
| `ui/markdown.rs` | 766-798 | IN-04: a cache hit never writes back a grown job vector | ℹ️ Info | The tail re-shapes each frame only when block count grows at equal length — rare after CR-02 |
| `docs/decisions.md` | 1343, 1393 | IN-05: two cited line numbers are stale (`ui_editor.rs:1325` → `:1929`; `reducer.rs:294-296` → `:301-303`) | ℹ️ Info | A reader trusting the offsets lands in unrelated code; the symbols named are correct |
| `ui_session.rs` / `app.rs` | 27-39 / 81 | IN-06: `TranscriptView` is app-global, so `at_bottom`/`jump_to_latest` cross a session switch | ℹ️ Info | One-frame overlay flash possible; the per-session offset itself is correct |
| `reducer.rs` | 272-293, 317-329 | IN-07: a reconnect-race placeholder keeps `session.updated_at` as `created_at`, so it can sort oddly until commit | ℹ️ Info | Pre-existing; the window is one message and `MessageUpdated` repairs it |
| `crates/*` / `bins/client` | — | No dependency added; `Cargo.toml` absent from the phase diff | ✓ Clean | `mbx deny check` still could not run (environment), but the AGPL surface is unchanged |

**Review criticals independently re-checked:**
- **CR-01 fixed.** `Key.scale` is populated from `theme::type_scale(ctx).base() * 10` (`markdown.rs:678-686, 762`) and `theme::apply` installs the new scale (`theme.rs:868-874`). `a_same_length_replacement_or_a_scale_change_misses_the_cache` pins the scale miss and passes.
- **CR-02 fixed.** `Key.text_hash` (FNV-1a over bytes) is populated at `markdown.rs:690-697, 760`; the same test pins a same-length, one-byte-different replacement as a miss, and `text_hash("abcdefghij") != text_hash("abcdefghik")` is asserted. Passes.

**No carried warning was found to falsify a phase must-have.** WR-06 is the closest: it contradicts the *generalisation* in plan 08's truth but not the two copy fixes the roadmap scopes here, and it sits on the gallery-only prompt variant. It should be closed before Phase 5 consumes `prompt_style(true)`.

### Human Verification Required

#### 1. Scroll feel under a live stream

**Test:** Open a long session mid-stream, scroll up two screens, let a turn run, then press `↓ latest`.
**Expected:** The view does not move while output arrives; the control appears only while scrolled up; pressing it lands at the true bottom and the follow re-arms for subsequent output.
**Why human:** The harness sends a wheel event and the test asserts an offset delta < 1 pt, which it does; whether the follow *feels* pinned and whether it re-arms after the animated jump is a judgement.

#### 2. Markdown legibility in both themes at both sizes

**Test:** Read a message containing prose, a heading, a list, a blockquote and a fenced block at 1440×900 and 390×844 in both themes.
**Expected:** Contrast, spacing and the code fence read correctly against `docs/ui-design.md` §3; the `Pre` fallback is legible rather than clipped.
**Why human:** Tokens are contrast-gated and the frame tests prove presence, but a blockquote's tint and a fence's ground need an eye.

#### 3. The 700–900 px overlay with a pinned permission

**Test:** Resize 900 → 690 px with a permission prompt pending.
**Expected:** The prompt stays pinned above the composer and remains reachable in the Compact overlay band.
**Why human:** The frame test proves prompt-above-composer at 1440; the overlay band is a layout judgement.

#### 4. Browser pass on the wasm build

**Test:** Serve the wasm build, open a session and watch a turn stream.
**Expected:** The transcript paints the same rows, markdown and scroll behaviour in a browser as on desktop.
**Why human:** Only a real browser exercises the wasm build, the socket and the rasteriser.

#### 5. The turn number's meaning (A2 off-by-one)

**Test:** Open a session mid-turn, let the turn finish, then reload the client.
**Expected:** The header shows the last *completed* turn and never a number the checkpoint log cannot support; it increments by exactly one at the checkpoint; after a reload it reads the same `turn N · jj <change>` (the client replays from event 0 — `bins/server/src/routes/ws.rs:96`).
**Why human:** The absence test, the present test and the counter are automated; the reading of what `N` means, and the replay path across a real reload, are not.

#### 6. Licence gate (`mbx deny check`)

**Test:** On a machine with `cargo-deny` installed, run `mbx deny check`.
**Expected:** The AGPL-compatible dependency policy passes; `Cargo.lock` is unchanged.
**Why human:** `cargo-deny` is not installed in this environment, so the one phase-gate command that could not run needs a developer machine. This phase adds no dependency.

### Gaps Summary

No gap blocks the phase goal. The derived stream model is real and singular: `chat_stream::items` is one pure, egui-free pass that pairs each tool call with its result by `call_id`, places an orphan at its arrival index and a compaction marker immediately before the message the reducer anchored it to — all asserted by index and by frame geometry, in both themes. The transcript paints only that list, with one `push_id` per item key, markdown for the documented subset with a total `Pre` fallback, an honest `turn N · jj <change>` that prints nothing without a checkpoint, an idle state that invents no activity, and a scroll area that follows only at the bottom and offers a jump that lands there. All five roadmap success criteria and all 21 must-have truths resolve: 20 verified, 1 uncertain only because `cargo-deny` is absent.

Five items are legitimately manual (the four in `03-VALIDATION.md` plus the turn-number reading `03-08` added), and the licence gate needs a machine with `cargo-deny`. Fifteen review findings remain open as carried warnings/infos; the two criticals (CR-01 type scale, CR-02 equal-length replacement) are independently confirmed fixed. Two carried warnings deserve attention before the next phase: **WR-06** (the gallery-only prompt still advertises two shortcuts nothing implements — it becomes user-facing when Phase 5 reuses `prompt_style(true)`, and it contradicts the decisions entry's own heading) and **WR-05** (`***bold italic***` loses two markers inside a sentence). Neither falsifies a must-have of this phase; both are cheap to close.

---

_Verified: 2026-11-17T23:23:18Z_
_Verifier: the agent (gsd-verifier)_
