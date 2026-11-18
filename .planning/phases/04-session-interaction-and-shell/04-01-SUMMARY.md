---
phase: 04-session-interaction-and-shell
plan: 01
subsystem: ui
tags: [egui, permissions, reducer, session-screen, frame-tests, accesskit]

# Dependency graph
requires:
  - phase: 03-session-transcript
    provides: chat_stream items, the AccessKit frame harness, and the named state fixtures
provides:
  - "SessionState.resolved + ResolvedPermission — the client retains an answered prompt for the turn"
  - "ui::permission_prompt driven by PermissionDecision, with a tool chip and an honest (None, Some) status line"
  - "ui::text::permission_decision_label — the phase's single label table"
  - "ClientApp.permission_answers — the optimistic answer shown between the click and the event"
  - "fixtures::permission_resolved and the click-then-settle frame test"
affects: [04-02, 04-05, 04-09]

# Actuals (#2632) — same estimateTokens scale as the plan's `estimate` (chars/4 over the diff).
actuals:
  tokens: 12176
  tasks: 3
  commits: 4

tech-stack:
  added: []
  patterns:
    - "A ui/ component takes protocol types as props, so its button set cannot drift from what the server asked"
    - "Provisional client state is volatile and explicitly outranked by the event that supersedes it"

key-files:
  created: []
  modified:
    - bins/client/src/reducer.rs
    - bins/client/src/ui/permission_prompt.rs
    - bins/client/src/ui/text.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/app.rs
    - bins/client/src/ui/fixtures.rs
    - bins/client/src/ui/screen_tests.rs
    - bins/client/src/ui/gallery.rs
    - docs/decisions.md

key-decisions:
  - "The settled record keeps the whole prompt: criterion 1 is about the resolved prompt, and a toast would lose the screen"
  - "SessionState.resolved is cleared in the SyncCheckpoint arm so a replayed long session cannot pin settled cards above the composer"
  - "The decider is printed only when the event carries a name; today's server sends none, so (None, Some) reads 'who is not reported'"
  - "The button set is PermissionPrompt.choices; compact keeps the first allow and the first deny from that list"
  - "ClientApp.permission_answers is in-memory only and the PermissionResolved event always wins"

patterns-established:
  - "Protocol-typed props in ui/: PermissionPrompt speaks PermissionDecision, not a private enum"
  - "Optimistic UI is a map pruned to the open prompts, never a second source of truth"

requirements-completed: [SESSION-04]

coverage:
  - id: D1
    description: "An answered prompt settles into a card that names the decision, and the decider only when the event carries one"
    requirement: SESSION-04
    verification:
      - kind: unit
        ref: "bins/client/src/reducer.rs#a_resolved_prompt_moves_from_open_to_settled"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/permission_prompt.rs#a_settled_prompt_with_no_named_decider_does_not_say_waiting"
        status: pass
    human_judgment: false
  - id: D2
    description: "A click records the decision locally, posts it, and the frame then shows the settled card with no permission button left"
    requirement: SESSION-04
    verification:
      - kind: e2e
        ref: "bins/client/src/ui/screen_tests.rs#the_permission_answer_settles_the_card"
        status: pass
    human_judgment: false
  - id: D3
    description: "The offered buttons are exactly the server's PermissionPrompt.choices"
    requirement: SESSION-04
    verification:
      - kind: unit
        ref: "bins/client/src/ui/permission_prompt.rs#a_prompt_offers_exactly_the_choices_it_is_given"
        status: pass
    human_judgment: false
  - id: D4
    description: "The settled list is bounded by the turn: Asked → Resolved → Checkpoint ends with no open prompt and no settled card"
    requirement: SESSION-04
    verification:
      - kind: unit
        ref: "bins/client/src/reducer.rs#a_settled_prompt_is_forgotten_when_the_turn_ends"
        status: pass
    human_judgment: false
  - id: D5
    description: "Visual legibility of the settled card at both themes and sizes, and a permission answered on another device"
    requirement: SESSION-04
    verification: []
    human_judgment: true
    rationale: "The frame harness proves painted text and geometry, not composition legibility; a second device needs two clients and a real broker (04-VALIDATION.md manual rows)."

duration: 7min
completed: 2026-11-18
plan_head_before: eb8914a01ce596c0ac8cdbf082847a4254a38d05
plan_head_after: a9ca79647603061e6983a7d13dc7126c60248095
status: complete
---

# Phase 4 Plan 1: Inline permission answers Summary

**A clicked permission prompt settles in place into a card that names the decision, prints the decider only when the event carries one, and offers exactly the buttons the server asked for**

## Performance

- **Duration:** 7 min (started 2026-11-18T14:56:59Z, completed 2026-11-18T15:03:39Z)
- **Tasks:** 3
- **Files modified:** 9 (8 Rust sources + `docs/decisions.md`)
- **Commits:** 4 measured (`git rev-list --count eb8914a..HEAD` at SUMMARY write)

## Accomplishments

- `SessionState` now retains an answered prompt: `ResolvedPermission { prompt, decision, decided_by }` and `resolved: Vec<…>`, populated by the `PermissionResolved` arm only for a prompt that was open, and cleared in the `SyncCheckpoint` arm so a replayed long session cannot pin cards above the composer.
- `ui::permission_prompt` speaks the protocol's `PermissionDecision`, takes its button set from `PermissionPrompt.choices`, paints the asking tool as a chip, and its `status_line` has the missing `(None, Some(decision))` arm — the exact state today's server produces — so a decided prompt no longer claims to be waiting.
- `ui::text::permission_decision_label` is the phase's one label table; `ui_session.rs`'s duplicate `permission_label` table is deleted.
- The session screen renders open prompts and settled prompts through the one component, and shows the local answer immediately after a click (`ClientApp.permission_answers`, volatile and pruned to the open prompts) while `PermissionResolved` remains the authority.
- `fixtures::permission_resolved()` carries both settled shapes (a named decider and an absent one), and `the_permission_answer_settles_the_card` clicks a real "Allow once" button, proves both the post and the local record, then asserts the settled frame has no permission button left.

## Task Commits

Each task was committed atomically:

1. **Task 1: Retain the decision — `ResolvedPermission`, the fold, the checkpoint clear** — `441b41e` (feat)
2. **Task 2: The component speaks `PermissionDecision`, and stops saying "waiting"** — `2b6eede` (feat)
3. **Task 3: The screen's two chrome slots, the optimistic answer, the fixture and the frame test** — `4a80553` (feat)

**Plan metadata:** `a9ca796` (docs: decisions entry), plus the SUMMARY commit this file lands in.

## Files Created/Modified

- `bins/client/src/reducer.rs` — `ResolvedPermission`, `SessionState.resolved`, the two fold arms, the checkpoint clear, and four tests (the move, the clear, a resolution with no ask, a named decider).
- `bins/client/src/ui/permission_prompt.rs` — `PermissionPrompt` on `PermissionDecision`: `choices`, `tool`, `answered(Option<&str>, …)`, the four-arm `status_line`, and five tests.
- `bins/client/src/ui/text.rs` — `permission_decision_label` plus the six-label distinctness test.
- `bins/client/src/ui_session.rs` — `permissions_ui` renders open + settled cards through the component; `permission_label` deleted; the optimistic map pruned in `poll_session`.
- `bins/client/src/app.rs` — `permission_answers`, initialised in `from_persisted`, cleared in `close_session`, written in `answer_permission`.
- `bins/client/src/ui/fixtures.rs` — `permission_resolved()` and its guard test; the fixture joins the authed list.
- `bins/client/src/ui/screen_tests.rs` — `the_permission_answer_settles_the_card` (before / click / after, plus the two-shape fixture).
- `bins/client/src/ui/gallery.rs` — a three-choice prompt with a tool chip, and the compact answered variant on `DenyOnce`.
- `docs/decisions.md` — the SESSION-04 record (bounds, honesty rule, volatile answer, server choices).

## Decisions Made

- The settled record keeps the whole prompt. Criterion 1 is about the *resolved prompt* showing who decided, and a toast would satisfy the letter while losing the screen.
- `resolved` is bounded by the turn (`SyncCheckpoint` clears it). The replay order `… Asked, Resolved, …, SyncCheckpoint` means at most the current turn's answers survive.
- The decider is printed only when the event carries a name. The server drops the `AuthContext` before `broker.resolve`, so `decided_by` is always `None` today; `(None, Some)` says "who is not reported" rather than fabricating a "you".
- The offered buttons are `PermissionPrompt.choices`; the desktop fallback is today's four, and compact keeps the first allow and first deny *from the provided list*, so "Deny for this session" is expressible and "Always for project" is not invented.
- The optimistic answer is in-memory only and never persisted: another editor may have answered first (`any_editor: true`), and the event always wins.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Recorded the phase decision in `docs/decisions.md`**
- **Found during:** Task 1 review (the plan's task text and `04-RESEARCH.md` Fact 4 both say the choice must be recorded)
- **Issue:** `AGENTS.md` requires every non-obvious decision to be recorded in `docs/decisions.md`, and the research explicitly asks for the `resolved`-list bound to be written down. The plan's `files_modified` did not list the file.
- **Fix:** Appended a dated SESSION-04 entry (record keeps the prompt; cleared at the checkpoint; honest absent decider; volatile optimistic answer; server-owned button set).
- **Files modified:** `docs/decisions.md`
- **Verification:** documentation only; the phase's fmt/clippy/test/wasm gates are unaffected
- **Committed in:** `a9ca796`

**2. [Rule 3 - Blocking] Suppressed `dead_code` on `ResolvedPermission` for exactly one task**
- **Found during:** Task 1 (`mbx clippy -p smutje-client --all-targets -- -D warnings` failed on three unread fields)
- **Issue:** The record is read by `ui_session.rs`, which is Task 3's file; Task 1 alone cannot compile under `-D warnings` without a suppression.
- **Fix:** Added `#[cfg_attr(not(test), allow(dead_code, reason = "the session screen reads every field; this task only lands the fold"))]`, then **removed it in Task 3** once the screen read the fields.
- **Files modified:** `bins/client/src/reducer.rs`
- **Verification:** the workspace clippy gate passes with no suppression in the final tree
- **Committed in:** `441b41e` (added) and `4a80553` (removed)

---

**Total deviations:** 2 auto-fixed (1 missing critical, 1 blocking)
**Impact on plan:** Both are record-keeping/compile-gate necessities. No behaviour outside the plan's scope, no new dependency, and no server or protocol change.

## Issues Encountered

- None. The only surprise worth naming is a deliberate test construction: `the_permission_answer_settles_the_card` folds `SessionUpdated { status: Active }` alongside `PermissionResolved`, because that is what the server does and without it the pre-existing "waiting for a permission answer that is not in this stream" banner would paint over a settled card. The banner rule itself was left untouched.

## Authentication Gates

None.

## User Setup Required

None — no external service configuration required.

## Known Stubs

None. The component's desktop fallback (`DEFAULT_CHOICES`) is not a stub: it is the set the session screen shipped before the component took the server's list, and the gallery is its only caller without a prompt in hand. The session screen always passes `.choices(&prompt.choices)`.

## Threat Flags

None — no new network endpoint, auth path, file-access pattern or schema change. The threat register's T-04-01/02/03 mitigations are the status-line arm, the checkpoint clear and the server-owned choice list, each with its test.

## Next Phase Readiness

- The two mechanisms later Phase-4 plans build on are proven: `SessionState` owns answered state (so a reloaded log replays it answered) and `ui/` components speak protocol types (so a button set cannot drift from the server's ask).
- 04-02 can rely on `ui::text::permission_decision_label` as the single label table; 04-05/04-09 should reuse the "volatile map pruned to the source of truth" pattern for focus and queue state rather than inventing a second authority.
- Verification evidence: `reducer::` 21 passed, `ui::permission_prompt::` 5 passed, `ui::screen_tests::` 10 passed + 1 ignored (the count reporter), `ui::fixtures::` 8 passed; `mbx test -p smutje-client` 248 passed; `mbx test --workspace` all green; `mbx clippy --workspace --all-targets -- -D warnings` clean; `mbx build -p smutje-client --target wasm32-unknown-unknown` succeeds (one pre-existing `dead_code` warning on `Api::patch_json`, untouched by this plan).

## Self-Check: PASSED

- Files: all nine modified paths exist on disk (`reducer.rs`, `ui/permission_prompt.rs`, `ui/text.rs`, `ui_session.rs`, `app.rs`, `ui/fixtures.rs`, `ui/screen_tests.rs`, `ui/gallery.rs`, `docs/decisions.md`).
- Commits: `441b41e`, `2b6eede`, `4a80553`, `a9ca796` are ancestors of HEAD.
- Task acceptance criteria re-run: reducer vector ownership and the checkpoint clear pass; all four `status_line` arms pass; the two-choice `.choices` test passes; `permission_label` is gone (`grep` finds only `ui/text.rs`'s table).
- Plan-level `<verification>` re-run: the four filtered suites are green in the counts above.

---
*Phase: 04-session-interaction-and-shell*
*Completed: 2026-11-18*
