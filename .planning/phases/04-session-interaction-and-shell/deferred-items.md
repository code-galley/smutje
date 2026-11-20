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
