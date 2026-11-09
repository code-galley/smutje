<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Smutje

Smutje (German for a ship's cook) is a self-hostable coding-agent harness written
entirely in Rust. A central server hosts projects, users, and sessions; egui
clients for desktop, web (WASM), Android, and iOS steer them. Any capable client
or the server itself can execute the agent loop, and sessions move between
executors with Jujutsu (`jj`) keeping the code in sync. It stays compatible with
OpenCode assets: config, agents, commands, providers, permissions, MCP, LSP, and
plugins.

The full specification is in [`docs/spec.md`](docs/spec.md). Decisions and
assumptions are tracked in [`docs/decisions.md`](docs/decisions.md), and phase
status in [`docs/progress.md`](docs/progress.md).

## Status

Phase 1 (workspace, protocol, core server) is implemented:

- Rust workspace with every crate from the spec as a stub plus the implemented
  `protocol`, `storage`, and `server` crates and the `devcli` test client.
- Shared protocol types: ids, users, devices, projects, sessions, messages,
  parts, events, executor status, REST DTOs, WebSocket framing, and protocol
  version negotiation.
- axum server: health/readiness, REST CRUD for projects and sessions, message
  storage with an append-only event log, a WebSocket hub with handshake,
  durable replay, and live streaming, and Phase 1 development bearer auth.
- Postgres persistence via sqlx with embedded migrations and repository traits.
- Container image, Docker/Podman compose files, Traefik examples, CI, and an
  end-to-end test script.

The agent loop, providers, tools, permissions, MCP/LSP, jj sync, real auth, and
the GUI arrive in Phases 2–10.

## Quick start (Docker or Podman)

```sh
cp .env.example .env        # set SMUTJE_DEV_TOKEN and POSTGRES_PASSWORD
docker compose --env-file .env -f deploy/docker-compose.yml up --build
```

The server listens on <http://localhost:8080>. Check it:

```sh
curl http://localhost:8080/healthz
curl http://localhost:8080/readyz
```

Create a project, session, message, and watch the event stream:

```sh
export SMUTJE_DEV_TOKEN=dev-token
cargo run -p smutje-devcli -- create-project --name demo
cargo run -p smutje-devcli -- create-session --project <project-id>
cargo run -p smutje-devcli -- post --session <session-id> "hello"
cargo run -p smutje-devcli -- watch --session <session-id>
```

Or run the complete live-delivery and replay check:

```sh
cargo run -p smutje-devcli -- e2e --url http://127.0.0.1:8080 --token dev-token
```

`scripts/e2e.sh` does the same through compose, including build and teardown.

## Local development

Requirements: Rust 1.95 (installed by `rustup` from `rust-toolchain.toml`), a
container runtime for sandboxing later, and Postgres 16 for the server.

```sh
docker run --rm -d --name smutje-db \
  -e POSTGRES_USER=smutje -e POSTGRES_PASSWORD=smutje -e POSTGRES_DB=smutje \
  -p 5432:5432 postgres:16-alpine

cargo run -p smutje-server
```

Configuration comes from environment variables (`SMUTJE_LISTEN`,
`DATABASE_URL`, `SMUTJE_DEV_TOKEN`, `SMUTJE_DEV_USER`, `SMUTJE_EVENT_BUFFER`,
`RUST_LOG`) and optionally a TOML file pointed to by `SMUTJE_CONFIG`.

Before submitting a change, run what CI runs:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p smutje-protocol --target wasm32-unknown-unknown
cargo build -p smutje-client --target wasm32-unknown-unknown
```

On macOS with Rancher Desktop the testcontainers-based integration tests need
`DOCKER_HOST=unix://$HOME/.rd/docker.sock`; without a Docker socket they skip.

## Layout

```
crates/   protocol, config, providers, agent, tools, mcp, lsp, sync, auth,
          storage, sandbox, editor, terminal, debug, plugins, forge
bins/     server, client, devcli
deploy/   Containerfile, compose files, Traefik and Quadlet examples
docs/     spec.md, decisions.md, progress.md, releasing.md
scripts/  e2e.sh
```

## License

AGPL-3.0-or-later. See [`LICENSE`](LICENSE). Every source file carries an SPDX
header, dependencies are checked with `cargo-deny`, and the network-facing
components must link to their source as AGPL section 13 requires.
