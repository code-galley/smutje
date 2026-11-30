<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# 261130-p2u — Summary

**Status:** complete (code); manual Pi check pending
**Date:** 2026-11-30

## What changed

- `bins/client/src/main.rs`
  - `limits_from_adapter` replaces a wgpu `DeviceDescriptor`'s
    `required_limits` with the adapter's own limits, keeping the label,
    features and memory hints.
  - `wgpu_options()` wraps `egui-wgpu`'s default descriptor closure with it, so
    the native client asks for `adapter.limits()` — 4096 on the Pi's V3D,
    8192+ on a desktop GPU — instead of egui's hardcoded 8192.
  - `NativeOptions` now names `renderer: eframe::Renderer::Wgpu` and passes
    those options; the renderer was previously selected implicitly because
    `eframe`'s default features enable both `glow` and `wgpu`.
  - New test `the_device_request_asks_for_the_adapter_limits` pins egui's 8192
    request down to a 4096 adapter.
- `bins/client/Cargo.toml` names the `wgpu` feature on `eframe` (already on via
  defaults) because the code now uses `eframe::wgpu` types directly.

## Verification

- `mbx check -p smutje-client` — passed.
- `mbx test -p smutje-client the_device_request_asks_for_the_adapter_limits` —
  1 passed, 0 failed.
- `make gate` — fmt, web bundle, clippy (`-D warnings`), the serial workspace
  tests, and both wasm32 builds passed; it stopped at `mbx deny check` on a
  **new, unrelated** advisory (`RUSTSEC-2026-0620`, `curve25519-dalek` AVX-512
  backend), which affected neither this change nor any tested step.
- `mbx deny check` after the separate ignore commit below — advisories ok,
  bans ok, licenses ok, sources ok.

## Follow-up taken to unblock the gate

The advisory was handled in its own commit, not folded into the client fix:
`deny.toml` gains a documented `RUSTSEC-2026-0620` ignore and
`docs/decisions.md` records why it is unreachable (stable toolchain, no
`target-cpu` flags) and when to remove it (`ed25519-dalek` 3 /
`curve25519-dalek` 5.1).

## What the tests cannot prove

No GPU adapter exists in CI, so the unit test only proves the limit rule. The
actual device request needs the rebuilt aarch64 binary started on the Pi; the
window opening without `LimitsExceeded` is the acceptance check.
