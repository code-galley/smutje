---
phase: 04-session-interaction-and-shell
plan: 05
subsystem: ui
tags: [egui, focus, keyboard-shortcuts, accesskit, source-scan, frame-tests]

# Dependency graph
requires:
  - phase: 04-session-interaction-and-shell
    provides: "the composer widget, `classify`, the salted composer/transcript ids, the frame harness and the discipline scan module from plans 01-04"
provides:
  - "`FocusTarget`/`FocusRequest` plus `request_focus`/`take_focus`: screen-scoped, one-shot keyboard focus"
  - "a `focus` prop on `ui::composer::Composer` so the widget takes focus on its own response"
  - "the global Cmd/Ctrl+Enter arm deleted; `handle_shortcuts` owns no submit key"
  - "`ui::discipline` scans that keep the retired focus bool and the global Enter path from returning"
  - "`fixtures::long_transcript()` and `two_session_apps()`/`two_session_apps_from()`"
  - "a two-mounted-screens test proving focus, scroll and drafts do not collide"
affects: [05-focus-mode, session-view, agent-chat]

# Actuals (#2632) — same estimateTokens scale as the plan's estimate (chars/4).
actuals:
  tokens: 8375      # git diff PLAN_HEAD_BEFORE..HEAD = 33,499 chars / 4
  tasks: 3
  commits: 3

tech-stack:
  added: []
  patterns:
    - "one-shot request/consume: state records `FocusRequest { target, token }`, the owning screen consumes and clears it"
    - "source scans as regression fences for deleted identifiers, with the needle built from `concat!` fragments"

key-files:
  created: []
  modified:
    - bins/client/src/app.rs
    - bins/client/src/ui/composer.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/ui_terminal.rs
    - bins/client/src/ui_editor.rs
    - bins/client/src/ui_main.rs
    - bins/client/src/ui/mod.rs
    - bins/client/src/ui/fixtures.rs
    - bins/client/src/ui/screen_tests.rs

key-decisions:
  - "`SessionMention` is declared but not yet produced; it names the second focus target so Phase 5's chat composer adds a sibling instead of reusing the session one"
  - "`handle_shortcuts`'s palette shortcut was narrowed from `consume_shortcut(COMMAND, K)` to `consume_key(COMMAND, K)` so the new scan can forbid the logical-match form outright"
  - "the two-screen scroll test asserts B's offset is *unchanged* rather than zero: B starts pinned to the bottom (`stick_to_bottom`), so zero was never its resting value"
  - "the source scan is named `no_retired_focus_bool_left`, not the retired identifier itself, because the module lives inside the tree it walks and its own name would fail the self-match gate"

patterns-established:
  - "One-shot focus: `request_focus(target)` stores a typed request; `take_focus(target)` consumes it and clears the slot, so a screen that draws twice cannot pull it twice"
  - "Deleted-identifier fences: a scan walks `src/`, counts the needle built with `concat!`, and first asserts its own source carries zero whole needles"

requirements-completed: [SESSION-05, SESSION-09]

# Coverage metadata (#1602)
coverage:
  - id: D1
    description: "Focus is a typed one-shot request scoped to a target; every former writer asks for `SessionComposer` and the reader consumes it once"
    requirement: SESSION-05
    verification:
      - kind: unit
        ref: "bins/client/src/ui/mod.rs#ui::discipline::no_retired_focus_bool_left"
        status: pass
      - kind: integration
        ref: "bins/client/src/ui/screen_tests.rs#ui::screen_tests::two_mounted_session_views_keep_focus_and_scroll_apart"
        status: pass
    human_judgment: false
  - id: D2
    description: "Cmd/Ctrl+Enter submits only from the composer; the app-level shortcut is gone, and a scan keeps it gone"
    requirement: SESSION-05
    verification:
      - kind: unit
        ref: "bins/client/src/ui/composer.rs#ui::composer::tests::command_enter_submits_from_the_composer"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/mod.rs#ui::discipline::no_enter_shortcut_in_handle_shortcuts"
        status: pass
    human_judgment: false
  - id: D3
    description: "Two mounted session views take focus, scroll and drafts independently, proved across instances"
    requirement: SESSION-09
    verification:
      - kind: integration
        ref: "bins/client/src/ui/screen_tests.rs#ui::screen_tests::two_mounted_session_views_keep_focus_and_scroll_apart"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/fixtures.rs#ui::fixtures::tests::the_long_transcript_overflows_a_tall_viewport"
        status: pass
    human_judgment: false

duration: 8 min
completed: 2026-11-18
status: complete
commits: 3
plan_head_before: c2ccbca1bfa8b90774fe8600a2e956eabf68a478
plan_head_after: 8c1dafc65829fd382ea90b51533f8dee673b1ab6
---

# Phase 4 Plan 5: Focus and submit are screen-scoped, and two session views are proved independent

**`FocusRequest { target, token }` replaces the composer focus bool, the global Cmd/Ctrl+Enter arm is deleted, and a two-mounted-screens test proves focus, scroll and drafts do not collide.**

## Performance

- **Duration:** 8 min
- **Started:** 2026-11-18T20:57:02Z
- **Completed:** 2026-11-18T21:05:27Z
- **Tasks:** 3
- **Files modified:** 9

## Accomplishments

- `FocusTarget`/`FocusRequest` with `request_focus`/`take_focus`: focus is a typed, one-shot request a single screen consumes, so two mounted session views can no longer fight over one bool.
- All seven former `focus_composer` sites repointed — init, the draft-send refocus in `post_message`, the terminal's "send output", the editor's "send selection", the palette's `FocusInput`, the session Focus button, and the post-send refocus in `poll_session`; the last one is why "send, then type again" still works.
- `handle_shortcuts` no longer consumes Cmd/Ctrl+Enter; `ui::composer::classify` is the only submit path, so Cmd+Enter can no longer send while the user types in the editor.
- Two source scans added to `ui::discipline`, both with the `concat!` self-match gate: the retired focus bool, and `Key::Enter`/the shortcut-consuming call inside `handle_shortcuts`.
- `fixtures::long_transcript()` (24 extra turns) and `two_session_apps_from()`, plus the cross-instance test that asserts A's composer holds focus (by shipped `composer_id`, not the shared "Message" label), that the wheel moves only A's transcript, and that each view paints its own draft.

## Task Commits

Each task was committed atomically:

1. **Task 1: `FocusRequest { target, token }` replaces the bool, everywhere** — `2c9148d` (feat)
2. **Task 2: the global Cmd/Ctrl+Enter arm is deleted** — `1d25a23` (feat)
3. **Task 3: two mounted session views are provably independent** — `8c1dafc` (test)

**Plan metadata:** `docs(04-05)` — see the completion commit.

## Files Created/Modified

- `bins/client/src/app.rs` — `FocusTarget`, `FocusRequest`, `focus`/`focus_token` fields, `request_focus`/`take_focus`, draft-send refocus, and the deleted global Enter arm plus its `send_requested` flag.
- `bins/client/src/ui/composer.rs` — the `focus` prop and its `request_focus()` call on the field's own response; `command_enter_submits_from_the_composer`.
- `bins/client/src/ui_session.rs` — `take_focus(FocusTarget::SessionComposer)` before the widget, `.focus(focus)`, the Focus button and the `poll_session` success arm repointed, the `send_requested` drain removed.
- `bins/client/src/ui_terminal.rs` — "send output to the agent" requests focus instead of setting a bool.
- `bins/client/src/ui_editor.rs` — "send selection" does the same.
- `bins/client/src/ui_main.rs` — the palette's `FocusInput` requests focus after switching the mobile tab.
- `bins/client/src/ui/mod.rs` — `no_retired_focus_bool_left` and `no_enter_shortcut_in_handle_shortcuts`.
- `bins/client/src/ui/fixtures.rs` — `long_transcript()`, `two_session_apps()`, `two_session_apps_from()`, and two fixture guards.
- `bins/client/src/ui/screen_tests.rs` — `two_mounted_session_views_keep_focus_and_scroll_apart`.

## Decisions Made

- **`SessionMention` is declared but unused.** It names the second target the enum exists to distinguish; the plan asked for it so Phase 5's chat composer adds a sibling rather than reusing the session variant. Marked `#[allow(dead_code, reason = …)]` with that reason.
- **The token is asserted, not compared.** `take_focus` clears the slot (that is what makes the request one-shot) and `debug_assert!`s `request.token <= self.focus_token` so the token's contract is visible and the field is genuinely read in every build.
- **The two-screen scroll assertion is "unchanged", not "zero".** `ScrollArea::stick_to_bottom(true)` pins a fresh view to the bottom, so B's resting offset is its `max_offset`, never `0.0`. The test records both offsets before the wheel and asserts A's changed while B's did not — the same claim, stated against the value the widget actually holds.
- **The scan is named for what it forbids, not with the forbidden identifier.** `no_focus_composer_left` would have carried the needle whole in its own name and tripped the self-match gate this module depends on.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The palette's Cmd+K had to stop using `consume_shortcut`**
- **Found during:** Task 2 (the scan for `consume_shortcut` in `handle_shortcuts`)
- **Issue:** `handle_shortcuts` legitimately used `consume_shortcut(&KeyboardShortcut::new(COMMAND, K))` for the command palette. The plan's new scan forbids that call in this function, so as written the scan could never pass on a correct tree.
- **Fix:** Narrowed the palette arm to `consume_key(Modifiers::COMMAND, Key::K)` — the same logical match on the same key, now naming both — and dropped the then-unused `KeyboardShortcut` import. The Enter arm was deleted outright, not narrowed, exactly as the plan required.
- **Files modified:** `bins/client/src/app.rs`
- **Verification:** `mbx test -p smutje-client ui::discipline::` — 9 passed, including both new scans; the existing palette tests and the full client suite (292 passed) still pass.
- **Committed in:** `1d25a23` (Task 2 commit)

**2. [Rule 1 - Bug] The scan's own name would have failed its own self-match gate**
- **Found during:** Task 1 (writing `no_focus_composer_left`)
- **Issue:** The `ui::discipline` invariant is that `ui/mod.rs` carries zero whole needles, because the module lives inside the tree it walks. A test named `no_focus_composer_left` puts the needle in its own source, so the scan could never pass on a compliant tree. The same trap caught a doc comment that spelled `consume_shortcut` in Task 2.
- **Fix:** Renamed to `no_retired_focus_bool_left` and reworded the Task 2 doc comment to describe "the shortcut-consuming call" without writing the identifier; both deviations are documented on the scans themselves.
- **Files modified:** `bins/client/src/ui/mod.rs`
- **Verification:** `mbx test -p smutje-client ui::discipline::` — 9 passed.
- **Committed in:** `2c9148d` / `1d25a23`

---

**Total deviations:** 1 auto-fixed (1 blocking), 1 auto-fixed bug.
**Impact on plan:** No scope creep. The palette shortcut keeps its exact behaviour; the scans remain passable on a compliant tree, which is the property they exist to protect.

## Issues Encountered

- The plan's line references (`app.rs:97`, `ui_session.rs:439-442`) predate plan 04's edits: the bool was already write-only when this plan started. `take_focus` therefore also restores the reader the plan assumed, which the Focus button and `poll_session` refocus now feed.
- The wasm32 client build emits one pre-existing `dead_code` warning (`api.rs::patch_json`, unreachable on wasm). It is not caused by this plan and is out of scope; the build still exits zero.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Phase 5 can mount the same composer twice: focus, scroll and drafts are per-instance and the ids are salted by session.
- `FocusTarget::SessionMention` and `FocusTarget::SessionComposer` give the chat surface a place to add its own variant rather than reusing the session one.
- No blockers.

---
*Phase: 04-session-interaction-and-shell*
*Completed: 2026-11-18*

## Self-Check: PASSED

- All three task commits are ancestors of HEAD: `2c9148d`, `1d25a23`, `8c1dafc`.
- Every file named under `key-files.modified` exists on disk.
- `focus_composer` appears nowhere under `bins/client/src`, confirmed by `grep` and by `ui::discipline::no_retired_focus_bool_left`.
- Plan verification: `mbx test -p smutje-client ui::discipline::` 9 passed; `ui::composer::` 17 passed; `ui::screen_tests::` 12 passed, 1 ignored; `mbx build -p smutje-client --target wasm32-unknown-unknown` exits zero.
- Workspace gates: `mbx fmt --all` (clean), `mbx clippy --workspace --all-targets -- -D warnings` and `mbx test --workspace` both pass.
