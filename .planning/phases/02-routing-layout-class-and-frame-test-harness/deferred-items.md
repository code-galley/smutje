# Deferred Items — Phase 2

Out-of-scope discoveries, logged rather than fixed (executor scope boundary).

| Item | Where | Found during | Why deferred |
|---|---|---|---|
| `Api::patch_json` is dead code in the wasm32 client build | `bins/client/src/api.rs:702` | 02-09, plan-level `mbx build -p smutje-client --target wasm32-unknown-unknown` | Pre-existing: the method predates this plan and `api.rs` is untouched since `e60c0d1`. It emits one `dead_code` warning in the wasm build only; the native clippy gate is clean. |
| `mbx deny check` cannot run | environment | 02-09 | `cargo-deny` is not installed (`mbx` answers "a command with a similar name exists: `bench`"). No dependency changed in this plan, so the AGPL-compatibility gate has nothing new to inspect. The same gap was recorded by plan 08. |
| `mbx deny check` cannot run | environment | 02-10 | Same gap as plans 08 and 09: `cargo-deny` is not installed, so the licence gate has nothing to run. This plan adds no dependency (it moves functions between two existing modules and deletes one), so the AGPL surface is unchanged. The other five phase-gate commands pass. |

