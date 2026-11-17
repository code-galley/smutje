# Deferred Items — Phase 3

Out-of-scope discoveries logged during plan execution. Not fixed here
(`SCOPE BOUNDARY` in the executor deviation rules).

## 2026-11-17 — `Api::patch_json` is dead on wasm32 (pre-existing)

- **Found during:** 03-01 task 3's wasm32 gate (`mbx build -p smutje-client
  --target wasm32-unknown-unknown`).
- **Warning:** `method patch_json is never used` at `bins/client/src/api.rs:702`.
- **Why it is pre-existing:** every caller (`executor_update_message`,
  `executor_set_status`) is `#[cfg(not(target_arch = "wasm32"))]`, so the
  method is only read on native targets. Plan 03-01 changes neither `api.rs`
  nor any wasm gating; the warning is a property of `api.rs` alone.
- **Not fixed because:** unrelated to this plan's files, and the fix (a
  `cfg_attr` allow or a cfg on the method) is a client-API cleanup that no
  plan in this phase owns.
- **Impact:** none on the wasm build, which succeeds. The plan's no-warning
  gate is satisfied for every file this plan touched; the remaining warning
  is recorded here for the phase gate to pick up.
