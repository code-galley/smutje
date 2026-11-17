# Deferred items — Phase 1 (`01-typography-and-design-tokens`)

Findings recorded during plan execution that are **out of scope** for the plan
that found them (pre-existing, or caused by a sibling plan). Not fixed here.

## Plan 01-06

- **`bins/client/src/api.rs:702` — `patch_json` is dead code in the wasm32 build.**
  Both callers (`executor_update_message`, `executor_set_status`) are
  `#[cfg(not(target_arch = "wasm32"))]`, so `mbx build -p smutje-client --target
  wasm32-unknown-unknown` prints `warning: method `patch_json` is never used`.
  Pre-existing at `d1fa495` and unrelated to the spacing rename; the native
  `mbx clippy --workspace --all-targets -- -D warnings` gate is clean, and the
  plan's wasm check fails only on `error[E`/`could not compile`. Whoever owns
  the api module should either `#[cfg(not(target_arch = "wasm32"))]` the helper
  itself or silence it with a reason.
