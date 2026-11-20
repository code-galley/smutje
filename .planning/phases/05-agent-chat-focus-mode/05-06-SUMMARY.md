---
phase: 05-agent-chat-focus-mode
plan: 06
subsystem: ui
tags: [gate, decisions, acceptance-table, falsifiability, mbx, wasm32, escape]

# Dependency graph
requires:
  - phase: 05-agent-chat-focus-mode
    provides: "waves 1-4: the focus route, density, header figure, five-section sidebar, thinking rules, sidebar matrix and the phone pass, all green at 375 passed / 1 ignored"
  - phase: 04-session-interaction-and-shell
    provides: "04-VALIDATION.md's shape, the six-command gate and the serial --test-threads=1 rationale"
provides:
  - "05-VALIDATION.md — the six gate commands with exit status and counts, the five-criterion acceptance table naming existing tests, the manual-only list with the browser pass marked blocked, and an honest-limits section"
  - "nine docs/decisions.md entries dated 2026-11-21, each naming its code and its test"
  - "a non-vacuous Escape assertion in ui_agent_chat's entry test, proved by a sabotaged handler"
affects: [orchestrator independent verification, phase close]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "A gate record is a table of exit status and counts, never a summary sentence"
    - "An acceptance row names a test that fails when the claim is false; a test on the wrong route (Screen::Session) is excluded by name, not borrowed"
    - "A key claim is driven through the handler that owns the key: frame_ui does not call handle_shortcuts"

key-files:
  created:
    - .planning/phases/05-agent-chat-focus-mode/05-VALIDATION.md
    - .planning/phases/05-agent-chat-focus-mode/05-06-SUMMARY.md
  modified:
    - docs/decisions.md
    - bins/client/src/ui_agent_chat.rs

key-decisions:
  - "The Escape half of focus_mode_opens_from_the_session_header_and_escape_does_not_close_it was vacuous; it now calls app.handle_shortcuts(ui.ctx()) before frame_ui, and was proved live against a sabotaged handler"
  - "The nine entries carry 2026-11-21 (the local date of execution), not the plan's stale 2026-11-20"
  - "The Offline -> Idle tone is recorded inside entry 6 (the sheet's claims rule), because the plan's nine entry headings are a fixed budget and the tone is the same judgement: a dot is a live claim"
  - "CHAT-05 was not flipped and the phase was not marked complete; independent verification is the orchestrator's next step"

requirements-completed: []

# Metrics
duration: ~30min
completed: 2026-11-21
---

# Phase 5 Plan 06: The gate, the nine decisions and the acceptance table Summary

**Six `mbx` commands are green at 777 passed / 0 failed / 1 ignored across 54 targets (client 375/1 ignored), nine dated decisions each name the code and the test that make them true, and the five ROADMAP criteria are pinned to existing tests — with the phase's one vacuous Escape assertion made falsifiable and proved so against a sabotaged handler.**

## Performance

- **Duration:** ~30 min
- **Tasks:** 3/3 (3 commits)
- **Files modified:** 2, created: 2
- **Gate:** six commands, all exit 0

## Accomplishments

1. **The gate, run and recorded.** `mbx fmt --all`, `mbx clippy --workspace
   --all-targets -- -D warnings`, `mbx test --workspace -- --test-threads=1`
   (with `DOCKER_HOST` pointed at Rancher Desktop), both wasm32 builds and
   `mbx deny check`. The table in `05-VALIDATION.md` §3 carries exit status and
   counts per command, plus five focus-specific filter counts.

2. **The vacuous Escape test repaired (required beyond the plan's letter).**
   `frame_ui` never calls `handle_shortcuts` — its owner is `eframe::App::ui` —
   so the bare press asserted nothing. With `handle_shortcuts` temporarily
   sabotaged to leave the route, the old test still passed. The repaired test
   adds `app.handle_shortcuts(ui.ctx())` before `frame_ui` (the same prologue as
   `app.rs:1317` and 05-05's `the_phone_exit_is_the_breadcrumb_only`) and fails
   against the same sabotage with:

   ```text
   assertion `left == right` failed: 1440×900: Escape must not close focus mode — it never navigates (D-27, D-44)
     left: Session
    right: AgentChat
   ```

   The sabotage was reverted before the gate run; `app.rs` is untouched.

3. **Nine decisions.** `docs/decisions.md` gains nine `## 2026-11-21 — …` entries:
   the two inferences (unmounting the shell chrome; the 900 px stacking
   breakpoint), the resolved ambiguities (which presentations collapse — `Line`
   exempt, `task` named out; an empty live-diff map is `not reported`), the
   per-row absolute-id rule, the usage/window rule including `$0.210` against
   §4.2's `$0.21`, the sheet's tone rule (`Offline` → `StatusTone::Idle`, with
   `running_rows_name_the_device_and_the_state`), the `FOCUS`/"Focus mode"
   control, and D-56's live status line with its `in_flight` source and why it is
   not SESSION-06's removed suffix. Every entry names its code and its test.

4. **`05-VALIDATION.md`.** The six commands, the gate as run, the five-criterion
   acceptance table (each row 1:1 with CHAT-01…CHAT-05), the manual-only list
   with the browser pass recorded as **blocked**, and an honest-limits section.

## Task Commits

| Task | Commit | Message |
|------|--------|---------|
| Repair + 1 | `29b6fcb` | `test(05-06): make the Escape half of the focus entry test non-vacuous` |
| 2 | `51c018b` | `docs(05-06): record the phase's nine judgement calls with their tests` |
| 3 + SUMMARY | *(this commit)* | `docs(05-06): record the gate, the five criteria and the honest limits` |

## Gate results (verbatim counts)

| Command | Exit | Counts |
|---------|------|--------|
| `mbx fmt --all` | 0 | no diff |
| `mbx clippy --workspace --all-targets -- -D warnings` | 0 | 0 diagnostics |
| `mbx test --workspace -- --test-threads=1` | 0 | 54 targets, **777 passed, 0 failed, 1 ignored**; client **375 passed / 1 ignored** of 376 in 42.74 s |
| `mbx build -p smutje-protocol --target wasm32-unknown-unknown` | 0 | finished |
| `mbx build -p smutje-client --target wasm32-unknown-unknown` | 0 | finished |
| `mbx deny check` | 0 | `advisories ok, bans ok, licenses ok, sources ok` |

Focus filters: `ui_agent_chat::` 16, `ui::screen_tests::` 38 (+1 ignored),
`ui::chat_sidebar::` 10, `ui_session::tests::a_` 12, `ui::discipline::` 9 — all
0 failed. `the_focus_route_matches_no_stream_item_variant` is among the 16, so the
structural guard is in the gate.

## Decisions Made

- **The Escape repair is a test change, not a source change.** The alternative —
  making `frame_ui` call `handle_shortcuts` — would give the frame a second key
  owner and could eat Escape from focused widgets (`owns_escape` exists to prevent
  that). The prologue keeps the test honest and the production owner where it is.
- **Dates are 2026-11-21**, the local date of execution; the plan's Task 2 text
  says 2026-11-20 because it was written the day before. The file's previous last
  entry is 2026-11-20, so the new block is unambiguous.
- **The `Offline → Idle` tone lives in entry 6.** The plan fixes nine headings;
  the tone is the same judgement as the rest of entry 6 (a dot is a live claim,
  and a non-failure state must not wear `danger`), so it is a named bullet there
  rather than a tenth entry. Its test (`running_rows_name_the_device_and_the_state`)
  is cited.
- **No requirement was marked and no phase status changed** (see Deviations).
- **`the_permission_answer_settles_the_card` is excluded by name** from the
  acceptance table: it renders `Screen::Session`, so it is not evidence for the
  focus route. The focus route's own proof
  (`a_permission_prompt_paints_above_the_composer_in_focus_mode`) is cited instead.

## Deviations from Plan

### Required repair (spawn brief, inside the plan's declared scope)

**1. [Rule 1 - Bug] The Escape half of the focus entry test was vacuous**
- **Found during:** Task 1 (pre-gate audit requested by the brief)
- **Issue:** `harness.press(Key::Escape, |ui| app.frame_ui(ui))` asserted a route
  change that no code could perform, because `frame_ui` does not call
  `handle_shortcuts`. With Escape wired to `router.go(Screen::Session)` the test
  passed (`1 passed; 0 failed`).
- **Fix:** the press runs `app.handle_shortcuts(ui.ctx())` before `frame_ui`; the
  sabotage then produced the failure text quoted above. Sabotage reverted.
- **Files modified:** `bins/client/src/ui_agent_chat.rs`
- **Commit:** `29b6fcb`

### Plan-text adjustments (no behavioural change)

**2. [Rule 3 - Blocking] Entry dates** — Task 2 says `## 2026-11-20 — …`; the
brief says 2026-11-21 (today, local). Nine entries carry 2026-11-21.

**3. [Rule 3 - Blocking] Task 2's verify command** — `grep -c "2026-11-20"` counts
old entries, not new ones; the check used was `grep -c "^## 2026-11-21"` = **9**.

**4. [Rule 2 - Missing critical functionality] The plan contradicts itself on the
count** — `success_criteria` says "Eight decisions", while `must_haves`, the
objective and Task 2's list all say nine. Nine were written, matching the list.

**5. [Rule 4 - Architectural] State, roadmap and requirements were not advanced**
— per the orchestrator's instruction, CHAT-05 is not flipped and the phase is not
marked complete; independent verification runs next. `STATE.md` records the plan
as executed and awaiting verification. (Also: `REQUIREMENTS.md`'s CHAT-03
check-box and its traceability row already disagree — `[x]` against `Pending` —
pre-existing and left for the orchestrator.)

## Authentication Gates

None. `mbx deny check` ran without a network gate; `DOCKER_HOST` was supplied for
the Postgres suites.

## Known Stubs

None. Every `not reported` in the focus route is an honest absence backed by a
null check and a test, not a placeholder: `context not reported` requires a window
and a usage event, `cost not reported` requires a missing price, and the sheet's
blind sections are `Row::not_reported()` with no tone. No component receives
hard-coded empty data to satisfy a render.

## Deferred Issues

- **Browser/wasm pass is blocked, not passed.** `trunk`/`wasm-bindgen` are not
  installed and `bins/client/dist` was last written 2026-11-10, before phases 1–5.
  Recorded in `05-VALIDATION.md` §5; the roadmap's desktop **and browser**
  acceptance is therefore half-met.
- **The dot does not pulse** — §4.2's motion belongs to A11Y-05 (Phase 9); the
  constant `0.25` paints full accent.
- The pre-existing untracked `animation-sample/` directory is untouched.

## Self-Check: PASSED

- [x] `docs/decisions.md` exists; `grep -c "^## 2026-11-21"` = 9
- [x] `.planning/phases/05-agent-chat-focus-mode/05-VALIDATION.md` exists
- [x] all 23 cited test identifiers resolve to `fn <name>(` under `bins/client/src`
- [x] commits `29b6fcb` and `51c018b` exist
- [x] `mbx test -p smutje-client ui_agent_chat::` → 16 passed, 0 failed
