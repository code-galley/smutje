<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Progress

Updated as tasks complete. Acceptance checks are run at the end of every phase;
a phase is only marked done when its acceptance line passes.

## Phase 1 — Workspace, Protocol, Core Server

- [x] 1. Cargo workspace with all spec crates and both binaries as stubs, flat
      `crates/` layout, shared lints, `rust-toolchain.toml` (1.95.0, wasm32).
- [x] 2. CI: fmt, clippy (warnings as errors), tests with a Postgres service,
      wasm32 builds for `protocol` and `client`, cargo-deny, e2e job.
- [x] 3. AGPL-3.0-or-later LICENSE, SPDX headers in every source and manifest,
      README, AGENTS.md, `docs/decisions.md`, `docs/progress.md`.
- [x] 4. Protocol types in `crates/protocol`: ids, User, Device, Project,
      Session, Message, Part variants, Event, ExecutorStatus, REST DTOs,
      WebSocket framing, protocol version constants; serde round-trip tests.
- [x] 5. `crates/storage`: sqlx/Postgres, migrations for users, devices,
      projects, sessions, messages, event log; repository traits; integration
      tests against a Postgres container. (SQLite deferred — see decisions.)
- [x] 6. `bins/server`: axum app, config from env and TOML file, tracing,
      health/readiness, graceful shutdown.
- [x] 7. REST endpoints: create/list/get projects and sessions, list/post
      messages (stored only, no agent yet), list events.
- [x] 8. WebSocket event hub: handshake, subscribe per session, durable replay
      from the event log, live broadcast with duplicate filtering.
- [x] 9. Temporary dev auth: one static bearer token from env on REST and
      WebSocket (query parameter for browsers), fixed dev user.
- [x] 10. Protocol version handshake: compatible, outdated, incompatible.
- [x] 11. Containerfile (multi-stage, slim, non-root), Docker and Podman
      compose, Traefik examples, Quadlet unit, example `.env`, healthchecks.
- [x] 12. `bins/devcli`: create-project, create-session, post, watch, e2e.
- [x] 13. End-to-end test: compose up, devcli e2e, live events and reconnect
      replay asserted; `scripts/e2e.sh` and a CI job.

**Acceptance (Phase 1):** `docker compose up` starts the server; a test client
creates a project and session and receives events over WebSocket.

Verified on 2026-11-09:

- `cargo fmt --all -- --check` — pass.
- `cargo clippy --workspace --all-targets -- -D warnings` — pass.
- `cargo deny check` — advisories ok, bans ok, licenses ok, sources ok
  (after the testcontainers upgrade and the documented dev-only ignore).
- `cargo test --workspace` — protocol 13, storage 3 unit + 4 Postgres,
  server 8 unit + 4 API, devcli 7 unit; 39 tests, all pass.
- `cargo build -p smutje-protocol --target wasm32-unknown-unknown` and
  `cargo build -p smutje-client --target wasm32-unknown-unknown` — pass.
- devcli `e2e` against a locally running server and Postgres container — pass
  (live delivery, reconnect after the last event id, no stale replay).
- `bash scripts/e2e.sh` — pass on 2026-11-09: `docker compose up -d --build`
  built the release image in 100s, the stack became healthy, devcli `e2e`
  reported `e2e success: ... first_event 1 second_event 2`, and the script tore
  the stack down with `down -v`. This satisfies the Phase 1 acceptance check.

## Open follow-ups

- SQLite support for `crates/storage` (schema translation, second migration set,
  sqlx pool abstraction) — deferred from Phase 1, tracked for Phase 5.
- Web client assets and the AGPL source link are added with the egui client in
  Phase 6; the deployment README already documents the requirement.
- Real authentication, device registry, and permissions replace the Phase 1
  development token and fixed user in Phases 2–5.

## Phase 2 — Agent Loop, Tools, Permissions, Providers

Not started. Begins only after the Phase 1 acceptance check above passes.
