<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Walking Skeleton — Smutje (as it already stands)

**Phase:** 1 (GSD milestone "UI contract")
**Generated:** 2026-11-16

> This milestone is **brownfield**. Spec phases 1–9 already shipped a working client,
> server, Postgres storage and sandbox, so the skeleton below **pre-exists** this
> milestone. Nothing in this file is work to be done; it is the factual stack that
> later phases inherit, recorded so no plan re-scaffolds, re-routes, re-deploys or
> invents a second build path.

## Capability proven end to end (already shipping)

> A signed-in user opens the client on desktop or in a browser, sees their projects
> and sessions over the live event stream, and can drive an agent turn in a sandbox —
> all over the server's existing HTTP and WebSocket routes.

## Stack as it stands

| Layer | What exists | Where |
|---|---|---|
| Language | Rust only (edition 2024, pinned 1.95.0) | `rust-toolchain.toml` |
| Workspace layout | flat `crates/<name>` and `bins/<name>` | `Cargo.toml` |
| Client | egui/eframe 0.37, `eframe` features `persistence` + `glow`; native `eframe::run_native`, web `eframe::WebRunner` | `bins/client/src/main.rs`, `bins/client/src/app.rs` (`ClientApp::new`) |
| Client structure | `bins/client` declares only `[[bin]]`; modules are `theme.rs` (+ `theme/fonts.rs`), `state.rs`, `reducer.rs`, `components.rs`, `ui/` (20 modules), the `ui_*.rs` screens | `bins/client/src/` |
| Protocol | `crates/protocol` compiles for wasm32 (no tokio, no filesystem) | `crates/protocol` |
| Server | axum; static web client served through `ServeDir`/`ServeFile` from `settings.web_dir` | `bins/server/src/app.rs:231-234` |
| Storage | Postgres by default (SQLite where the spec allows) | `crates/storage` |
| Sandbox | all container-runtime calls live in `crates/sandbox` (rootless Podman first, Docker fallback) | `crates/sandbox` |
| Sync | all `jj-lib` usage lives in `crates/sync`, pinned | `crates/sync` |
| Deploy | `deploy/Containerfile`, `docker-compose.yml` (+ `.traefik.yml`, `.override.yml`), `podman-compose.yml`, quadlet units, Traefik dynamic config | `deploy/` |
| Assets | compiled-in binaries live under `assets/` via `include_bytes!` | `assets/branding/`, plus `assets/fonts/` (four JetBrains Mono NL faces + `OFL.txt`) added by this phase |
| Wasm bundle | trunk builds `bins/client/dist`; `scripts/web-e2e.sh` skips with a message when trunk is absent | `scripts/web-e2e.sh` |

## Commands (the only ones)

- `mbx build`, `mbx test`, `mbx clippy`, `mbx fmt`, `mbx run`, `mbx deny check` — **never** plain `cargo`; `target/` is an mbx-managed symlink and `mbx clean` replaces `cargo clean`.
- Wasm check: `mbx build -p smutje-client --target wasm32-unknown-unknown` (the target is pinned in `rust-toolchain.toml`; CI runs the same at `.github/workflows/ci.yml:92-93`).
- Release size measurement: `mbx build -p smutje-client --target wasm32-unknown-unknown --release` then `stat -c%s target/wasm32-unknown-unknown/release/smutje-client.wasm`. Measured at the end of this phase: **16,262,700 bytes**, from 15,375,696 before it — the four bundled faces' recorded cost is in `docs/decisions.md`.

## Test harness

- No `tests/` directory for the client. Every client test is an inline `#[cfg(test)] mod tests` inside the bin crate, beside the code it tests.
- 74 `#[test]` functions in `bins/client/src` at this phase's start; **109** at its end (the phase added 35: fonts, roles, contrast, spacing, accent, probe, and the four-case gallery pass).
- Frame-level tests run a real `egui::Context` through two `ctx.run_ui` passes and **must** clear `output.textures_delta` (epaint panics otherwise) — the precedent is `ui/gallery.rs`'s `lay_out` helper.
- Workspace gate before finishing any task: `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings`, `mbx test --workspace`, the wasm32 build, and `mbx deny check` when dependencies change.

## What this phase changed in the skeleton

Fonts and tokens only: `assets/fonts/` (four JetBrains Mono NL faces plus OFL), `theme/fonts.rs`, the role ramp and palette inside `theme.rs`, and the gallery as their proof surface. No route, no screen structure, no server or protocol change, no new crate.

## What later phases inherit from this file

- Phase 2 adds `Screen`, `LayoutClass` and `ui/test_harness.rs` **inside** this structure — no framework install, no new test runner.
- Phases 3–8 rebuild screens against `theme.rs` and `ui/`; they do not touch `bins/server` or `crates/protocol`.
- Phase 9 adds the announcement policy and the cross-screen evidence, not a retrofit of roles.
