---
phase: 03-session-transcript
plan: 08
subsystem: ui
tags: [rust, egui, composer, copy, decisions-log, phase-gate, wasm32]

requires:
  - phase: 03-session-transcript
    provides: "03-05's honest header and 03-07's bottom-pinned scroll — the screens whose decisions this plan records"
  - phase: 03-session-transcript
    provides: "03-01…03-07's chat_stream, markdown, todo panel, reducer and fixtures — the code each entry names"
provides:
  - "a composer that advertises no interrupt key and no shell escape"
  - "an absence-plus-one-presence unit test a deletion alone cannot satisfy"
  - "eight appended docs/decisions.md entries covering D-38…D-43, A2/A3/A4/A7 and both ui-design deviations"
  - "a recorded phase-gate run: five green commands, cargo-deny unavailable in this environment"
affects: [phase-04-composer-and-permissions, phase-05-compact-focus-mode, gsd-verify-work]

actuals:
  tokens: 3243    # chars/4 over the realized diff (12 972 chars)
  tasks: 3
  commits: 2      # measured: git rev-list --count 66ec839..58d9d71
  plan_head_before: 66ec8397147b8ae3c8258461d81f91acc5a3679b
  plan_head_after: 58d9d71c7e62d542fad5a92b62da26a663d8ad16

tech-stack:
  added: []
  patterns:
    - "Assemble a forbidden copy string with concat! inside the test that asserts its absence, so the source scan and the test can both be green (the same pattern the component-vocabulary scan uses)"
    - "A decisions entry names the code path, the test and the line it is true at; an unproven claim is not written even when the plan's wording asserts it"
    - "A gate command that cannot run in this environment is recorded as not run, never reported as a pass"

key-files:
  created: []
  modified:
    - bins/client/src/ui/composer.rs
    - docs/decisions.md
    - .planning/phases/03-session-transcript/deferred-items.md

key-decisions:
  - "The rewritten test assembles `! for shell` with `concat!` rather than writing it literally: the plan requires the string to be absent from bins/client/src while the test must assert its absence, so the needle is built at compile time and the source scan stays honest."
  - "The markdown entry records that links have no hover destination instead of repeating the plan's expected wording: AGENTS.md requires decisions to be true, and ui/markdown.rs:997-1008 styles a link without on_hover_text."
  - "`mbx deny check` is recorded as unavailable (`cargo-deny` is not installed) rather than installed or simulated: a package-manager install is outside the executor's auto-fix rules, and this phase adds no dependency."

requirements-completed: [SESSION-06]

coverage:
  - id: D1
    description: "The composer advertises only what exists: no interrupt keycap, no shell-escape placeholder, and a test that cannot be satisfied by deletion alone"
    requirement: "SESSION-06"
    verification:
      - kind: other
        ref: "git grep -n \"esc interrupt\" -- bins/client/src (no match)"
        status: pass
      - kind: other
        ref: "git grep -n \"! for shell\" -- bins/client/src (no match)"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/composer.rs#the_agent_chat_prompt_advertises_no_shell_escape_or_interrupt"
        status: pass
      - kind: other
        ref: "mbx clippy -p smutje-client --all-targets -- -D warnings"
        status: pass
    human_judgment: false
  - id: D2
    description: "Eight decisions appended to docs/decisions.md, append-only, including both ui-design deviations and the accepted streamed-part kind flip"
    requirement: "SESSION-06"
    verification:
      - kind: other
        ref: "git diff --numstat 66ec839..HEAD -- docs/decisions.md (179 insertions, 0 deletions)"
        status: pass
      - kind: other
        ref: "grep -c '^## 2026-11-17' docs/decisions.md (5 before, 13 after)"
        status: pass
    human_judgment: true
    rationale: "Automation proves the count and that no line was deleted; whether each entry's claim is true and names the right code and test is a reading task the verifier must do."
  - id: D3
    description: "fmt, workspace clippy at -D warnings, the workspace suite and both wasm32 builds pass"
    verification:
      - kind: other
        ref: "mbx fmt --all (exit 0, no reformat)"
        status: pass
      - kind: other
        ref: "mbx clippy --workspace --all-targets -- -D warnings (exit 0)"
        status: pass
      - kind: integration
        ref: "mbx test --workspace (exit 0; smutje-client 239 tests, 238 passed, 1 ignored)"
        status: pass
      - kind: other
        ref: "mbx build -p smutje-client --target wasm32-unknown-unknown (exit 0)"
        status: pass
      - kind: other
        ref: "mbx build -p smutje-protocol --target wasm32-unknown-unknown (exit 0)"
        status: pass
    human_judgment: false
  - id: D4
    description: "The licence gate (mbx deny check) proves the AGPL-compatibility claim"
    verification:
      - kind: other
        ref: "mbx deny check — could not run: cargo-deny is not installed (`no such command: deny`)"
        status: unknown
    human_judgment: true
    rationale: "The command cannot run in this worktree, and this phase adds no dependency; a human must confirm the environment gap (recorded in deferred-items.md) is acceptable for the phase rather than read it as a pass."
  - id: D5
    description: "The five manual-only checks from 03-VALIDATION.md plus the turn-number reading are handed to the human with steps"
    verification: []
    human_judgment: true
    rationale: "Scroll feel, markdown legibility, the 700–900 px permission overlay, the browser pass and the turn number's meaning are not assertable by the automated suite; they require a person at the screen."

# Metrics
duration: 3 min
completed: 2026-11-17
status: complete
---

# Phase 3 Plan 8: Composer Copy and the Phase's Decisions Summary

**The composer stopped promising an interrupt key and a shell escape, eight decisions went into the log with the code and tests that prove them, and five of the six phase-gate commands passed.**

## Performance

- **Duration:** 3 min
- **Started:** 2026-11-17T23:08:39Z
- **Completed:** 2026-11-17T23:12:33Z
- **Tasks:** 3
- **Files modified:** 3

## Accomplishments

- The agent-chat composer now draws only `tab switch agent` and `ctrl+p commands`; the `esc interrupt` keycap is gone because SESSION-10's cancel route is deferred.
- The agent-chat placeholder reads `Ask, or type / for commands, @ for files`; `! for shell` is gone because the composer has no shell-escape path, and the non-prompt branch is byte-identical to before.
- The old test was renamed and rewritten to assert three absences plus the surviving `@ for files`, so neither a leftover hint nor an emptied placeholder can pass.
- Eight decisions were appended to `docs/decisions.md` (179 added lines, none deleted), covering the item list, markdown, the todo panel, the absent ModeToggle, the four-character change id, the server-status activity signal, the composer copy fix, and subagent calls as cards.
- The phase gate was run in full: fmt, workspace clippy at `-D warnings`, the workspace suite, both wasm32 builds; `mbx deny check` could not run because `cargo-deny` is not installed.

## Task Commits

Each task was committed atomically:

1. **Task 1: The two copy fixes and the test that must change with them** - `87549d1` (fix)
2. **Task 2: The phase's decisions, appended once** - `58d9d71` (docs)
3. **Task 3: The phase gate** - no code change; the run is recorded below

**Plan metadata:** the `docs(03-08): complete …` commit that ships this SUMMARY.

_Note: Task 3 changes no source, by design — it is the gate whose result belongs in this file._

## Files Created/Modified

- `bins/client/src/ui/composer.rs` — dropped the interrupt keycap and the shell-escape clause, and rewrote the copy test to assert absence plus one surviving hint.
- `docs/decisions.md` — eight appended entries in the file's existing format; newest at the bottom, no older line touched.
- `.planning/phases/03-session-transcript/deferred-items.md` — recorded the unavailable `cargo-deny` and the disclosed missing link hover.

## Gate Results

| Command | Result |
|---------|--------|
| `mbx fmt --all` | exit 0, no files reformatted |
| `mbx clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `mbx test --workspace` | exit 0; `smutje-client` 239 tests — 238 passed, 1 ignored (`report_screen_text_counts`, its original reason) |
| `mbx build -p smutje-client --target wasm32-unknown-unknown` | exit 0; one pre-existing `patch_json` dead-code warning (`api.rs:702`), logged by 03-01 in `deferred-items.md` |
| `mbx build -p smutje-protocol --target wasm32-unknown-unknown` | exit 0 |
| `mbx deny check` | **could not run** — `error: no such command: deny`; `cargo-deny` is not installed |

## Manual-Only Checks (for the human)

These are the four items `03-VALIDATION.md` lists and has not automated, plus the one this phase added. They are **manual**; nothing in the gate above proves them.

1. **Scroll feel under a live stream.** Open a long session mid-stream, scroll up two screens, and let a turn run. The view must not move, the `↓ latest` control must appear, and using it must land at the true bottom with the follow then re-armed.
2. **Markdown legibility in both themes at 1440×900 and 390×844.** Read a message containing prose, a heading, a list, a blockquote and a fenced block; compare contrast and spacing against `docs/ui-design.md` §3.
3. **The 700–900 px context overlay with a pending permission.** Resize 900 → 690 with a permission unanswered; the prompt must stay pinned above the composer and remain reachable at both widths.
4. **Browser pass on the wasm build.** Serve the wasm build, open a session, and watch a turn stream; the roadmap's acceptance pattern requires desktop **and** browser for every screen phase.
5. **The turn number's meaning (A2).** Open a session mid-turn and confirm the header shows the last *completed* turn and never a number the checkpoint log cannot support; let the turn finish and confirm it increments by exactly one. This is the off-by-one the absence/presence tests cannot see.

## Decisions Made

- The test assembles the removed copy with `concat!`: the plan's acceptance criteria require `esc interrupt` and `! for shell` to be absent from `bins/client/src`, while the test must assert their absence. Building the needle at compile time satisfies both without weakening the assertion — and it follows the repository's existing scan-test pattern.
- The markdown decision entry states that links are styled but carry no hover destination. `ui/markdown.rs:997-1008` has no `on_hover_text`, so repeating the plan's "destination on hover" would have put a false claim in the log `AGENTS.md` asks to be trustworthy.
- The licence gate is recorded, not simulated. `cargo-deny` is absent; installing it is a package-manager install outside the executor's auto-fix rules, and the phase adds no dependency.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Assembled the removed copy with `concat!` in the rewritten test**
- **Found during:** Task 1 (the two copy fixes and the test that must change with them)
- **Issue:** Task 1's action writes `assert!(!placeholder(true).contains("! for shell"))`, but its acceptance criteria require `git grep -n "! for shell" -- bins/client/src` to return nothing. A literal assertion would leave the forbidden string in the file and fail the gate.
- **Fix:** The needle is `concat!("!", " for shell")`; the assertion is unchanged in meaning and the literal does not appear in the source. A comment says why, so a later reader does not "simplify" it back.
- **Files modified:** `bins/client/src/ui/composer.rs`
- **Verification:** The test passes; both `git grep` checks return nothing; clippy is clean (the two placeholder branches remain distinct, so `if_same_then_else` does not fire).
- **Committed in:** `87549d1` (Task 1 commit)

**2. [Rule 2 - Missing Critical, AGENTS.md-driven] Recorded the real link-hover state instead of the plan's wording**
- **Found during:** Task 2 (the phase's decisions, appended once)
- **Issue:** The plan's prescribed markdown bullet says links are painted "with the destination on hover". `ui/markdown.rs:997-1008` styles a link and never calls `on_hover_text`; the destination is parsed and kept but not shown. Writing the plan's sentence would make the decisions log assert something the code does not do, contradicting `AGENTS.md`'s decisions-log rule.
- **Fix:** The entry says the link is styled with no opener and that the destination is not yet shown on hover — the gap arrives with the opener, not before it. The gap is also recorded in `deferred-items.md`.
- **Files modified:** `docs/decisions.md`, `.planning/phases/03-session-transcript/deferred-items.md`
- **Verification:** Read `ui/markdown.rs:997-1008` and `Span::Link`; grep finds no `on_hover_text` in `ui/markdown.rs`; the append-only diff is 179 additions and 0 deletions.
- **Committed in:** `58d9d71` (Task 2 commit)

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 AGENTS.md-driven documentation correction)
**Impact on plan:** Neither changes scope. The first keeps two mutually exclusive acceptance criteria satisfiable at once; the second keeps the decisions log truthful, which is the reason the task exists. No production behaviour beyond the intended copy removal changed.

## Issues Encountered

- **`mbx deny check` cannot run.** `cargo-deny` is not installed in this worktree (`no such command: deny`), the same environment limitation every Phase 2 plan recorded. This phase adds no dependency, so the licence surface is unchanged, but "deny passed" is not claimed. Logged in `deferred-items.md`.
- **Pre-existing wasm warning.** The client wasm build emits `method patch_json is never used` at `bins/client/src/api.rs:702` (every caller is native-only). It is out of this plan's scope, does not affect the exit code, and was already logged by 03-01 in `deferred-items.md`.
- **No test was weakened or `#[ignore]`d to make the gate pass.** The one ignored test, `report_screen_text_counts`, remains ignored for its original reporting reason and predates this plan.
- The workspace suite has no failure outside `bins/client`; no foreign-crate flake was observed.

## User Setup Required

None — no external service configuration required.

## Next Phase Readiness

- Phase 3's deliverables are all in place: the derived item list, markdown, the todo panel, the honest header, bottom-pinned scroll, the copy fixes and the decisions log.
- Ready for `/gsd-verify-work`, which owns the five manual checks above.
- The one outstanding environment gap is `cargo-deny`; it blocks a full licence-gate claim, not any code in this phase.

## Self-Check: PASSED

- `bins/client/src/ui/composer.rs` — FOUND
- `docs/decisions.md` — FOUND
- Commit `87549d1` is an ancestor of HEAD — FOUND
- Commit `58d9d71` is an ancestor of HEAD — FOUND

---
*Phase: 03-session-transcript*
*Completed: 2026-11-17*
