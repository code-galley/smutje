---
phase: 04-session-interaction-and-shell
plan: 14
subsystem: docs
tags: [protocol-docs, decisions-log, phase-gate, mbx, cargo-deny, uat-gap-closure]

# Dependency graph
requires:
  - phase: 04-session-interaction-and-shell
    provides: "04-10 — `select_session` routes, and the two frame tests that pin Open and the palette rows"
  - phase: 04-session-interaction-and-shell
    provides: "04-11 — `create_session` writes `idle`, migration 0005 moves the column default, `create_session_writes_idle_explicitly`"
  - phase: 04-session-interaction-and-shell
    provides: "04-12 — `maybe_start` publishes `Active` before the spawn, `an_accepted_turn_is_marked_active_before_it_runs`"
  - phase: 04-session-interaction-and-shell
    provides: "04-13 — `reset_orphaned_sessions` at boot, `a_restart_does_not_leave_a_server_session_busy`"
provides:
  - "`SessionStatus::Active`'s doc comment reads 'a turn is in flight' — comment only, no wire change, no protocol version bump"
  - "`send_plan`'s doc comment names the two tests that keep its `Active` assumption true and why narrowing the gate to `streaming` is T-04-31"
  - "three `docs/decisions.md` entries (idle-on-create, accepted-turn write, selecting-routes) each naming its code and its test"
  - "a recorded six-command gate run: 5 of 6 green, `mbx deny check` red on a pre-existing unmaintained-`chrono` advisory"
affects: ["re-verification of UAT tests 12 and 13", "any later dependency-hygiene plan (chrono advisory)", "04-VERIFICATION"]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "A protocol doc comment is corrected where the wire is not: no version bump, no additive requirement, nothing to migrate"
    - "A cross-layer invariant is written beside the line that depends on it, naming the test that pins the other layer"
    - "A gate result is reported per command with its exit status; a load-sensitive flake is recorded with the serial result beside it rather than averaged into a pass"

key-files:
  created: []
  modified:
    - crates/protocol/src/model.rs
    - bins/client/src/app.rs
    - docs/decisions.md

key-decisions:
  - "The `Active` correction is a comment only: `SessionStatus`'s derive set, `#[default] Active` and the serde attributes are untouched, so there is no wire change and no protocol version bump."
  - "`send_plan`'s behaviour is deliberately unchanged; only its doc comment grew, so `an_idle_session_does_not_queue`, `an_active_session_queues_between_steps` and `the_send_decision_covers_every_branch` pass unmodified."
  - "Gap 2 (first message queued forever) is recorded as phase 4's own, introduced by plan 04-04's `SendPlan::Queue`; gap 1 (Open does not navigate) is recorded as pre-existing since spec phase 6 (`6af4d84`), so neither is looked for in the wrong commit."
  - "The gate is NOT claimed green: `mbx deny check` fails advisories on RUSTSEC-2026-0543 (chrono is unmaintained). It is pre-existing (Cargo.lock untouched since `fda2c93`, deny.toml since `6af4d84`, no dependency added here) and out of this plan's scope — replacing chrono is a dependency decision, and the plan forbids adding dependencies."
  - "`mbx test --workspace` never came out green in parallel on this machine; it is green serially (715 passed, 54 targets). The failures are the known 10 ms/1 ms executor-timeout family, reported both ways rather than papered over."

requirements-completed: [FOUND-01, SESSION-05]

# Metrics
duration: 7min
completed: 2026-11-20
---

# Phase 4 Plan 14: The invariants written down, and the phase gate run

**`Active` now says "a turn is in flight" with no wire change, `send_plan`'s doc names the tests that keep that true, three decision entries record both UAT gaps and their provenance — and the six-command gate is green on five, with `mbx deny check` red on a pre-existing unmaintained-`chrono` advisory that this plan cannot fix without a dependency decision**

## Performance

- **Duration:** ~7 min
- **Started:** 2026-11-20T17:36:10Z
- **Completed:** 2026-11-20T17:42:43Z
- **Tasks:** 2
- **Files modified:** 3 (plus this SUMMARY)

## Accomplishments

- `crates/protocol/src/model.rs:124-126` — `SessionStatus::Active`'s doc comment now reads "A turn is in flight … `Active` is never the state of a fresh session", which is what all six readers already meant. The derive set, `#[default] Active` and `#[serde(rename_all = "snake_case")]` are untouched, so this is a comment, not a wire change: no protocol version bump, nothing to migrate.
- `bins/client/src/app.rs:96-101` — `send_plan`'s doc comment gained the cross-layer invariant: `Active` is trustworthy because the server creates sessions `Idle` and writes `Active` only on acceptance, naming `project_session_message_flow` and `an_accepted_turn_is_marked_active_before_it_runs`, plus the explicit instruction not to narrow the gate to `streaming` (T-04-31). No code line in `send_plan` changed.
- `docs/decisions.md` — three entries appended (96 lines added, 0 deleted): the idle-on-create invariant (including that the status is written at creation, that every reader already agreed, that the client rule stays, that a restart is part of it, that device-assigned rows are excluded, that the migration backfill and the boot repair are one statement, and that this gap was phase 4's); the accepted-turn write (acceptance is the moment, the write publishes, a failed write is non-fatal, refusals stay status-neutral); and selecting-a-session-routes (pre-existing since spec phase 6, the route is the method's first statement, one writer per affordance, the palette's project row, and the accepted restart-visibility change).
- The gate was run end to end through `mbx`, with results recorded below rather than summarised into "green".

## Task Commits

Each task was committed atomically:

1. **Task 1: The corrected comment, the cross-layer note, and the three decision entries** - `50919a0` (docs)
2. **Task 2: The phase gate, through mbx** - this SUMMARY and the metadata commit (`docs(04-14): complete ...`); the task's deliverable is the recorded gate, not a code change.

## Files Created/Modified

- `crates/protocol/src/model.rs` — `Active`'s doc comment only (4 lines changed, all `///`).
- `bins/client/src/app.rs` — `send_plan`'s doc comment only (7 lines added, all `///`).
- `docs/decisions.md` — three appended entries; nothing above them edited.

Verified mechanically that the two Rust files changed **only doc-comment lines**:

```
git diff 2ee606d..HEAD -- crates/protocol/src/model.rs bins/client/src/app.rs \
  | grep -E '^[+-]' | grep -vE '^(\+\+\+|---)' | grep -vE '^[+-][[:space:]]*///'
→ only doc-comment lines changed
```

## The phase gate — every result, as it happened

All six commands were run from the repo root, all through `mbx`, with `DOCKER_HOST=unix:///Users/scheffel.m/.rd/docker.sock` exported and `postgres:11-alpine` already tagged locally (no pull, which returns 401 here).

| # | Command | Exit | Result |
|---|---------|------|--------|
| 1 | `mbx fmt --all` | 0 | no changes (`mbx fmt --all -- --check` also clean) |
| 2 | `mbx clippy --workspace --all-targets -- -D warnings` | 0 | clean, zero warnings |
| 3 | `mbx test --workspace` | **101** (parallel) / 0 (serial) | see the flake section: four parallel attempts, each hitting a pre-existing executor-timeout test; **green with `--test-threads=1`: 715 passed, 0 failed, 54 targets** |
| 4 | `mbx build -p smutje-client --target wasm32-unknown-unknown` | 0 | builds; one pre-existing warning (`Api::patch_json` never used, recorded in `deferred-items.md` under 04-04) |
| 5 | `mbx build -p smutje-protocol --target wasm32-unknown-unknown` | 0 | builds, zero warnings |
| 6 | `mbx deny check` | **1** | `advisories FAILED, bans ok, licenses ok, sources ok` — see below |

**Five of six are green. The gate is not green, and this SUMMARY does not claim it is.**

### `mbx deny check` — red on a pre-existing advisory

```
error[unmaintained]: chrono is unmaintained
   ┌─ Cargo.lock:85:1
   ├ ID: RUSTSEC-2026-0543
   ├ The chrono crate is unmaintained; all versions are affected.
   ├ Solution: No safe upgrade is available!
advisories FAILED, bans ok, licenses ok, sources ok
```

Why this is **not** a regression of this closure, and why it was not fixed here:

- **No dependency changed.** This plan's only Rust edits are doc comments; `Cargo.lock` is untouched (last modified at `fda2c93`, spec phase 9) and `deny.toml` was last edited at `6af4d84` (spec phase 6). The advisory is a property of the tree, not of this plan.
- **The check has never run on this tree before.** `04-VALIDATION.md` records that `mbx deny check` **could not run** at phase close because `cargo deny` was not installed; the tool is installed now, so the advisory check is being exercised for the first time. The finding is newly *visible*, not newly *introduced*.
- **Fixing it is a decision, not an edit.** The only remedy the advisory offers is replacing `chrono` (with `jiff` or `time`), which reaches every crate including `smutje-protocol`; the alternative — adding `RUSTSEC-2026-0543` to `deny.toml`'s ignore list — is a change to the project's security posture. This plan forbids adding dependencies and scopes itself to `crates/protocol/src/model.rs`, `bins/client/src/app.rs` and `docs/decisions.md`; `deny.toml` is not in its `files_modified`.

**Escalated, not waived:** the orchestrator (or a dependency-hygiene plan) must decide between a `chrono` migration and a documented `deny.toml` ignore entry. `chrono` is used for every timestamp in the protocol, so this is a real, cross-crate decision — Rule 4 territory, not an auto-fix.

### The executor-timeout flake, recorded both ways

`bins/server/tests/executors.rs` and `bins/server/src/executors.rs` contain the pre-existing timing fragility described in `deferred-items.md`: the harness sets `executor_timeout = 10ms` while starting ~16 testcontainers, and one lib unit test builds a registry with a **1 ms** timeout and asserts `is_online` immediately after `register`.

Four parallel `mbx test --workspace` attempts, one fresh run each:

| Attempt | Exit | Failure |
|---------|------|---------|
| 1 | 101 | `a_registered_executor_is_listed_and_can_take_a_session` (`bins/server/tests/executors.rs:307`) — `left: String("offline")`, `right: "online"` |
| 2 (`--no-fail-fast`) | 101 | `executors::tests::silence_past_the_timeout_makes_an_executor_stale` (`bins/server/src/executors.rs:278`, `assertion failed: registry.is_online(device(1)).await`); `an_executor_cannot_write_to_a_session_it_does_not_own` (`:800`, "the assigned executor may write"); `a_registered_executor_is_listed_and_can_take_a_session` (`:307`) |
| 3 | 101 | `executors::tests::silence_past_the_timeout_makes_an_executor_stale` (`:278`) |
| 4 | 101 | `a_registered_executor_is_listed_and_can_take_a_session` (`bins/server/tests/executors.rs:317`, "the move succeeds: that executor is not available") |

Then, serially:

| Command | Result |
|---------|--------|
| `mbx test -p smutje-server --test executors -- --test-threads=1` | **16 passed, 0 failed** (14.08 s) |
| `mbx test -p smutje-server --lib executors::tests::silence_past_the_timeout_makes_an_executor_stale` (3 runs) | **1 passed** each time |
| `mbx test --workspace -- --test-threads=1` | **exit 0 — 715 passed, 0 failed, 54 test targets** |

Two facts that make this pre-existing rather than a phase-4 failure:

- `bins/server/src/executors.rs` was last changed in `e60c0d1` (2026-11-12, spec phase 9) — untouched by this milestone, and the 1 ms unit test is one of its own.
- The failing assertion is a *timing* comparison (`last_seen_at` vs `Utc::now()` against a 1–10 ms timeout), and it passes 3/3 alone and 100% of the time under `--test-threads=1`. Nothing in this closure — a doc comment and a markdown append — can shift wall-clock timing.

No assertion was relaxed, no timeout widened and no test deleted to reach green. Widening the executor timeout stays out of scope, as `deferred-items.md` records.

### The eight closure tests ran rather than skipping

No `skipping Postgres tests` line appears in any run (`grep -in skipping` over every log: empty). The Postgres containers started for real. In the serial workspace run:

| Test | Suite | Result |
|------|-------|--------|
| `create_session_writes_idle_explicitly` | `crates/storage/tests/postgres.rs` | ok (12 passed in that target) |
| `project_session_message_flow` | `bins/server/tests/api.rs` | ok (15 passed in that target) |
| `an_accepted_turn_is_marked_active_before_it_runs` | `bins/server/tests/api.rs` | ok |
| `a_turn_moves_the_session_from_idle_to_active_and_back` | `bins/server/tests/api.rs` | ok |
| `a_restart_does_not_leave_a_server_session_busy` | `bins/server/tests/api.rs` | ok |
| `the_conversation_open_button_opens_the_session` | `bins/client/src/ui_main.rs` | ok (319 passed in the client lib) |
| `opening_a_session_from_the_palette_navigates` | `bins/client/src/ui_main.rs` | ok |

## Decisions Made

- **The `Active` correction is documentation, not protocol.** No version bump: the serde shape, the derive set and `#[default]` are untouched, so a peer on the old build decodes identically. This is what the plan's must-have "no wire change and no version bump" means in practice.
- **The `deny` failure is escalated, not absorbed.** Recording it as a pre-existing tree-wide advisory with the evidence (unchanged `Cargo.lock` and `deny.toml`, no dependency added, tool newly installed) is the honest outcome; editing `deny.toml` or swapping `chrono` would be an architectural change this plan may not make.
- **Parallel-vs-serial is reported, not averaged.** The gate command as written (`mbx test --workspace`) exits non-zero on this machine; the serial run is the one that proves the suites pass. Both are in the table above so a later reader does not have to believe either alone.

## Deviations from Plan

None to the plan's edits or assertions. One environment-level finding, handled as the plan's Task 2 rules direct:

**1. [Rule 3 / environment] `mbx deny check` now runs and fails an advisory**
- **Found during:** Task 2, gate command 6.
- **Issue:** `RUSTSEC-2026-0543` — `chrono 0.4.45` is unmaintained; `advisories FAILED`.
- **Fix:** none applied, deliberately. It is pre-existing (no dependency or manifest changed by this plan), and both remedies (swap `chrono`, or ignore the advisory in `deny.toml`) are out of this plan's `files_modified` scope and need a decision.
- **Recorded in:** the gate table and the dedicated section above, for the orchestrator.
- **Not committed as a fix:** nothing was added to `deny.toml` and no dependency was added.

**2. [Known pre-existing flake] executor-timeout tests under parallel load**
- **Found during:** Task 2, gate command 3.
- **Issue / evidence / resolution:** the table above; serial runs are green, and the affected files were last changed in spec phase 9.
- **Deliberately not fixed:** widening `executor_timeout` (or the 1 ms unit-test timeout) is outside this plan and already logged in `deferred-items.md` under 04-13.

## Issues Encountered

- **`mbx test --workspace` is not green in parallel on this machine** (4 attempts). The serial form is, and is what the SUMMARY reports. The plan's Task 2 anticipated exactly this for `tests/executors.rs`; the lib unit test `silence_past_the_timeout_makes_an_executor_stale` is the same defect one layer down (a 1 ms timeout versus wall clock) and showed up in 2 of the 4 attempts.
- **`.planning/config.json` is still dirty** (the orchestrator's `workflow._auto_chain_active: false` write). Out of this plan's scope; left uncommitted as instructed.
- `git status --porcelain` after the gate shows only that file: no stray artefact, no mock script, no untracked build output.

## Known Stubs

None. Every change is a comment or a markdown entry; there is no code path, no placeholder value and no hardcoded empty state in this plan.

## Threat Model Outcome

| Threat | Disposition | Evidence |
|--------|-------------|----------|
| T-04-45 (lost rationale) | mitigated | three entries, 96 lines added / 0 deleted (`git diff --numstat`), each naming code and at least one test, including which gap was pre-existing |
| T-04-46 (stale contract) | mitigated | `Active`'s comment now matches every reader; `send_plan`'s doc names the two tests that hold it |
| T-04-47 (build slip) | **partially** | five of six commands green; `deny` red on a pre-existing advisory (escalated), Postgres suites ran rather than skipped |
| T-04-48 (unrecorded UX change) | accepted and recorded | entry (c)'s last bullet: a restart now opens the restored session |
| T-04-SC (package-manager installs) | mitigated | no package installed by this plan |

## Next Phase Readiness

- Both invariants and both gaps' provenance are written where the next reader will look; re-verification of UAT tests 12 and 13 is the orchestrator's, and nothing here becomes false because of this closure.
- **Open item for the orchestrator:** `mbx deny check` is red on `RUSTSEC-2026-0543` (unmaintained `chrono`). It needs a decision — a `chrono` migration or a documented `deny.toml` ignore — before the gate can be called green.
- **Open item, known:** the executor-timeout flake in `bins/server/tests/executors.rs` and `bins/server/src/executors.rs`'s 1 ms unit test will keep making a parallel workspace run look red; `--test-threads=1` is the reliable form until the timeout is widened or a clock is injected.

---

*Phase: 04-session-interaction-and-shell*
*Completed: 2026-11-20*

## Self-Check: PASSED

- `crates/protocol/src/model.rs` contains "A turn is in flight" immediately above `#[default] Active` — FOUND.
- `bins/client/src/app.rs` contains the cross-layer comment naming `project_session_message_flow` and `an_accepted_turn_is_marked_active_before_it_runs` — FOUND.
- `docs/decisions.md` — `git diff --numstat` = 96 added / 0 deleted; `grep -c "^## 2026-11-20"` = 3 — FOUND.
- Commit `50919a0` — FOUND in `git log`.
- Gate: fmt 0, clippy 0, both wasm32 builds 0, `test --workspace -- --test-threads=1` 0 (715 passed), `deny check` **1** (recorded above, not claimed green).
