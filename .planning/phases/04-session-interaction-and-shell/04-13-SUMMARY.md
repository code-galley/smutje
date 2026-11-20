---
phase: 04-session-interaction-and-shell
plan: 13
subsystem: api
tags: [axum, postgres, sqlx, session-status, restart-recovery, testcontainers]

# Dependency graph
requires:
  - phase: 04-session-interaction-and-shell
    provides: "04-11 — migration 0005 defaults `sessions.status` to `idle` and its one-shot backfill shares this plan's predicate"
  - phase: 04-session-interaction-and-shell
    provides: "04-12 — the api `Harness` carries `state` and `store`, so a second `AppState` can be built from the same store"
  - phase: 04-session-interaction-and-shell
    provides: "04-04 — the client queue keyed on `Active`/`WaitingForPermission`, the reason an unrepaired row never sends"
provides:
  - "`PgStore::reset_orphaned_sessions` — inherent, returns the row count, excludes `executor_device_id IS NOT NULL`"
  - "`AppState::assemble` runs the reset before `agent_store`, the permission broker and `active_sessions` exist, so `init` and `from_store` both heal"
  - "`a_restart_does_not_leave_a_server_session_busy` — a second `AppState` over the same database is the restart, and both halves of the rule are asserted"
  - "`Harness.database_url` — the api tests can now build a second `AppState` over their own database"
affects: [04-14, client composer after deploy, any future startup repair]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Boot repair lives in `AppState::assemble`, not in `main`, so no start path (server, embedded, test) can skip it"
    - "A restart is simulated by constructing a second `AppState::from_store` over the same `PgStore`, never by mocking the rows"
    - "The reset and the migration's backfill are one predicate in two places, each comment naming the other"

key-files:
  created: []
  modified:
    - crates/storage/src/lib.rs
    - bins/server/src/state.rs
    - bins/server/tests/api.rs

key-decisions:
  - "The reset is inherent on `PgStore`, not a `SessionRepository` method: only the startup path needs it and that path already holds the concrete store."
  - "`updated_at` is not bumped by the reset, because a boot repair is not user-visible activity and would reorder every stale conversation in the sidebar and the project list."
  - "Device-assigned sessions are excluded in SQL, not filtered afterwards: a remote executor owns its session's status and may still be running it; `handoff::reclaim_sessions` is what repairs those."
  - "No `SessionUpdated` is published for a reset row: no client is connected at boot and boot-repair history would be noise in the event log."

patterns-established:
  - "Every reader treats `Active` as 'a turn is in flight'; the server is the only layer that can prove a turn did not survive a restart."

requirements-completed: [SESSION-05]

# Metrics
duration: 12min
completed: 2026-11-20
---

# Phase 4 Plan 13: A restart heals the sessions it left mid-turn

**`AppState::assemble` now runs `PgStore::reset_orphaned_sessions` before it builds `active_sessions` or the permission broker, so a restart returns every server-executed session left `active`/`waiting_for_permission`/`migrating` to `idle` and its composer sends again — while a device-assigned session keeps exactly the status its executor left it in**

## Performance

- **Duration:** ~12 min
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments

- `PgStore::reset_orphaned_sessions` (`crates/storage/src/lib.rs:281-311`) resets `active`, `waiting_for_permission` and `migrating` rows with `executor_device_id IS NULL`, returns `rows_affected()`, binds every status through `status_to_str`, and leaves `updated_at` untouched. Its doc comment names the migration it mirrors, and the migration already names it back.
- `AppState::assemble` (`bins/server/src/state.rs:84-92`) calls it as its first statement, before `agent_store`, the broker and `active_sessions` are constructed, and logs `reset sessions left mid-turn by a previous run` only when it healed something. Both `init` and `from_store` go through `assemble`, so no start path can skip the repair.
- `Harness` now keeps `database_url`, which turns "a second boot" into one line in a test: `AppState::from_store(harness.store.clone(), Settings::for_tests(harness.database_url.clone(), TOKEN))` runs the same `assemble` a real process restart runs, over the same rows.
- `a_restart_does_not_leave_a_server_session_busy` asserts both halves of the rule: the three server-executed statuses become `idle`, and the session assigned to a freshly created device stays `Active`.

## Task Commits

Each task was committed atomically:

1. **Task 1: The failing test — a restart heals mid-turn rows, except the device's** - `dd7868c` (test)
2. **Task 2: `reset_orphaned_sessions`, called while the state is assembled** - `a992564` (feat)

Task 1's commit was amended once to fold in `mbx fmt --all`'s reflow of the new test, so the test commit is format-clean; its content and message are unchanged from the original `79197d9`.

## Files Created/Modified

- `crates/storage/src/lib.rs` — `reset_orphaned_sessions`, inherent on `PgStore` beside `connect`/`migrate`, with the predicate, the device exclusion and the `updated_at` rule in the doc comment.
- `bins/server/src/state.rs` — the call at the top of `assemble`, with the reason it must precede the in-memory pieces, and a warning log carrying the healed count.
- `bins/server/tests/api.rs` — `Harness { app, state, store, database_url, _container }`, the new test, and the imports it needs (`DeviceCapabilities`, `Platform`, `DeviceRepository`, `NewDevice`).

## Red assertion, recorded

Task 1's test failed on the unfixed tree at exactly the intended point, and the failure was a status comparison, not a compile error:

```
thread 'a_restart_does_not_leave_a_server_session_busy' panicked at bins/server/tests/api.rs:546:9:
assertion `left == right` failed: a server-executed session left active by a restart must be idle
  left: Active
 right: Idle
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 14 filtered out; finished in 1.00s
```

## Reset count, recorded

The reset reported **3** rows in the restart test, and **0** in the harness's first boot — captured by temporarily printing `reset` in `assemble` under `--nocapture` and reverting the print before task 2's commit (the same technique 04-12 used). Three rows is exactly the intent: `active`, `waiting_for_permission` and `migrating` are healed, and the device-assigned `active` row is left alone by the `executor_device_id IS NULL` predicate.

## Verification Run

All Postgres-backed tests genuinely ran (no skip lines under `--nocapture`), with `DOCKER_HOST=unix:///Users/scheffel.m/.rd/docker.sock` exported and no image pulled:

| Command | Result |
|---------|--------|
| `mbx test -p smutje-server --test api a_restart_does_not_leave_a_server_session_busy` (before task 2) | FAILED 0/1 — the red assertion above |
| `mbx test -p smutje-server --test api a_restart_does_not_leave_a_server_session_busy` (after task 2) | ok 1/1 |
| `mbx test -p smutje-server --test api` | ok 15 passed, 0 failed |
| `mbx test -p smutje-server --test executors` | flaky under parallel container load, see Deviations — 16/16 with `--test-threads=1` |
| `mbx clippy -p smutje-storage -p smutje-server --all-targets -- -D warnings` | clean |
| `mbx fmt --all` | no changes after the task-1 amend |

## Deviations from Plan

None to the plan's code or assertions — both tasks were executed as written.

One out-of-scope finding, recorded in `deferred-items.md` rather than fixed (Rule 1 does not apply: it is a pre-existing test-harness timing problem, not a defect this plan introduced):

**1. [Scope boundary] `bins/server/tests/executors.rs` is flaky under its own parallel load**
- **Found during:** Task 2's `mbx test -p smutje-server --test executors` run.
- **Issue:** The executor harness sets `executor_timeout = 10ms`; `LiveExecutor::is_stale` compares `Utc::now()` with the `last_seen_at` written by `register`. With 16 testcontainers starting at once, more than 10 ms elapses before the next assertion, so a just-registered executor reads `offline` (`executors.rs:307`) or a write is refused.
- **Evidence it is pre-existing:** stashing this plan's changes and running the suite three times on `dd7868c` failed 2 of 3 runs, naming `a_registered_executor_is_listed_and_can_take_a_session` and `an_executor_cannot_write_to_a_session_it_does_not_own`; `--test-threads=1` passes 16/16 on both trees.
- **Not fixed because:** it is a harness timeout, unrelated to `SESSION-05`, and touching it would be an in-flight change to another plan's test file. Recorded in `deferred-items.md` under `## 04-13` for `04-14`.

## Known Stubs

None. The reset writes real rows, the test reads them back from Postgres, and no value is placeholder or hardcoded.

## Issues Encountered

`.planning/config.json` is dirty in the working tree (`_auto_chain_active: false` added, trailing newline dropped) — a gsd-tools artifact that predates this plan's first commit. It is not part of this plan's `files_modified` scope, so it was left uncommitted rather than folded into a task commit.

## Next Phase Readiness

- `04-14` (the phase gate) can rely on every boot healing server-executed rows; it owns `docs/decisions.md`, which is where the "boot repair is not activity" and "a device owns its session's status" decisions belong.
- The client needs no change: it queues on `Active`/`WaitingForPermission` and flushes on `Idle`, and the server now guarantees a restart produces `Idle` for anything it owned.
- The executor-suite flake is waiting in `deferred-items.md`; it will keep making an otherwise-clean phase gate look red unless run with `--test-threads=1`.

---

## Self-Check: PASSED

- `crates/storage/src/lib.rs` contains `pub async fn reset_orphaned_sessions` and `executor_device_id IS NULL` — FOUND.
- `bins/server/src/state.rs` calls `store.reset_orphaned_sessions()` as the first statement of `assemble`, before `let store = Arc::new(store);` — FOUND.
- `bins/server/tests/api.rs` contains `a_restart_does_not_leave_a_server_session_busy` and `database_url: url` — FOUND.
- Commits `dd7868c`, `a992564` — FOUND in `git log`.

*Phase: 04-session-interaction-and-shell*
*Completed: 2026-11-20*
