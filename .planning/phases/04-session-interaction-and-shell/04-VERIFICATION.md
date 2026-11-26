---
phase: 04-session-interaction-and-shell
verified: 2026-11-20T23:59:00Z
status: human_needed
score: 70/70 must-haves verified
re_verification:
  previous_status: gaps_found
  previous_score: 57/61
  gaps_closed:
    - "At phone width every interactive control on every mounted tab of the session screen is at least 44 px tall in the AccessKit tree, and the walk that proves it visits all seven MobileTab variants with a per-tab non-vacuity floor (04-16/T1; the walk now iterates PHONE_TABS, each tab fixed where it is drawn)"
    - "A size measured on a clamped or collapsed frame is never written back: the gate is this panel's own dragged()/drag_stopped(), and an observed size outside size_range is refused (04-16/T2; the clamp test asserts its own premise and would fail against the old pointer.any_down gate)"
    - "Answering a permission shows the user their own answer until PermissionResolved arrives, and the event is what settles the card: the POST-success arm deletes nothing (04-16/T3; the new test polls a ready 2xx before folding the event)"
    - "The queue never flushes into the turn a just-resolved post started: the first enqueue in the SendPlan::Queue branch arms awaiting_turn_until (04-16/T4; the test proves both the held frame and the eventual flush)"
  gaps_remaining: []
  regressions: []
post_merge_note: >
  This report was merged with upstream's 2026-11-26 batch, which fixed the same
  phone touch floor independently and replaced D-41's pinned permission prompt
  with anchored transcript rows. The tree kept this branch's production code and
  its seven-tab walk, and kept the upstream panel-resize handle check alongside
  this phase's `size_range` refusal. The claims above still hold on the merged
  tree (the four gaps' tests are green), but the command table is pre-merge.

human_verification:
  - test: "Browser (wasm) pass — 04-UAT test 9: serve the build, sign in, open a session, stream a turn, queue a message, answer a permission, drag a panel"
    expected: "Same behaviour as desktop, no missing glyphs, no console errors"
    why_human: "STILL BLOCKED and must not be recorded as a pass. `command -v trunk` and `command -v wasm-bindgen` both return not-found, and the only bundle in the tree (bins/client/dist, smutje-client.js + 43 MB .wasm) is dated 10 Nov 13:16, before phases 1-4. Testing the stale bundle would test the wrong code. 04-UAT.md:55-59 keeps it `result: blocked`, `blocked_by: release-build`. The phase's own acceptance pattern (ROADMAP.md:18) requires a manual desktop AND browser pass, so the browser half is an acceptance blocker even though every automated truth passes."
  - test: "Session screen in both themes at 1440×900: empty, mid-stream, permission pending, permission settled, queued"
    expected: "Each state is legible — contrast, spacing, nothing clipped by the chrome"
    why_human: "The 28-case matrix proves each state paints strings only it paints above a measured node floor; it cannot judge legibility or composition. 04-UAT read these states by eye at 390×844 in the Dark theme only."
  - test: "A permission answered from a second client"
    expected: "This client settles the card with the decision, no button left, decider 'who is not reported', card does not vanish"
    why_human: "04-UAT test 10 settled the card, but its helper's POST 404'd on a stale request id and the event log shows both cards resolved 0.6–3.7 s after the ask from this client, so the cross-device half is unexercised. That is the path that also exercises the POST/event ordering the new test now pins with a synthetic promise."
  - test: "Phone sweep with a thumb at 390×844 across all seven tabs"
    expected: "Every control is reachable and comfortable, not merely ≥44 px"
    why_human: "`every_phone_hit_target_meets_the_touch_floor` proves geometry from the AccessKit tree for all seven tabs in both themes; reachability with a real thumb and scroll gesture is judgement. 04-UAT test 8 passed by eye before the fix, when five tabs went unvisited by the walk and four of them painted sub-44 px controls — so that pass must not be cited as the measured one."
  - test: "Panel resize feel: grab both splitters at 1440 and 900, drag to their limits"
    expected: "The cursor changes and the split tracks the pointer; after a quit each class returns at its own size"
    why_human: "The harness proves a synthetic drag moves the splitter and that the size is persisted and reopened; it cannot say whether the handle grabs where a hand expects."
---

# Phase 4: Session interaction and shell — Verification Report

**Phase Goal:** The session screen becomes usable rather than readable — a user can answer a permission, send and queue a message, and arrange the panels they need.
**Verified:** 2026-11-20T23:59:00Z
**Status:** human_needed — every automated must-have passes; the phase's own acceptance pattern still has a manual browser half that cannot be run
**Re-verification:** Yes — third pass, after 04-16 (the four gaps) and the inserted 04-15 (`SESSION-11`). The previous report's verdicts were **not** copied: each of the four gaps was re-derived from the tree, and the 04-15 must-haves were added to the denominator (61 → 66), as were 04-16's (66 → 70).

## What was run

Against this checkout (`6612577`), all through `mbx`, with `DOCKER_HOST=unix:///Users/scheffel.m/.rd/docker.sock` for every Postgres-backed suite:

| Command | Exit | Result |
|---|---|---|
| `mbx test -p smutje-client` | 0 | **328 passed, 1 ignored, 0 failed** (was 319 at the previous report) |
| `mbx test -p smutje-client every_phone_hit_target_meets_the_touch_floor` | 0 | 1 passed (`ui::screen_tests::every_phone_hit_target_meets_the_touch_floor`) |
| `mbx test -p smutje-client a_click_on_a_clamped_panel_does_not_overwrite_the_stored_width` | 0 | 1 passed (`ui_main::tests::…`) |
| `mbx test -p smutje-client the_post_success_arm_leaves_the_prompt_for_the_event` | 0 | 1 passed (`ui::screen_tests::…`) |
| `mbx test -p smutje-client a_queue_filled_by_the_queue_branch_does_not_flush_into_the_started_turn` | 0 | 1 passed (`app::tests::…`) |
| `mbx test -p smutje-client ui::screen_tests` | 0 | 28 passed, 1 ignored (was 22) |
| `mbx test -p smutje-client ui::composer` | 0 | 18 passed (unchanged) |
| `mbx test -p smutje-client app::tests` | 0 | 19 passed (was 18) |
| `mbx test -p smutje-client ui_main::tests` | 0 | 20 passed (was 19) |
| `mbx test -p smutje-client reducer::tests` / `state::tests` | 0 / 0 | 22 / 6 passed (unchanged) |
| `mbx test -p smutje-client model` | 0 | 5 passed (the SESSION-11 client tests) |
| `mbx test -p smutje-client permission` | 0 | 8 passed (incl. `the_permission_answer_settles_the_card`) |
| `mbx test -p smutje-client draft` / `queue` / `persisted` | 0 / 0 / 0 | 3 / 11 / 2 passed |
| `mbx test -p smutje-protocol` | 0 | 27 passed |
| `mbx test -p smutje-agent` | 0 | 13 + 4 passed |
| `mbx test -p smutje-storage --test postgres` | 0 | 13 passed |
| `mbx test -p smutje-server --test api` | 0 | 18 passed (incl. the three 04-11…13 tests and the three SESSION-11 tests) |
| `mbx clippy --workspace --all-targets -- -D warnings` | 0 | clean (cached: finished in 0.72 s, so it confirms the current tree is the tree that linted, not a fresh lint of new code) |
| `mbx deny check` | 0 | advisories ok, bans ok, licenses ok, sources ok |

**Not run, and why:** `mbx fmt --all` (a write operation — verification is read-only); both wasm32 builds; `mbx test --workspace -- --test-threads=1` (the 730-test serial gate; targeted suites were preferred per instruction, and every crate this phase touched was run individually instead); `mbx test -p smutje-server --test executors` (known flaky under its own parallel load, `deferred-items.md` under 04-13 — unrelated to these gaps). Nothing in this report's score depends on the skipped commands except plan 04-09 truth 4, recorded from 04-16's gate table.

**Also verified by command, not assumption:** `trunk` and `wasm-bindgen` are both absent from `PATH`; `bins/client/dist` is dated 10 Nov 13:16. That is the evidence behind the `human_verification` entry for UAT test 9.

## Goal Achievement

### ROADMAP success criteria

ROADMAP.md now carries **six** criteria (the sixth was added with the inserted 04-15).

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Answer inline; settled prompt names the decider; history reload keeps it answered | ✓ VERIFIED (recorded limitation on the decider) | Fold: `reducer.rs:185-218` moves the prompt into `resolved` with its decision, keyed only on a prompt still in `permissions`; `a_resolved_prompt_moves_from_open_to_settled` (`reducer.rs:911`), `a_named_decider_is_kept` (`:1007`), `a_resolution_without_an_ask_settles_nothing` (`:989`) — 22 `reducer::tests` pass. Frame: `the_permission_answer_settles_the_card` passes, and `the_post_success_arm_leaves_the_prompt_for_the_event` (`screen_tests.rs:814`) now proves the settled card survives the production ordering (POST before event). **Limitation:** the server always sends `decided_by: None` (`agent_support.rs`), so "who decided" is always the honest absence — recorded in `docs/decisions.md` (2026-11-18) and accepted by 04-09 truth 3. |
| 2 | Enter sends, Shift+Enter newlines, `@` popup, `/` client-local only, queue with author, draft per session | ✓ VERIFIED | Keys: `composer.rs` `classify` with exact-modifier arms; `ui::composer` 18/18 (`enter_submits_and_removes_the_key`, `shift_enter_is_a_newline_and_stays_for_the_widget`, `cmd_enter_and_ctrl_enter_submit`, `an_open_popup_owns_enter`, `an_ime_composition_owns_enter`). Mentions and slash: `trailing_word`, `typing_a_mention_and_pressing_enter_accepts_it`, `an_unmatched_mention_says_what_it_searched`, plus `every_slash_command_has_a_dispatched_action` (`ui_main::tests`, 20/20) and `a_known_slash_runs_and_an_unknown_one_is_posted`. Queue with author: `send_plan` (`app.rs:103`), `the_queued_message_names_its_author`, `the_queued_line_names_its_author_and_device`; `queue` filter 11/11. Drafts: `a_draft_survives_a_session_round_trip`, `a_cleared_draft_stays_empty`, `a_draft_send_with_a_queue_arms_the_grace_deadline`. The CR-03 race that used to make this criterion partial is closed (gap 4 below). |
| 3 | Context and bottom panels resize, collapse, and return at the same size after a restart on the same device class | ✓ VERIFIED (one assertion gap, one doc residue) | Per-class store `PanelPrefs`/`PanelLayout` (`state.rs:42-110`), `panel_prefs_round_trip_per_class`, `a_blob_with_a_short_panels_object_loads`, `the_three_classes_are_distinct_prefs` (6/6 `state::tests`). Mount: class/role-salted ids (`ui_main.rs:1918-1933`), `default_size(stored)` (`:124-152`). Reopen: `the_terminal_panel_opens_at_the_persisted_size` and `a_dragged_size_is_persisted_and_reopened` both pass — the second now exercises the *new* write-back gate, which is the regression proof that the gate still admits a real drag. Collapse: `a_collapsed_panel_is_not_mounted`, `collapsing_the_terminal_is_remembered_per_class`, `the_initial_state_reads_the_blob`. **Assertion gap:** the *context* panel's persisted reopen width is wired identically but still no test measures it; only the bottom panel's is asserted. **Doc residue:** `docs/decisions.md:1747-1751` (the second 2026-11-18 panel entry) still describes the retired `pointer.any_down()` gate — see anti-patterns. Neither is a behavioural defect: the clamp case is now closed and tested. |
| 4 | Draws in both themes at 1440×900 and 390×844, composer above the status bar, empty/mid-stream/permission-pending legible | ✓ VERIFIED by assertion for drawing; legibility by eye only | `the_session_states_draw_at_desktop_and_phone_width` renders **28 cases** (7 states × 2 sizes × 2 themes); each state declares a string only it paints, and the count floor is measured in the same pass, so a state that stops drawing drops below it. `the_table_covers_every_session_state` keeps the table at seven. `the_composer_sits_above_the_chrome` asserts the composer's bottom is above the tab strip's reported rect **and** above `844 − (TOUCH_TARGET + P24) − TOUCH_TARGET`. **What is not proven by assertion:** "legibly" — contrast and composition (see human_verification). |
| 5 | At phone width every hit target meets the minimum touch size and nothing overlaps the composer | ✓ **VERIFIED (both clauses)** — was ✗ | Floor: `every_phone_hit_target_meets_the_touch_floor` (`screen_tests.rs:1581`) now walks **all seven `MobileTab` variants × both themes** on a populated screen with per-tab non-vacuity floors and by-label disclosure guards; the six previously sub-floor sites are fixed where they are drawn (`ui_context.rs:116/432/503/538-539/600/823`, `ui_editor.rs:1092`). Overlap: `nothing_overlaps_the_composer` measures every interactive node against the composer's `TextInput` rect, including the jump overlay after a wheel, in both themes. See gap 1 below for the vacuity audit. |
| 6 | A user can set the model for an existing session from the session screen; it applies to the next turn (never to a turn already running), persists on the session, and reaches every controller through `SessionUpdated` | ✓ VERIFIED (04-15 / `SESSION-11`) | Route `PATCH /api/v1/sessions/{id}` (`app.rs:33-35` → `routes/sessions.rs:60-89`), double-optional body, ownership 404, trim + empty rejection; `ServerAgentStore::set_session_model` (`agent_support.rs:43-51`) writes the row then appends and publishes `SessionUpdated`. Next-turn semantics: `run_turn` reloads the row (`turn.rs:83-88`) before `AgentLoop::new`, and `run_inner` resolves the model **once** (`run.rs:157-158` → `:374-382`), so a mid-turn PATCH cannot touch the running turn. Client picker on the composer's model button, `pick_model` consumed (`ui_session.rs:632`), `server default` sends `null`, `last_model` demoted to "last ran …". Tests: protocol 27/27 (`update_session_request_distinguishes_absent_null_and_value`), agent 13+4 (`session_model_outranks_agent_config_and_default`), storage 13/13 (`set_session_model_writes_clears_and_bumps_updated_at`), server api 18/18 (`updating_a_session_model_sets_clears_and_announces_it`, `…_rejects_empty_bodies_and_unknown_sessions`, `…_in_another_users_project_is_not_found`), client 5/5 model tests. |

### The four gaps, re-derived from the tree

Not read from 04-16-SUMMARY.md. Each entry states what the code does now, what the test asserts, and — where the summary could be hiding a vacuous pass — whether the test would actually go red.

#### Gap 1 — phone touch floor on every mounted tab: **CLOSED**

- **The walk iterates all seven variants.** `screen_tests.rs:1599` — `const PHONE_TABS: [MobileTab; 7]` listing Sessions, Chat, Files, Editor, Terminal, Diff, Sync; the test body (`:1581-1698`) is `for theme in [Dark, Light] { for tab in PHONE_TABS { … } }`.
- **It cannot pass by not mounting the tab.** Each pass clicks the shell's own strip button (`click_phone_tab`, `:1488`) and then asserts `app.mobile_tab == tab` (`:1592-1595`). A tab that fails to switch fails before any measurement.
- **Does a tab with zero nodes fail?** Yes. `phone_tab_floor` (`:1534-1545`) gives every variant a floor between 11 (Terminal) and 21 (Chat) with **no wildcard arm** — so adding a `MobileTab` variant is a compile error, not a silent omission — and `assert_phone_floor` (`:1701-1719`) asserts `checked >= min_checked` before it looks at heights.
- **Does an empty Diff tab fail now?** Yes, twice over. The `patch >= 2` guard (`:1606-1616`) requires the working-copy card **and** the live-diff card disclosure; the only two producers of a `"patch"` disclosure in the whole client are `ui_context.rs:686` and `ui_context.rs:768`, both inside the diff bodies. With no diff seeded the count is 0 and the assertion fires. Independently, an empty Diff body drops below its floor of 15. `phone_disclosures` (`:1380-1392`) reads `Role::DisclosureTriangle` labels, so a node count from the shell's own buttons cannot satisfy it. `fixtures::the_phone_population_carries_a_diff_a_change_and_thinking` (`fixtures.rs:1007`) is the guard on the fixture that feeds all this.
- **The geometry is really ≥44 px at 390, and only at 390.** File/dir rows: `row_height = 21.0_f32.max(primitives::touch_min_size(ui).y)` (`ui_context.rs:538-539`) → 44 at phone, 21 at desktop because `touch_min_size` returns `Vec2::ZERO` above the 600 px boundary (`primitives.rs:342-348`). The five small buttons now carry `.min_size(primitives::touch_min_size(ui))` where they are drawn: `ui_context.rs:116` (hide panel), `:432` (reload tree), `:503` (Open editor), `:600` (reload diff), `:823` (reload jj), plus `ui_editor.rs:1092` (close tab). `primitives::clickable_row` still allocates exactly the height it is told (`primitives.rs:477-504`) — the fix is at the call site, as the plan required, not a widened assertion.
- **Honest limits, stated by the test itself** (`:1571-1580`): each diff *line row* is a selectable `Label`, not a target, and the reasoning prose sits inside the measured header; `ScrollBar` and `Splitter` are excluded by role (`phone_targets`, `:1345-1372`).
- **Test observed:** `ui::screen_tests::every_phone_hit_target_meets_the_touch_floor ... ok`, exit 0. I could not mutate the tree (read-only), so the "empty Diff would fail" conclusion is derived from the two disclosure producers above, not from an observed red run — stated as such rather than overstated.
- **Bookkeeping corrected:** the test's doc comment (`:1571-1580`) and `04-VALIDATION.md:72` now name what the walk covers. The stale 04-UAT test-8 note (which says the walk only covers Chat and Sessions) is a historical record of what the user saw, not a live claim.

#### Gap 2 — panel write-back gate: **CLOSED**

- **The gate is this panel's own splitter.** `ui_main.rs:304-326`: `let resizing = resize.is_some_and(|r| r.dragged() || r.drag_stopped()); if !resizing { return; }`. Both call sites (`:136-143` context, `:179-186` terminal) pass `ctx.read_response(panel_resize_id(…))`, and `panel_resize_id` (`:1962-1964`) rebuilds egui's handle id from the same salt the panel mounted with.
- **A clamp cannot be stored even mid-drag.** `:320-323` refuses any `observed` that is not strictly inside `size_range` (`observed <= min || observed >= max → return`), so a drag that ends pinned at an edge does not persist the edge.
- **The test asserts its own premise.** `ui_main::tests::a_click_on_a_clamped_panel_does_not_overwrite_the_stored_width` (`:2636-2673`): stores 760, renders in a 900×900 window, then — *before* clicking — asserts a `Role::Splitter` node exists and that the leftmost one sits at `x > 200` (`:2651-2661`), i.e. the panel really is narrower than 700 and the frame really is clamped. Only then does it click the middle of the window and assert `Persisted` still holds 760.
- **It would fail if the gate were removed.** `Harness::click` (`test_harness.rs:146-174`) runs a frame carrying `PointerButton { pressed: true }`; under the old `input.pointer.any_down()` gate that frame passed, and the clamped observed width (<700) differs from 760 by more than the 0.5 pt threshold, so the value would have been stored and `dirty_persist` set. The premise assertion is what makes that counterfactual sound rather than hypothetical.
- **Regression proof that the gate is not over-tight:** `a_dragged_size_is_persisted_and_reopened` and `the_terminal_panel_opens_at_the_persisted_size` both still pass, so `read_response` does find the handle and `dragged()`/`drag_stopped()` do fire on a real drag.
- **Test observed:** `ui_main::tests::a_click_on_a_clamped_panel_does_not_overwrite_the_stored_width ... ok`, exit 0.
- **Residue (documentation, not behaviour):** the primary 2026-11-18 entry is corrected (`docs/decisions.md:1584-1597`, "corrected by 04-16 T2") and the code's doc comment (`ui_main.rs:291-303`) now matches the code, but a **second** 2026-11-18 entry at `docs/decisions.md:1747-1751` still says `write_back_panel_size` gates on `pointer.any_down()`. See anti-patterns.

#### Gap 3 — the permission event is the authority: **CLOSED**

- **The POST-success arm deletes nothing.** `ui_session.rs:129-160`: `Ok((_, Ok(()))) => {}` with the reason in a comment; the failure arm only toasts. The optimistic-answer map is pruned by prompt presence (`:167-174`), which now only becomes false **after** the event has moved the prompt into `resolved`.
- **The test drives the production ordering.** `screen_tests.rs:814-936`: click `Allow once` (asserts the decision is recorded locally) → install a **ready** `(request_id, Ok(()))` promise and call `app.poll_session` → assert the promise was consumed, the prompt is **still** in `permissions` (len 1), and the optimistic answer survives → render and assert the open card shows the user's own answer ("Allow once by you") above the original title → fold `permission_resolved` through `SessionState::apply_payload_json`, the same call `live.poll` makes → assert (a) `resolved.len() == 1` with `decision == AllowOnce`, (b) `permissions.is_empty()`, (d) `resolved[0].prompt.description == "Run the test suite?"` → a second `poll_session` prunes the optimistic answer → render and assert `Allow once · who is not reported` + the original title, and (c) no `Button` node whose label contains `Allow` or `Deny`.
- **Production ordering is unchanged and is the one tested:** `poll_all` calls `poll_session` at `app.rs:990` and `live.poll` at `:999`. The test polls the POST first for exactly that reason (`screen_tests.rs:804-812` explains it, including why `Live`'s socket is not driven directly: its fields are private to `live.rs`).
- **It would fail if the removal were restored:** the assertion at `:850-855` (`permissions.len() == 1` after the POST) goes red, and so does the settled-card assertion, because the reducer settles only a prompt it still finds open.
- **Test observed:** `ui::screen_tests::the_post_success_arm_leaves_the_prompt_for_the_event ... ok`, exit 0. The normal path is also still green: `the_permission_answer_settles_the_card ... ok`.

#### Gap 4 — the queue cannot flush into a just-started turn: **CLOSED**

- **The first enqueue in the `Queue` branch arms the deadline.** `app.rs:714-738`: inside `if entry.queue.is_empty()` both `entry.armed_at = checkpoints` and `entry.awaiting_turn_until = Some(now + TURN_START_GRACE_SECS)`. The comment states the one rule ("whoever first fills the queue arms…, whichever arm of `send_plan` queued it") and keeps the deliberate scope note that nothing is posted there.
- **The rest of the decision path is untouched.** `post_message` still arms the grace for a draft send that leaves a queue (`app.rs:784-792`), and `flush_ready` (`:163-179`) is unchanged: the idle fallback still returns true only when `!state.awaiting_turn`.
- **The test proves both halves.** `app::tests::a_queue_filled_by_the_queue_branch_does_not_flush_into_the_started_turn` (`:1791-1855`) reconstructs the CR-03 repro exactly — idle session, a *ready but unpolled* successful post, then a second Enter — asserts `send_plan(...) == SendPlan::Queue` (so it is the `send_pending` arm, not `Active`), asserts the queue has 1 and `awaiting_turn_until.is_some()`, then after `poll_session`: the post was folded, `checkpoints` is still 4, **the queue is still 1** (nothing posted into the turn the post started), `armed_at == 4`; then bumps `checkpoints` to 5 and polls again: **the queue is empty**. Held frame and eventual flush are both asserted, so the guard cannot degenerate into a permanent block.
- **Test observed:** `app::tests::a_queue_filled_by_the_queue_branch_does_not_flush_into_the_started_turn ... ok`, exit 0. The neighbouring queue tests (`a_post_that_starts_no_turn_does_not_wedge_the_queue`, `a_failed_queued_send_returns_to_the_front`, `an_active_session_queues_between_steps`, `the_front_of_the_queue_flushes_first`, `a_draft_send_with_a_queue_arms_the_grace_deadline`) all pass unchanged — 11/11 under the `queue` filter.
- **Second door, recorded not closed:** the queued-send *failure* arm clears the deadline on any `ApiError` (`ui_session.rs`, the `poll_session` failure arm), so an ambiguous failure can retry into the turn that POST started. `deferred-items.md` under 04-16, with its own reproduction. This is outside the must-have, which is about the success/Idle interleaving.

### Observable truths (all 16 plans, 70 must-have truths)

| Plan | Truths | Status |
|---|---|---|
| 04-01 | inline answer settles naming the decision / decider only when carried / buttons from `choices` / replay leaves no open prompt and the list is turn-bounded / optimistic answer holds until the event and the event wins | 5 ✓ (gap 3 closed) |
| 04-02 | `press_with`, `type_text`, `drag` (proved on the shipped splitter), `rect_of`, `Harness::tab_until_focused` | 5 ✓ |
| 04-03 | exact-modifier Enter/Shift+Enter; IME/arrow/Tab/Escape untouched; popup owns Enter; one popup for `@` and `/`; `@` = loaded paths; every `/` name dispatches | 6 ✓ |
| 04-04 | mid-turn message held in the client queue; author shown; one flush per completed turn and never twice; per-session draft; the screen uses `ui::composer`; `/name` runs locally | 6 ✓ (gap 4 closed) |
| 04-05 | `FocusRequest{target,token}`; two mounted views independent; Cmd/Ctrl+Enter composer-scoped; `focus_composer` scan | 4 ✓ (`no_enter_shortcut_in_handle_shortcuts`, `no_retired_focus_bool_left`) |
| 04-06 | geometry per class; old blob still loads; 168/230 by role; class-salted id differs | 4 ✓ |
| 04-07 | both panels resize and reopen at `Persisted`; no write-back from a clamped frame; collapse survives restart; 168/230 from the theme; Terminal\|Problems with no Debug | 5 ✓ (gap 2 closed) |
| 04-08 | every control ≥44 px from AccessKit; floor is a phone step only; composer above the chrome and nothing overlaps; non-vacuity counted | 4 ✓ (gap 1 closed) |
| 04-09 | 7 states × 2 themes × 2 sizes with unique signatures; the table cannot pass by painting chrome; every decision recorded; gate green | 4 ✓ (`docs/decisions.md` carries the phase's 2026-11-18 entries plus eight 2026-11-20 entries, the four gap-closure ones included; clippy + deny re-run green) |
| 04-10 | Open opens the session; works when already selected; palette/session-created/startup paths; palette project row routes | 4 ✓ |
| 04-11 | new session idle; column default idle; turnless POST stays idle; old rows repaired | 4 ✓ |
| 04-12 | accepted turn is Active before spawn; refusal path unchanged; real turn ends idle | 3 ✓ |
| 04-13 | restart resets server-executed mid-turn rows; device-assigned rows keep status; repair before serving | 3 ✓ |
| 04-14 | `Active` doc says "turn in flight"; `send_plan` invariant comment; three decision entries; gate green | 4 ✓ |
| **04-15** | **model settable on an existing session from the session screen and used by the next turn / a mid-turn choice never rewrites the turn in flight / persisted on the row, published as `SessionUpdated`, visible to every controller / the model button opens a picker and `pick_model` is consumed / cleared-to-default says so and does not show the last turn's model as the selection** | **5 ✓ (new)** |
| **04-16** | **seven-tab walk with per-tab non-vacuity / clamped frame never written back, only this panel's drag inside `size_range` / the event settles the card and the POST-success arm deletes nothing / a queue filled by the Queue branch is guarded by the same deadline** | **4 ✓ (new)** |

**Score: 70/70 truths verified.** Arithmetic: 61 (04-01…04-14, unchanged denominator) + 5 (04-15) + 4 (04-16) = 70. The four 04-16 truths restate the four that failed last time, and those failures are now closed in their own plans too — that is a fix, not a double count: the same code satisfies both statements.

The 57 truths that were already green were re-confirmed by the suites above rather than re-derived line by line; the ones whose code actually changed (composer, permission card, drafts, panel write-back, phone walk) were re-read at the source, and the tests that pin them are named in the tables here.

### Required artifacts

| Artifact | Status | Details |
|---|---|---|
| `bins/client/src/reducer.rs` | ✓ | `ResolvedPermission`, `SessionState.resolved`, both fold arms (`:185-218`), checkpoint clear, `MAX_SETTLED_PERMISSIONS` cap |
| `bins/client/src/ui/permission_prompt.rs` | ✓ | speaks `PermissionDecision`; `offered_choices`; `(None, Some)` status-line arm |
| `bins/client/src/ui/text.rs` | ✓ | `permission_decision_label`, uniqueness test |
| `bins/client/src/ui/composer.rs` | ✓ | `Submit`/`classify`/`composer_id`/`slash_of`/`trailing_word`/`queued_line`, `CompletionPopup`, `ComposerAction::pick_model` now consumed |
| `bins/client/src/ui/test_harness.rs` | ✓ | `press_with` `:105`, `click` `:146`, `type_text` `:187`, `drag` `:225`, `tab_until_focused` `:377`, `rect_of` `:412`, drag probe `:920` |
| `bins/client/src/state.rs` | ✓ | `SessionComposer{ draft, queue, armed_at, awaiting_turn_until }`, `PanelPrefs`/`PanelLayout` `:42-110`, `BottomTab` |
| `bins/client/src/theme.rs` | ✓ | `TERMINAL_SESSION=168`, `TERMINAL_EDITOR=230`, `TOUCH_TARGET=44`, `is_phone_width` `:467`, phone `interact_size` step `:983-990` |
| `bins/client/src/router.rs` | ✓ | `LayoutClass: Hash`; `Router::go` is the only writer of the private `screen` |
| `bins/client/src/ui_main.rs` | ✓ | `write_back_panel_size` `:304-326` (splitter gate + range refusal), `panel_resize_id` `:1962`, clamp test `:2636`, class/role salts `:1918-1933`, `Persisted` defaults `:124-152`, first-frame eviction `:259-278`, slash table `:1735`, palette project route `:1628` |
| `bins/client/src/ui_context.rs` | ✓ | `row_height = 21.0.max(touch_min_size.y)` `:538-539`; `min_size(touch_min_size)` at `:116`, `:432`, `:503`, `:600`, `:823`; both `"patch"` disclosures at `:686` and `:768` |
| `bins/client/src/ui_editor.rs` | ✓ | close-tab `×` at the touch floor `:1088-1096` |
| `bins/client/src/ui/fixtures.rs` | ✓ | `populate_phone_session` `:697`, its guard test `:1007`, `permission_resolved`, `queued_message`, `long_transcript`, `two_session_apps` |
| `bins/client/src/ui/screen_tests.rs` | ✓ | 7-state matrix, permission fold test, POST-then-event test `:814`, two-view isolation, panel tests, seven-tab walk `:1581`, placement/overlap |
| `bins/client/src/ui_session.rs` | ✓ | POST-success arm deletes nothing `:129-160`; optimistic map pruned by prompt presence `:167-174`; model picker `:616-698`; "last ran …" / "model not reported" `:893-904` |
| `bins/client/src/app.rs` | ✓ | Queue-branch arm `:714-738`; `flush_ready` `:163-179`; `set_session_model` `:897`, `apply_session_row` `:921`; CR-03 test `:1791` |
| `bins/client/src/api.rs` | ✓ | `patch_session` `:280` |
| `crates/protocol/src/api.rs` | ✓ | `UpdateSessionRequest { model: Option<Option<String>> }` `:74-91` with `double_option`; round-trip test `:320-339` |
| `crates/storage/src/lib.rs` | ✓ | `set_session_model` `:509-523` (model + `updated_at`, `NotFound("session")`), `reset_orphaned_sessions`, `create_session` status |
| `crates/storage/migrations/0005_session_status_default_idle.sql` | ✓ | default `idle` + one-shot backfill excluding device-assigned rows |
| `bins/server/src/routes/sessions.rs` | ✓ | `update` `:60-89`: ownership via `load_owned_session`, 400 on absent/empty, trim, `Json<Session>` |
| `bins/server/src/agent_support.rs` | ✓ | `set_session_model` `:43-51` → row, append `SessionUpdated`, publish; best-effort append `:57-73` |
| `bins/server/src/app.rs` | ✓ | `.patch(routes::sessions::update)` on the protected router `:33-35` |
| `bins/server/src/turn.rs` | ✓ | session reloaded at turn start `:83-88`; `Active` before spawn |
| `bins/server/src/state.rs` | ✓ | `reset_orphaned_sessions()` first in `assemble` |
| `crates/agent/src/run.rs` | ✓ | `resolve_model_id` `:374-382` → `pick_model_id` `:957-964`; resolved once per turn, no reload in the loop |
| `crates/protocol/src/model.rs` | ✓ | corrected `Active` doc, no wire change |
| `docs/decisions.md` | ✓ (one stale bullet) | the phase's 2026-11-18 entries plus eight 2026-11-20 entries, incl. the corrected panel geometry, the permission authority, the coverage walk and arm-and-hold; `:1747-1751` is still stale |
| `deny.toml` | ✓ | `RUSTSEC-2026-0543` ignored with a written reason |
| `04-VALIDATION.md` | ✓ | SESSION-09 row corrected to name all seven tabs, the populated screen and the disclosure guards (`:72`) |

### Key links

| From | To | Via | Status |
|---|---|---|---|
| `ui/screen_tests.rs` walk | every mounted tab's control | the walk is the authority; each sub-floor control was fixed at its drawing site, not by widening the assertion | ✓ WIRED |
| `ui_context.rs` rows/buttons | `primitives::touch_min_size` | one helper, six call sites, `ZERO` above 600 px so desktop is untouched | ✓ WIRED |
| `ui_main.rs::write_back_panel_size` | egui's panel resize handle | `panel_resize_id(ui, salt) = scope_id().with(salt).with("__resize")`, read with `ctx.read_response` | ✓ WIRED (proved by a real drag persisting and reopening) |
| `ui_main.rs::write_back_panel_size` | `state.rs::panels_mut` | writes `Persisted` **and** `dirty_persist`, gated on `dragged()/drag_stopped()` and a strictly-in-range size | ✓ WIRED |
| `ui_session.rs` POST arm | `reducer.rs` resolution | POST deletes nothing; the event moves the prompt into `resolved`, which is the only thing that can title the card | ✓ WIRED |
| `ui_session.rs::permissions_ui` | `reducer::resolved` | the settled card's only source; the prompt survives until the event | ✓ WIRED |
| `app.rs::submit_composer` Queue branch | `flush_ready`'s `awaiting_turn` | the first enqueue arms the same `TURN_START_GRACE_SECS` a draft send arms | ✓ WIRED |
| `app.rs::send_plan` | `turn.rs::maybe_start` | `Active` ⇒ queue; `Active` is only written when a turn is accepted | ✓ WIRED |
| `POST/PATCH /api/v1/sessions/{id}` | `ServerAgentStore` | route → row write → `SessionUpdated` append → hub publish; a bare store write would leave other controllers stale | ✓ WIRED |
| `crates/agent/src/run.rs::resolve_model_id` | `sessions.model` | read once per turn from the `Session` loaded by `run_turn`; a PATCH is inert until the next reload | ✓ WIRED |
| `ui/composer.rs` model button | `ui_session.rs` picker | `action.pick_model` / `action.model_button` are consumed; the picker is keyed by `composer_id(session).with("model_picker")` so two mounted views cannot share it | ✓ WIRED |
| `app.rs::apply_session_row` | open session + session list | the single place a PATCH reply becomes the selection, so header/composer/status cannot disagree | ✓ WIRED |
| `ui_main.rs` Open arm | `Screen::Session` | `select_session` writes the route first, before the already-selected guard | ✓ WIRED (04-10, regression-checked) |
| `state.rs::assemble` | `lib.rs::reset_orphaned_sessions` | same predicate as migration 0005, every boot | ✓ WIRED (04-13, regression-checked) |

### Data-flow trace (Level 4)

| Artifact | Data variable | Source | Real data | Status |
|---|---|---|---|---|
| status chip / composer chip | `session.status` | `SessionUpdated` written by `maybe_start` and `AgentLoop::run`, read from Postgres | ✓ | FLOWING |
| settled permission card | `session.resolved` | `PermissionResolved` appended in `agent_support.rs`; the prompt it titles comes from `permissions`, which now survives the POST | ✓ (server never fills `decided_by`; honest absence by design) | FLOWING — no longer racy |
| queued line | `composers[id].queue` | `submit_composer` → `Queue` branch; `queued_message` takes `me.display_name` + `persisted.device_name` | ✓ | FLOWING |
| terminal panel height | `persisted.panels(class).terminal` | `Persisted` JSON blob, per class | ✓ | FLOWING |
| context panel width | `persisted.panels(class).right` | same blob; written only by a real drag inside range, reopened via `default_size` | ✓ | FLOWING (no test measures the reopen; see SC3) |
| model label (header, composer, status bar) | `session.session.model` | `PATCH` reply → `apply_session_row`, or `SessionUpdated` → reducer; never `last_model` | ✓ | FLOWING |
| model picker rows | `settings_data.models` | `GET /api/v1/models`, fetched on first open | ✓ | FLOWING |
| Problems list | `EditorTabState.diagnostics` | `the_problems_list_is_wired_to_the_open_tabs` | ✓ | FLOWING |
| file tree rows (phone) | `files.dirs` entries | loaded tree | ✓ | FLOWING — rows are now 44 px at phone width |

### Behavioral spot-checks

| Behavior | Command | Result | Status |
|---|---|---|---|
| Seven-tab phone floor, both themes | `mbx test -p smutje-client every_phone_hit_target_meets_the_touch_floor` | exit 0; `ui::screen_tests::every_phone_hit_target_meets_the_touch_floor ... ok` | ✓ PASS |
| Clamp write-back | `mbx test -p smutje-client a_click_on_a_clamped_panel_does_not_overwrite_the_stored_width` | exit 0; `ui_main::tests::… ... ok` | ✓ PASS |
| POST-before-event permission ordering | `mbx test -p smutje-client the_post_success_arm_leaves_the_prompt_for_the_event` | exit 0; `ui::screen_tests::… ... ok` | ✓ PASS |
| Queue held on the Idle frame, flushed on the checkpoint | `mbx test -p smutje-client a_queue_filled_by_the_queue_branch_does_not_flush_into_the_started_turn` | exit 0; `app::tests::… ... ok` | ✓ PASS |
| Whole client crate (incl. composer, drafts, permission, panels) | `mbx test -p smutje-client` | 328 passed, 1 ignored, 0 failed | ✓ PASS |
| Composer keys and popups | `mbx test -p smutje-client ui::composer` | 18 passed | ✓ PASS |
| Panel drag persists and reopens through the new gate | `mbx test -p smutje-client persisted` | 2 passed (`a_dragged_size_is_persisted_and_reopened`, `the_terminal_panel_opens_at_the_persisted_size`) | ✓ PASS |
| Permission normal path | `mbx test -p smutje-client permission` | 8 passed (incl. `the_permission_answer_settles_the_card`) | ✓ PASS |
| Drafts and queue | `mbx test -p smutje-client draft` / `queue` | 3 / 11 passed | ✓ PASS |
| Three-body PATCH contract | `mbx test -p smutje-protocol update_session_request_distinguishes_absent_null_and_value` | exit 0; `api::tests::… ... ok` | ✓ PASS |
| Model precedence chain | `mbx test -p smutje-agent session_model_outranks_agent_config_and_default` | exit 0; `run::tests::… ... ok` | ✓ PASS |
| Storage writes/clears/bumps | `mbx test -p smutje-storage --test postgres set_session_model_writes_clears_and_bumps_updated_at` | exit 0; `… ... ok` (real Postgres; no "skipping" line printed) | ✓ PASS |
| PATCH announces, trims, 404s, 400s | `mbx test -p smutje-server --test api updating_a_session` | 3 passed | ✓ PASS |
| Server API suite (04-11…13 regressions) | `mbx test -p smutje-server --test api` | 18 passed | ✓ PASS |
| Client model picker | `mbx test -p smutje-client model` | 5 passed | ✓ PASS |
| Lint | `mbx clippy --workspace --all-targets -- -D warnings` | exit 0 | ✓ PASS |
| License/ban/source policy | `mbx deny check` | advisories ok, bans ok, licenses ok, sources ok | ✓ PASS |
| Browser pass (UAT test 9) | — | `trunk` and `wasm-bindgen` not installed; bundle dated 10 Nov | ? BLOCKED (human) |

### Requirements coverage

| Requirement | Source plan(s) | REQUIREMENTS.md status | Verdict | Evidence |
|---|---|---|---|---|
| SESSION-04 | 04-01, 04-09, 04-16 | line 30 `[ ]`, table line 145 `Pending` | ✓ SATISFIED (recorded limitation on the decider) | `reducer.rs:185-218`; `screen_tests.rs:814` and the fold test; replay leaves no open prompt; UAT 1 |
| SESSION-05 | 04-03, 04-04, 04-05, 04-11…04-14, 04-16 | line 31 `[x]`, table line 146 `Complete` | ✓ SATISFIED (the residual CR-03 race is closed; one second door recorded in `deferred-items.md`) | `ui/composer.rs`; `app.rs:103/163/714-738`; `screen_tests.rs` queue test; `app::tests` 19/19 |
| SESSION-08 | 04-06, 04-07, 04-09, 04-16 | line 34 `[ ]`, table line 149 `Pending` | ✓ SATISFIED (bottom half fully asserted; context width code-verified only; clamp gate closed) | `state.rs:42-110`; `ui_main.rs:124-152`, `:304-326`, `:2636`; panel tests green |
| SESSION-09 | 04-08, 04-09, 04-02, 04-05, 04-16 | line 35 `[ ]`, table line 150 `Pending` | ✓ SATISFIED, including ROADMAP SC5's touch floor at last | `screen_tests.rs:1581-1698`; `ui_context.rs` / `ui_editor.rs` touch sites; `04-VALIDATION.md:72` |
| SESSION-11 | 04-15 | line 36 `[x]`, table line 151 `Complete` | ✓ SATISFIED | `protocol/api.rs:74-91`; `storage/lib.rs:509-523`; `routes/sessions.rs:60-89`; `agent_support.rs:43-51`; `run.rs:374-382`; five client tests; ROADMAP SC6 |

**Orphaned requirements:** none. Every ID in ROADMAP's Phase 4 list (SESSION-04, -05, -08, -09, -11) is claimed by at least one plan, and every ID declared in the 16 plans is either one of those five or FOUND-01 (04-10, 04-14 — routing, already Complete in Phase 2).

**Traceability note for the orchestrator:** three IDs are still `Pending` in REQUIREMENTS.md (lines 30/34/35 and the table) and ROADMAP.md:25 still shows Phase 4 unchecked. The code satisfies them; the bookkeeping is the orchestrator's to change, and the only open acceptance item is the browser pass.

### Anti-patterns found

| File | Line | Pattern | Severity | Impact |
|---|---|---|---|---|
| `docs/decisions.md` | 1747-1751 | "gates on `pointer.any_down()`" in the second 2026-11-18 panel entry | ⚠ Warning | stale description of retired code. The primary entry (`:1584-1597`) and the code doc comment (`ui_main.rs:291-303`) are correct, so this is one unrotated paragraph, not a behaviour claim the code violates |
| 04-UAT.md | 53 | note says the automated walk "only covers Chat and Sessions" | ℹ Info | a historical record of what the user saw at the time; the walk now covers all seven. Rewriting a UAT note is the orchestrator's call, not a code gap |
| `bins/client/src/ui_session.rs` | poll_session failure arm | the queued-send failure arm clears `awaiting_turn_until` on any `ApiError` | ⚠ Warning (known, deferred) | an ambiguous failure can retry into the turn that POST started — the CR-03 shape through a second door. `deferred-items.md` under 04-16, with its own reproduction |
| `bins/server/src/turn.rs` | 21 | `maybe_start`'s model guard is narrower than `resolve_model_id`'s chain | ℹ Info (known, deferred) | clearing to "server default" on a server with `config.model` but no `default_model` stores the message and starts no turn — `deferred-items.md` under 04-15 |

No placeholder or `TODO` stubs were found in the phase's artifacts, and no sub-floor control, no prompt-deleting arm, no unarmed queue branch and no `pointer.any_down()` gate remains in the client.

### Human verification required

1. **Browser (wasm) pass — 04-UAT test 9.** Serve the build, sign in, open a session, stream a turn, queue a message, answer a permission, drag a panel. *Expected:* same behaviour as desktop, no missing glyphs, no console errors. *Why human, and why not a pass:* `trunk` and `wasm-bindgen` are both uninstalled and the only bundle in the tree predates phases 1-4, so the phase's browser half cannot be tested against the shipped code. **This is the one item that prevents a `passed` verdict for the phase.**
2. **Both-theme legibility at 1440×900** across empty / mid-stream / permission pending / settled / queued. The matrix proves the right strings paint; it cannot judge contrast or composition.
3. **A permission answered from a second client.** UAT test 10 settled the card, but from this client after a 404'd POST; the cross-device path is unexercised.
4. **Phone sweep with a thumb across all seven tabs.** The geometry is now measured for every tab; reachability with a real thumb is not.
5. **Panel resize feel** at 1440 and 900, dragging both handles to their limits.

### Gaps summary

Nothing that the phase's must-haves require is missing. All four items the previous report recorded are closed in the code, pinned by a test that would fail if the fix were reverted, and observed green in this run:

1. **The phone floor now reaches every mounted tab.** The walk iterates `PHONE_TABS` (all seven variants, both themes), clicks the real strip and asserts the switch, demands a per-tab non-vacuity floor from a wildcard-free `match`, and guards the Diff and Chat bodies by disclosure label. The six sub-floor sites are fixed where they are drawn; desktop keeps its 21 px row because `touch_min_size` is zero above the breakpoint.
2. **The panel write-back gate is the splitter's own response plus a range refusal**, and the clamp test asserts its own premise (the window really clamps) before it clicks — so it would go red against the old global pointer gate.
3. **The permission card is settled by its event, never by its POST.** The POST-success arm deletes nothing, and the new test polls a ready 2xx *before* folding `PermissionResolved`, then asserts one settled card, no open prompt, no button and the original title.
4. **The queue arms its deadline at the first enqueue in the `Queue` branch**, and the test proves both halves — nothing posts on the Idle frame, and the message still flushes on the checkpoint.

Two things keep this from `passed`, and neither is an unmet must-have:

- **The browser pass is blocked on tooling** (UAT test 9). ROADMAP.md:18 makes a browser pass part of every screen phase's acceptance, so the phase cannot be declared complete on automation alone. This is a `human_needed`, not a `gaps_found`: the code has not been shown to fail anything.
- **One stale decisions paragraph** (`docs/decisions.md:1747-1751`) still describes the retired `pointer.any_down()` gate. Documentation only; the primary entry and the code are correct. It is named here so it is fixed rather than rediscovered.

A smaller item worth carrying forward rather than fixing: the **context panel's** persisted reopen width is wired identically to the bottom panel's but no test measures it (SC3's "assertion gap"). The clamp test's premise assertion does at least prove the context panel's geometry responds to the window.

---

_Verified: 2026-11-20T23:59:00Z_
_Verifier: gsd-verifier (deepseek-v4.1-flash)_
