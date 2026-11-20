---
phase: 04-session-interaction-and-shell
verified: 2026-11-18T22:02:20Z
status: gaps_found
score: 35/43 must-haves verified
covered_files: [".planning/phases/04-session-interaction-and-shell/04-01-PLAN.md", ".planning/phases/04-session-interaction-and-shell/04-01-SUMMARY.md", ".planning/phases/04-session-interaction-and-shell/04-02-PLAN.md", ".planning/phases/04-session-interaction-and-shell/04-02-SUMMARY.md", ".planning/phases/04-session-interaction-and-shell/04-03-PLAN.md", ".planning/phases/04-session-interaction-and-shell/04-03-SUMMARY.md", ".planning/phases/04-session-interaction-and-shell/04-04-PLAN.md", ".planning/phases/04-session-interaction-and-shell/04-04-SUMMARY.md", ".planning/phases/04-session-interaction-and-shell/04-05-PLAN.md", ".planning/phases/04-session-interaction-and-shell/04-05-SUMMARY.md", ".planning/phases/04-session-interaction-and-shell/04-06-PLAN.md", ".planning/phases/04-session-interaction-and-shell/04-06-SUMMARY.md", ".planning/phases/04-session-interaction-and-shell/04-07-PLAN.md", ".planning/phases/04-session-interaction-and-shell/04-07-SUMMARY.md", ".planning/phases/04-session-interaction-and-shell/04-08-PLAN.md", ".planning/phases/04-session-interaction-and-shell/04-08-SUMMARY.md", ".planning/phases/04-session-interaction-and-shell/04-09-PLAN.md", ".planning/phases/04-session-interaction-and-shell/04-09-SUMMARY.md", ".planning/phases/04-session-interaction-and-shell/04-VALIDATION.md", "bins/client/src/app.rs", "bins/client/src/editor_util.rs", "bins/client/src/reducer.rs", "bins/client/src/router.rs", "bins/client/src/state.rs", "bins/client/src/theme.rs", "bins/client/src/ui/composer.rs", "bins/client/src/ui/fixtures.rs", "bins/client/src/ui/gallery.rs", "bins/client/src/ui/mod.rs", "bins/client/src/ui/permission_prompt.rs", "bins/client/src/ui/primitives.rs", "bins/client/src/ui/screen_tests.rs", "bins/client/src/ui/sidebar.rs", "bins/client/src/ui/test_harness.rs", "bins/client/src/ui/text.rs", "bins/client/src/ui_context.rs", "bins/client/src/ui_editor.rs", "bins/client/src/ui_main.rs", "bins/client/src/ui_session.rs", "bins/client/src/ui_terminal.rs", "docs/decisions.md"]
covered_digest: "v4:sha256:1804f653e34a9e26b7047cca2553d787b5fb3725aebcf1af3b5c761c5517e286"
behavior_unverified: 0
overrides_applied: 0
gaps:
  - truth: "A user answers a permission prompt inline, from the session screen, and the card settles into a state that names the decision (the optimistic answer holds until PermissionResolved arrives)."
    status: failed
    reason: "A prompt answered from this client is deleted from `permissions` by the POST-success arm before the event stream can fold `PermissionResolved`, and the optimistic map is pruned in the same pass because the prompt is gone. The event then finds no prompt and settles nothing, so the card vanishes instead of settling. The ordering is deterministic: the route returns 204 immediately after signalling the broker (server appends the event afterwards), and `poll_session` runs before `live.poll` in the same frame."
    artifacts:
      - path: "bins/client/src/ui_session.rs"
        issue: "lines 116-121 remove the prompt on a successful POST; lines 134-139 then prune `permission_answers`, so no optimistic card survives either"
      - path: "bins/client/src/reducer.rs"
        issue: "lines 193-204 only settle a prompt that is still in `permissions` ('a resolution without an ask settles nothing'), so the event after the local removal is a no-op"
      - path: "bins/client/src/ui/screen_tests.rs"
        issue: "`the_permission_answer_settles_the_card` injects `PermissionResolved` while the prompt is still open and never polls the POST promise (by its own comment), so it cannot see the production ordering"
    missing:
      - "Do not remove the prompt on POST success: let the event move it into `resolved`, or move it there from the POST arm (the prompt is the only thing that can title the card)"
      - "Add a test that drives `poll_session` with a ready successful POST first and folds `PermissionResolved` in the following `live.poll`, asserting one settled card and no open prompt"
  - truth: "The queue flushes one message per completed turn and never into the turn a just-resolved post started (CR-03)."
    status: failed
    reason: "The grace deadline is armed only on a draft send that already leaves a non-empty queue. The exact CR-03 repro — idle session, Enter, Enter again before the POST resolves, so the second message is queued by the `send_pending` branch — leaves `awaiting_turn_until` unset; when the POST resolves the client is still `Idle`, `armed_at == checkpoints`, and `flush_ready`'s idle fallback returns true, posting the queued message into the turn the first post just started. `maybe_start` then refuses a second turn and the message is stored but never answered (T-04-31)."
    artifacts:
      - path: "bins/client/src/app.rs"
        issue: "line 694 'Arming is not flushing: the deadline is left alone here' — the Queue branch never arms; lines 744-750 arm only when `!from_queue && !queue.is_empty()`, which is false in the CR-03 repro because the queue is filled after that post starts"
      - path: "bins/client/src/app.rs"
        issue: "`a_draft_send_with_a_queue_arms_the_grace_deadline` pre-fills the queue before calling `post_message`, so it pins the reverse ordering, not the reported one"
    missing:
      - "Arm `awaiting_turn_until` in the `SendPlan::Queue` branch as well (or arm on every successful post), so a queue filled by the `send_pending` branch is guarded"
      - "Add a test that sets `send_pending` to a ready successful post with a queue filled by the Queue branch and asserts `flush_queue` posts nothing on the following `Idle` frame"
  - truth: "A size measured on a clamped or collapsed frame is never written back, so a narrow window cannot silently shrink the saved size."
    status: failed
    reason: "The write-back gate is `pointer.any_down()` anywhere in the window, not the panel's own resize drag. A window narrower than the stored panel width (or shorter than the stored terminal height) makes `observed` differ from `stored` on every frame; the next click anywhere in the app persists the clamped value. It also marks the blob dirty on every frame of a drag, flushing the whole blob to disk each frame."
    artifacts:
      - path: "bins/client/src/ui_main.rs"
        issue: "lines 283-306: `if !ctx.input(|input| input.pointer.any_down()) { return; }` — any pointer press, not the splitter's response"
      - path: "docs/decisions.md"
        issue: "the panel-geometry entry repeats the false claim that `pointer.any_down()` distinguishes a clamp from a user choice"
    missing:
      - "Gate on the panel's own `drag_stopped()`/`dragged()` response, or require `observed` strictly inside `size_range` so a clamp can never be stored"
      - "Add a test: stored right width 760, window 900, one click anywhere, assert `Persisted` still holds 760"
  - truth: "At phone width every interactive control on the session screen is at least 44 px tall."
    status: failed
    reason: "The walk visits only the Chat and Sessions tabs. At 390×844 five other session tabs are mounted (Files, Editor, Terminal, Diff, jj), and the Files/Diff/Sync panels paint 21 px hand-allocated rows and five `ui.small_button`s, which egui's small class gives `min_size: Vec2::ZERO` (the phase's own decision record says so). The status bar pill additionally reports a 44 px node while `Ui::interact` clips its band to the 44 px panel, leaving ~32 px hittable. So both the floor and the 'measured from the AccessKit tree' claim are unmet for controls the walk never visits."
    artifacts:
      - path: "bins/client/src/ui/screen_tests.rs"
        issue: "`every_phone_hit_target_meets_the_touch_floor` (1249-1291) walks `permission_pending` on Chat and the Sessions tab only; its doc claims 'every interactive node at 390×844'"
      - path: "bins/client/src/ui_main.rs"
        issue: "lines 88-100 mount Files/Editor/Terminal/Diff/Sync at phone width, so those panels are part of the session screen"
      - path: "bins/client/src/ui_context.rs"
        issue: "line 500 `clickable_row(ui, 21.0, …)`; `small_button` at lines 412, 471, 554, 765"
      - path: "bins/client/src/ui/primitives.rs"
        issue: "lines 297-314 overlay a 44 px band with `Ui::interact`, which stores `clip_rect ∩ rect`; the node reports 44 px but the hittable band is clipped"
    missing:
      - "Loop the walk over all seven `MobileTab` variants (with a fixture that loads a file tree, or a tree fixture) and a per-tab non-vacuity floor"
      - "Raise the file-tree row and the five `small_button`s with `primitives::touch_min_size`"
      - "Allocate the pill's band instead of overlaying it (or centre the status row) and assert the node rect intersected with the panel rect"
deferred:
  - truth: "The editor's bottom terminal opens at 230 px from `theme::size::TERMINAL_EDITOR`."
    addressed_in: "Phase 8"
    evidence: "Phase 8 SC4 mounts terminals ('terminals are tabbed per terminal'); the editor terminal does not exist in Phase 4. Both `TERMINAL_EDITOR` (230) and `terminal_height(TerminalRole::Editor)` exist but `PanelPrefs` holds one `terminal` per class, so the role salt gives two `PanelState`s and one persisted number — Phase 8 must make the persisted height role-keyed or 230 stays unreachable (WR-10). The session half (168) is verified."
---

# Phase 4: Session interaction and shell — Verification Report

**Phase Goal:** The session screen becomes usable rather than readable — a user can answer a permission, send and queue a message, and arrange the panels they need.
**Verified:** 2026-11-18T22:02:20Z
**Status:** gaps_found
**Re-verification:** No — initial verification

## Goal Achievement

The composer and harness work is genuinely delivered: Enter/Shift+Enter, the `@`/`/` popup, per-session drafts, the focus request, and the per-class panel geometry are all present, wired and tested. Three of the phase's central promises are not achieved in the running client, and the phone touch floor is incomplete (four failures in all):

1. **Answering a permission makes the card vanish, not settle** — the exact opposite of SC1 and of plan 04-01's first truth, and the review's WR-05 is still open.
2. **CR-03 is not actually fixed for its own repro** — the queue guard covers the "queue already non-empty at draft send" case, not "a message queued because a post was in flight".
3. **The clamp guard is not a drag gate** — any click persists a clamped panel size.
4. **The 44 px phone floor misses five of the seven tabs** — 21 px file rows and five `.small_button`s remain, and the pill's hit band is clipped.

### Observable Truths

| # | Plan | Truth | Status | Evidence |
| - | ---- | ----- | ------ | -------- |
| 1 | 04-01 | Answering a prompt inline settles the card with a named decision | ✗ FAILED | `ui_session.rs:116-121` deletes the prompt on POST success before `live.poll` folds the event; `reducer.rs:193-204` then settles nothing. The card disappears (WR-05) |
| 2 | 04-01 | A settled card names the decider only when the event carries one, else "not reported", never "waiting" | ✓ VERIFIED | `permission_prompt::status_line`'s `(None, Some)` arm + `a_settled_prompt_with_no_named_decider_does_not_say_waiting`; the frame test asserts "Allow once · who is not reported" |
| 3 | 04-01 | The buttons are the server's `PermissionPrompt.choices`, not a hardcoded four | ✓ VERIFIED | `offered_choices()` uses `choices.unwrap_or(DEFAULT_CHOICES)`; `a_prompt_offers_exactly_the_choices_it_is_given`; phone keeps one allow + one deny from the list |
| 4 | 04-01 | A replayed Asked→Resolved log leaves no open prompt and one settled card; the list is cleared at turn end and bounded | ✓ VERIFIED | `a_resolved_prompt_moves_from_open_to_settled`, `a_settled_prompt_is_forgotten_when_the_turn_ends`, `the_settled_list_stays_bounded_without_a_checkpoint` (cap added for non-jj projects) |
| 5 | 04-01 | The optimistic answer shows until `PermissionResolved` arrives; the event wins | ✗ FAILED | The optimistic card is pruned in the same pass that removes the prompt (`ui_session.rs:116-139`), i.e. before the event arrives. It is shown only for the one frame before the POST promise is polled |
| 6 | 04-02 | `press_with` presses a key with modifiers | ✓ VERIFIED | `ui/test_harness.rs:105`; Shift+Enter/Cmd+Enter tests drive it |
| 7 | 04-02 | `type_text` types into a focused field | ✓ VERIFIED | `:187`; used by the mention tests |
| 8 | 04-02 | `drag` drags a handle, proven on the shipped splitter | ✓ VERIFIED | `:225`; `dragging_the_context_panel_changes_where_its_controls_are` (`:920`) moves the real `Panel::right` and asserts the FILES chip moved |
| 9 | 04-02 | `rect_of` reports a control's rectangle | ✓ VERIFIED | `:412`; `label_center` derives from it; used by the phone assertions |
| 10 | 04-02 | `tab_until_focused` is a `Harness` method | ✓ VERIFIED | `:377`, reusable by screen tests |
| 11 | 04-03 | Enter submits, Shift+Enter newlines, by exact modifier tests | ✓ VERIFIED | `classify` + `submit_modifiers`/`newline_modifiers`; `enter_submits_and_removes_the_key`, `shift_enter_is_a_newline_and_stays_for_the_widget`, `alt_enter_is_not_a_submit` |
| 12 | 04-03 | Non-submit modified keys (IME, arrows, Tab, Escape) are left to the widget/popup | ✓ VERIFIED | `classify` only retains-removes submit Enters; `an_ime_composition_owns_enter` |
| 13 | 04-03 | With the popup open the composer does not submit; the popup owns Enter/arrows/Tab/Escape with exact modifiers | ✓ VERIFIED | `popup_was_open → Submit::Ignore`; egui's `consume_unmodified_key`; `an_open_popup_owns_enter` |
| 14 | 04-03 | `@` files and `/` client-local commands through one `CompletionPopup`; accepted text replaces the word in place | ✓ VERIFIED | `suggestions_for`; `typing_a_mention_and_pressing_enter_accepts_it` (text becomes `@push.rs`) |
| 15 | 04-03 | `@` candidates are only loaded tree + session paths; an unmatched `@word` says so | ✓ VERIFIED | `editor_util::mention_paths(project_paths + session)`; "no loaded file matches @zzz" (`an_unmatched_mention_says_what_it_searched`) |
| 16 | 04-03 | Every `/` name maps to a dispatched `PaletteActionKind` | ✓ VERIFIED | `slash_commands()` (14) + `slash_kind()`; `palette_actions` projects the same table; `a_known_slash_runs_and_an_unknown_one_is_posted` |
| 17 | 04-04 | A message written while the agent runs is queued, including before the first token and between steps | ✓ VERIFIED | `send_plan` queues on `Active`/`WaitingForPermission`, not on `streaming`; `a_queued_message_is_not_posted` and `the_send_decision_covers_every_branch` (Active + `streaming: false` still queues) |
| 18 | 04-04 | A queued message shows its author in the delivered meta voice | ✓ VERIFIED | `queued_line` "Queued from Jonas · from phone: …"; `the_queued_line_names_its_author_and_device` |
| 19 | 04-04 | The queue flushes one message per completed turn, only when idle + checkpoint, idle-failed-turn fallback, never twice | ✗ FAILED | The re-arm works on the flush path (`a_second_message_waits_for_the_next_turn`), but the send_pending path is unguarded (CR-03, gap 2) |
| 20 | 04-04 | Each session keeps its own draft | ✓ VERIFIED | `composers[session].draft`; `save_composer`/`load_composer`; `a_draft_survives_a_session_round_trip` |
| 21 | 04-04 | The screen's composer is `ui::composer`; the inline key block and `ends_with('\n')` pop are gone | ✓ VERIFIED | `composer_ui` builds `ui::composer::Composer`; `ends_with('\\n')` appears only in the "is gone" doc comment; no `consume_key(…, Enter)` in `ui_session.rs` |
| 22 | 04-04 | A submitted `/name` runs the client-local command instead of posting | ✓ VERIFIED | `composer_ui` resolves `slash_of` → `slash_kind` → `run_palette`; frame test lands on Settings with no post |
| 23 | 04-05 | Focus is a one-shot request carrying a target and a token | ✓ VERIFIED | `FocusRequest { target, token }`, `request_focus`/`take_focus` (clears the slot). WR-09: the token check is trivial and the request is not session-scoped, but one-shot holds |
| 24 | 04-05 | Two mounted session views keep independent drafts, focus and scroll; nothing keyed by a constant | ✓ VERIFIED | Composer id/transcript salt/panel salts all carry the session; `two_mounted_session_views_keep_focus_and_scroll_apart` compares AccessKit ids and offsets. Drafts are keyed per session (`composers`); the two-mounted test covers focus+scroll only (IN-01 for gallery `session: None`) |
| 25 | 04-05 | Cmd/Ctrl+Enter submits from the composer and nowhere else | ✓ VERIFIED | `classify` owns it; `handle_shortcuts` has no Enter arm; `ui::discipline` scan |
| 26 | 04-05 | `focus_composer` no longer exists, enforced by a scan | ✓ VERIFIED | `grep -rn focus_composer bins/client/src` → 0; discipline test |
| 27 | 04-06 | Panel geometry is persisted per device class | ✓ VERIFIED | `PanelLayout { desktop, compact, phone }`, `Persisted::panels(class)`, `panel_prefs_round_trip_per_class`. IN-04: `phone.*` and `compact.right` are never read (Phone returns before panels); structural, not user-visible |
| 28 | 04-06 | An older preferences blob still loads and keeps token/theme | ✓ VERIFIED | `#[serde(default)]` + `legacy_settings_without_an_accent_load` (no `panels` key) |
| 29 | 04-06 | The terminal default is 168 session / 230 editor, keyed on a role | ⚠️ PARTIAL (deferred) | `size::TERMINAL_SESSION=168` is the `PanelPrefs` default; `terminal_height(role)` and 230 exist but have no caller, and `PanelPrefs.terminal` is one value per class — the editor's 230 is unreachable (WR-10). Editor half deferred to Phase 8 |
| 30 | 04-06 | A class-salted panel id differs per class | ✓ VERIFIED | `right_panel_salt`/`terminal_panel_salt`; `the_panel_salts_differ_per_class_and_role` |
| 31 | 04-07 | The panels resize and reopen at the `Persisted` size for the class | ✓ VERIFIED | `the_terminal_panel_opens_at_the_persisted_size` (200 vs 240, and neither leaks into Compact); `a_dragged_size_is_persisted_and_reopened` |
| 32 | 04-07 | A size measured on a clamped or collapsed frame is never written back | ✗ FAILED | `write_back_panel_size` gates on `pointer.any_down()` anywhere (gap 3) |
| 33 | 04-07 | Collapsing the context panel or terminal survives a restart, per class | ✓ VERIFIED | `collapsing_the_terminal_is_remembered_per_class` (toggle → Persisted, Compact untouched), `the_initial_state_reads_the_blob`; `×` writes through |
| 34 | 04-07 | The terminal opens at 168 in the session and 230 in the editor from the theme constants | ⚠️ PARTIAL (deferred) | Session 168 verified from `Persisted`/`PanelPrefs::default`; editor terminal is Phase 8 (same WR-10 caveat) |
| 35 | 04-07 | The bottom panel offers Terminal and Problems, honestly, with no Debug tab | ✓ VERIFIED | `BottomTab { Terminal, Problems }`, no `Debug` variant; `the_bottom_panel_offers_terminal_and_problems` asserts the Problems empty state and its absence on Terminal |
| 36 | 04-08 | At phone width every interactive control on the session screen is ≥44 px | ✗ FAILED | The walk visits Chat + Sessions only; Files/Diff/Sync mount 21 px rows and five `small_button`s, and the pill's band is clipped (gap 4) |
| 37 | 04-08 | The floor is a phone step; desktop keeps its shipped size | ✓ VERIFIED | `theme::apply` sets `interact_size.y = TOUCH_TARGET` only when `is_phone_width`; `the_touch_floor_is_a_phone_step` (390→44, 1440→24) |
| 38 | 04-08 | The composer sits above the status bar at 390×844 and nothing overlaps it | ✓ VERIFIED | `the_composer_sits_above_the_chrome` (tab-strip rect + arithmetic bound) and `nothing_overlaps_the_composer` (including the jump-to-latest overlay), both themes |
| 39 | 04-08 | The hit-target test cannot pass vacuously: it counts nodes and excludes only ScrollBar/Splitter | ✓ VERIFIED | `assert_phone_floor` demands 20/14 checked nodes; `phone_targets` excludes only `ScrollBar`/`Splitter`. (Its *scope* is the gap-4 problem, not its non-vacuity machinery) |
| 40 | 04-09 | Every introduced session state draws at 1440×900 and 390×844 in both themes with a unique signature | ✓ VERIFIED | `the_session_states_draw_at_desktop_and_phone_width` — 7 states × 2 sizes × 2 themes, `SESSION_STATES` guard |
| 41 | 04-09 | The matrix cannot pass on shell chrome; each state declares a string and a dead state fails | ✓ VERIFIED | Per-state signatures + a derived floor from a title-only frame (`floor(size, theme)`); `absent` assertions (e.g. no "waiting" on permission_resolved) |
| 42 | 04-09 | Every decision is in `docs/decisions.md`, including the decider shortfall | ✓ VERIFIED | 13 phase-4 entries on 2026-11-18, including the settled-card/decider entry and AR-04-1 ("who is not reported") |
| 43 | 04-09 | The phase gate is green (fmt, clippy, workspace tests, both wasm32, `mbx deny check`) | ⚠️ UNCERTAIN | fmt, clippy, client tests and both wasm32 checks re-run green; `mbx deny check` cannot run (no `cargo-deny`, no dependency added). See Behavioral Spot-Checks |

**Score:** 35/43 truths verified (2 partial/deferred, 1 uncertain, 5 failed)

### Deferred Items

| # | Item | Addressed In | Evidence |
| - | ---- | ------------ | -------- |
| 1 | The editor's terminal opens at 230 px | Phase 8 | Phase 8 SC4: "terminals are tabbed per terminal"; the editor terminal is mounted there. `PanelPrefs.terminal` must become role-keyed first (WR-10) |

### Required Artifacts

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `bins/client/src/reducer.rs` | `ResolvedPermission`, `resolved`, the fold arms, checkpoint clear + cap | ✓ VERIFIED | `MAX_SETTLED_PERMISSIONS` cap covers the non-jj case (CR-02 closed as a bound, not a true turn boundary) |
| `bins/client/src/ui/permission_prompt.rs` | `PermissionDecision`-driven component, `tool` chip, `(None, Some)` arm | ✓ VERIFIED | `status_line` never says "waiting" for an answered card |
| `bins/client/src/ui/text.rs` | `permission_decision_label` — one label table | ✓ VERIFIED | Exhaustive + uniqueness test |
| `bins/client/src/ui_session.rs` | Open + settled chrome, both through the component | ✗ STUB-equivalent on the live path | The settled slot exists (`permissions_ui`), but only `resolved` feeds it and the own-answer path never appends there |
| `bins/client/src/ui/fixtures.rs` | `permission_resolved()`, `queued_message()`, `long_transcript()`, `two_session_apps()` | ✓ VERIFIED | Both decider shapes; used by the matrix |
| `bins/client/src/ui/screen_tests.rs` | Click-then-settle test, phone walk, matrix | ⚠️ PARTIAL | The matrix and chrome assertions are genuine; the click-then-settle test injects the event early; the phone walk covers 2 of 7 tabs |
| `bins/client/src/ui/test_harness.rs` | `press_with`, `type_text`, `drag`, `rect_of`, `tab_until_focused` | ✓ VERIFIED | Drag proved on the shipped splitter |
| `bins/client/src/ui/composer.rs` | `Submit`, `classify`, `composer_id`, `slash_of`, `trailing_word`, popup wiring, empty mention state | ✓ VERIFIED | Focus gate (`has_focus(id)`) closes CR-01; `CompletionPopup` gives the TextEdit the composer id |
| `bins/client/src/editor_util.rs` | `project_paths` + `mention_paths` + `rank_files` | ✓ VERIFIED | One ranking rule for finder and mentions |
| `bins/client/src/ui_main.rs` | `slash_commands()`, panel salts, persisted defaults, Terminal/Problems | ✓ VERIFIED | Except the write-back gate (gap 3) |
| `bins/client/src/state.rs` | `SessionComposer`, `QueuedMessage`, `PanelPrefs`, `PanelLayout` | ✓ VERIFIED | Lenient deserialization proven |
| `bins/client/src/theme.rs` | Phone `interact_size` step, 168/230, `TerminalRole` | ✓ VERIFIED | 230 unreachable (WR-10); `terminal_height` is dead code |
| `docs/decisions.md` | The phase's decisions | ✓ VERIFIED | Includes the incorrect clamp claim (gap 3) |

### Key Link Verification

| From | To | Via | Status | Details |
| ---- | -- | --- | ------ | ------- |
| `reducer::resolved` | `ui_session::permissions_ui` | only source of a settled card | ✗ NOT_WIRED on the live own-answer path | The event never finds the prompt; the link works only for prompts answered elsewhere or replayed |
| `permission_prompt` | `crates/protocol` | `PermissionDecision` vocabulary | ✓ WIRED | Buttons + labels from one enum |
| `ui_session::answer_permission` | `app` | POST + optimistic answer until the event | ✗ PARTIAL | Optimistic answer is dropped at POST success, before the event |
| `app::send_plan`/`flush_ready` | `reducer` status/checkpoints | no re-derivation | ✓ WIRED | `a_second_message_waits_for_the_next_turn` |
| `app::post_message` | queue guard | deadline armed for a draft send | ✗ PARTIAL | Armed only when the queue is already non-empty (gap 2) |
| `ui_session::composer_ui` | `ui::composer` | the one widget, suggestions + slash table + send decision | ✓ WIRED | `a_known_slash_runs_and_an_unknown_one_is_posted` |
| `ui_main::slash_commands` | `composer` | `/` suggestions | ✓ WIRED | Palette rows derive from the same table |
| `state::Persisted::panels(class)` | `ui_main` `default_size` | per-class size | ✓ WIRED | Two-blob test proves per class |
| `ui_main::write_back_panel_size` | `Persisted` | drag-gated write | ✗ PARTIAL | Any pointer down, not the splitter (gap 3) |
| `theme::interact_size` | `screen_tests` walk | floor per node | ✗ PARTIAL | The step is real; the walk's coverage is not (gap 4) |

### Data-Flow Trace (Level 4)

| Artifact | Data Variable | Source | Produces Real Data | Status |
| -------- | ------------- | ------ | ------------------ | ------ |
| Settled permission card | `SessionState.resolved` | `PermissionResolved` fold | Yes for other-editor answers and replay; **no** for this client's own answer (the prompt is deleted first) | ⚠️ DISCONNECTED on the own-answer path |
| Queued messages | `SessionComposer.queue` | `submit_composer` Queue branch | Yes, with author/device | ✓ FLOWING |
| Queue flush | `flush_ready` | `status`, `checkpoints`, `armed_at`, deadline | Yes, but the deadline is unset on the send_pending path | ⚠️ PARTIAL |
| Panel sizes | `Persisted::panels(class)` | `default_size` / write-back | Yes (read verified); write-back can store a clamp | ⚠️ PARTIAL |
| Phone hit targets | AccessKit node bounds | `interact_size` + per-control floors | Yes for visited tabs; unvisited tabs contain 21 px rows/small buttons | ✗ DISCONNECTED (scope) |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| Full client suite | `mbx test -p smutje-client` | 317 passed; 0 failed; 1 ignored, 10.44 s | ✓ PASS |
| Formatting | `mbx fmt --all -- --check` | exit 0 | ✓ PASS |
| Workspace clippy | `mbx clippy --workspace --all-targets -- -D warnings` | exit 0 | ✓ PASS |
| wasm32 protocol | `mbx check -p smutje-protocol --target wasm32-unknown-unknown` | exit 0 | ✓ PASS |
| wasm32 client | `mbx check -p smutje-client --target wasm32-unknown-unknown` | exit 0 (1 pre-existing dead-code warning, recorded in `deferred-items.md`) | ✓ PASS |
| Licence gate | `mbx deny check` | `no such command: deny` | ? SKIP (environment) |
| Permission click → settle | `the_permission_answer_settles_the_card` (in suite) | Passes, but it injects `PermissionResolved` before the POST resolves and never polls the promise | ✓ PASS (test) / ✗ FAIL (production path, code trace) |
| Queue guard on the send_pending path | `a_draft_send_with_a_queue_arms_the_grace_deadline` (in suite) | Passes; pre-fills the queue before the post, so it pins the other ordering | ✓ PASS (scoped) |
| Phone floor | `every_phone_hit_target_meets_the_touch_floor` (in suite) | Passes on Chat (22 nodes) and Sessions (16); never visits Files/Editor/Terminal/Diff/jj | ✓ PASS (scoped) |
| Panel drag persistence | `a_dragged_size_is_persisted_and_reopened` (in suite) | Passes: 168 → ~218, relaunch reopens taller | ✓ PASS |
| Seven-state matrix | `the_session_states_draw_at_desktop_and_phone_width` (in suite) | Passes: 28 cases + coverage guard | ✓ PASS |

### Probe Execution

| Probe | Command | Result | Status |
| ----- | ------- | ------ | ------ |
| — | — | No `scripts/*/tests/probe-*.sh` exists; plan 02's "drag probe" is a Rust `#[test]` (`dragging_the_context_panel_changes_where_its_controls_are`) and it passes | N/A |

### Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
| ----------- | ----------- | ----------- | ------ | -------- |
| SESSION-04 | 04-01, 04-09 | Answer a permission inline; the answered state survives history reload | ✗ PARTIAL | The POST succeeds and replay settles; the live own-answer card vanishes (gap 1). The decider is honestly "who is not reported" (AR-04-1, recorded) |
| SESSION-05 | 04-03, 04-04, 04-05, 04-09 | `@` mentions, `/` client-local commands, queue while running with author | ✗ PARTIAL | Composer, popup, drafts, sends and the queue-while-active path verified; the CR-03 send_pending path can strand a queued message (gap 2) |
| SESSION-08 | 04-06, 04-07 | Context + bottom panels resizable, collapsible, persisted per class | ✗ PARTIAL | Read, drag and collapse verified per class; the clamp guard is not a drag gate (gap 3); the editor 230 default deferred to Phase 8 |
| SESSION-09 | 04-02, 04-05, 04-08, 04-09 | Frame test over empty/mid-stream/permission states, both themes, phone width | ✗ PARTIAL | Harness, matrix and chrome assertions verified; the 44 px phone floor is incomplete (gap 4) |

No orphaned requirement IDs: REQUIREMENTS.md maps exactly SESSION-04/05/08/09 to Phase 4 and all four are claimed by plans. All four remain `Pending` in REQUIREMENTS.md, consistent with this verdict.

### Anti-Patterns Found

No `TBD`/`FIXME`/`XXX`/`TODO`/`PLACEHOLDER` markers in any modified file. The review's three criticals were re-checked independently:

| Finding | Severity | Status | Impact |
| ------- | -------- | ------ | ------ |
| CR-01 `classify` consumed the frame's Enter globally | critical | ✓ FIXED | `owns_the_keyboard` gates on `has_focus(composer_id)`; `enter_belongs_to_another_field_while_it_has_the_focus` pins it. No test drives the palette's Enter on the Session route (the review's suggested test), but the gate is structurally sound |
| CR-02 settled list unbounded without a checkpoint | critical | ✓ FIXED (bounded) | `MAX_SETTLED_PERMISSIONS` caps it; `the_settled_list_stays_bounded_without_a_checkpoint`. The open-prompt list still has no turn-boundary reconciliation (stale prompts stay answerable) — warning, not a must-have |
| CR-03 queued during an in-flight post is flushed into that turn | critical | ✗ NOT FIXED for its repro | gap 2 |
| WR-01 send in flight on a session switch is dropped | warning | OPEN | Message loss on switch; the error arm also drops a queued message when the selection changed |
| WR-02 clamp write-back / per-frame blob flush | warning | OPEN | gap 3 |
| WR-03 phone floor misses tabs | warning | OPEN | gap 4 |
| WR-04 pill band clipped | warning | OPEN | Part of gap 4 |
| WR-05 answered prompt vanishes | warning | OPEN | gap 1 |
| WR-06 a failed permission POST leaves the card "answered" with no buttons | warning | OPEN | No retry path; the error arm only toasts. Should be fixed with gap 1 |
| WR-07 `composers` survives logout/login | warning | OPEN | Residual in-memory drafts and queued text on a shared device; contradicts the "nothing persisted" hygiene claim |
| WR-08 no repaint for the queue deadline | warning | OPEN | A flush that starts no turn can wait for the 5 s deadline only after the next input event |
| WR-09 `FocusRequest` not session-scoped; token check is trivial | warning | OPEN | `debug_assert!(token <= focus_token)` can never fail; the doc promises a guarantee it does not implement |
| WR-10 terminal height per class vs panel salt per role | warning | OPEN | 230 unreachable; deferred to Phase 8 (see Deferred Items) |
| IN-01…IN-07 | info | OPEN | IN-01 (gallery's two `session: None` composers share an id), IN-02 (dead `streaming` param), IN-03 (stale `#[allow(dead_code)]` hides real dead code — including WR-10), IN-04 (unread `phone.*`/`compact.right`), IN-05 (unconstructed `FocusTarget::SessionMention`), IN-06 (write-only `at_bottom`), IN-07 (one-shot `seed_open_flags`) |

### Human Verification Required

These are the manual-only items from `04-VALIDATION.md`; they can only be judged after the four gaps are closed, and none of them is the sole proof of a requirement.

1. **Panel drag feel and per-class reopen**
   **Test:** Drag both handles to their limits at 1440 and 900; quit and reopen at each class.
   **Expected:** The cursor changes, the split tracks the pointer, and each class reopens at its own size (168 is the terminal's first-run height).
   **Why human:** "Does the handle grab where a hand expects" is judgement; the automated half only proves the write-back.

2. **`@` mention popup placement while typing a long line**
   **Test:** Type a long mention at 390 px and at 1440.
   **Expected:** The list anchors under the caret and does not cover the caret or leave the screen.
   **Why human:** Anchoring under a wrapped caret is visual.

3. **Phone thumb reachability on the real tabs**
   **Test:** Walk the session at 390×844 through Files, Diff, jj, Terminal and Editor as well as Chat and Sessions.
   **Expected:** Every control is at least 44 px and reachable; nothing sits over the composer.
   **Why human:** The automated walk proves geometry only on the tabs it visits (gap 4), and reachability is a thumb judgement.

4. **Browser pass**
   **Test:** Serve the wasm build; answer a permission, send, queue two messages, drag a panel.
   **Expected:** Same behaviour as desktop, including the settled permission card (after gap 1 is fixed).
   **Why human:** The roadmap acceptance requires desktop **and** browser for every screen phase.

5. **IME composition on a real platform**
   **Test:** Type with a CJK IME, press Enter mid-composition, then Shift+Enter.
   **Expected:** Enter commits the candidate and does not send; Shift+Enter still newlines.
   **Why human:** The harness cannot emit `ImeEvent`s.

6. **A permission answered on another device**
   **Test:** Answer from a second client; watch this one.
   **Expected:** The card settles with the decision and "who is not reported", and no button is left.
   **Why human:** Needs two clients and a real broker (this is the path that works today).

7. **`mbx deny check`**
   **Test:** Run it in an environment with `cargo-deny` installed.
   **Expected:** Pass; no dependency changed this phase.
   **Why human:** The tool is absent here.

### Gaps Summary

The phase's foundation is real: the harness gained the four capabilities every later assertion needed, the composer owns its key decision with an exact modifier test and a focus gate, the `@`/`/` popup is one egui popup over the client's own candidate sets, drafts are per session, focus is a one-shot request, panel geometry is per device class and reopens from `Persisted`, and the seven-state matrix at both sizes and themes is genuine. The review's CR-01 and CR-02 fixes are sound.

Four must-have truths fail:

1. **SESSION-04 / SC1 — the answered card vanishes.** The POST-success arm deletes the prompt before the event stream can settle it, and the optimistic answer is pruned in the same pass. A prompt answered by this client only ever settles if it was answered by another editor or replayed from a cold log. This is the phase's headline interaction and it does not work as specified.
2. **CR-03 is not fixed for its own repro.** The grace deadline is armed only when a draft send already leaves a non-empty queue; a message queued by the `send_pending` branch is flushed into the turn the resolved post started, exactly the T-04-31 stranding the phase exists to remove.
3. **The panel write-back is not drag-gated.** Any pointer press persists a clamped observation, so a narrow window can silently shrink the saved layout; the decision record repeats the false claim.
4. **The phone touch floor is incomplete.** The walk visits 2 of 7 session tabs; Files/Diff/jj mount 21 px rows and five `.small_button`s, and the executor pill's 44 px node hides a clipped ~32 px band. SC5's "every hit target" is not met.

The remaining open review warnings (WR-01, 04, 06, 07, 08, 09, 10 and the seven infos) are recorded but none beyond the four above falsifies a must-have; WR-06 should be closed alongside gap 1 because a failed POST otherwise leaves a dead "answered" card with no retry.

---

_Verified: 2026-11-18T22:02:20Z_
_Verifier: the agent (gsd-verifier)_
