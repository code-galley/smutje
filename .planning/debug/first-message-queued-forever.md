---
status: diagnosed
trigger: "it says queued from dev when i send the message"
created: 2026-11-20T00:00:00Z
updated: 2026-11-20T00:00:00Z
goal: find_root_cause_only
---

## Current Focus

hypothesis: A session is created with the DB default `status = 'active'`, which the client
  (correctly, by its own contract) reads as "a turn is in flight", so the composer queues the
  first message into a queue that can only flush on `Idle` — a state a session that never ran a
  turn never reaches.
test: Trace every writer of `sessions.status`, every reader in the client, and the one path that
  could move a fresh session out of `Active`.
expecting: No writer transitions a fresh session to `Idle`; no client-visible signal other than
  `status` can distinguish "fresh" from "turn running".
next_action: none — diagnosed; hand off to planner.

## Symptoms

expected: In a brand-new session, typing a message and pressing Enter posts it (`POST
  /api/v1/sessions/{id}/messages`) and starts an agent turn.
actual: The composer instead shows a queued line ("Queued from dev: …"); no POST is made, no turn
  starts, and the session stays WORKING/Active indefinitely. The queued text cannot be recovered by
  waiting or by re-opening the session.
errors: none — no error is surfaced. The queued line is the only feedback.
reproduction:
  1. `POST /api/v1/projects`, then `POST /api/v1/sessions` (response carries `"status":"active"`).
  2. Open the session in the client; the composer chip reads WORKING and the sidebar reads
     "running".
  3. Type text, press Enter.
  4. Observe: "Queued from dev: …" appears above the composer; no message is posted; no turn runs.
  5. Workaround proven by hand: make a turn finish by some other route (session → Idle); the
     composer then sends normally.
started: phase 4, plan 04-04 (commit `444a38f`), which introduced `SendPlan::Queue`. Before that
  the first message was posted directly, which is why earlier-phase UAT could send.

## Status lifecycle (as the code actually drives it)

```
POST /api/v1/sessions
  routes/sessions.rs:24  create_session(NewSession{..})
  storage/lib.rs:381-393  INSERT INTO sessions (id, project_id, title, agent, model) ...
                          (status column omitted)
  migrations/0001_init.sql:38  status text NOT NULL DEFAULT 'active'
  ──► status = Active          <-- NO CODE SETS THIS; the DB default does
      no event is appended; nothing publishes SessionUpdated

POST /api/v1/sessions/{id}/messages   (role == user ⇒ starts_turn)
  routes/messages.rs:76-88  append message + publish message_created   (always, unconditionally)
  routes/messages.rs:95-97  turn::maybe_start(&state, &session)
    turn.rs:21-23   no model and no default model        → return        (status unchanged)
    turn.rs:27-36   assigned to an ONLINE device         → return        (device owns status)
    turn.rs:39-46   already in active_sessions           → return        (message stranded)
    turn.rs:49-61   otherwise spawn(run_turn)
      run_turn: config load, provider registry, tooling, sync, sandbox  (seconds)
      crates/agent/src/run.rs:133-136  set_session_status(Active) + SessionUpdated
      ... steps, tools ...
      agent_support.rs:244             WaitingForPermission + SessionUpdated  (permission ask)
      agent_support.rs:282             Active              + SessionUpdated  (decision)
      crates/agent/src/run.rs:138-145  set_session_status(Idle) + SessionUpdated
      turn.rs:50-56                    error arm: agent_store.set_session_status(Idle) + SessionUpdated
```

Notes:
- `ServerAgentStore::set_session_status` (`agent_support.rs:85-111`) is the writer the agent loop
  uses, and it publishes `SessionUpdated`, so the client hears every turn transition.
- The permission broker's `set_status` (`agent_support.rs:189-207`) publishes `SessionUpdated`
  too.
- `handoff.rs` writes `Migrating` and back to `Idle` through `state.store` with **no**
  `SessionUpdated` (only `HandoffProgress` and `ExecutorStatusChanged`), so a connected client never
  observes a handoff's status transitions — it only reads them from a fresh list/get.
- `routes/executors.rs:264-276` lets a remote executor PATCH any status, with no event published
  either.
- `SessionStatus::Archived` is never written by any code path.
- There is **no** startup reconciliation: `active_sessions` is an in-memory `HashSet`
  (`state.rs:64`) that starts empty, and the broker's pending-prompt map starts empty, but the
  `sessions` table keeps whatever it held at shutdown.

Reader summary (who treats `Active` as what):

| Reader | File | Meaning it assumes |
|---|---|---|
| `send_plan` | `bins/client/src/app.rs:113` | turn in flight → queue |
| `flush_ready` | `bins/client/src/app.rs:160` | not Idle → never flush |
| `SessionState::is_streaming` | `bins/client/src/reducer.rs:333` | Active is a precondition for streaming |
| `observe_session` | `bins/client/src/app.rs:772` | Active = the turn started |
| composer chip | `bins/client/src/ui/text.rs:112` | "WORKING" |
| sidebar row | `bins/client/src/ui/sidebar.rs:298` | "running" / "running on {device}" |
| devcli e2e wait | `bins/devcli/src/agent_e2e.rs:159-163` | Idle = turn finished |
| protocol doc comment | `crates/protocol/src/model.rs:124` | "may run and accepts messages" (the odd one out) |

## Evidence

- timestamp: 2026-11-20
  checked: `crates/storage/src/lib.rs:381-393`
  found: `INSERT INTO sessions (id, project_id, title, agent, model)` omits `status`, so every new
    session takes the column default.
  implication: no application code chooses the initial status; the schema does.

- timestamp: 2026-11-20
  checked: `crates/storage/migrations/0001_init.sql:38` and `ls migrations/`
  found: `status text NOT NULL DEFAULT 'active'`; migrations are `0001`–`0004`, none alters the
    sessions default or backfills rows.
  implication: the default is `active` today and there is no migration that has ever changed it.

- timestamp: 2026-11-20
  checked: `bins/server/src/routes/sessions.rs:17-34`
  found: `create` calls `create_session` and returns it; it appends no event and publishes nothing.
  implication: the client learns `Active` from the create response / session list only, never from
    a status transition.

- timestamp: 2026-11-20
  checked: every `SessionStatus::` write in the workspace
  found: `Active` is written only by `crates/agent/src/run.rs:135` (turn start) and
    `bins/server/src/agent_support.rs:282` (after a permission answer). No other code sets it.
  implication: `Active` is written by the agent loop exactly when a turn begins — creation is the
    only place it appears without a turn.

- timestamp: 2026-11-20
  checked: `bins/client/src/app.rs:96-124` (`send_plan`) and the call site `:669-698`
  found: `submit_composer` passes `known = self.session.session.is_some()`; for a session selected
    from the create response that is `true`, and `status()` is `Active` → `SendPlan::Queue`. The
    text is moved into `composers[session].queue` and the buffer is cleared.
  implication: the first keystroke never reaches `post_message`; no `send_pending` is set.

- timestamp: 2026-11-20
  checked: `bins/client/src/app.rs:156-170` (`flush_ready`) and `:789-812` (`flush_queue`)
  found: flush requires `known && !send_pending && queued > 0 && !streaming && status == Idle`.
    A fresh session is Active, so flush returns immediately, every poll, forever. There is no
    deadline or liveness escape on that branch (the only deadline, `TURN_START_GRACE_SECS`, guards
    the *other* fallback).
  implication: the queue cannot self-heal; the wedge is permanent for the life of the session.

- timestamp: 2026-11-20
  checked: `bins/client/src/live.rs:247-297` and `bins/client/src/app.rs:899-951`
  found: the live socket only folds events into `SessionState`; nothing re-fetches
    `GET /api/v1/sessions/{id}`, and no event is produced for a session that never runs a turn.
  implication: there is no polling path that could later correct a wrong initial status.

- timestamp: 2026-11-20
  checked: `crates/protocol/src/event.rs:31-116`
  found: the event set is `MessageCreated/Updated`, `PartDelta`, `SessionUpdated`,
    `PermissionAsked/Resolved`, `HandoffProgress`, `ExecutorStatusChanged`, `Usage`,
    `SessionCompacted`, `FileDiff`, `SyncCheckpoint`. There is no `TurnStarted`/`TurnFinished` and
    no per-session "busy" field on `Session`.
  implication: `Session.status` is the only client-visible in-flight signal; the protocol offers no
    alternative a client could switch to without a protocol change.

- timestamp: 2026-11-20
  checked: `bins/server/src/state.rs:64` and its three readers
    (`turn.rs:39,58`, `handoff.rs:176-183`, `routes/executors.rs:109-113`)
  found: `active_sessions: Arc<StdMutex<HashSet<SessionId>>>` is the authoritative local
    "turn is running" set, but it is only used for the maybe_start guard, the handoff pause check,
    and the executor-count display. No client-facing endpoint exposes it.
  implication: the truth exists server-side but is not on the wire; per-session it must be
    projected through `status`.

- timestamp: 2026-11-20
  checked: `bins/server/src/turn.rs:20-62` and `bins/server/src/routes/messages.rs:76-102`
  found: the POST succeeds (201) and the message is stored/published *before* `maybe_start` runs.
    When a turn is already in flight, `maybe_start` logs "message left for the next turn" and
    returns; nothing re-reads the message later. When no model is configured it returns even
    earlier.
  implication: "send and let the server reject it" is not an available client strategy — a
    mid-turn POST is silently stranded. This is why the client queue exists at all.

- timestamp: 2026-11-20
  checked: `docs/decisions.md:1521-1546` and `:1747-1780`
  found: both entries assert "`Active` alone means 'turn running'" and justify queueing on `Active`
    without `streaming`, because `streaming` is false pre-first-token and during inter-step gaps.
    Neither entry considers a session whose `Active` predates any turn.
  implication: the client's rule is deliberate and correct *given* `Active` means in flight; the
    invariant it relies on is what creation violates. The fix belongs where the invariant is
    broken, not in the rule.

- timestamp: 2026-11-20
  checked: `crates/protocol/src/model.rs:120-135`
  found: `Active`'s doc says "The agent may run and the session accepts messages"; `Idle` says
    "No work in flight; waiting for the next user message". `Active` is also the enum's
    `#[default]`.
  implication: the doc comment reads like a fresh session should be `Active`, but every consumer
    reads it as in flight. The comment is stale/misleading relative to the implemented contract;
    it should be corrected to "a turn is in flight". `SessionStatus::default()` is not called
    anywhere today (grep), so `#[default]` is currently inert.

- timestamp: 2026-11-20
  checked: `git log --oneline -- bins/client/src/app.rs`, `git log -S "SendPlan::Queue"`
  found: `444a38f feat(04-04): hold a per-session draft and a client-side queue` is the commit that
    introduced `SendPlan::Queue`; no earlier client could queue.
  implication: matches the reported "it used to work in UAT".

- timestamp: 2026-11-20
  checked: `bins/server/tests/api.rs:159-234`, `crates/storage/tests/postgres.rs:76-133`
  found: `project_session_message_flow` asserts `session["status"] == "active"` right after
    creation (api.rs:198), and `projects_and_sessions_round_trip` asserts
    `session.status == SessionStatus::Active` (postgres.rs:121).
  implication: the wrong behaviour is currently *pinned by tests*; both assertions must flip to
    `Idle`, and the API test should additionally assert the turnless POST leaves it Idle.

## Eliminated

- hypothesis: the client could detect the absence of a turn from another signal it already has
  (streaming, checkpoints, event count, a live turn id), so only the client needs fixing.
  evidence: `streaming` is set only by `PartDelta` and false for the whole pre-first-token window
  and every inter-step gap (`decisions.md:1528-1536`); `checkpoints` only increments after a
  completed turn; there is no turn id, no `TurnStarted` event, and no `turn_running` field on
  `Session`; the live socket never re-fetches metadata. A fresh session is byte-identical to a
  turn that has just been accepted but has not emitted its first event — the client cannot tell
  them apart, which is exactly why `send_plan` refuses to gate on `streaming`.
  timestamp: 2026-11-20

- hypothesis: the queue would eventually flush through the `Idle` fallback, so the symptom is
  merely a delay.
  evidence: `flush_ready` (`app.rs:156-170`) returns false while `status != Idle`; no branch has a
  timeout. `TURN_START_GRACE_SECS` only guards `awaiting_turn`, which is cleared the moment
  `Active` is observed (`app.rs:768-782`), so even that deadline does not help. Confirmed by the
  user's report and the hand workaround (only a real turn finishing changes the status).
  timestamp: 2026-11-20

- hypothesis: a later `SessionUpdated` or a metadata poll corrects the stale `Active`.
  evidence: `routes/sessions.rs` publishes no event at creation; `live.rs` only folds events;
  nothing in the client polls `GET /sessions/{id}`. For a session that never runs a turn, no event
  is ever appended.
  timestamp: 2026-11-20

- hypothesis: the client should stop queueing on `Active` and rely on the server to reject a
  mid-turn POST.
  evidence: `routes/messages.rs` stores and publishes the message *before* `maybe_start`, and
  `maybe_start` returns silently when a turn is already in flight (`turn.rs:39-46`) or when no
  model is configured (`:21-23`). There is no 409 and no retry — the POST is a silent strand.
  `docs/decisions.md` records this as the reason the client queue exists.
  timestamp: 2026-11-20

- hypothesis: the defect is that `Active` is the enum's `#[default]`, so some `Default::default()`
  path fabricates it.
  evidence: `SessionStatus::default()` is called nowhere in the workspace (grep). The value comes
  from the SQL column default, not from Rust.
  timestamp: 2026-11-20

## Root cause

`PgStore::create_session` does not write `status` (`crates/storage/src/lib.rs:381-393`), so a new
session inherits `DEFAULT 'active'` (`crates/storage/migrations/0001_init.sql:38`). Every consumer
of `SessionStatus` — the client's queue (`app.rs:113`), its flush gate (`app.rs:160`), the composer
chip "WORKING", the sidebar "running", and the protocol's own description of `Idle` — reads
`Active` as "a turn is in flight". The client therefore decides the first message must be queued,
and the only state that can release the queue (`Idle`) is written exclusively by
`AgentLoop::run` at the end of a turn (`crates/agent/src/run.rs:138-145`). No turn is running and
none can start, because the message that would start one is sitting in the client queue. The
wedge is total and permanent: nothing times out, nothing re-polls the status, and the queued text
is in-memory only, so a client restart silently loses it.

Secondary but same shape: the server never reconciles statuses at startup. `active_sessions`
(`state.rs:64`) and the broker's pending-prompt map are both in-memory and start empty, so after
any restart, every session left in `Active` or `WaitingForPermission` is unreachable — and
`WaitingForPermission` sits on the *same* queueing branch (`app.rs:113`) with the flush gate shut
(`app.rs:160`), producing an identical "queued forever" dead end even where the broker could never
be answered again.

## Files involved

- `crates/storage/migrations/0001_init.sql:38` — `status text NOT NULL DEFAULT 'active'`: the
  origin of the value. No later migration changes it.
- `crates/storage/src/lib.rs:370-395` — `create_session` omits `status` from the INSERT, making
  the schema the sole author of the initial lifecycle state.
- `crates/protocol/src/model.rs:120-135` — `Active`'s doc comment ("may run and accepts messages")
  contradicts every consumer's reading ("in flight"); `#[default] Active` is currently inert but is
  a trap.
- `bins/client/src/app.rs:96-124` — `send_plan` queues on `Active || WaitingForPermission`; correct
  given an honest status, fatal given the fabricated one.
- `bins/client/src/app.rs:156-170` — `flush_ready` needs `Idle`; no liveness escape on that
  branch, so the queue cannot self-heal.
- `bins/client/src/app.rs:669-698` — `submit_composer` moves the text into the queue and clears
  the composer; this is where the user's text leaves the input.
- `bins/client/src/reducer.rs:311-334` — `status()` defaults to `Active`, and `is_streaming()`
  requires `Active`; both inherit the ambiguity.
- `bins/client/src/ui/composer.rs:493-498` — `queued_line` produces the reported "Queued from
  {author}: …" text.
- `bins/client/src/state.rs:1032-1055` — `QueuedMessage` / `SessionComposer.queue` are in-memory
  and not persisted, so the wedged text is lost on restart.
- `bins/server/src/turn.rs:20-62` — `maybe_start` may accept a turn, skip it (no model, remote
  executor, already running), and never writes `Active` for the accepted case; `run_turn` does
  expensive setup before `AgentLoop::run` publishes it.
- `bins/server/src/routes/messages.rs:76-102` — stores and publishes the message before
  `maybe_start`; the POST always returns 201, so a stranded message is invisible to the client.
- `crates/agent/src/run.rs:131-147` — the only place a turn's `Active`/`Idle` pair is written.
- `bins/server/src/agent_support.rs:85-111`, `:189-207`, `:244`, `:282` — status writes that do
  publish `SessionUpdated` (the client's only status feed).
- `bins/server/src/handoff.rs:74-95`, `:137-143` — writes `Migrating`/`Idle` with no
  `SessionUpdated`; `reclaim_sessions` only repairs `Migrating`.
- `bins/server/src/routes/executors.rs:264-276` — remote executor PATCHes any status with no event.
- `bins/client/src/ui/text.rs:112`, `bins/client/src/ui/sidebar.rs:298-313` — the visible
  consequence: "WORKING" and "running" on a session that has never run.
- `docs/decisions.md:1521-1546`, `:1747-1780` — the reasoning that assumes `Active` implies a turn.

## Hypotheses considered

1. **CONFIRMED** — created-as-`Active` + client queue keyed on `Active` + flush keyed on `Idle` =
   permanent queue. (Root cause above.)
2. **ELIMINATED** — another client signal (streaming / checkpoint / turn id) distinguishes a fresh
   session from a just-started turn. It does not exist; a fresh session and a pre-first-token turn
   are indistinguishable on the wire.
3. **ELIMINATED** — the queue is only delayed and flushes on the `Idle` fallback. The fallback
   requires `Idle`, which never arrives.
4. **ELIMINATED** — the server rejects/serialises mid-turn posts, so the client could just send.
   The POST succeeds and the message is silently stranded.
5. **ELIMINATED** — a later event or poll corrects the status. Nothing appends events for a
   never-run session, and the client does not poll metadata.
6. **CONSIDERED, REJECTED as the fix** — the protocol says `Active` means "may run and accepts
   messages", so creation is right and the client is wrong. Rejected because eight readers across
   three binaries treat `Active` as in flight; making the client reinterpret it would require a new
   wire signal (protocol change) and would leave the sidebar, the chip, and devcli lying. Correcting
   the comment and the initial value is the smaller, coherent change.

## Layer decision

**The fix is owned by the server/storage layer (option a), with one small server-side addition
(a3). It is not a client change.**

Rationale:

- `Active` is already the *de facto* "turn in flight" wire value: the composer chip, the sidebar,
  `is_streaming`, the queue, the flush gate, and devcli's completion wait all read it that way, and
  the agent loop writes it at exactly turn start. The one writer that disagrees with that contract
  is the schema default. Fixing the writer restores the invariant every reader already assumes,
  including readers that are not this client (devcli, executors, future controllers).
- The client rule "queue on `Active` even when nothing streams" is deliberate and load-bearing
  (`T-04-31`, `docs/decisions.md:1528-1536`): narrowing it to `streaming` would strand messages in
  the pre-first-token window and in every tool/provider gap. Any client-only fix therefore has to
  invent a heuristic ("no checkpoint yet", "no events yet") that is false for a genuine turn and
  would make the second message of a real first turn post into a running turn. Worse than the bug.
- The client cannot see `active_sessions`; making it visible would be a protocol addition
  (`Session.turn_running` or a new event), which is a bigger, versioned change for no gain once the
  initial status is honest.
- "Both" is only warranted in the sense of (a3) below: setting `Active` synchronously when the
  server accepts a turn. Today `maybe_start` spawns `run_turn`, which loads config, builds the
  provider registry, initialises tooling, fetches sync state, and creates a sandbox *before*
  `AgentLoop::run` publishes `Active`. With creation fixed to `Idle`, that window re-opens the
  original symptom for a fast second message (`maybe_start` would find the session already in
  `active_sessions` and strand it). Writing `Active` inside `maybe_start` right after the
  `active_sessions.insert` succeeds — and publishing `SessionUpdated` there — closes the window
  and makes `Active` mean "a turn has been accepted and has not finished", which is exactly what
  every reader wants.

Concretely (for the planner; no code changed here):

1. `PgStore::create_session` writes `status` explicitly as `idle` in the INSERT (and `RETURNING`
   it, as it already does). Do not depend on a column default for a semantic value.
2. New migration (`0005_*.sql`): `ALTER TABLE sessions ALTER COLUMN status SET DEFAULT 'idle'`,
   plus a one-shot backfill for rows that cannot possibly be running: `status = 'idle' WHERE status
   IN ('active', 'waiting_for_permission') AND executor_device_id IS NULL`. Migrations run before
   the server serves requests, and both `active_sessions` and the broker's pending map are empty
   then, so a server-executed turn cannot be in flight.
3. Startup reconciliation in `AppState::from_store` (or immediately after the store connects), with
   the same predicate, so every restart heals wedges left by an older build — this is what repairs
   the user's current session without asking them to discard it. Leave device-assigned sessions
   alone: a remote executor may genuinely still be running them, and it owns their status
   (`PATCH /executors/sessions/{id}/status`).
4. `maybe_start`: on the path that actually spawns `run_turn`, write `Active` (through the
   publishing path, i.e. append `SessionUpdated`) *before* the spawn, and keep the existing early
   returns (no model / remote executor / already running) status-neutral. `AgentLoop::run`'s own
   `Active` write becomes redundant but harmless; the `Idle` writes must stay.
5. Docs only: correct `SessionStatus::Active`'s doc comment to "a turn is in flight" and record the
   invariant in `docs/decisions.md` (a fresh session is `Idle`; `Active` is written only when a
   turn is accepted). Do **not** change the protocol version — the wire shape is unchanged. Do not
   change `#[default]` on the enum in this fix (inert today; changing it is a separate decision).

Deliberately **not** doing: gating the client queue on `streaming`, on a checkpoint count, or on
"has this session ever been seen busy". Each reintroduces `T-04-31`.

## Tests that should pin this

Storage (`crates/storage/tests/postgres.rs`):
- `projects_and_sessions_round_trip` line 121 currently asserts `SessionStatus::Active` for a new
  session — flip to `Idle` with the message "a session that has never run a turn is not busy".
- Add `create_session_writes_idle_explicitly`: create, then `get_session`, assert `Idle`; and (if
  the schema default is kept) insert a row through raw SQL omitting `status` and assert it lands
  `Idle` too, so the migration's default is pinned.

Server API (`bins/server/tests/api.rs`):
- `project_session_message_flow` line 198: `assert_eq!(session["status"], "idle")`. Then after the
  existing `POST /messages` (the harness has `default_model: None`, so `maybe_start` returns at
  `turn.rs:21-23`), add `GET /api/v1/sessions/{id}` → still `"idle"`. That single pair is the
  regression test for this gap: a fresh session is idle, and a turnless POST leaves it idle, so a
  client that queues on `Active` will send.
- New `a_turn_moves_the_session_from_idle_to_active_and_back`: build the harness with a mock
  script (`settings.mock_script = Some(<temp JSON>)`, `settings.default_model =
  Some("mock/mock-model")` — see `bins/server/src/mock.rs` for the format), create project +
  session, assert `idle`, POST a user message, then poll
  `GET /api/v1/sessions/{id}/events` (the log is durable; no socket race) until a `session_updated`
  payload with `status == "active"` and later one with `"idle"` appear. Assert the assistant reply
  exists. This is the end-to-end shape a real client relies on.
- New `a_restart_does_not_leave_a_server_session_busy`: with a shared `PgStore`, `set_session_status`
  a session to `Active` (and another to `WaitingForPermission`), build a second `AppState` from the
  same store, assert both read back `Idle`; and assert a session with `executor_device_id = Some(..)`
  keeps its status. Pins the boot reconciliation and its one deliberate exception.

Client (`bins/client/src/app.rs`, tests module):
- `an_idle_session_does_not_queue` (`:1607`) and `the_send_decision_covers_every_branch` (`:1444`)
  already pin the client contract for `Idle` → `Send`; they pass today and must keep passing. No
  client change is planned, so no new client test is strictly required.
- Add a comment (not a test) to `send_plan` recording the cross-layer invariant: "`Active` is
  trustworthy because the server creates sessions `Idle` and writes `Active` only when a turn is
  accepted — pinned by `bins/server/tests/api.rs::project_session_message_flow`." Otherwise the
  next reader will re-litigate gating on `streaming`.
- Truly end-to-end through the client is not currently possible: `bins/client` has no integration
  test harness (`ls bins/client` → `src`, `dist`, `Cargo.toml`; the existing "app" tests use
  `offline_app`, where `task::spawn` returns `None`). The cheapest real seam if the planner wants
  one: a `bins/client/tests/first_message.rs` that starts the axum app (dev-dependency on
  `smutje-server`) and drives `ClientApp::submit_composer` under `#[tokio::test]`. Cargo does not
  build dev-dependencies for the `wasm32` target, so `mbx` wasm checks stay green — but it is a
  heavy dependency edge; the two server assertions above cover the same invariant with far less
  machinery. The manual UAT row ("new session → type → Enter → the message posts and the turn
  starts; no queued line") should be added to the phase validation either way.

## Other first-use dead ends with the same shape

1. **`WaitingForPermission` after a restart — identical wedge, no user escape.** The status is set
   by the broker (`agent_support.rs:244`) and only cleared when the in-memory `pending` map is
   answered or times out. After a restart the map is empty, so nothing can answer; the composer
   queues on that status (`app.rs:113`) and the flush gate is shut (`app.rs:160`). The UI does show
   a banner (`ui_session.rs:291-297`), but it offers no action. The startup reconciliation in
   item 3 above fixes this too; the alternative is a "reset to idle" control, which is worse.
2. **A session left `Migrating` by a dead handoff.** `CreateSessionRequest` has no executor field
   (`crates/protocol/src/api.rs:31-43`), so a new session is always server-side; a session only
   becomes device-assigned through `handoff::move_session` (`set_session_executor`). If the process
   dies between `set_session_status(Migrating)` (`handoff.rs:74-78`) and the closing
   `set_session_status(Idle)` (`:91-95`), the row stays `Migrating`. `reclaim_sessions` repairs
   that only when the assigned device is later reaped (`handoff.rs:137-143`); a server-killed
   handoff that had not yet reassigned the device is not repaired at all. `send_plan` *sends* on
   `Migrating` (it only queues on `Active`/`WaitingForPermission`) while `flush_ready` refuses it,
   so a submit posts into a session the server may then run concurrently with the intended target.
   Not a dead end like the reported one, but the same class of stale-status damage and worth folding
   into the startup reconciliation (`UPDATE … SET status='idle' WHERE status='migrating' AND
   executor_device_id IS NULL`) plus a consistency rule for `send_plan` vs `flush_ready`.
3. **The queue only advances for the selected session.** `flush_queue` reads
   `self.selected_session` (`app.rs:789-812`), so a message queued in session A flushes only while
   A is open. If the user queued in A (because A looked busy), switched to B, and never returns,
   A's message never posts even after A goes Idle. It does self-heal on reopening A, so it is
   milder than the reported bug — but it is the same "queued, not sent" experience and should be a
   known limitation (or a follow-up: flush every session with a queue and a known status).
4. **Queued text is not persisted.** `SessionComposer.queue` lives in `ClientApp`
   (`state.rs:1044-1055`) and is deliberately volatile (`docs/decisions.md:1541-1544`). Combined
   with the wedge, a client restart silently deletes what the user typed with no indication it was
   ever queued. If the create-status fix ships, this stays a documented trade-off rather than a
   data-loss path; a toast on restart would be out of scope.
5. **`Archived` is unreachable** (no writer anywhere). Harmless today, but the sidebar/chip handle
   it, so a future archive route must remember that `Archived` sessions must not enter the queue
   branch and that `send_plan` will happily post into them (`send_plan` only queues on
   `Active`/`WaitingForPermission`).
