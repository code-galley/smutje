<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
---
mode: quick
quick_id: 261130-p2u
files_modified:
  - bins/client/src/main.rs
  - bins/client/Cargo.toml
  - docs/decisions.md
autonomous: true
---

# 261130-p2u — The native client's wgpu device request (three fixes)

Task 1 (the limit clamp) shipped as `d3119b6`. The Pi then surfaced two further
failures, each of which required a second focused change. All three fixes live in
`bins/client/src/main.rs`; the reasoning is in `docs/decisions.md`.

## Fix 1 — Request the adapter's own limits (`d3119b6`, 2026-11-30)

`egui-wgpu` 0.37 hardcodes `max_texture_dimension_2d: 8192`; the Pi's adapter
reports 4096, so `request_device` rejected with `FailedLimit`. `limits_from_adapter`
wraps the default device-descriptor closure and replaces only `required_limits`
with the adapter's reported limits. The client names its renderer
(`eframe::Renderer::Wgpu`) explicitly. Gate passed.

## Fix 2 — Prefer the EGL adapter (`EGL` selector, 2026-11-30)

The next error was `Wgpu(RequestDeviceError(..., Core(Device(Lost))))`. A
`Device(Lost)` is the render node being taken away: wlroots (`labwc`) holds
`/dev/dri/renderD128` as master, and a second standalone device request is
evicted. `native_adapter_selector` was added to prefer the `Backend::Gl` (EGL)
adapter over the exclusive Vulkan one; the limit clamp is retained.

Fix 2 compiled and clippy-cleaned, but **was not committed/pushed** at the time
of writing — the Xcode SDK-license gate (`cc-rs` exit-69 on the native test binary
and release build) began firing on this macOS host after the first run, so the
native test/release were the only gated paths. The wasm (web) build was unaffected.

## Fix 3 — Route through composited EGL (wlEGL), excluding exclusive Vulkan (`45544d0`, 2026-12-01)

Fix 2 alone could not succeed. Investigation confirmed the decisive fact:
`egui_wgpu::WgpuSetupCreateNew`'s default instance has `backends: PRIMARY | GL`,
where `PRIMARY` is **Vulkan**. wgpu enumerates adapters across every enabled
backend, and a Vulkan probe talks to `/dev/dri` directly (its display handle is
"unused" on Vulkan) — so it is the *instance* probing Vulkan **first** that
triggers the eviction, even after the selector picks EGL. `wgpu` docs state that
on GLES the `InstanceDescriptor` display handle is *required* and must be identical
on the instance and the surface. `eframe` injects the event loop's `OwnedDisplayHandle`
into the setup's `display_handle` field whenever it is `None`, and the `egui_wgpu`
`Painter` creates its surface from the same window handle — so the wlEGL path is
intern consistent once Vulkan is gone.

**The fix:** force the instance onto `Backends::GL` (EGL/wlEGL on Wayland, GLx on
X11 as fallback) — the only GL-family backend in this wgpu (`GLES` is absent).
This makes the instance enumerate only EGL, which presents through the injected
display handle, leaving one uncontended device. The display handle is left `None`
so `eframe` injects it; the trait is auto-implemented for `OwnedDisplayHandle`.

**Gate (2026-12-01):** `mbx fmt --all`, `mbx clippy --workspace --all-targets --
-D warnings`, `mbx test --workspace` (455 passed, incl. `the_instance_exclusively
_uses_egl_not_vulkan`), `mbx build --target wasm32-unknown-unknown`, and
`mbx deny check` (advisories/bans/licenses/sources all ok). Committed `45544d0` and
pushed to `main`.

## Outstanding — how to rebuild the Pi client today

The app repo ships only the server image (`deploy/Containerfile` is server-only);
there is no aarch64 path in the client CI. The current `main` has **all three
fixes** (clamp + EGL selector + wlEGL backend exclusion) — unlike an earlier
rebuild that had only the clamp. Two options:

- **Build off-host** via `docker buildx --platform linux/arm64`, mirroring the
  server image — needs a client `Containerfile`. (Recommended.)
- **Build on the Pi** with `mbx build -p smutje-client --release --target
  aarch64-unknown-linux-gnu` (the Xcode gate is absent on Linux).

**Both routes are prepared (2026-12-01); the user chose both:**

- **Route A — Pi-build (native glibc, no gate):** `mbx build -p smutje-client
  --release --target aarch64-unknown-linux-gnu` on `uconsole`. The `aarch64`
  target is already installed there, the `target/` dir is a 71G warm cache, and
  the Pi (X11, not Wayland) has no Xcode gate. Faithful to the Pi's libc.
- **Route B — off-host buildx:** `deploy/Containerfile.client` — mirrors the
  server image. `docker buildx build --platform linux/arm64 -f
  deploy/Containerfile.client .` produces the native arm64 binary + the web
  bundle; a trixie-slim runtime stage installs the display stack (Mesa
  `libegl1/libgl1/libgles2` + Wayland/X11 libs) and runs the client on a display
  host. `gcc-aarch64-linux-gnu` is a safety net for glibc cross on an x86 qemu
  host.

On the Pi: launch and confirm no more `Device(Lost)`; if the compositor *also*
denies the EGL device now, fall back to native `glow`.

## Also still open

- **AT Proto PLC route for `caos.sys-tem.xyz`**: re-create the account against
  `https://plc.directory`, or expose the private PLC on a trusted hostname so
  `did_resolver_url` can be set. (Separate from the wgpu work.)

## Verified resolution (2026-12-01) — the client renders on the Pi

Re-checked live on `uconsole` (Pi CM5, X11 `Xorg :1`):

- **Mesa GL/EGL/Vulkan libs are all installed** (`libEGL`, `libGLESv2`, `libGL`,
  `libGLX_mesa`, `libgbm`, `libvulkan`) — the "verify the libs" doubt is closed.
- **Vulkan is dead here:** the only ICD is a stale NVIDIA Tegra JSON
  (`nvidia_icd.json` → missing `libnvidia-rmapi-tegra`), so `vkCreateInstance`
  finds no drivers. `PRIMARY`/Vulkan is unusable, so keeping `GL`-only is correct,
  not a workaround to undo.
- **Both binaries render on `DISPLAY=:1`:** the aarch64 release build and the
  `mbx run` dev build start, print the font audit, and stay alive; an
  `ffmpeg x11grab` screenshot shows the painted Smutje window. The old
  `Device(Lost)` does not recur — the `GL` path never probes Vulkan.
- **The reported `CreateSurfaceError({})` is a non-local display, not `:1`.** No
  display at all gives a `WinitEventLoop(... DISPLAY is set ...)` error; the
  empty-map surface error means the GLES/EGL HAL failed to init entirely, i.e.
  winit found a display but EGL had no hardware context (X-forward/VNC/xrdp/
  container). Launch on the Pi's own display: `DISPLAY=:1 smutje-client`
  (or `DISPLAY=:1 mbx run -p smutje-client`).

**Next (separate):** the app points at `http://127.0.0.1:8080` and shows "offline"
because no server is running on the Pi — start/reach the server to go past login.

## Correction (2026-12-01) — GL-only is wrong; use PRIMARY | GL

`Backends::GL`-only renders on the Pi's `:1` (Mesa GLES) but gives macOS **zero**
backends (`wgpu` has no usable GL without ANGLE). That empty instance makes
`eframe::run_native` return `Wgpu(CreateSurfaceError(..FailedToCreateSurfaceForAnyBackend({})))`
— the empty-map error reproduced by `mbx run -p smutje-client` on the dev Mac.
The failing `mbx run` was the **Mac** build, not the Pi.

Fix: `renderer_backends()` now returns `Backends::PRIMARY | Backends::GL`
(Metal/Vulkan/D3D12 plus GL); the selector still prefers the GL adapter on the
Pi, and Vulkan there is dead anyway, so `Device(Lost)` does not return. Test
renamed to `the_instance_keeps_a_usable_backend_besides_gl`.
