---
phase: 04-session-interaction-and-shell
plan: 04
subsystem: ui
tags: [egui, composer, queue, drafts, slash-commands, session]

requires:
  - phase: 04-03
    provides: "ui::composer's Submit/classify/composer_id/slash_of, the CompletionPopup wiring and ui_main::slash_kind"
  - phase: 04-02
    provides: "the frame harness (settle/click/type_text/press) this plan's screen test drives"
provides:
  - "state::SessionComposer { draft, queue, armed_at, awaiting_turn_until } and state::QueuedMessage"
  - "ClientApp.composers, save_composer/load_composer, submit_composer/post_message/queued_message"
  - "app::SendPlan/send_plan and app::FlushState/flush_ready — the send and flush decisions as pure functions"
  - "ClientApp.observe_session/flush_queue — the polling-path flush, one message per completed turn"
  - "ui::composer::queued_line and the slice-valued queued prop"
  - "fixtures::queued_message"
affects: [04-05, 04-08, 04-09]

actuals:
  tokens: 15391
  tasks: 3
  commits: 3
  plan_head_before: d4e701a4d205b1e65dc5880f0087a6071a562320
  plan_head_after: 7f9f066a3c3f6a37d868d11bfa60407d620c8c67

tech-stack:
  added: []
  patterns:
    - "A client-side queue whose send gate is the server's status alone (Active means busy, streaming does not)"
    - "A pure flush decision behind a struct, so eight booleans cannot be swapped positionally (and clippy's too_many_arguments stays quiet)"
    - "One message per completed turn: re-arm the checkpoint baseline and a bounded awaiting-turn deadline in the same step"
    - "std::mem::take the composer buffer to hand a widget &mut String while the app is still read for its props"

key-files:
  created:
    - .planning/phases/04-session-interaction-and-shell/deferred-items.md
  modified:
    - bins/client/src/state.rs
    - bins/client/src/app.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/ui/composer.rs
    - bins/client/src/ui/gallery.rs
    - bins/client/src/ui/fixtures.rs
    - bins/client/src/ui/screen_tests.rs
    - docs/decisions.md

key-decisions:
  - "send_plan queues on status == Active unconditionally: is_streaming() is false before the first token and in every inter-step gap, which is exactly where a POST is stranded"
  - "An unknown session sends; SessionState::status() defaults to Active, so a status read would queue a message nothing could flush"
  - "flush_ready triggers on checkpoints > armed_at with an Idle fallback, and is false while streaming or status != Idle even with a bumped checkpoint"
  - "flush_queue removes the front, posts it and re-arms armed_at plus a TURN_START_GRACE_SECS deadline in one step, so the second queued message cannot enter the turn the first started"
  - "The deadline is a liveness bound, not a model timing assumption: it expires so a POST that starts no turn (no model configured) cannot wedge the queue"
  - "Drafts live in ClientApp.composers and are never persisted; close_session saves and select_session restores, so clearing a known draft stays cleared"
  - "ui_session::composer_ui is the shared widget; the inline consume_key block, its ends_with('\\n') pop and its IME scan are deleted"
  - "A fully typed /name closes the completion popup, because otherwise its own Enter would accept the complete name forever and block the keyboard submit"
  - "send_requested and its arm stay until plan 05: app.rs::handle_shortcuts still sets it, but it now funnels into submit_composer"

patterns-established:
  - "Client-authored state that has no server counterpart lives in ClientApp keyed by SessionId, not in SessionState"
  - "The polling path is the queue's clock: observe the session, then flush, so a frame test can drive it without a timer"

requirements-completed: [SESSION-05]

coverage:
  - id: D1
    description: "Each session keeps its own draft: switching away and back restores what was typed there, and one session never sees another's text"
    requirement: SESSION-05
    verification:
      - kind: unit
        ref: "bins/client/src/app.rs#a_draft_survives_a_session_round_trip"
        status: pass
      - kind: unit
        ref: "bins/client/src/app.rs#a_cleared_draft_stays_empty"
        status: pass
    human_judgment: false
  - id: D2
    description: "A message written mid-turn is queued rather than posted, including between steps when nothing is streaming"
    requirement: SESSION-05
    verification:
      - kind: unit
        ref: "bins/client/src/app.rs#an_active_session_queues_between_steps"
        status: pass
      - kind: unit
        ref: "bins/client/src/app.rs#a_queued_message_is_not_posted"
        status: pass
      - kind: unit
        ref: "bins/client/src/app.rs#an_idle_session_does_not_queue"
        status: pass
      - kind: unit
        ref: "bins/client/src/app.rs#an_unknown_session_sends"
        status: pass
    human_judgment: false
  - id: D3
    description: "The queue flushes one message per completed turn, never into a live turn, and never twice"
    requirement: SESSION-05
    verification:
      - kind: unit
        ref: "bins/client/src/app.rs#the_flush_never_fires_into_a_live_turn_or_a_just_flushed_frame"
        status: pass
      - kind: unit
        ref: "bins/client/src/app.rs#the_front_of_the_queue_flushes_first"
        status: pass
      - kind: unit
        ref: "bins/client/src/app.rs#a_second_message_waits_for_the_next_turn"
        status: pass
      - kind: unit
        ref: "bins/client/src/app.rs#a_post_that_starts_no_turn_does_not_wedge_the_queue"
        status: pass
    human_judgment: false
  - id: D4
    description: "A failed queued send returns to the front of the queue instead of into the user's draft"
    requirement: SESSION-05
    verification:
      - kind: unit
        ref: "bins/client/src/app.rs#a_failed_queued_send_returns_to_the_front"
        status: pass
    human_judgment: false
  - id: D5
    description: "The session's composer is the shared widget: no key inspection, one implementation, and the panel salted by session"
    requirement: SESSION-05
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/screen_tests.rs#the_text_helpers_paint_before_and_after_their_move"
        status: pass
      - kind: other
        ref: "grep -n 'consume_key\\|Event::Key' bins/client/src/ui_session.rs → only the doc comment and the test's harness press"
        status: pass
      - kind: other
        ref: "grep -rn 'TextEdit::multiline' bins/client/src → ui_editor/ui_main forms plus ui/composer.rs only"
        status: pass
    human_judgment: false
  - id: D6
    description: "A queued message names its author and device in the message header's voice, and no such line paints when nothing is queued"
    requirement: SESSION-05
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/screen_tests.rs#the_queued_message_names_its_author"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/composer.rs#the_queued_line_names_its_author_and_device"
        status: pass
    human_judgment: false
  - id: D7
    description: "A submitted /name the client owns runs locally; an unknown one is posted as text"
    requirement: SESSION-05
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui_session.rs#a_known_slash_runs_and_an_unknown_one_is_posted"
        status: pass
    human_judgment: false
  - id: D8
    description: "The queue's flush is driven by the polling path rather than a timer"
    requirement: SESSION-05
    verification:
      - kind: unit
        ref: "bins/client/src/ui_session.rs + app::tests — every queue assertion is observable without an async runtime"
        status: pass
    human_judgment: false
  - id: D9
    description: "A queued message is legible when the agent is genuinely running (colour, placement above the field, no overlap at phone width) and the popup does not obstruct it"
    verification: []
    human_judgment: true
    rationale: "Visual legibility and the popup's z-order over a real queued line are eye checks; the frame test proves presence, not that the line reads well or is unobstructed at 390×844."

# Metrics
duration: 35min
completed: 2026-11-18
status: complete
---

# Phase 4 Plan 4: Per-session drafts and the client-side queue Summary

**A per-session composer draft and a client-side queue whose flush advances exactly one message per completed turn, with `ui::composer` as the session screen's only composer and `/name` running locally**

## Performance

- **Duration:** ~35 min (resumed an interrupted attempt whose uncommitted Task-1 work was already in the worktree)
- **Started:** 2026-11-18T20:20:00Z (approx.)
- **Completed:** 2026-11-18T20:55:00Z
- **Tasks:** 3
- **Files modified:** 7 source files (+ this summary, `docs/decisions.md`, `deferred-items.md`)

## Accomplishments

- `SessionComposer { draft, queue, armed_at, awaiting_turn_until }` and `QueuedMessage` in `state.rs`; `ClientApp.composers` keyed by session, saved on `close_session` and restored on `select_session`, so a draft survives a switch and never leaks across sessions.
- `send_plan` queues any **known** `Active` or `WaitingForPermission` session unconditionally — the pre-first-token and inter-step state that used to post and strand — and sends for an unknown session.
- `flush_ready` (behind `FlushState`) refuses a live or permission-waiting turn, triggers on a bumped checkpoint with an `Idle` fallback, and blocks the frame right after a flush; `flush_queue` posts the front, re-arms `armed_at` and a 5 s deadline, so a second message cannot enter the turn the first started and a POST that starts no turn cannot wedge the queue.
- `ui_session::composer_ui` is now the shared widget: the inline `consume_key`, the `ends_with('\n')` pop and the private IME scan are deleted; the composer panel and its field are salted by session.
- Queued lines paint one notice per entry through `ui::composer::queued_line`, naming author and device in the message header's voice, and they are absent when nothing is queued.
- A submitted `/settings` runs the Settings route; `/unknown-thing` falls through and is posted as text.
- `fixtures::queued_message` seeds a genuinely `Active`, streaming session with one queued message, guarded so the fixture cannot drift to idle.

## Task Commits

Each task was committed atomically:

1. **Task 1: The per-session draft and the client-side queue, as data plus two decisions** - `444a38f` (feat)
2. **Task 2: The session composer becomes the real widget, and `/` runs instead of posting** - `92aff5b` (feat)
3. **Task 3: The flush on the polling path, the queued fixture, and the frame evidence** - `7f9f066` (feat)

**Plan metadata:** `docs(04-04): complete drafts and queue plan` (this commit)

## Files Created/Modified

- `bins/client/src/state.rs` — `QueuedMessage`, `SessionComposer`, and the default/clone round-trip test.
- `bins/client/src/app.rs` — the `composers` map, `save_composer`/`load_composer`, `SendPlan`/`send_plan`, `FlushState`/`flush_ready`, `submit_composer`/`post_message`/`queued_message`, `observe_session`/`flush_queue`, and the queue's unit tests.
- `bins/client/src/ui_session.rs` — `poll_session` observes and flushes, requeues a failed queued send at the front, and `composer_ui` is the widget plus the status chip, keycap hint and Focus control; the slash dispatch and its frame test.
- `bins/client/src/ui/composer.rs` — the slice-valued `queued` prop, `queued_line`, the exact-name popup rule and its tests.
- `bins/client/src/ui/gallery.rs` — the queued sample goes through `queued_line`.
- `bins/client/src/ui/fixtures.rs` — `queued_message()` and its guard test.
- `bins/client/src/ui/screen_tests.rs` — `the_queued_message_names_its_author` (presence and absence).
- `docs/decisions.md` — the five decisions behind the queue.
- `.planning/phases/04-session-interaction-and-shell/deferred-items.md` — a pre-existing wasm-only dead-code warning in `api.rs`.

## Decisions Made

- `Active` alone means "a turn is running"; `is_streaming()` is not the gate because it is false in exactly the gaps where a POST strands.
- The flush keys on `SyncCheckpoint`, with an `Idle` fallback for a failed turn; one message per turn is enforced by re-arming `armed_at` **and** a bounded deadline.
- The deadline is a liveness bound (5 s), cleared by an observed `Active`/streaming or by expiry, and by a failed send.
- Drafts stay in memory only — persisting unpublished text was rejected.
- A fully typed `/name` closes the completion popup, because otherwise its own Enter re-accepts the complete name and the keyboard can never submit it.
- `send_requested` and its drain stay until plan 05, which deletes the global Cmd/Ctrl+Enter path; the arm already funnels into `submit_composer`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] A complete `/name` could not be submitted from the keyboard**
- **Found during:** Task 2 (the slash-dispatch frame test)
- **Issue:** After the popup accepted a command, the buffer held the complete name, which still matched the suggestion list, so the popup reopened on the next frame. Its own Enter consumed every subsequent press to "accept" the same name again; `action.send` never became true and `/settings` could only be sent with the mouse.
- **Fix:** `suggestions_for` no longer offers a command whose name exactly equals the typed word — there is nothing left to complete — so the popup stays closed and the next Enter submits.
- **Files modified:** `bins/client/src/ui/composer.rs`
- **Verification:** `ui_session::tests::a_known_slash_runs_and_an_unknown_one_is_posted` types `/settings`, presses Enter once and asserts the route and an empty buffer; the existing popup tests still pass.
- **Committed in:** `92aff5b` (Task 2)

**2. [Rule 3 - Blocking] `post_message` needed a `pub(crate)` author helper shared with the polling path**
- **Found during:** Task 3 (the failed-send requeue)
- **Issue:** `poll_session` lives in `ui_session.rs` and could not call a private `ClientApp::queued_message`, so the requeued message could not be rebuilt with the client's own author/device facts.
- **Fix:** widened the helper to `pub(crate)` and used it from both `submit_composer` and the error arm, so one place decides what a queued message says.
- **Files modified:** `bins/client/src/app.rs`, `bins/client/src/ui_session.rs`
- **Verification:** `mbx clippy --workspace --all-targets -- -D warnings`.
- **Committed in:** `7f9f066` (Task 3)

### Design notes (not deviations)

- `composer_ui` keeps the `MESSAGE` section label, the status chip line, the keycap hint and a Focus/sending row around the widget, as the plan requires; the widget paints its own `Message Smutje` label and `Send`, so the panel has both a section header and the field label. The old uppercase `SEND` button and the duplicate model label were dropped because the widget already paints those controls — two send buttons in one panel would be a defect.
- `send_requested` is kept, per the plan's conditional: `app.rs::handle_shortcuts` still sets it until plan 05. Its arm now calls `submit_composer`.

---

**Total deviations:** 2 auto-fixed (1 bug, 1 blocking)
**Impact on plan:** Both are confined to the composer's own files. No scope creep; no architectural change.

## Issues Encountered

- The plan's Task-1 work arrived uncommitted from an interrupted run. It compiled and its tests passed as found; it was reviewed against the plan, corrected where needed (the author helper, the removed `send_current_message` alias, formatting) and committed as Task 1.
- The wasm32 client build prints a pre-existing dead-code warning for `Api::patch_json` (used only by `cfg(not(wasm32))` methods). Out of scope; recorded in `deferred-items.md`.

## Authentication Gates

None.

## User Setup Required

None - no external service configuration required.

## Known Stubs

None.

## Threat Flags

None. The queue adds no network, auth, file-access or schema surface; its posts go through the existing `POST /messages` path.

## Next Phase Readiness

- Plan 05 can delete `send_requested` and the global Cmd/Ctrl+Enter arm, and replace `focus_composer` with the one-shot `FocusRequest`; both writers already funnel through `submit_composer` and the widget owns Enter.
- Plan 08's phone work can measure the composer's `TextInput` rect and the queued notice at 390×844; the line is one notice per entry, so a long queue is a layout question rather than a data one.
- The residual race named in the plan (a slower `active_sessions` removal than one poll) still needs the manual "queue across a real turn" check and plan 09's `docs/decisions.md` note; the decisions entry above records the ordering on this side.

## Self-Check: PASSED

- `bins/client/src/state.rs`, `bins/client/src/app.rs`, `bins/client/src/ui_session.rs`, `bins/client/src/ui/composer.rs`, `bins/client/src/ui/fixtures.rs`, `bins/client/src/ui/screen_tests.rs` all exist.
- `444a38f`, `92aff5b`, `7f9f066` are ancestors of HEAD.
- `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings`, `mbx test --workspace`, `mbx build -p smutje-client --target wasm32-unknown-unknown` and `mbx build -p smutje-protocol --target wasm32-unknown-unknown` all succeeded.

---

*Phase: 04-session-interaction-and-shell*
*Completed: 2026-11-18*
