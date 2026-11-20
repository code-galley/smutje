---
phase: 04-session-interaction-and-shell
plan: 11
subsystem: database
tags: [postgres, sqlx, migrations, session-status, uat-gap-closure]

# Dependency graph
requires:
  - phase: 04-session-interaction-and-shell
    provides: "the client-side queue keyed on Active (04-04) whose correctness exposed the creation default"
  - phase: 03-session-transcript
    provides: "the sessions table, PgStore::create_session and the API session routes"
provides:
  - "create_session writes status = idle explicitly, so no fresh session is ever Active without a turn"
  - "migration 0005: sessions.status DEFAULT 'idle' plus a one-shot backfill of active/waiting_for_permission/migrating rows with no executor device"
  - "storage test create_session_writes_idle_explicitly (explicit write and column default asserted independently)"
  - "API test project_session_message_flow asserting idle at creation and after a turnless POST"
affects: [04-12-PLAN, 04-13-PLAN, "any later plan that reads sessions.status"]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Status is written, never inherited: INSERT names the column and binds status_to_str so the enum stays the one vocabulary"
    - "Schema repair is additive: a new numbered migration, never an edit to 0001_init.sql"

key-files:
  created:
    - crates/storage/migrations/0005_session_status_default_idle.sql
  modified:
    - crates/storage/src/lib.rs
    - crates/storage/tests/postgres.rs
    - bins/server/tests/api.rs

key-decisions:
  - "The fix lives in storage, not the client: send_plan's queue on Active is load-bearing (T-04-31) and creation never wrote the state it assumes."
  - "Migration 0005 leaves updated_at alone — a boot repair is not user-visible activity and would reorder the sidebar."
  - "The 0005 backfill and 04-13's reset_orphaned_sessions share one predicate, executor_device_id IS NULL, because a device owns its session's status."
  - "No protocol bump: the wire shape is unchanged, only the initial value."

patterns-established:
  - "Two-sided default: the writer and the column default are asserted independently, so a forgotten column cannot silently reintroduce Active."

requirements-completed: [SESSION-05]

# Metrics
duration: 3min
completed: 2026-11-20
---

# Phase 4 Plan 11: A fresh session is idle, on the wire and in the database

**`create_session` now writes `status = idle` and migration 0005 moves the column default to idle, un-wedging the first message of every new session (04-UAT test 13).**

## Performance

- **Duration:** ~3 min
- **Started:** 2026-11-20T17:26:07Z
- **Completed:** 2026-11-20T17:28:54Z
- **Tasks:** 2
- **Files modified:** 4 (3 modified, 1 created)

## Accomplishments

- `PgStore::create_session` names `status` in its INSERT and binds `status_to_str(SessionStatus::Idle)`, so a created session can no longer inherit `active`.
- New migration `0005_session_status_default_idle.sql` sets `sessions.status DEFAULT 'idle'` and backfills rows left `active`/`waiting_for_permission`/`migrating` by an older build, restricted to `executor_device_id IS NULL`.
- `create_session_writes_idle_explicitly` pins both halves independently: the explicit write, and a raw `INSERT` that omits the column landing idle.
- `project_session_message_flow` now asserts `idle` both in the create response and after a turnless `POST /messages` — the cross-layer proof the client's queue gate relies on.
- `projects_and_sessions_round_trip` pinned `Active` before; it now pins `Idle`.

## Task Commits

Each task was committed atomically:

1. **Task 1: The failing tests — idle at creation, idle after a turnless POST, idle by default** — `27f4339` (test)
2. **Task 2: Write the status at creation, and move the column default with a new migration** — `0540c2f` (feat)

**Plan metadata:** `docs(04-11): complete idle-at-creation gap closure plan` (this commit)

## Files Created/Modified

- `crates/storage/src/lib.rs` — `create_session`'s INSERT names `status` and binds `status_to_str(SessionStatus::Idle)` (`:384-402`).
- `crates/storage/migrations/0005_session_status_default_idle.sql` — `ALTER COLUMN status SET DEFAULT 'idle'` plus the one-shot backfill; picked up by `sqlx::migrate!` with no code change.
- `crates/storage/tests/postgres.rs` — `Harness` keeps `database_url`; `projects_and_sessions_round_trip` flipped to idle; new `create_session_writes_idle_explicitly`.
- `bins/server/tests/api.rs` — `project_session_message_flow` asserts idle at creation and after the turnless POST.

## Red-first evidence

| Test | Before task 2 | After task 2 |
|------|---------------|--------------|
| `create_session_writes_idle_explicitly` | FAILED — `left: Active, right: Idle` at "create_session must write the status, not inherit a column default" | ok |
| `projects_and_sessions_round_trip` | FAILED — `left: Active, right: Idle` at "a session that has never run a turn is not busy" | ok |
| `project_session_message_flow` (api) | FAILED — `left: String("active"), right: "idle"` at "a new session has never run a turn" | ok |

## Verification

- `mbx test -p smutje-storage --test postgres` — **12 passed, 0 failed**. Postgres tests **actually ran** against a throwaway container (9.32 s, later 5.26 s); no `skipping Postgres tests` line was printed.
- `mbx test -p smutje-server --test api project_session_message_flow` — **1 passed** (Postgres ran; 1.05 s).
- `mbx clippy -p smutje-storage --all-targets -- -D warnings` — clean.
- `mbx fmt --all -- --check` — clean after `mbx fmt -p smutje-server -p smutje-storage`.
- `git diff --stat crates/storage/migrations/0001_init.sql` — empty; the change is one new numbered file.

## Decisions Made

- **Storage, not client.** `send_plan`'s queue on `Active` is correct and load-bearing (`docs/decisions.md` T-04-31); the defect was that `create_session` never wrote the state that rule assumes. The client is untouched in this plan.
- **`updated_at` deliberately not bumped** by the backfill: the reset is not user-visible activity, and bumping it would reorder every stale conversation in the sidebar and project list.
- **Device-assigned rows excluded.** A remote executor owns its session's status and `handoff::reclaim_sessions` repairs it; the predicate is shared with 04-13's `reset_orphaned_sessions`.
- **No protocol bump.** Only the initial value changes; the wire shape does not.

## Deviations from Plan

None — the plan executed exactly as written. Two *environment* adjustments were needed to make the Postgres-backed tests run instead of skip (see Issues Encountered); neither touches repository files.

## Issues Encountered

- **The Postgres tests skipped at first** (a skip is not a pass). `testcontainers` looks for `/var/run/docker.sock`, but this machine runs Rancher Desktop at `unix:///Users/scheffel.m/.rd/docker.sock`, so the tests printed `skipping Postgres tests: cannot start container: Socket not found`. Re-ran with `DOCKER_HOST=unix:///Users/scheffel.m/.rd/docker.sock`.
- **Image pull then failed with a 401** (`postgres:11-alpine`, Docker Hub credentials rejected by the local Docker config). `postgres:16-alpine` was already in the local image store, so it was tagged locally as `postgres:11-alpine` (`docker tag`) — no pull, no repo change — and the container then started. The `testcontainers` default tag is what the test harness asks for; nothing in the tree changed.
- Net effect: every Postgres test reported here **ran**, including the container start (1–9 s per run), and none printed a skip.

## User Setup Required

None. (For local runs of the Postgres suites, export `DOCKER_HOST=unix:///Users/scheffel.m/.rd/docker.sock` — a machine-level convenience, not a project requirement, so it is not written into the tree.)

## Next Phase Readiness

- 04-12 can rely on `Idle` at creation: it starts from a session that has never run a turn and asserts that explicitly.
- 04-13's `reset_orphaned_sessions` should reuse the predicate here verbatim (`active`/`waiting_for_permission`/`migrating` with `executor_device_id IS NULL`); the migration comment already points at it.
- Existing databases are repaired when 0005 runs at startup; a session the user already wedged on `Active` becomes `idle` on the next server start.

---

*Phase: 04-session-interaction-and-shell*
*Completed: 2026-11-20*

## Self-Check: PASSED

- `crates/storage/src/lib.rs` — FOUND, contains the new INSERT with `status`
- `crates/storage/migrations/0005_session_status_default_idle.sql` — FOUND
- `crates/storage/tests/postgres.rs` — FOUND, contains `create_session_writes_idle_explicitly`
- `bins/server/tests/api.rs` — FOUND, contains the turnless-POST idle assertion
- Commit `27f4339` — FOUND
- Commit `0540c2f` — FOUND
