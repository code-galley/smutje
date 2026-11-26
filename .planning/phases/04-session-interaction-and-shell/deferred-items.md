# Deferred items — Phase 04

Out-of-scope findings noticed while executing this phase's plans. Not fixed here.

## 04-04

- `bins/client/src/api.rs:702` — `Api::patch_json` is used only by
  `#[cfg(not(target_arch = "wasm32"))]` methods (`executor_update_message`,
  `executor_set_status`) but carries no `cfg` of its own, so the wasm32 client
  build prints `warning: method patch_json is never used` (exit 0; the check
  passes). Pre-existing since `e60c0d1`; fixing it means either gating the
  helper with the same `cfg` or routing a browser call through it. Not related
  to SESSION-05, so it is recorded rather than changed in this plan.

## 04-13

- `bins/server/tests/executors.rs` — the suite is flaky under its own parallel
  load: `harness()` sets `settings.executor_timeout = 10ms`, and
  `LiveExecutor::is_stale` (`bins/server/src/executors.rs:47-51`) compares
  `Utc::now()` against a `last_seen_at` written at registration. Any >10 ms gap
  between `register` and the following assertion — one JSON round trip through
  the router, with 16 testcontainers starting at once — reads `offline`.
  Reproduced **without** this plan's changes: 2 of 3 runs of
  `mbx test -p smutje-server --test executors` on the `dd7868c` tree failed,
  naming `a_registered_executor_is_listed_and_can_take_a_session`
  (`executors.rs:307`, `online` vs `offline`) and
  `an_executor_cannot_write_to_a_session_it_does_not_own`; `--test-threads=1`
  passes 16/16 on both trees. Fixing it
  means a longer timeout in the executor harness or an injected clock; it is a
  test-harness timing problem, not a session-status one, so it is recorded here
  rather than changed in this plan.


## 04-14

- **Migrate `chrono` → `jiff` or `time`** — RUSTSEC-2026-0543: `chrono 0.4.45`
  is unmaintained and all versions are affected, so there is no upgrade. The
  phase gate closes with a documented ignore in `deny.toml` and a decision entry
  (`docs/decisions.md`, 2026-11-20), which is debt with a name rather than a
  fix. Replacement is a protocol change: `chrono`'s `DateTime<Utc>` appears in
  `crates/protocol`'s message and event types, so it needs a protocol version
  bump (additive rule, `AGENTS.md`) plus a story for stored timestamps and
  cached client sessions, across `crates/protocol`, `crates/storage`,
  `crates/sync`, `crates/agent`, `bins/server`, `bins/devcli` and
  `bins/client`. It does not belong in this gap closure. Tracked for its own
  phase; remove the `deny.toml` ignore in the same commit that drops the last
  `chrono` dependency.

## 04-15

- **`maybe_start`'s model guard is narrower than `resolve_model_id`'s chain.**
  `bins/server/src/turn.rs:21` starts a turn only when `session.model` or
  `settings.default_model` is set, while `pick_model_id`
  (`crates/agent/src/run.rs`) also honours the agent definition's model and the
  OpenCode config's `model`. On a server with no `SMUTJE_MODEL` but a
  `config.model`, clearing a session back to "server default" from the new
  picker stores the message and starts no turn — silently, by the deliberate
  rule recorded in `docs/decisions.md` (2026-11-19, "`maybe_start` starts nothing
  when the project has no model configured while the POST still succeeds"). Not
  changed here: fixing it means resolving the same chain in two places (or
  deleting the guard and letting `run_turn` report `NoModel` as a visible
  `Agent error:` reply), which is a decision about that rule, not about this
  picker.
- **`Session.agent` still has the identical dead button.** `ComposerAction`
  carries `pick_agent` (`ui/composer.rs:22`) and nothing consumes it, exactly as
  `pick_model` did before this plan. The `PATCH` body is shaped so `agent` is an
  additive field; it is deliberately not shipped here.


## 04-16

- **The queued-send failure arm clears the awaiting-turn deadline on any
  `ApiError`** (`bins/client/src/ui_session.rs`, the `poll_session` failure arm
  around `:80-94`): it re-inserts the text and sets `awaiting_turn_until = None`.
  That is right for a POST that never left, but an *ambiguous* failure — request
  delivered, response lost or timed out — means the server may have accepted the
  turn, and clearing the deadline lets the idle fallback retry the message into
  the turn that POST started: CR-03's stranding shape through a second door. Not
  fixed in 04-16 (it is a second site with its own reproduction), recorded so it
  is not mistaken for closed by T4's test.
- **The Queue branch arms only on the first enqueue**, by design (mirroring
  `armed_at`): later enqueues inherit the guard from the first arm or from
  `flush_ready`'s re-arm rather than refreshing it. Benign today because the
  guard is a liveness bound that `observe_session` clears when a turn goes live;
  a future change that re-arms per message must keep the baseline rule intact.

## 2026-11-26

- **A permission prompt cannot survive a restart, by design.** The broker is
  memory-only, so boot healing closes every open prompt with `DenyOnce`: the
  answer the user was about to give is lost and the call is denied. Making a
  prompt durable would need a reattachable executor, which the restart rule
  forbids; this is recorded as the accepted residual, not a bug.
