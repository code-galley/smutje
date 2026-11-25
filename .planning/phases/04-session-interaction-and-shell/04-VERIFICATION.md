---
phase: 04-session-interaction-and-shell
verified: 2026-11-25T22:34:35Z
status: human_needed
score: 66/66 must-haves verified
covered_files:
  - ".planning/phases/04-session-interaction-and-shell/04-01-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-01-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-02-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-02-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-03-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-03-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-04-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-04-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-05-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-05-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-06-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-06-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-07-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-07-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-08-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-08-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-09-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-09-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-10-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-10-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-11-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-11-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-12-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-12-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-13-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-13-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-14-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-14-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-15-PLAN.md"
  - ".planning/phases/04-session-interaction-and-shell/04-15-SUMMARY.md"
  - ".planning/phases/04-session-interaction-and-shell/04-VALIDATION.md"
  - "bins/client/src/app.rs"
  - "bins/client/src/ui/screen_tests.rs"
  - "bins/client/src/ui_context.rs"
  - "bins/client/src/ui_editor.rs"
  - "bins/client/src/ui_main.rs"
  - "bins/client/src/ui_session.rs"
  - "bins/server/src/agent_support.rs"
  - "bins/server/src/routes/sessions.rs"
  - "bins/server/tests/api.rs"
  - "crates/protocol/src/api.rs"
  - "crates/storage/src/lib.rs"
  - "docs/decisions.md"
covered_digest: "v4:sha256:68a64d5479fdbdf337df5f7cf0c84425257e0ac75fe3d37e79cba3b3aeabde2c"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 57/61
  gaps_closed:
    - "At phone width every interactive control on the session screen is at least 44 px tall, measured from the AccessKit tree (ROADMAP success criterion 5; the walk now loops all seven MobileTabs and the file-tree rows plus the four reload/open buttons and the Editor tab controls ask for the floor)"
    - "A size measured on a clamped or collapsed frame is never written back, so a narrow window cannot silently shrink the saved size (the gate now reads this panel's own `__resize` handle, not `pointer.any_down()`)"
    - "Answering optimistically shows the user their own answer until the `PermissionResolved` event arrives; the event always wins (the POST-success arm no longer deletes the prompt, and a test drives the production ordering)"
    - "The queue flushes one message per completed turn and never into the turn a just-resolved post started (the `SendPlan::Queue` branch arms `awaiting_turn_until`, and a test pins the CR-03 interleaving)"
  gaps_remaining: []
  regressions: []
advisory:
  - finding: "A failed permission-answer POST leaves the optimistic answer in `permission_answers`, so the prompt renders as answered (decision shown, no buttons) while the server never recorded it, until a `PermissionResolved` event or a reload."
    category: other
    reason: "Pre-existing, not introduced by this gap closure: the old failure arm behaved the same (it toasted, and `retain` kept the answer while the prompt stayed open). Fixing it means clearing the entry for `request` in the `Ok((_, Err(error)))` arm. No test exercises the failure path."
    evidence_status: "none provided"
human_verification:
  - test: "Browser (wasm) pass: build and serve the client, sign in, open a session, stream a turn, queue a message, answer a permission, change the model, drag a panel"
    expected: "Same behaviour as desktop, no missing glyphs, no console errors"
    why_human: "Still blocked and must not be recorded as a pass: there is no bundle in the tree at all now (`bins/client/dist` is gitignored and absent), and neither `trunk` nor `wasm-bindgen` is installed to build one. Testing any stale artefact would test the wrong code. 04-UAT test 9 is `blocked` for this reason."
  - test: "Session screen in both themes at 1440×900: empty, mid-stream, permission pending, permission settled, queued, and the model picker open"
    expected: "Each state is legible — contrast, spacing, nothing clipped by the chrome"
    why_human: "The 28-case matrix proves each state paints its unique strings above a measured floor; it cannot judge legibility or composition. 04-UAT exercised these states on desktop in the Dark theme only, and the model picker (04-15) has never been looked at by a human."
  - test: "A permission answered from a second client"
    expected: "This client settles the card with the decision, no button left, decider 'who is not reported', and the card does not vanish"
    why_human: "04-UAT test 10 settled the card, but its helper's POST 404'd on a stale request id and the event log shows both cards resolved 0.6–3.7 s after the ask from this client — the cross-device half is unexercised. The POST/event race is now closed in code, but nothing has exercised a genuinely remote resolution."
  - test: "Panel resize feel: grab both splitters at 1440 and 900, drag to their limits"
    expected: "The cursor changes and the split tracks the pointer; after a quit each class returns at its own size"
    why_human: "The harness proves a synthetic drag moves the splitter and that the size is persisted (`a_dragged_size_is_persisted_and_reopened`) and that a click cannot persist a clamp (`a_click_does_not_persist_a_clamped_panel_width`), not that the handle grabs where a hand expects."
---

# Phase 4: Session interaction and shell — Verification Report

**Phase Goal:** The session screen becomes usable rather than readable — a user can answer a permission, send and queue a message, and arrange the panels they need.
**Verified:** 2026-11-25T22:34:35Z
**Status:** human_needed
**Re-verification:** Yes — after the 2026-11-25 gap closure (commits `7e50564`, `d1616e9`, `3651763`, `d1bda0e`), the inserted plan 04-15, and the follow-up test commit `248791e`. Every verdict below was re-derived from the current tree; the previous report's prose was not copied.

## What was run

The gap fixes are committed on `main` at `248791e`; this report was derived from that checkout (follow-up commit `248791e` adds only the mid-turn model test).

| Command | Run by | Result |
|---|---|---|
| `mbx fmt --all` | orchestrator gate, 2026-11-25 | exit 0 |
| `mbx clippy --workspace --all-targets -- -D warnings` | orchestrator gate | exit 0 |
| `mbx test --workspace` | orchestrator gate | 54 targets, 729 passed, 0 failed, 0 panics |
| `mbx check -p smutje-protocol --target wasm32-unknown-unknown` | orchestrator gate | exit 0 |
| `mbx check -p smutje-client --target wasm32-unknown-unknown` | orchestrator gate | exit 0 |
| `mbx deny check` | — | **NOT RUN**: `cargo-deny` is not installed in this environment (`no such command: deny`; `which cargo-deny` finds nothing). The gate is **5 of 6**, not a deny pass. No manifest or dependency changed in the gap closure. |
| `mbx test -p smutje-client` | verifier, 2026-11-25 | **327 passed, 1 ignored, 0 failed** |
| `mbx test -p smutje-client every_phone_hit_target_meets_the_touch_floor` | verifier | 1 passed |
| `mbx test -p smutje-client a_click_does_not_persist_a_clamped_panel_width` | verifier | 1 passed |
| `mbx test -p smutje-client a_dragged_size_is_persisted_and_reopened` | verifier | 1 passed |
| `mbx test -p smutje-client a_resolved_post_keeps_the_prompt_until_the_event` | verifier | 1 passed |
| `mbx test -p smutje-client a_message_queued_behind_a_post_waits_for_the_turn` | verifier | 1 passed |
| `mbx test -p smutje-server --test api a_model_changed_mid_turn` | verifier, 2026-11-25 | 1 passed (follow-up commit `248791e`) |
| `mbx test -p smutje-server` (lib + api + executors) | follow-up record, 2026-11-25 | 24 + 19 + 16 passed, 0 failed |
| `mbx clippy -p smutje-server --all-targets -- -D warnings` | follow-up record | exit 0 |
| `mbx fmt --all` (re-run) | follow-up record | exit 0 |
| `gsd-tools query verify.artifacts` on plans 04-01, 04-04, 04-07, 04-08, 04-15 | verifier | all declared artifacts exist and pass (6/6, 4/4, 3/3, 6/6, 4/4) |

The full workspace gate (including the Postgres-backed storage and server suites) was not re-run by this verifier; the orchestration record above is from this tree, the follow-up record covers the full server suite, and the gap-closure commits touch only `bins/client/**` and `docs/decisions.md` plus `04-VALIDATION.md`, so no server or storage behaviour changed under them. The follow-up `248791e` adds a test only.

## Goal Achievement

### ROADMAP success criteria

| # | Criterion | Status | Evidence |
|---|---|---|---|
| 1 | Answer inline; settled prompt names the decider; history reload keeps it answered | ✓ VERIFIED (recorded decider limitation) | Fold: `reducer.rs:185-218` is the **only** writer into `resolved` (the `PermissionResolved` arm at `:203`; replay clears it at `:283`). The POST-success arm now records nothing (`ui_session.rs:117-146`) and the optimistic answer is pruned only when the event removes the prompt (`:148-155`). `a_resolved_post_keeps_the_prompt_until_the_event` (`ui_session.rs:1972`) drives a ready successful POST before the event and asserts one prompt, no settled card, the optimistic answer held, then exactly one settled card titled by the prompt and an empty answer map. `the_permission_answer_settles_the_card` (`screen_tests.rs:707`) still passes. **Limitation:** the server still always sends `decided_by: None` (`agent_support.rs` permission path), so "who decided" is the honest absence — recorded in `docs/decisions.md` (2026-11-18) and accepted by 04-09 truth 3. |
| 2 | Enter sends, Shift+Enter newlines, `@` popup, `/` client-local only, queue with author, draft per session | ✓ VERIFIED | Keys: `composer.rs:379` `classify` with exact-modifier arms; tests `enter_submits_and_removes_the_key` (`:559`), `shift_enter_is_a_newline_and_stays_for_the_widget` (`:570`), `cmd_enter_and_ctrl_enter_submit` (`:591`), `an_open_popup_owns_enter` (`:622`), `an_ime_composition_owns_enter` (`:633`). Mentions/slash: `trailing_word` (`:506`), `typing_a_mention_and_pressing_enter_accepts_it` (`:693`), `unmatched_mention_says_what_it_searched` (`:857`), one slash table at `ui_main.rs:1752` with `every_slash_command_has_a_dispatched_action` (`:2242`) and `a_known_slash_runs_and_an_unknown_one_is_posted` (`ui_session.rs:1903`). Queue: `send_plan` (`app.rs:103`), `QueuedMessage` (`state.rs:1048`), author line `the_queued_message_names_its_author` (`screen_tests.rs:670`). **The CR-03 queue race is closed:** the `SendPlan::Queue` branch arms `awaiting_turn_until` on the first enqueue (`app.rs:714-733`), `observe_session` clears it once the turn is live or the deadline is spent (`:806-820`), and `a_message_queued_behind_a_post_waits_for_the_turn` (`:1362`) pins ready POST → Queue branch → Idle frame → no flush. `a_second_message_waits_for_the_next_turn` (`:1806`) and `a_post_that_starts_no_turn_does_not_wedge_the_queue` (`:1861`) still hold. Drafts: `a_draft_survives_a_session_round_trip` (`app.rs:1528`). |
| 3 | Context and bottom panels resize, collapse, and return at the same size after a restart on the same device class | ✓ VERIFIED (one assertion gap) | Per-class store: `PanelPrefs`/`PanelLayout` (`state.rs:42-110`), `panels(class)`/`panels_mut` (`:210-230`); `a_blob_with_a_short_panels_object_loads` (`:1114`), `panel_prefs_round_trip_per_class` (`:1136`). Mount: class-salted ids `right_panel_salt`/`terminal_panel_salt` (`ui_main.rs:1943-1958`), `default_size(stored)` (`:124-127`, `:151-152`). **The clamp write-back is fixed:** `write_back_panel_size` (`ui_main.rs:297-313`) returns unless `resized`, and `panel_is_being_resized` (`:321-324`) reads the panel's own handle id (`id_source.with("__resize")`, `:1935`) and requires `dragged()`/`drag_stopped()`. That id matches egui 0.37's own `resize_widget_id` (`egui-0.37.0/src/containers/panel.rs:37`) and `Id::with` is documented identical to `with_salt` (`id.rs:130-140`). Tests: `a_click_does_not_persist_a_clamped_panel_width` (`ui_main.rs:2661` — stored 760, window 900 clamps the panel to ≤668, settle + one click leaves 760), `a_dragged_size_is_persisted_and_reopened` (`screen_tests.rs:1020` — a real 50 px drag persists ~218 and a fresh app reopens 30 px higher), `the_terminal_panel_opens_at_the_persisted_size` (`:966`), collapse `a_collapsed_panel_is_not_mounted` (`:1081`), `collapsing_the_terminal_is_remembered_per_class` (`ui_main.rs:2626`), `the_initial_state_reads_the_blob` (`:2693`). **Assertion gap (unchanged):** the *context panel's* persisted reopen width is wired identically but no test measures it; only the bottom panel's is asserted. |
| 4 | Draws in both themes at 1440×900 and 390×844, composer above the status bar, empty/mid-stream/permission-pending legible | ✓ VERIFIED by assertion for drawing; legibility is by eye only | `the_session_states_draw_at_desktop_and_phone_width` (`screen_tests.rs:393`) renders **28 cases** (7 states × 2 sizes × 2 themes) with per-state unique signatures and a derived floor. `the_table_covers_every_session_state` (`:466`) keeps the table at seven. `the_composer_sits_above_the_chrome` (`:1487`) asserts the composer's bottom against the mobile tab strip's reported rect **and** against `844 − (TOUCH_TARGET + P24) − TOUCH_TARGET`. `nothing_overlaps_the_composer` (`:1547`) measures every interactive node against the composer's `TextInput`, including the jump overlay. **Not proven by assertion:** "legibly" — contrast and composition (see human_verification). |
| 5 | At phone width every hit target meets the minimum touch size and nothing overlaps the composer | ✓ VERIFIED (both clauses) | **The walk covers all seven tabs.** `every_phone_hit_target_meets_the_touch_floor` (`screen_tests.rs:1264`) loops Sessions, Chat, Files, Editor, Terminal, Diff and jj in both themes with a per-tab non-vacuity floor (`TABS`, `:1268`) and real fixtures (`phone_tab_app`, `:1358`); `assert_phone_floor` (`:1453`) fails on too few checked nodes and names every sub-floor node with role and height. The predicate is `is_input(role) \|\| role == Unknown` and excludes only `ScrollBar`/`Splitter` (`phone_targets`, `:1212`), so a raw `allocate_exact_size` row is measured as an `Unknown` node with its real bounds (confirmed in egui: focusable raw widgets get a node, `context.rs:1562-1566` and `response.rs:990-1006`). The fix sites are real: file/dir rows `height = 21.0.max(touch_min_size.y)` (`ui_context.rs:518`), reload tree (`:417-420`), Open editor (`:483-486`), reload diff (`:577-580`), reload jj (`:795-799`), Editor tab label and close `×` (`ui_editor.rs:1086-1100`). `touch_min_size` is `Vec2::ZERO` off-phone (`primitives.rs:342-348`), so desktop keeps 21 px rows and the stock sizes; `the_touch_floor_is_a_phone_step` (`theme.rs:1779`) asserts 44 at 390 and 24 at 1440 in one test. Remaining interactive controls in those bodies are stock `Button`/`TextEdit`/`SelectableLabel` (lifted by the phone `interact_size` step) or `CollapsingHeader` (which clamps to `interact_size.y`, egui `collapsing_header.rs:567-568`). The status-bar pill and the 04-15 model picker rows are asserted separately by name. |
| 6 | A user can set the model for an existing session from the session screen; it applies to the next turn (never to a turn already running), persists on the session, and reaches every controller through `SessionUpdated` | ✓ VERIFIED | Wire: `UpdateSessionRequest` double-optional (`protocol/api.rs:74`, test `:319`). Storage: `set_session_model` (`storage/lib.rs:509`, test `postgres.rs:203`). Server: `PATCH /api/v1/sessions/{id}` (`routes/sessions.rs:67-96`) goes through `ServerAgentStore::set_session_model` (`agent_support.rs:43-52`), which writes the row, appends `SessionUpdated` and publishes it; tests `updating_a_session_model_sets_clears_and_announces_it` (`api.rs:610`), `..._rejects_empty_bodies...` (`:708`), `..._another_users...` (`:769`). Next turn: `run_turn` reloads the row (`turn.rs:84-86`) and `pick_model_id` prefers `session.model` (`agent/run.rs:374-382`, test `:986`). Client: `Api::patch_session` (`api.rs:280`), `set_session_model`/`apply_session_row` (`app.rs:892-927`), picker on the composer button (`ui_session.rs:611-695`, `composer.rs:279-285`), tests `picking_a_model_patches_once_and_the_header_reads_it` (`screen_tests.rs:1690`), `clearing_to_the_server_default...` (`:1820`), `escape_closes_the_model_picker_without_patching` (`:1908`), `an_empty_model_list_says_so...` (`:1940`), `a_failed_model_change...` (`:1967`). **Mid-turn immutability is now exercised:** `a_model_changed_mid_turn_applies_to_the_next_turn_not_the_running_one` (`bins/server/tests/api.rs`) parks a two-call turn on its permission prompt after the first model call, PATCHes `mock/alpha` → `mock/beta` while it waits (asserting the row and the `SessionUpdated` announcement), releases the prompt, and asserts both recorded `ChatRequest.model`s of the first turn are `alpha`, then that a second turn resolves `beta` and persists it. The rendezvous is the prompt, not a sleep; `next_event` blocks on the hub broadcast. `run_inner` resolves once before its loop (`agent/run.rs:158-161`) and every step sends `model_info.id` (`:203`), which is exactly what the test observes. |

### Observable truths (all 15 plans, 66 must-have truths)

| Plan | Truths | Status |
|---|---|---|
| 04-01 | inline answer settles naming the decision / decider only when carried / buttons from `choices` / replay leaves no open prompt and the list is turn-bounded / optimistic answer holds until the event and the event wins | 5 ✓ (gap 3 closed: POST-success arm records nothing, `ui_session.rs:117-146`; ordering test `:1972`) |
| 04-02 | `press_with`, `type_text`, `drag` (proved on the shipped splitter), `rect_of`, `Harness::tab_until_focused` | 5 ✓ |
| 04-03 | exact-modifier Enter/Shift+Enter; IME/arrow/Tab/Escape untouched; popup owns Enter; one popup for `@` and `/`; `@` = loaded paths; every `/` name dispatches | 6 ✓ |
| 04-04 | mid-turn message held in the client queue; author shown; one flush per completed turn and never twice; per-session draft; the screen uses `ui::composer`; `/name` runs locally | 6 ✓ (gap 4 closed: `Queue` arms the grace, `app.rs:714-733`; ordering test `:1362`) |
| 04-05 | `FocusRequest{target,token}`; two mounted views independent; Cmd/Ctrl+Enter composer-scoped; `focus_composer` scan | 4 ✓ (`no_enter_shortcut_in_handle_shortcuts` `ui/mod.rs:514`, `no_retired_focus_bool_left` `:584`) |
| 04-06 | geometry per class; old blob still loads; 168/230 by role; class-salted id differs | 4 ✓ (`theme.rs:101/109/480-501`, `router.rs:50`) |
| 04-07 | both panels resize and reopen at `Persisted`; no write-back from a clamped frame; collapse survives restart; 168/230 from the theme; Terminal\|Problems with no Debug | 5 ✓ (gap 2 closed: `ui_main.rs:297-324/1935`; tests `:2661`, `screen_tests.rs:1020`) |
| 04-08 | every control ≥44 px from AccessKit; floor is a phone step only; composer above the chrome and nothing overlaps; non-vacuity counted | 4 ✓ (gap 1 closed: `screen_tests.rs:1264-1475` over 7 tabs; `theme.rs:1779`) |
| 04-09 | 7 states × 2 themes × 2 sizes with unique signatures; the table cannot pass by painting chrome; every decision recorded; gate green | 4 ✓ (14 decisions dated 2026-11-18 + 5 dated 2026-11-20; gate is **5 of 6** — `deny` could not run in this environment, so this is not a deny pass) |
| 04-10 | Open opens the session; works when already selected; palette/session-created/startup paths; palette project row routes | 4 ✓ (`app.rs:617` writes the route before the guard; tests `ui_main.rs:2119`, `:2165`) |
| 04-11 | new session idle; column default idle; turnless POST stays idle; old rows repaired | 4 ✓ (`lib.rs:419-427`, `migrations/0005…sql`, `postgres.rs:146`, `api.rs:198+`) |
| 04-12 | accepted turn is Active before spawn; refusal path unchanged; real turn ends idle | 3 ✓ (`turn.rs:55-57` before `tokio::spawn:69`; test `api.rs:285`) |
| 04-13 | restart resets server-executed mid-turn rows; device-assigned rows keep status; repair before serving | 3 ✓ (`lib.rs:299-315` with `executor_device_id IS NULL`; `state.rs:89`; test `api.rs:464`) |
| 04-14 | `Active` doc says "turn in flight"; `send_plan` invariant comment; three decision entries; gate green | 4 ✓ (`protocol/model.rs:123-128`, `app.rs:95-102`, `deny.toml:28`; gate 5 of 6 as above) |
| 04-15 | set the model from the session screen and the next turn runs on it; a mid-turn choice never changes the running turn; row + `SessionUpdated` + every controller; the model button opens the picker and `pick_model` is consumed; clearing says server default and drops `last_model` as the selection | 5 ✓ (mid-turn immutability now proved by `api.rs::a_model_changed_mid_turn_applies_to_the_next_turn_not_the_running_one`, commit `248791e`) |

**Score: 66/66 truths verified.**

The previous pass verified 61 truths across 14 plans and failed four. All four are now verified. Plan 04-15 was inserted after that pass (roadmap success criterion 6 / SESSION-11), so the must-have set grew by five, and the follow-up test `248791e` closes its last behaviour-unverified truth; the score denominator is therefore 66 and every truth has evidence. `re_verification.previous_score` keeps the recorded 57/61.

### Required artifacts

| Artifact | Status | Details |
|---|---|---|
| `bins/client/src/reducer.rs` | ✓ | `ResolvedPermission`, `SessionState.resolved`, both fold arms, checkpoint clear, `MAX_SETTLED_PERMISSIONS` cap; `PermissionResolved` is the only `resolved` writer (`:203`) |
| `bins/client/src/ui/permission_prompt.rs` | ✓ | speaks `PermissionDecision`; `offered_choices`; `(None, Some)` status arm (`:190`, test `:226`) |
| `bins/client/src/ui/text.rs` | ✓ | `permission_decision_label` (`:127`), uniqueness test `:190` |
| `bins/client/src/ui/composer.rs` | ✓ | `Submit`/`classify`/`composer_id`/`slash_of`/`trailing_word`/`queued_line`; model button (`:279-285`) and `flat_button` floor (`:353-367`) |
| `bins/client/src/ui/test_harness.rs` | ✓ | `press_with` `:105`, `type_text` `:187`, `drag` `:225`, `tab_until_focused` `:377`, `rect_of` `:412`, drag probe `:920` |
| `bins/client/src/state.rs` | ✓ | `SessionComposer{ draft, queue, armed_at, awaiting_turn_until }` `:1048`; `PanelPrefs`/`PanelLayout` `:42-110`; `BottomTab` `:353` |
| `bins/client/src/theme.rs` | ✓ | `TERMINAL_SESSION=168` `:101`, `TERMINAL_EDITOR=230` `:109`, `TOUCH_TARGET=44` `:111`, phone `interact_size` step `:983-990`, phone-step test `:1779` |
| `bins/client/src/ui/primitives.rs` | ✓ | `touch_min_size` (`:342-348`, zero off-phone); `clickable_row` (`:477-504`) |
| `bins/client/src/router.rs` | ✓ | `LayoutClass: Hash` `:50`; `Router::go` `:129` is the only writer of the private `screen` |
| `bins/client/src/ui_main.rs` | ✓ | `write_back_panel_size` `:297-313`, `panel_is_being_resized` `:321-324`, `RESIZE_ID_SALT="__resize"` `:1935`, class/role salts `:1943-1958`, `Persisted` defaults `:124-152`, first-frame eviction `:270-289`, bottom panel `:332-348`, slash table `:1752`, palette project route `:1643-1646`; clamp test `:2661` |
| `bins/client/src/ui_context.rs` | ✓ | file/dir rows `:518` (44 at phone, 21 at desktop); reload tree `:417-420`, Open editor `:483-486`, reload diff `:577-580`, reload jj `:795-799` all ask `touch_min_size` |
| `bins/client/src/ui_editor.rs` | ✓ | Editor tab label `:1086-1089` and close `×` `:1094-1097` ask `touch_min_size`; desktop is a no-op |
| `bins/client/src/ui/screen_tests.rs` | ✓ | 7-state matrix `:393`, permission fold `:707`, panel tests `:966/:1020/:1081`, seven-tab phone walk `:1264` with fixtures `:1358` and floors `:1268`, placement/overlap `:1487/:1547`, model tests `:1690/:1820/:1908/:1940/:1967` |
| `bins/client/src/ui_session.rs` | ✓ | POST arm records nothing `:117-146`; answer-map pruning `:148-155`; new ordering test `:1972`; model picker `:611-695`; `selected_model_row`/`label` `:592-605` |
| `bins/client/src/app.rs` | ✓ | `send_plan` `:103`; `Queue` arms `awaiting_turn_until` `:714-733`; draft-send arming `:780-787`; `observe_session` `:806-820`; `flush_queue` `:827-861`; CR-03 test `:1362`; `select_session` routes `:617`; `patch_session`/`apply_session_row` `:892-927` |
| `bins/client/src/ui/fixtures.rs` | ✓ | `permission_resolved` `:124`, `queued_message` `:173`, `long_transcript` `:197`, `two_session_apps` `:375` |
| `crates/protocol/src/api.rs` | ✓ | `UpdateSessionRequest` `:74`; three-body serde test `:319` |
| `crates/storage/src/lib.rs` | ✓ | `reset_orphaned_sessions` `:299`; `create_session` writes `idle` `:419-427`; `set_session_model` `:509` |
| `crates/storage/migrations/0005_session_status_default_idle.sql` | ✓ | default `idle` + one-shot backfill excluding device-assigned rows |
| `bins/server/src/routes/sessions.rs` | ✓ | PATCH handler `:67-96`: owned, trims, 400s absent/empty, returns the row |
| `bins/server/src/agent_support.rs` | ✓ | `set_session_model` `:43-52`: row → append `SessionUpdated` → publish, append failure warned |
| `bins/server/tests/api.rs` | ✓ | `a_model_changed_mid_turn_applies_to_the_next_turn_not_the_running_one` (follow-up `248791e`): prompt as rendezvous, PATCH mid-flight, alpha/alpha then beta |
| `bins/server/src/turn.rs` | ✓ | `set_session_status(Active)` `:55-57` before `tokio::spawn` `:69`; session reloaded at turn start `:84-86` |
| `bins/server/src/state.rs` | ✓ | `reset_orphaned_sessions()` `:89`, before hub/broker/`active_sessions` |
| `crates/agent/src/run.rs` | ✓ | `resolve_model_id` `:374-382`; `pick_model_id` session-first `:962-970`; precedence test `:986` |
| `crates/protocol/src/model.rs` | ✓ | corrected `Active` doc, no wire change |
| `docs/decisions.md` | ✓ | 14 entries dated 2026-11-18 + 5 dated 2026-11-20, including the corrected panel write-back gate and the model decision |
| `deny.toml` | ✓ | `RUSTSEC-2026-0543` ignored with a written reason (the `deny` command itself could not run here) |

### Key links

| From | To | Via | Status |
|---|---|---|---|
| `ui_main.rs` Open arm | `Screen::Session` | `select_session` writes the route first (`app.rs:617`), before the already-selected guard `:618` | ✓ WIRED — `the_conversation_open_button_opens_the_session` (`ui_main.rs:2119`) drives the real control twice |
| `app.rs` `select_session` | `router.rs::go` | `Router::go` is the only writer of the private `screen` | ✓ |
| `create_session` INSERT | migration 0005 default | both say `idle` | ✓ |
| `turn.rs::maybe_start` | `agent_support::set_session_status` | appends + publishes `SessionUpdated`, the client's only status feed | ✓ (hub read before the spawn's first poll) |
| `state.rs::assemble` | `lib.rs::reset_orphaned_sessions` | same predicate as the migration, every boot | ✓ |
| `app.rs::send_plan` | `turn.rs::maybe_start` | `Active` ⇒ queue; `Active` is written only when a turn is accepted | ✓ |
| `app.rs::send_plan` / `flush_queue` | `reducer.rs` status/streaming/checkpoints | reads, never re-derives; `awaiting_turn` comes from the deadline | ✓ |
| `ui_session.rs` POST arm | `reducer::resolved` | the POST records nothing; the `PermissionResolved` event is the **only** writer into `resolved` | ✓ WIRED — `a_resolved_post_keeps_the_prompt_until_the_event` |
| `ui_session.rs::permissions_ui` | `reducer::resolved` | the settled card's only source | ✓ |
| `ui_session.rs` composer slot | `ui::composer` | one implementation | ✓ (`ui_session.rs:527`) |
| `theme.rs` phone step | `screen_tests.rs` walk | one `interact_size.y` step; the walk visits all seven tabs with per-tab floors | ✓ WIRED |
| `ui_main.rs::write_back_panel_size` | `state.rs::panels_mut` | writes `Persisted` + `dirty_persist`, gated on this panel's `__resize` handle | ✓ WIRED |
| `routes/sessions.rs` PATCH | `agent_support::ServerAgentStore` | the row write, event append and publish stay together | ✓ |
| `agent/run.rs::resolve_model_id` | session row | `run_turn` reloads the row at turn start; `run_inner` resolves once and every step sends the same `model_info.id`; the running turn holds its own copy | ✓ WIRED — `a_model_changed_mid_turn_applies_to_the_next_turn_not_the_running_one` |

`gsd-tools query verify.key-links` reports these cross-module links as "target not referenced in source" because it matches literal path strings; that heuristic is not evidence of a broken link here. Each row was traced by hand, and the behavioural half is covered by the named tests.

### Data-flow trace (Level 4)

| Artifact | Data variable | Source | Real data | Status |
|---|---|---|---|---|
| status chip / composer chip | `session.status` | `SessionUpdated` events written by `maybe_start` and `AgentLoop::run`, read from Postgres | ✓ | FLOWING |
| settled permission card | `session.resolved` | `PermissionResolved` appended in `agent_support`; the event is now the only writer | ✓ (server never fills `decided_by`; honest absence by design) | FLOWING |
| optimistic answer | `permission_answers` | `answer_permission` → retained until the event removes the prompt | ✓ | FLOWING (failed-POST path recorded as advisory) |
| queued line | `composers[id].queue` | `submit_composer` → `Queue` branch; `queued_message` takes `me.display_name` + `persisted.device_name` | ✓ | FLOWING |
| terminal panel height | `persisted.panels(class).terminal` | `Persisted` JSON blob, per class; written only from the handle's drag | ✓ | FLOWING |
| Problems list | `EditorTabState.diagnostics` | `the_problems_list_is_wired_to_the_open_tabs` (`screen_tests.rs:1149`) | ✓ | FLOWING |
| file tree rows (phone) | `files.dirs` entries | loaded tree | ✓ data, and the row rect is now 44 px at phone width | FLOWING |
| model selection | `session.model` | PATCH reply / `SessionUpdated` row; header, composer and picker all read `selected_model_row` | ✓ | FLOWING |

### Behavioral spot-checks

| Behavior | Command | Result | Status |
|---|---|---|---|
| Phone floor, all seven tabs, both themes | `mbx test -p smutje-client every_phone_hit_target_meets_the_touch_floor` | 1 passed | ✓ PASS |
| Clamped frame never persists (stored 760, window 900, one click) | `mbx test -p smutje-client a_click_does_not_persist_a_clamped_panel_width` | 1 passed | ✓ PASS |
| A real drag still persists and reopens | `mbx test -p smutje-client a_dragged_size_is_persisted_and_reopened` | 1 passed | ✓ PASS |
| POST-ready before `PermissionResolved` | `mbx test -p smutje-client a_resolved_post_keeps_the_prompt_until_the_event` | 1 passed | ✓ PASS |
| Queue behind a post waits for the turn | `mbx test -p smutje-client a_message_queued_behind_a_post_waits_for_the_turn` | 1 passed | ✓ PASS |
| Whole client suite (phone/theme matrix, panels, composer, queue, model picker) | `mbx test -p smutje-client` | 327 passed, 1 ignored, 0 failed | ✓ PASS |
| Workspace gate | orchestrator record | fmt/clippy/729 tests/2 wasm checks green; `deny` unavailable | ✓ PASS, 5 of 6 (not a deny pass) |
| Mid-turn model change never reaches the running turn | `mbx test -p smutje-server --test api a_model_changed_mid_turn` | 1 passed (alpha/alpha, then beta) | ✓ PASS |
| Browser pass | — | no bundle in the tree; `trunk`/`wasm-bindgen` absent | ? SKIP (human, blocked) |

### Probe execution

Not applicable — the phase declares no `scripts/**/tests/probe-*.sh` and no probe-based criteria; `find scripts -path '*/tests/probe-*.sh'` is empty.

### Requirements coverage

| Requirement | Source plan(s) | REQUIREMENTS.md status | Verdict | Evidence |
|---|---|---|---|---|
| SESSION-04 | 04-01, 04-09 | line 30 `[ ]`, table line 145 `Pending` | ✓ SATISFIED (recorded limitation on the decider) | `reducer.rs:203` is the only resolved writer; POST arm `ui_session.rs:117-146`; `a_resolved_post_keeps_the_prompt_until_the_event` `:1972`; `screen_tests.rs:707`; replay leaves no open prompt |
| SESSION-05 | 04-03, 04-04, 04-05, 04-11, 04-12, 04-13, 04-14 | line 31 `[x]`, table line 146 `Complete` | ✓ SATISFIED | `ui/composer.rs`; `app.rs:103/714/827/1362`; `screen_tests.rs:670`; the CR-03 race is closed and the existing queue tests hold |
| SESSION-08 | 04-06, 04-07, 04-09 | line 34 `[ ]`, table line 149 `Pending` | ✓ SATISFIED (bottom half fully asserted; context width code-verified only) | `state.rs:42-110`; `ui_main.rs:124-152/297-324`; `screen_tests.rs:966/1020/1081`; `ui_main.rs:2661` |
| SESSION-09 | 04-08, 04-09, 04-02, 04-05 | line 35 `[ ]`, table line 150 `Pending` | ✓ SATISFIED as written and ROADMAP SC5's floor now holds | `screen_tests.rs:393/1264`; `theme.rs:983-990/1779`; every session-screen body's bypass sites floored |
| SESSION-11 | 04-15 | line 36 `[x]`, table line 151 `Complete` | ✓ SATISFIED (mid-turn immutability is now proved by the follow-up test) | `protocol/api.rs:74`; `storage/lib.rs:509`; `routes/sessions.rs:67-96`; `agent_support.rs:43-52`; `agent/run.rs:374-382/962-970`; `ui_session.rs:611-695`; `bins/server/tests/api.rs` mid-turn test; tests above |

**Orphaned requirements:** none. Every phase-4 ID declared in REQUIREMENTS.md (SESSION-04, -05, -08, -09, -11) is claimed by at least one plan, and no plan declares a phase-4 ID the roadmap does not list. FOUND-01 is Phase 2's, claimed by 04-10/04-14 as a routing cross-reference.

**Traceability note for the orchestrator:** SESSION-04, SESSION-08 and SESSION-09 are still `Pending` in REQUIREMENTS.md (lines 30/34/35 and the table) although the code and tests now satisfy them; that bookkeeping is the orchestrator's to change.

### Test quality audit

| Test file | Linked requirement(s) | Active | Skipped | Circular | Strongest assertion | Verdict |
|---|---|---|---|---|---|---|
| `bins/client/src/ui/screen_tests.rs` | SESSION-04/05/08/09/11 | 27 | 1 (reporting helper, asserts nothing) | none | behavioural (frames clicked, rects measured, state transitions) | PASS |
| `bins/client/src/ui_session.rs` tests | SESSION-04/05/11 | 16 | 0 | none | behavioural (POST/event ordering, picker patch count) | PASS |
| `bins/client/src/app.rs` tests | SESSION-05 | 19 | 0 | none | behavioural (queue transitions, grace deadline) | PASS |
| `bins/client/src/reducer.rs` tests | SESSION-04 | 22 | 0 | none | value/behavioural (exact decision and decider) | PASS |
| `bins/client/src/ui_main.rs` tests | SESSION-08 | 20 | 0 | none | behavioural (clamp + click, drag, per-class flags) | PASS |
| `crates/protocol/src/api.rs` tests | SESSION-11 | 4 | 0 | none | value (three-body round trip) | PASS |
| `crates/storage/tests/postgres.rs` | SESSION-05/11 | workspace gate | 0 | none | value (row contents + `updated_at`) | PASS (not re-run here) |
| `bins/server/tests/api.rs` | SESSION-05/11 | 19 | 0 | none | behavioural (hub event, event log, ownership, next-turn reload, mid-turn model immutability) | PASS (named test re-run here; full suite from the follow-up record) |

**Disabled tests on requirements:** 1 ignored test exists — `report_screen_text_counts` (`screen_tests.rs:196`), a reporting helper that asserts nothing and is not linked to a requirement. Not a disabled proof.
**Circular patterns detected:** 0 (no expected-value generation from the system under test).
**Insufficient assertions:** 0. The 04-15 mid-turn invariant, which was the only coverage hole in the first re-verification, is now pinned by `a_model_changed_mid_turn_applies_to_the_next_turn_not_the_running_one` (`bins/server/tests/api.rs`, commit `248791e`): two recorded calls on `alpha`, a persisted and announced `beta`, and a second turn on `beta`.

### Anti-patterns found

| File | Line | Pattern | Severity | Impact |
|---|---|---|---|---|
| `bins/client/src/ui_context.rs` | 109 | `ui.small_button("×")` "Hide panel" | ℹ Info | Desktop/Compact context-panel chrome only; the phone Files/Diff/jj tabs call `files_panel`/`diff_panel`/`sync_panel` directly and never mount this row, so it is outside SC5's phone floor. |
| `bins/client/src/ui_settings.rs` | 308 | `ui.small_button("↻")` | ℹ Info | Settings screen, not the session screen; outside this phase's SC5 scope and pre-existing. |
| `bins/client/src/ui_session.rs` | 133-138 | POST `Err` arm toasts but leaves the optimistic answer in place | ⚠ Warning (advisory) | Pre-existing error-path wart: after a failed answer POST the card renders answered with no buttons until the event/reload. No test; not introduced by this closure. See `advisory`. |

No `TBD`/`FIXME`/`XXX` debt markers exist in any file the phase modified. No placeholder or empty-implementation stubs were found in the phase's artifacts. `pointer.any_down()` survives only in a test's explanatory comment (`ui_main.rs:2657/2677`), not as a gate.

### Decision coverage

Skipped — the phase has no `CONTEXT.md` with a `<decisions>` block (`gsd-tools query check.decision-coverage-verify` returns `skipped`, "no trackable decisions"). The 04-09/04-14 truths that require the decisions record are checked directly: 14 entries dated 2026-11-18 and 5 dated 2026-11-20 exist, including the corrected panel write-back entries (`docs/decisions.md:1581-1594`, `:1737-1748`) and the model decision (`:2055`).

### Root causes from 04-UAT — closed or bypassed?

| UAT gap | Root cause named | Verdict |
|---|---|---|
| Test 12 — Open does not navigate | `select_session` never wrote the route, and early-returned when already selected | **Closed, not bypassed.** `app.rs:617` writes `Screen::Session` as the method's first statement, before the guard at `:618`. `the_conversation_open_button_opens_the_session` (`ui_main.rs:2119`) clicks the real `Open` control, routes back to Projects with the session still selected and clicks again; the palette's project arm routes too (`:2165`). |
| Test 13 — first message queued | `create_session` omitted `status` (schema default `active`); nothing marked acceptance; nothing healed a restart | **Closed, not bypassed.** Four legs pinned: explicit `idle` (`lib.rs:419-427`) + migration 0005; `maybe_start` publishes `Active` before `tokio::spawn` (`turn.rs:55-69`, hub read with `try_recv`); `reset_orphaned_sessions` first in `assemble` (`state.rs:89`, test `api.rs:464`); the client-side assumptions documented (`app.rs:95-102`, `model.rs:123-128`). |

### Gaps summary

No gap remains. The four failures of the previous pass are closed in code and each is pinned by a test that fails if the fix is reverted:

1. **Phone touch floor (was the only deterministic SC failure).** The walk now mounts and measures every one of the seven phone tabs with a per-tab non-vacuity floor, and the file rows, the four context-panel buttons and the Editor tab controls ask for `touch_min_size` where they are drawn. `touch_min_size` is zero off-phone, so desktop geometry is unchanged; the phone-step test asserts both widths.
2. **Panel clamp write-back.** The gate reads this panel's own `__resize` handle (the id egui itself salts, verified in the vendored source), so a click anywhere in a clamped window cannot store the clamp, while a real drag still persists.
3. **Permission POST/event race.** The POST-success arm records nothing; `PermissionResolved` is the only writer into `resolved`; the prompt survives to title the card; the optimistic map is pruned by the event. The test drives the production poll order.
4. **Queue grace.** The `Queue` branch arms `awaiting_turn_until` on the first enqueue, so the double-Enter-before-the-POST-resolves interleaving no longer reaches the idle fallback. The existing one-per-turn, no-wedge and re-arm tests still pass.

What remains is evidence a machine cannot produce here: a browser pass (no bundle, no toolchain), visual legibility, a genuinely cross-device permission resolution, and drag feel. The follow-up test commit `248791e` closed the last behaviour-unverified truth — a mid-turn model change is now proved inert for the running turn and effective for the next — so no `behavior_unverified_items` remain and the score is 66/66. The gate is 5 of 6 — `mbx deny check` could not run because `cargo-deny` is not installed; that is recorded as unavailable, not as a pass, and no dependency or manifest changed in this closure.

One unevidenced, pre-existing observation is recorded as advisory: a failed permission-answer POST leaves the optimistic answer in place, so the card shows the user's pick with no buttons until the event or a reload. It is not a regression from this closure and no test demonstrates it.

---

_Verified: 2026-11-25T22:34:35Z_
_Verifier: gsd-verifier (deepseek-v4.1-flash)_
