---
phase: 04-session-interaction-and-shell
verified: 2026-11-20T19:05:00Z
status: gaps_found
score: 57/61 must-haves verified
re_verification:
  previous_status: gaps_found
  previous_score: 35/43
  gaps_closed:
    - "Clicking Open on a conversation row opens that session (04-UAT test 12; root cause: the route is now written inside select_session before the guard)"
    - "A newly created session is idle, so its first message is sent rather than queued (04-UAT test 13; root cause: create_session writes idle, the 0005 default is idle, maybe_start marks Active before spawn, and a restart resets orphaned rows)"
    - "A turn the server has accepted is active on the wire before the spawned work begins"
    - "Restarting the server returns every server-executed session left mid-turn to idle"
  gaps_remaining:
    - "At phone width every interactive control on the session screen is at least 44 px tall, measured from the AccessKit tree (the walk still visits only Chat and Sessions; Files/Diff/jj/Editor paint 21 px rows and small_buttons)"
    - "A size measured on a clamped or collapsed frame is never written back (the gate is still pointer-down-anywhere, not this panel's drag)"
    - "Answering optimistically shows the user their own answer until PermissionResolved arrives; the event always wins (the POST-success arm can still delete the prompt first)"
    - "The queue flushes one message per completed turn and never into the turn a just-resolved post started (the Queue branch still leaves awaiting_turn unset)"
  regressions: []
gaps:
  - truth: "At phone width every interactive control on the session screen is at least 44 px tall, measured from the AccessKit tree (ROADMAP success criterion 5; 04-08-PLAN truth 1)"
    status: failed
    reason: "The only hit-target walk renders the Chat tab and the Sessions tab. At 390×844 the session screen also mounts Files, Editor, Terminal, Diff and jj (ui_main.rs:91-99), and the Files/Diff/jj bodies still paint hand-allocated 21 px rows and five `ui.small_button`s, which egui's small class gives `min_size: Vec2::ZERO` — the project's own comment says so (theme.rs:972-980). Those are deterministic below-floor rects, so a walk that visited them would fail. Nothing in the gap-closure plans (04-10…04-14) touched ui_context.rs or ui_editor.rs, so the prior verification's gap 4 is unchanged."
    artifacts:
      - path: "bins/client/src/ui/screen_tests.rs"
        issue: "every_phone_hit_target_meets_the_touch_floor (1251-1290) walks `permission_pending` on Chat (1261) and `MobileTab::Sessions` (1285) only; its doc comment (1238-1249) and 04-VALIDATION.md call it 'every interactive node at 390×844'"
      - path: "bins/client/src/ui_context.rs"
        issue: "line 500 `clickable_row(ui, 21.0, …)` for every file/dir row; `small_button` at 412 (reload tree), 471 (Open editor), 554 (reload diff), 765 (reload jj)"
      - path: "bins/client/src/ui/primitives.rs"
        issue: "clickable_row (477-504) calls `allocate_exact_size(vec2(width, height), …)`, so the AccessKit node is exactly 21 px; touch_min_size (342-348) exists but no call site in ui_context.rs uses it"
      - path: "bins/client/src/ui_editor.rs"
        issue: "line 1085 `small_button(\"×\")` on the Editor tab at phone width"
      - path: "bins/client/src/theme.rs"
        issue: "lines 972-980 state that `.small_button` and hand-painted rects are NOT reached by the phone step and 'must be fixed where they are drawn, one by one' — four of those sites were fixed (sidebar, session header, pill, jump overlay), six were not"
    missing:
      - "Loop the walk over all seven MobileTab variants with a per-tab non-vacuity floor, and fix what it finds"
      - "Raise the file-tree row to `primitives::touch_min_size` height and the five `small_button`s to a 44 px control at phone width (plus the Editor tab's close-tab `×`)"
      - "Correct the doc comment and 04-VALIDATION.md's SESSION-09 row to name the tabs the walk covers"
  - truth: "A size measured on a clamped or collapsed frame is never written back, so a narrow window cannot silently shrink the saved size (04-07-PLAN truth 2)"
    status: failed
    reason: "The write-back gate is `pointer.any_down()` anywhere in the window, not this panel's own resize response. A frame where the panel is clamped (window narrower than the stored width, or taller terminal than the window) makes `observed` differ from `stored`; the next pointer press anywhere in the app then persists the clamped value and marks the blob dirty. The doc comment and the decisions entry claim the gate distinguishes a clamp from a choice; it cannot. No test exercises the clamp case (the prior verification asked for 'stored right width 760, window 900, one click anywhere' and none exists)."
    artifacts:
      - path: "bins/client/src/ui_main.rs"
        issue: "write_back_panel_size (282-306): `if !ctx.input(|input| input.pointer.any_down()) { return; }` — any press in the app, then `(observed - stored).abs() <= 0.5` and the store"
      - path: "bins/client/src/ui_main.rs"
        issue: "the same function's doc comment (284-289) asserts the opposite of what the code does"
    missing:
      - "Gate on the panel's own response (`response.dragged()` / `drag_stopped()`), or require `observed` strictly inside `size_range` so a clamp can never be stored"
      - "Add the clamp test: stored right width 760, window 900, one click anywhere, assert Persisted still holds 760"
      - "Correct the 2026-11-18 panel-geometry decisions entry"
  - truth: "Answering optimistically shows the user their own answer until the `PermissionResolved` event arrives; the event always wins (04-01-PLAN truth 5; ROADMAP success criterion 1)"
    status: partial
    reason: "The POST-success arm still deletes the prompt from `permissions`, and the optimistic map is pruned immediately afterwards; the reducer only settles a prompt it finds still open. So if the answer POST resolves before the event is folded, the card disappears and the event settles nothing. `poll_session` (which polls that POST and calls flush) runs before `live.poll` (which folds the event) in the same frame (app.rs:920 vs 929), so the ordering is a race, not a guarantee. 04-UAT test 1 and test 10 observed the event winning 4/4 times, so the user-facing path currently works; the previous verification's prescribed fix was never applied."
    artifacts:
      - path: "bins/client/src/ui_session.rs"
        issue: "lines 117-121: `Ok((request_id, Ok(()))) => self.session.permissions.retain(…)` removes the prompt on POST success; 133-138 then prunes `permission_answers`, so no optimistic card survives either"
      - path: "bins/client/src/reducer.rs"
        issue: "lines 185-218 settle only a prompt still present in `permissions` ('a resolution without an ask settles nothing')"
      - path: "bins/client/src/ui/screen_tests.rs"
        issue: "the_permission_answer_settles_the_card (704-796) injects PermissionResolved while the prompt is still open and never polls a ready POST first, so it cannot see the production ordering"
    missing:
      - "Do not remove the prompt in the POST-success arm — let the event move it into `resolved` (the prompt is the only thing that can title the card)"
      - "Add a test that drives `poll_session` with a ready successful POST first and folds PermissionResolved in the following `live.poll`, asserting one settled card and no open prompt"
  - truth: "The queue flushes one message per completed turn — only when the session is idle and a checkpoint has arrived since the last flush — with an idle failed turn as the fallback, and never twice (04-04-PLAN truth 3)"
    status: partial
    reason: "The `SendPlan::Queue` branch arms `armed_at` but deliberately leaves `awaiting_turn_until` unset ('Arming is not flushing: the deadline is left alone here'), and `post_message` only arms the grace when the queue was already non-empty at draft-send time. So the CR-03 repro — idle session, Enter, then Enter again before the POST resolves, the second message queued by the send_pending branch — reaches `flush_ready` with status still `Idle`, `checkpoints == armed_at` and `awaiting_turn == false`, and the idle fallback posts it into the turn the first message just started. `maybe_start` then refuses and the message is stored but never answered. 04-12 (Active written before spawn) shortens the window but does not close it, because flush runs before the event is folded. 04-UAT test 2 exercised a different path (queue while a permission is pending), which flushes correctly."
    artifacts:
      - path: "bins/client/src/app.rs"
        issue: "submit_composer 700-716: the Queue branch sets `armed_at` on first enqueue and never the deadline; 740-770 post_message arms only `.filter(|entry| !from_queue && !entry.queue.is_empty())`"
      - path: "bins/client/src/app.rs"
        issue: "flush_ready 163-179: the final `!state.awaiting_turn` fallback returns true in exactly this interleaving"
      - path: "bins/client/src/app.rs"
        issue: "tests 1260-1281 (`a_draft_send_with_a_queue_arms_the_grace_deadline`) pre-fill the queue before the post, and 1666-1712 (`a_second_message_waits_for_the_next_turn`) arms at flush time; neither pins the reported ordering"
    missing:
      - "Arm `awaiting_turn_until` in the Queue branch (or on every accepted post), so a queue filled by the send_pending branch is guarded"
      - "Add a test that sets a ready successful post with a queue filled by the Queue branch and asserts flush_queue posts nothing on the following Idle frame"
human_verification:
  - test: "Browser (wasm) pass: serve the build, sign in, open a session, stream a turn, queue a message, answer a permission, drag a panel"
    expected: "Same behaviour as desktop, no missing glyphs, no console errors"
    why_human: "Still blocked and must not be recorded as a pass: the only bundle in the tree (bins/client/dist) was built 10 Nov, before phases 1-4, and neither trunk nor wasm-bindgen is installed to rebuild it. Testing the stale bundle would test the wrong code. 04-UAT test 9 is `blocked` for this reason."
  - test: "Session screen in both themes at 1440×900: empty, mid-stream, permission pending, permission settled, queued"
    expected: "Each state is legible — contrast, spacing, nothing clipped by the chrome"
    why_human: "The 28-case matrix proves each state paints its unique strings above a measured floor; it cannot judge legibility or composition. 04-UAT exercised these states on desktop in the Dark theme only."
  - test: "A permission answered from a second client"
    expected: "This client settles the card with the decision, no button left, decider 'who is not reported', card does not vanish"
    why_human: "04-UAT test 10 settled the card, but its helper's POST 404'd on a stale request id and the event log shows both cards resolved 0.6–3.7 s after the ask from this client — the cross-device half is unexercised, and it is the path that also hides the POST/event race above."
  - test: "Panel resize feel: grab both splitters at 1440 and 900, drag to their limits"
    expected: "The cursor changes and the split tracks the pointer; after a quit each class returns at its own size"
    why_human: "The harness proves a synthetic drag moves the splitter and that the size is persisted (a_dragged_size_is_persisted_and_reopened), not that the handle grabs where a hand expects."
---

# Phase 4: Session interaction and shell — Verification Report

**Phase Goal:** The session screen becomes usable rather than readable — a user can answer a permission, send and queue a message, and arrange the panels they need.
**Verified:** 2026-11-20T19:05:00Z
**Status:** gaps_found
**Re-verification:** Yes — after the 04-10…04-14 gap closure, re-derived from the current tree (the previous report's verdicts were not copied)

## What was run

Against this checkout, with `DOCKER_HOST=unix:///Users/scheffel.m/.rd/docker.sock`:

| Command | Result |
|---|---|
| `mbx test -p smutje-client` | 319 passed, 1 ignored, 0 failed |
| `mbx test -p smutje-client ui_main::tests` | 19 passed (includes the two 04-10 tests) |
| `mbx test -p smutje-client ui::screen_tests` | 22 passed, 1 ignored |
| `mbx test -p smutje-client ui::composer` | 18 passed |
| `mbx test -p smutje-client app::tests` / `reducer::tests` / `state::tests` | 18 / 22 / 6 passed |
| `mbx test -p smutje-storage --test postgres create_session_writes_idle_explicitly` | passed |
| `mbx test -p smutje-server --test api a_restart_does_not_leave_a_server_session_busy` | passed |
| `mbx test -p smutje-server --test api an_accepted_turn_is_marked_active_before_it_runs` | passed |
| `mbx test -p smutje-server --test api a_turn_moves_the_session_from_idle_to_active_and_back` | passed |
| `mbx test -p smutje-server --test api project_session_message_flow` | passed |
| `mbx deny check` | advisories ok, bans ok, licenses ok, sources ok (RUSTSEC-2026-0543 ignored with a written reason) |

Not re-run: `mbx fmt`, workspace clippy and the two wasm32 builds (the orchestrator's gate record is fresh and these are write/expensive operations); the 715-test workspace suite (per instruction). Nothing in this report depends on them except plan 04-09 truth 4, which is recorded as verified from the gate.

## Goal Achievement

### ROADMAP success criteria

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Answer inline; settled prompt names the decider; history reload keeps it answered | ✓ VERIFIED (with a recorded limitation) | Fold: `reducer.rs:185-218` moves the prompt into `resolved` with its decision; `a_resolved_prompt_moves_from_open_to_settled` (`reducer.rs:911`), `a_named_decider_is_kept` (`:1007`), `a_resolution_without_an_ask_settles_nothing` (`:989`). Frame: `the_permission_answer_settles_the_card` (`screen_tests.rs:704`) clicks Allow once, asserts the answer is recorded and posted, folds the event, then asserts `Allow once · who is not reported`, the title survives, and no `Allow*` button remains. Replay: a replayed Ask→Resolve leaves `permissions` empty, so a reload cannot ask again (`:916-944`). **Limitation:** the server always sends `decided_by: None` (`agent_support.rs:269-276`), so "who decided" is always the honest absence — recorded in `docs/decisions.md` (2026-11-18) and accepted by 04-09 truth 3. **Residual race:** see gap 3. |
| 2 | Enter sends, Shift+Enter newlines, `@` popup, `/` client-local only, queue with author, draft per session | ✓ VERIFIED | Keys: `composer.rs:379` `classify` with exact-modifier arms; tests `enter_submits_and_removes_the_key` (`:559`), `shift_enter_is_a_newline_and_stays_for_the_widget` (`:570`), `cmd_enter_and_ctrl_enter_submit` (`:591`), `an_open_popup_owns_enter` (`:622`), `an_ime_composition_owns_enter` (`:633`). Mentions: `trailing_word` (`:506`), `typing_a_mention_and_pressing_enter_accepts_it` (`:693`), `shift_enter_does_not_accept_the_mention` (`:718`), `an_unmatched_mention_says_what_it_searched` (`:857`); candidate set from `editor_util::mention_paths` (`:219`) which unions the loaded tree with what the session touched. Slash: one table at `ui_main.rs:1735`, `every_slash_command_has_a_dispatched_action` (`:2217`) proves each name maps to a `PaletteActionKind` and that `run_palette` really dispatches; `a_known_slash_runs_and_an_unknown_one_is_posted` (`ui_session.rs:1718`). Queue with author: `send_plan` (`app.rs:103`), `QueuedMessage` (`state.rs:1048-1067`), `the_queued_message_names_its_author` (`screen_tests.rs:667`), `the_queued_line_names_its_author_and_device` (`composer.rs:652`). Drafts: `a_draft_survives_a_session_round_trip` (`app.rs:1387`), `a_cleared_draft_stays_empty` (`:1415`). **Residual race:** see gap 4. |
| 3 | Context and bottom panels resize, collapse, and return at the same size after a restart on the same device class | ✓ VERIFIED (one assertion gap) | Per-class store: `PanelPrefs`/`PanelLayout` (`state.rs:42-110`), `panels(class)`/`panels_mut` (`:210-230`); blob-compat `a_blob_with_a_short_panels_object_loads` (`:1114`), `panel_prefs_round_trip_per_class` (`:1136`), `the_three_classes_are_distinct_prefs` (`:1156`). Mount: class-salted ids `right_panel_salt`/`terminal_panel_salt` (`ui_main.rs:1918-1933`), `default_size(stored)` (`:124-127`, `:151-152`). Reopen: `the_terminal_panel_opens_at_the_persisted_size` (`screen_tests.rs:963`, proves a 40 px difference moves the composer 40 px and that Compact does *not* follow Desktop) and `a_dragged_size_is_persisted_and_reopened` (`:1017`, a real drag persists ~218 and a fresh app reopens 30 px higher). Collapse: `a_collapsed_panel_is_not_mounted` (`:1078`), `collapsing_the_terminal_is_remembered_per_class` (`ui_main.rs:2601`), `the_initial_state_reads_the_blob` (`:2633`). Drag works on the shipped splitter: `dragging_the_context_panel_changes_where_its_controls_are` (`test_harness.rs:920`). **Assertion gap:** the *context panel's* persisted reopen width is wired identically (`ui_main.rs:124-127`) but no test measures it; only the bottom panel's is asserted. **Defect:** see gap 2 (clamp write-back). |
| 4 | Draws in both themes at 1440×900 and 390×844, composer above the status bar, empty/mid-stream/permission-pending legible | ✓ VERIFIED by assertion for drawing; legibility is by eye only | `the_session_states_draw_at_desktop_and_phone_width` (`screen_tests.rs:390`) renders **28 cases** (7 states × 2 sizes × 2 themes); each state declares at least one string only it paints (`SESSION_STATES`, `:293-365`) and an optional absent-string negative; the count floor is measured in the same pass from a title-only frame, so a state that stops drawing drops below it. `the_table_covers_every_session_state` (`:463`) keeps the table at seven and names the six required states. Empty / mid-stream / permission-pending are all in the table with signatures (`"No session is open."`, `"Plan: retry thrice, then fail."`, `"Run the test suite?"`). Composer above the status bar: `the_composer_sits_above_the_chrome` (`:1327`) asserts the composer's bottom is above the mobile tab strip's *reported* rect **and** above `844 − (TOUCH_TARGET + P24) − TOUCH_TARGET`, so it is above the tab strip *and* the 44 px status bar (`ui_main.rs:57-70`). **What is not proven by assertion:** "legibly" — contrast and composition. 04-UAT read these states by eye at 390×844; the 1440×900 both-theme pass was not done in one sitting (see human_verification). |
| 5 | At phone width every hit target meets the minimum touch size and nothing overlaps the composer | ✗ FAILED (first clause) / ✓ VERIFIED (second clause) | Overlap and placement hold: `nothing_overlaps_the_composer` (`:1387`) measures every interactive node against the composer's `TextInput` rect, including the jump-to-latest overlay mounted after a wheel, in both themes. The floor holds **only for the tabs the walk visits**: `every_phone_hit_target_meets_the_touch_floor` (`:1251`) covers `MobileTab::Chat` (≥20 nodes checked, 22 measured) and `MobileTab::Sessions` (≥14/16) in both themes, with the status-bar pill asserted by name. It does **not** cover Files, Editor, Terminal, Diff or jj — and Files/Diff/jj paint `clickable_row(ui, 21.0, …)` and `small_button`s that egui's small class leaves at `min_size: Vec2::ZERO` (`theme.rs:972-980`). A 21 px node is below the 44 px floor by construction. See gap 1. |

### Observable truths (all 14 plans, 61 must-have truths)

| Plan | Truths | Status |
|---|---|---|
| 04-01 | inline answer settles naming the decision / decider only when carried / buttons from `choices` / replay leaves no open prompt and the list is turn-bounded / optimistic answer holds until the event and the event wins | 4 ✓, 1 ✗ (optimistic/POST race, gap 3) |
| 04-02 | `press_with`, `type_text`, `drag` (proved on the shipped splitter), `rect_of`, `Harness::tab_until_focused` | 5 ✓ |
| 04-03 | exact-modifier Enter/Shift+Enter; IME/arrow/Tab/Escape untouched; popup owns Enter; one popup for `@` and `/`; `@` = loaded paths; every `/` name dispatches | 6 ✓ |
| 04-04 | mid-turn message held in the client queue; author shown; one flush per completed turn and never twice; per-session draft; the screen uses `ui::composer`; `/name` runs locally | 5 ✓, 1 ✗ (Queue-branch grace, gap 4) |
| 04-05 | `FocusRequest{target,token}`; two mounted views independent; Cmd/Ctrl+Enter composer-scoped; `focus_composer` scan | 4 ✓ (`no_enter_shortcut_in_handle_shortcuts` `ui/mod.rs:514`, `no_retired_focus_bool_left` `:584`) |
| 04-06 | geometry per class; old blob still loads; 168/230 by role; class-salted id differs | 4 ✓ (`theme.rs:101/109/480-501`, `router.rs:49`) |
| 04-07 | both panels resize and reopen at `Persisted`; no write-back from a clamped frame; collapse survives restart; 168/230 from the theme; Terminal\|Problems with no Debug | 4 ✓, 1 ✗ (clamp gate, gap 2) |
| 04-08 | every control ≥44 px from AccessKit; floor is a phone step only; composer above the chrome and nothing overlaps; non-vacuity counted | 3 ✓, 1 ✗ (walk coverage, gap 1) |
| 04-09 | 7 states × 2 themes × 2 sizes with unique signatures; the table cannot pass by painting chrome; every decision recorded; gate green | 4 ✓ (`docs/decisions.md` 2026-11-18 ×9, 2026-11-20 ×3; `mbx deny check` re-run green) |
| 04-10 | Open opens the session; works when already selected; palette/session-created/startup paths; palette project row routes | 4 ✓ (`app.rs:603`; `ui_main.rs:1628`; tests `:2094`, `:2140` — the second clicks Open twice with the route already moved) |
| 04-11 | new session idle; column default idle; turnless POST stays idle; old rows repaired | 4 ✓ (`lib.rs:419-427`, `migrations/0005…sql`, `postgres.rs:146`, `api.rs:198+`, `a_turn_moves…:380` asserts `created["status"] == "idle"`) |
| 04-12 | accepted turn is Active before spawn; refusal path unchanged; real turn ends idle | 3 ✓ (`turn.rs:55-57` before `tokio::spawn`; test `api.rs:285` reads the hub with `try_recv` before the task's first poll) |
| 04-13 | restart resets server-executed mid-turn rows; device-assigned rows keep status; repair before serving | 3 ✓ (`lib.rs:299-315` with `executor_device_id IS NULL`; `state.rs:89` first in `assemble`, and both constructors go through it; test `api.rs:464`) |
| 04-14 | `Active` doc says "turn in flight"; `send_plan` invariant comment; three decision entries; gate green | 4 ✓ (`protocol/src/model.rs:123-128`, `app.rs:95-102`, `deny.toml:28`) |

**Score: 57/61 truths verified.**

### Required artifacts

| Artifact | Status | Details |
|---|---|---|
| `bins/client/src/reducer.rs` | ✓ | `ResolvedPermission`, `SessionState.resolved`, both fold arms, checkpoint clear, `MAX_SETTLED_PERMISSIONS` cap |
| `bins/client/src/ui/permission_prompt.rs` | ✓ | speaks `PermissionDecision`; `offered_choices`; `(None, Some)` status-line arm (`:190`, test `:226`) |
| `bins/client/src/ui/text.rs` | ✓ | `permission_decision_label` (`:127`), uniqueness test `:190` |
| `bins/client/src/ui/composer.rs` | ✓ | `Submit`/`classify`/`composer_id`/`slash_of`/`trailing_word`/`queued_line`, `CompletionPopup`, mention empty state |
| `bins/client/src/ui/test_harness.rs` | ✓ | `press_with` `:105`, `type_text` `:187`, `drag` `:225`, `tab_until_focused` `:377`, `rect_of` `:412`, drag probe `:920` |
| `bins/client/src/state.rs` | ✓ | `SessionComposer{ draft, queue, armed_at, awaiting_turn_until }` `:1048`, `PanelPrefs`/`PanelLayout` `:42-110`, `BottomTab` `:352` |
| `bins/client/src/theme.rs` | ✓ | `TERMINAL_SESSION=168` `:101`, `TERMINAL_EDITOR=230` `:109`, `TOUCH_TARGET=44` `:111`, `TerminalRole`/`terminal_height` `:480-501`, phone `interact_size` step `:983-990` |
| `bins/client/src/router.rs` | ✓ | `LayoutClass: Hash` `:49`; `Router::go` `:129` is the only writer of the private `screen` |
| `bins/client/src/ui_main.rs` | ✓ | class/role salts `:1918-1933`, `Persisted` defaults `:124-152`, first-frame eviction `:259-278`, bottom panel `:308-325`, slash table `:1735`, palette project route `:1628` |
| `bins/client/src/ui/fixtures.rs` | ✓ | `permission_resolved` `:124`, `queued_message` `:173`, `long_transcript` `:197`, `two_session_apps` `:375` |
| `bins/client/src/ui/screen_tests.rs` | ✓ | 7-state matrix `:390`, permission fold test `:704`, two-view isolation `:807`, panel tests `:963-1190`, phone walk `:1251`, placement/overlap `:1327/:1387` |
| `crates/storage/src/lib.rs` | ✓ | `reset_orphaned_sessions` `:299`; `create_session` writes status `:419-427` |
| `crates/storage/migrations/0005_session_status_default_idle.sql` | ✓ | default `idle` + one-shot backfill excluding device-assigned rows |
| `bins/server/src/turn.rs` | ✓ | `set_session_status(Active)` `:55-57` before `tokio::spawn` `:69` |
| `bins/server/src/state.rs` | ✓ | `reset_orphaned_sessions()` `:89`, before hub/broker/`active_sessions` |
| `crates/protocol/src/model.rs` | ✓ | corrected `Active` doc, no wire change |
| `docs/decisions.md` | ✓ | nine 2026-11-18 entries + three 2026-11-20 entries + the `chrono` debt entry |
| `deny.toml` | ✓ | `RUSTSEC-2026-0543` ignored with a written reason |

### Key links

| From | To | Via | Status |
|---|---|---|---|
| `ui_main.rs` Open arm (`:1055-1057`) | `Screen::Session` | `select_session` writes the route first (`app.rs:603`), before the already-selected guard `:604` | ✓ WIRED — `the_conversation_open_button_opens_the_session` drives the real control twice |
| `app.rs` `select_session` | `router.rs::go` | `Router::go` is the only writer of the private `screen` | ✓ |
| `create_session` INSERT | migration 0005 default | both say `idle`; a writer that omits the column cannot fabricate a busy session | ✓ |
| `turn.rs::maybe_start` | `agent_support::set_session_status` | appends + publishes `SessionUpdated`, the client's only status feed | ✓ (test reads the hub before the spawn's first poll) |
| `state.rs::assemble` | `lib.rs::reset_orphaned_sessions` | same predicate as the migration, every boot | ✓ |
| `app.rs::send_plan` | `turn.rs::maybe_start` | `Active` ⇒ queue; `Active` is now only written when a turn is accepted | ✓ (invariant comment `app.rs:95-102`; test `api.rs:285`) |
| `app.rs::send_plan` | `reducer.rs` status/streaming/checkpoints | reads, never re-derives | ✓ |
| `ui_session.rs::permissions_ui` | `reducer::resolved` | the settled card's only source | ✓ (and the reason gap 3 hurts: deleting the prompt removes the card) |
| `ui_session.rs` composer slot | `ui::composer` | one implementation; the inline key block and its `ends_with('\n')` pop are gone | ✓ (`:519`) |
| `theme.rs` phone step | `screen_tests.rs` walk | one `interact_size.y` step, but the walk visits 2 of 7 tabs | ⚠ PARTIAL (gap 1) |
| `ui_main.rs` `write_back_panel_size` | `state.rs::panels_mut` | writes `Persisted` + `dirty_persist`, but gated on any pointer press | ⚠ PARTIAL (gap 2) |

### Data-flow trace (Level 4)

| Artifact | Data variable | Source | Real data | Status |
|---|---|---|---|---|
| `status chip` / composer chip | `session.status` | `SessionUpdated` events written by `maybe_start` and `AgentLoop::run`, read from Postgres | ✓ | FLOWING |
| settled permission card | `session.resolved` | `PermissionResolved` appended in `agent_support.rs:264-276` | ✓ (server never fills `decided_by`; honest absence by design) | FLOWING (race in gap 3) |
| queued line | `composers[id].queue` | `submit_composer` → `Queue` branch; `queued_message` takes `me.display_name` + `persisted.device_name` | ✓ (UAT showed "queued from dev") | FLOWING |
| terminal panel height | `persisted.panels(class).terminal` | `Persisted` JSON blob, per class | ✓ | FLOWING |
| Problems list | `EditorTabState.diagnostics` | `the_problems_list_is_wired_to_the_open_tabs` (`screen_tests.rs:1146`) | ✓ | FLOWING |
| file tree rows (phone) | `files.dirs` entries | loaded tree | ✓ data, but 21 px targets | HOLLOW for SC5 |

### Behavioral spot-checks

| Behavior | Command | Result | Status |
|---|---|---|---|
| Gap-closure route fix | `mbx test -p smutje-client ui_main::tests` | 19 passed, incl. the two 04-10 tests | ✓ PASS |
| Phone/theme matrix + placement | `mbx test -p smutje-client ui::screen_tests` | 22 passed | ✓ PASS |
| Composer keys and popups | `mbx test -p smutje-client ui::composer` | 18 passed | ✓ PASS |
| Queue and drafts | `mbx test -p smutje-client app::tests` | 18 passed | ✓ PASS |
| Fresh session idle (DB) | `mbx test -p smutje-storage --test postgres create_session_writes_idle_explicitly` | passed | ✓ PASS |
| Restart heals mid-turn rows | `mbx test -p smutje-server --test api a_restart_does_not_leave_a_server_session_busy` | passed | ✓ PASS |
| Accepted turn Active before spawn | `mbx test -p smutje-server --test api an_accepted_turn_is_marked_active_before_it_runs` | passed | ✓ PASS |
| idle → active → idle | `mbx test -p smutje-server --test api a_turn_moves_the_session_from_idle_to_active_and_back` | passed | ✓ PASS |
| License/ban/source policy | `mbx deny check` | all ok | ✓ PASS |
| Phone floor on Files/Diff/jj/Editor | — | no test exists; code shows 21 px rows and `small_button`s | ✗ NOT COVERED (gap 1) |
| Clamp write-back | — | no test exists; gate is `pointer.any_down()` | ✗ NOT COVERED (gap 2) |
| POST-before-event permission ordering | — | no test drives a ready POST | ✗ NOT COVERED (gap 3) |
| Browser pass | — | stale bundle, no trunk/wasm-bindgen | ? SKIP (human) |

### Requirements coverage

| Requirement | Source plan(s) | REQUIREMENTS.md status | Verdict | Evidence |
|---|---|---|---|---|
| SESSION-04 | 04-01, 04-09 | line 30 `[ ]`, table line 144 `Pending` | ✓ SATISFIED (recorded limitation on the decider) | `reducer.rs:185-218`; `screen_tests.rs:704`; replay leaves no open prompt; UAT 1 |
| SESSION-05 | 04-03, 04-04, 04-05, 04-11, 04-12, 04-13, 04-14 | line 31 `[x]`, table line 145 `Complete` | ✓ SATISFIED (one residual race, gap 4) | `ui/composer.rs`; `app.rs:103/163/685/805`; `screen_tests.rs:667`; tests above |
| SESSION-08 | 04-06, 04-07, 04-09 | line 34 `[ ]`, table line 148 `Pending` | ✓ SATISFIED (bottom half fully asserted; context width code-verified only; clamp gate open) | `state.rs:42-110`; `ui_main.rs:124-152`; `screen_tests.rs:963/1017/1078` |
| SESSION-09 | 04-08, 04-09, 04-02, 04-05 | line 35 `[ ]`, table line 149 `Pending` | ✓ SATISFIED as written (a frame test over the states, both themes, at phone width — `screen_tests.rs:390`) — but ROADMAP SC5's touch floor is **not** satisfied (gap 1) | `screen_tests.rs:390/463`; `theme.rs:983-990` |

**Orphaned requirements:** none. Every requirement ID declared in the 14 plans is either one of the four above or FOUND-01 (04-10, 04-14 — routing, already Complete in Phase 2). No phase-4 requirement in REQUIREMENTS.md is unclaimed.

**Traceability note for the orchestrator:** three of the four IDs are still `Pending` in REQUIREMENTS.md (lines 30/34/35 and the table). The code satisfies them; the bookkeeping was not updated at the first close and is the orchestrator's to change.

### Anti-patterns found

| File | Line | Pattern | Severity | Impact |
|---|---|---|---|---|
| `bins/client/src/ui_main.rs` | 284-289 | doc comment claims `pointer.any_down()` distinguishes a clamp from a drag | ⚠ Warning | the comment is false; see gap 2 |
| `bins/client/src/ui_main.rs` | 298 | `pointer.any_down()` used as a drag gate | ⚠ Warning | gap 2 |
| `bins/client/src/ui_context.rs` | 500 | `clickable_row(ui, 21.0, …)` | 🛑 Blocker for SC5 | 21 px hit target on the phone Files tab |
| `bins/client/src/ui_context.rs` | 412, 471, 554, 765 | `small_button` with no `touch_min_size` | 🛑 Blocker for SC5 | sub-44 px targets on Files/Diff/jj at phone width |
| `bins/client/src/ui_editor.rs` | 1085 | `small_button("×")` close tab | ⚠ Warning | sub-44 px target on the phone Editor tab |
| `bins/client/src/ui/screen_tests.rs` | 1238-1249, 1251-1290 | doc/name claim "every interactive node at 390×844"; the body walks 2 tabs | ⚠ Warning | a false claim of coverage — the reason gap 1 survived two passes |
| `bins/client/src/app.rs` | 707 | "Arming is not flushing: the deadline is left alone here" | ⚠ Warning | gap 4; the comment documents the hole rather than closing it |
| `bins/client/src/ui_session.rs` | 117-121 | POST success removes the prompt the event needs to title the card | ⚠ Warning | gap 3 |

No placeholder or `TODO` stubs were found in the phase's artifacts.

### Root causes from 04-UAT — closed or bypassed?

| UAT gap | Root cause named | Verdict |
|---|---|---|
| Test 12 — Open does not navigate | `select_session` never wrote the route, and early-returned when already selected | **Closed, not bypassed.** `app.rs:603` writes `Screen::Session` as the method's first statement, before the guard at `:604`. The test clicks the real `Open` control at `ui_main.rs:2094`, then routes back to Projects *with the session still selected* and clicks Open again (`:2131-2141`) — that second click fails if the route ever moves back below the guard. The palette's project arm now routes too (`ui_main.rs:1628`, test `:2140`). |
| Test 13 — first message queued | `create_session` omitted `status`, taking the schema default `active`; readers treat `active` as "turn in flight"; nothing marked acceptance; nothing healed a restart | **Closed, not bypassed.** Four independent legs, each pinned: (a) explicit `idle` in the INSERT (`lib.rs:419-427`) and the column default in `0005…sql` with a backfill excluding device rows; (b) `maybe_start` publishes `Active` synchronously before `tokio::spawn` (`turn.rs:55-69`), asserted by reading the hub with `try_recv` before the spawned task can poll (`api.rs:328-341`); (c) `reset_orphaned_sessions` runs first in `assemble` (`state.rs:89`), the only two constructors both call `assemble`, and the test builds a second `AppState` over the same DB and asserts three statuses returned to idle while a device-assigned row stayed `Active` (`api.rs:540-568`); (d) the client-side assumptions are documented where they are made (`app.rs:95-102`, `model.rs:123-128`). |

### Gaps summary

The phase's central interactions are real: a permission answered inline settles with its decision and survives replay; the composer's keys, `@`/`/` popups, per-session drafts, client queue and author line all exist, are wired and are asserted; the panels are class-salted, `Persisted`-driven and come back after a relaunch. The two UAT blockers are genuinely fixed rather than worked around, and the fix for each is pinned by a test that would fail if the fix were reverted or reordered.

Four items keep this from a pass, in descending confidence:

1. **The phone touch floor is incomplete (definite, blocker for SC5).** The walk visits Chat and Sessions; the session screen at 390×844 also mounts Files, Diff, jj and Editor, whose bodies still paint 21 px rows and `small_button`s that the phone style step explicitly cannot reach. This is the prior verification's gap 4, unchanged, and it survives because the test's name and doc claim coverage it does not have.
2. **The panel write-back gate cannot tell a clamp from a drag (definite code fact, edge-case impact).** `pointer.any_down()` is any press in the window; the must-have says a clamped frame is never written back, and the doc comment says so too. No test covers the case.
3. **The permission card's "event always wins" is a race, not a guarantee.** The POST-success arm deletes the prompt the event needs; `poll_session` runs before `live.poll`. UAT observed the event winning 4/4, so the live path is currently right, but nothing pins the ordering and the previous verification's fix was never applied.
4. **The queue can flush into the turn a just-resolved post started.** The `Queue` branch deliberately leaves `awaiting_turn_until` unset, so the CR-03 interleaving (double-Enter inside one round trip) still reaches the idle fallback. 04-12 narrowed the window without closing it.

None of items 3–4 reproduced in the UAT run; both are races whose interleaving the code permits and no test excludes. Item 1 is deterministic and is the one that fails a ROADMAP success criterion outright.

---

_Verified: 2026-11-20T19:05:00Z_
_Verifier: gsd-verifier (deepseek-v4.1-flash)_
