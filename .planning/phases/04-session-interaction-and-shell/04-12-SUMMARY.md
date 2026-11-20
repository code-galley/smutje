---
phase: 04-session-interaction-and-shell
plan: 12
subsystem: api
tags: [axum, postgres, tokio, broadcast, session-status, testcontainers]

# Dependency graph
requires:
  - phase: 04-session-interaction-and-shell
    provides: "04-11 — sessions are created `idle`, so `Active` can mean 'a turn is in flight'"
  - phase: 04-session-interaction-and-shell
    provides: "04-04 — the client queue keyed on `Active`/`WaitingForPermission`"
provides:
  - "`maybe_start` publishes `SessionUpdated { status: Active }` through the agent store before it spawns the turn"
  - "the api harness keeps `state` and `store` and takes a settings hook"
  - "`an_accepted_turn_is_marked_active_before_it_runs` — an ordering assertion on the hub, not a timing"
  - "`a_turn_moves_the_session_from_idle_to_active_and_back` — the mock turn's idle → active → idle loop pinned from the event log"
affects: [04-13, 04-14, devcli completion wait, client composer chip, sidebar status]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Acceptance is a published status write: `agent_store.set_session_status` after the in-memory guard and before the spawn"
    - "Ordering tests on the current-thread runtime read the hub with `try_recv` and never await, so they assert order rather than timing"
    - "Turn tests pin the model to `mock/mock-model`; the registry registers only the mock, so no real provider is reachable"

key-files:
  created: []
  modified:
    - bins/server/src/turn.rs
    - bins/server/tests/api.rs

key-decisions:
  - "The acceptance write goes through `ServerAgentStore::set_session_status`, not `PgStore`, because only the agent store appends and publishes `SessionUpdated` — the client's only status feed."
  - "A failed acceptance write is logged and the turn still spawns: `AgentLoop::run` writes `Active` again before the first model call, and dropping a message over a status write would be worse than a short idle window."
  - "The harness keeps `state` and `store` but deliberately not the database URL; 04-13 adds the URL when its restart test builds a second `AppState`."

patterns-established:
  - "Refusals are status-neutral: no model, an online remote executor and an already-running turn return before any status write."

requirements-completed: [SESSION-05]

# Metrics
duration: 2min
completed: 2026-11-20
---

# Phase 4 Plan 12: An accepted turn is active on the wire before it runs

**`maybe_start` now publishes `SessionUpdated { status: Active }` the moment it accepts a turn, closing the multi-second idle window in which a client's second message was queued and then stranded**

## Performance

- **Duration:** 2 min
- **Started:** 2026-11-20T17:29:46Z
- **Completed:** 2026-11-20T17:31:27Z
- **Tasks:** 3
- **Files modified:** 2

## Accomplishments

- `maybe_start` (`bins/server/src/turn.rs:48-63`) writes `SessionStatus::Active` through `ServerAgentStore::set_session_status` after the `active_sessions` insert and before `tokio::spawn`, so the status is written and published before config loading, provider construction, tooling init, sync and sandbox creation run.
- The three refusal paths (no model, online remote executor, already in `active_sessions`) still return without touching the status, so `project_session_message_flow` still sees a turnless POST leave the session `idle`.
- A deterministic red-then-green test states the invariant as an ordering, not a race: `try_recv` on the hub immediately after `maybe_start` returns sees the event before the spawned future is polled once.
- A lifecycle guard drives a real mock turn end to end and asserts both halves a client depends on — the `active` that makes it queue and the `idle` that releases the queue — plus the assistant reply, so a turn that failed before producing output cannot pass.

## Task Commits

Each task was committed atomically:

1. **Task 1: The failing test — an accepted turn is published active before the work starts** - `3adc13d` (test)
2. **Task 2: `maybe_start` marks an accepted turn active, before the spawn** - `e9e7398` (feat)
3. **Task 3: The lifecycle guard — idle, then active, then idle again** - `07dd576` (test)

**Plan metadata:** `docs(04-12): complete accepted-turn-active gap closure plan` (this commit)

## Files Created/Modified

- `bins/server/src/turn.rs` — the synchronous, published `Active` write in `maybe_start`, with the window it closes named in the comment; a failure logs and the turn still spawns.
- `bins/server/tests/api.rs` — `Harness { app, state, store, _container }`, `harness_with_settings(web_dir, configure)` behind the unchanged `harness()`/`harness_with_web()` wrappers, plus `an_accepted_turn_is_marked_active_before_it_runs` and `a_turn_moves_the_session_from_idle_to_active_and_back`.

## Red assertion, recorded

Task 1's test failed on the unfixed tree at exactly the intended point:

```
panicked at bins/server/tests/api.rs:324:10:
an accepted turn must publish SessionUpdated before it spawns: Empty
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 12 filtered out; finished in 1.03s
```

After task 2 the same test passes, and `health_and_metadata_are_public` and `project_session_message_flow` pass unchanged through the harness refactor.

## Mock turn's observed status sequence, recorded

`a_turn_moves_the_session_from_idle_to_active_and_back` polls `GET /api/v1/sessions/{id}/events` and saw, in order:

```
session_updated active   (maybe_start's acceptance write — the new one)
session_updated active   (AgentLoop::run's own write, now redundant but harmless)
session_updated idle     (the turn finished; this is what releases the client's queue)
```

The poll re-lists the whole log each iteration, so a raw dump can repeat a status it has already seen (`["active","active","active","idle"]` was observed once); the test tracks `seen_active` and only accepts an `idle` that follows an `active`, so duplicates cannot change the verdict.

## Decisions Made

- The acceptance write uses `agent_store`, not `state.store`: only the agent store appends `SessionUpdated` and publishes it, and the client reads the event, not the row.
- The write is not fatal on error — the agent loop writes `Active` again before the first model call, and the cost of a failed status write must not be a dropped message.
- `Harness` stops discarding its `AppState` and `PgStore` but does **not** keep the database URL; nothing in this plan reads it, and `04-13` adds it when its restart test builds a second `AppState` from the same store.

## Deviations from Plan

None - plan executed exactly as written.

The observed status sequence was captured by temporarily printing the collected statuses under `--nocapture`, then reverting the print before the task commit; no debug output remains in the tree.

## Issues Encountered

None. The Postgres-backed tests genuinely ran: `DOCKER_HOST=unix:///Users/scheffel.m/.rd/docker.sock` was exported for every test invocation (testcontainers looks for `/var/run/docker.sock`, which is absent here), no image was pulled, and `--nocapture` showed zero `skipping server tests` lines.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- `04-13` can build a second `AppState` from `harness.store.clone()`; it still needs to add `database_url` to `Harness` (this plan left that field out on purpose).
- `Active` now truthfully means "a turn has been accepted and has not finished" for every reader — the client queue, `devcli`'s completion wait, the composer chip and the sidebar row.
- `AgentLoop::run`'s own `Active` write is now redundant; it was left in place deliberately, and the `Idle` writes that release the client's queue are untouched.

---

## Self-Check: PASSED

- `bins/server/src/turn.rs` contains `set_session_status(session_id, SessionStatus::Active)` before the spawn — FOUND.
- Both new tests exist in `bins/server/tests/api.rs` — FOUND.
- Commits `3adc13d`, `e9e7398`, `07dd576` — FOUND in `git log`.

*Phase: 04-session-interaction-and-shell*
*Completed: 2026-11-20*
