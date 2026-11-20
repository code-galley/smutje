---
status: resolved
phase: 04-session-interaction-and-shell
source: [04-01-SUMMARY.md, 04-02-SUMMARY.md, 04-03-SUMMARY.md, 04-04-SUMMARY.md, 04-05-SUMMARY.md, 04-06-SUMMARY.md, 04-07-SUMMARY.md, 04-08-SUMMARY.md, 04-09-SUMMARY.md, 04-VERIFICATION.md, 04-VALIDATION.md]
started: 2026-11-20T00:00:00Z
updated: 2026-11-20T18:55:00Z
---

## Current Test
<!-- OVERWRITE each test - shows where we are -->

[session closed — both issues fixed and verified by test; not yet re-tested by hand]

Gaps 12 and 13 were closed by plans 04-10 … 04-13 and verified in
`04-VERIFICATION.md` (57/61 must-haves). The counts below record the session as it
was run, not the state after the fix. Test 9 (browser/wasm) remains blocked on a
build toolchain that is not installed — see the verification report.

## Tests

### 1. Answer a permission prompt inline
expected: Open "UAT session" from the SESSIONS list, answer Allow once on the waiting read card and then on the write card; each settles in place with the decision named, no button left, no "waiting" copy, decider "who is not reported", and neither vanishes.
result: pass
note: "Verified live. The verification report's gap 1 (answered card vanishes) did NOT reproduce: the PermissionResolved event is folded before the POST promise is polled, so the card moves to `resolved` and settles. ui_session.rs:118-121 still removes the prompt on POST success, but by then the prompt is already gone."

### 2. Queue a message while the agent runs
expected: Send a message, then while the permission card is still pending type a second message and press Enter; it is queued (not posted) with a line naming you and this device; after Allow once on both cards the turn ends and the queued message runs and is answered, nothing stranded.
result: pass

### 3. Composer keys and refocus after send
expected: Shift+Enter newlines without sending; Cmd/Ctrl+Enter sends and focus returns to the composer for the next character; Cmd/Ctrl+Enter in the editor does not send; plain Enter in the composer sends.
result: pass

### 4. `@` mention and `/` command popups
expected: "@" lists loaded paths and filters; Enter accepts in place with the sigil intact; "@zzz" says no loaded file matches; "/" lists client-local commands and /settings opens Settings without posting; an unknown /name is posted as text.
result: pass

### 5. Per-session drafts survive a switch
expected: A half-typed message in UAT session is restored verbatim after visiting Scratch; Scratch's own draft stays separate and never shows UAT's text.
result: pass

### 6. Panel drag and per-class reopen
expected: The splitter drags with a resize cursor; compact opens at its own size; returning to desktop restores the dragged width, and it survives a relaunch.
result: pass

### 7. Collapse/restore and honest bottom tabs
expected: The terminal opens ~168 px tall with only Terminal and Problems (no Debug); Problems reads "No diagnostics reported for open files." when empty; a collapsed context panel and hidden terminal both survive a relaunch.
result: pass

### 8. Phone pass at 390x844
expected: At phone width every control is at least 44 px and reachable across all seven tabs; nothing overlaps the composer; the composer sits above the tab strip and status bar; the pill is hittable across its band.
result: pass
note: "Passed by eye at 390x844. Not a measured pass: ui_context.rs still holds the 21 px file-tree row and five small_button uses with no touch_min_size, which is what 04-VERIFICATION gap 4 describes; the automated walk only covers Chat and Sessions. Recorded as the user saw it."

### 9. Browser (wasm) pass
expected: Serve the wasm build, sign in and open a session; a turn streams, a message queues, a permission is answered and a panel drags as on desktop, with no missing glyphs and no console errors.
result: blocked
blocked_by: release-build
reason: "The only web bundle in the tree (bins/client/dist) was built on 10 Nov, before phases 1-4, and neither trunk nor wasm-bindgen is installed to rebuild it. Testing the stale bundle would test the wrong code."

### 10. A permission answered on another device
expected: A prompt answered from a second client settles here with the decision named, no button left, decider "who is not reported", and the card does not vanish.
result: pass
note: "The card settled as described, and the event log shows decided_by null. But the log also shows both cards resolved 3.7 s and 0.6 s after the ask, i.e. answered from this client, not the second one; the helper's POST 404'd on a stale request id. So the settled rendering passed, while the cross-device half of this test remains unexercised."

### 11. IME composition on a real platform
expected: Enter mid-composition commits the candidate and does not send; Shift+Enter still newlines once the composition is finished.
result: pass

### 12. Open a conversation from the project screen
expected: On the "UAT demo" project screen, clicking Open on a conversation row opens that session's screen.
result: issue
reported: "the button does not react to my click"
severity: blocker

### 13. Send the first message to a new session
expected: In a brand-new session, typing a message and pressing Enter posts it and starts the turn; no queued line appears.
result: issue
reported: "it says queued from dev when i send the message"
severity: blocker

## Summary

total: 13
passed: 10
issues: 2
pending: 0
skipped: 0
blocked: 1

## Gaps

- truth: "Clicking Open on a conversation row opens that session"
  status: resolved
  reason: "User reported: the button does not react to my click. Reproduced: a synthetic click at the button's own AccessKit rect (1315,358 47x27) leaves the screen on Projects, while the sidebar row for the same session navigates. ui_main.rs:1056-1057 calls select_session but never router.go(Screen::Session); the sidebar path at 761-765 does both."
  severity: blocker
  test: 12
  introduced_by: "spec phase 6 (6af4d84, 2026-11-10) — pre-existing, not a phase 4 regression"
  artifacts:
    - path: "bins/client/src/ui_main.rs"
      issue: "lines 1049-1058: the CONVERSATIONS Open arm calls select_session only, with no route change"
  missing:
    - "Call self.router.go(Screen::Session) in the Open arm — and at the other three incomplete sites (session created ui_main.rs:1224, startup restore :1262, palette Open session :1627) — or make the route call the first statement of select_session, before its early return"
    - "Never place the route call after the already-selected early return: that leaves the reported repro broken"
    - "Add a harness test that clicks Open, asserts Screen::Session, then routes back to Projects with the session still selected and clicks Open again"
  root_cause: "select_session never writes the route: Screen is private to Router and Router::go is its only writer, yet the CONVERSATIONS Open arm calls select_session alone. select_session also early-returns when the session is already selected, which is the reported repro — the breadcrumb back to Projects keeps selected_session, so not one field changes. The sidebar arm is the only complete pair (select_session + router.go)."
  debug_session: .planning/debug/open-conversation-button-does-not-navigate.md

- truth: "The first message to a new session is sent, not queued"
  status: resolved
  reason: "User reported: it says queued from dev when i send the message. A new session is created with status Active (crates/storage/migrations/0001_init.sql:38 DEFAULT 'active'; the protocol defines Active as 'the agent may run and the session accepts messages'), but send_plan (app.rs:113-118) reads Active as 'a turn is alive' and returns Queue. flush_ready refuses a live turn, so nothing ever starts a turn, no checkpoint arrives, and the first message stays queued forever. Only a session that has already finished a turn (Idle) can be sent to."
  severity: blocker
  test: 13
  introduced_by: "phase 4 plan 04-04 (queue while the agent runs) — phase 3 sent the first message directly"
  artifacts:
    - path: "bins/client/src/app.rs"
      issue: "send_plan lines 113-118 conflate SessionStatus::Active with 'turn in flight'"
    - path: "crates/storage/migrations/0001_init.sql"
      issue: "line 38: sessions default to 'active', which the protocol documents as 'accepts messages'"
    - path: "bins/client/src/app.rs"
      issue: "flush_ready (FlushState) refuses Active, so a queued first message can never flush"
  missing:
    - "Write status = 'idle' explicitly in create_session and change the column default in a new migration"
    - "Reconcile at startup: reset server-executed sessions (executor_device_id IS NULL) from active/waiting_for_permission/migrating to idle, before active_sessions and the broker exist"
    - "Have maybe_start write Active (publishing SessionUpdated) synchronously when it accepts a turn, before spawning run_turn, closing the setup-latency window"
    - "Correct Active's protocol doc to 'a turn is in flight' and record the invariant (no protocol bump)"
    - "Flip bins/server/tests/api.rs:198 and crates/storage/tests/postgres.rs:121 to idle; add a turnless-POST-stays-idle test, an idle->active->idle event-log test, and a restart-reconciliation test"
  root_cause: "PgStore::create_session omits status, so a new session takes the schema default 'active' (migrations/0001_init.sql:38) — the only case where Active exists without a turn. Every reader takes Active as 'in flight': send_plan queues, flush_ready needs Idle, and the only writer of Idle is the end of a turn (crates/agent/src/run.rs:138-145). No turn can start, so the queue never flushes and the session never leaves Active. maybe_start also fails to mark acceptance, and nothing reconciles sessions left mid-flight by a restart."
  debug_session: .planning/debug/first-message-queued-forever.md

