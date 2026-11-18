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
