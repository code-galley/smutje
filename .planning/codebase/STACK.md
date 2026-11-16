---
last_mapped_commit: fda2c939e8ea1ac9736351d75812daf054e70418
last_mapped_at: 2026-11-16
---
# Technology Stack

**Analysis Date:** 2026-11-16

## Languages

**Primary:**
- Rust 1.95.0 (edition 2024) - Entire workspace: 16 crates under `crates/`, 6 binaries under `bins/`. Toolchain pinned in `rust-toolchain.toml`; workspace metadata in `Cargo.toml` (`rust-version = "1.95"`, `resolver = "3"`).

**Secondary:**
- SQL (PostgreSQL dialect) - Embedded migrations in `crates/storage/migrations/*.sql`, runtime-checked queries via sqlx in `crates/storage/src/lib.rs`.
- TOML - Server config (`bins/server/src/config.rs`), auth config (`crates/auth/src/config.rs`), `Cargo.toml`, `rust-toolchain.toml`, `Trunk.toml`.
- JSON / JSONC - OpenCode-compatible config (`crates/config/src/loader.rs`), protocol payloads, test fixtures under `tests/fixtures/`.
- Markdown - Agent and command definitions with YAML frontmatter (`crates/config/src/markdown.rs`).
- Bash - E2E and packaging scripts in `scripts/`.
- HTML / CSS - WASM entry point `bins/client/index.html`.

**Not present:** No JavaScript/TypeScript source tree, no `package.json`, no Node build chain. The OpenCode JS plugin shim is specified for `crates/plugins` but that crate is a stub (no JS files, no `deno_core`/Wasmtime dependency). No Python, Go, or Nix sources.

## Runtime

**Environment:**
- `tokio` 1.54.1 multi-threaded runtime for the server, dev CLI, and native executor paths (`bins/server/src/main.rs`, `#[tokio::main]`).
- `wasm-bindgen-futures` for async in the browser client (`bins/client/src/main.rs`).
- `eframe`/`egui` event loop for native desktop and WASM GUI (`bins/client/src/app.rs`).
- `std::thread` plus `portable-pty` for native PTY reads (`crates/terminal/src/pty.rs`).

**Package Manager:**
- Cargo workspace; `Cargo.lock` is committed (751 locked packages) and container builds use `--locked`.
- Local development must route Cargo through the `mbx` wrapper (`mbx build`, `mbx test`, etc.) per `AGENTS.md`; `target/` is a symlink into mbx's cache.
- Web bundle builder: `trunk` 0.22.1 (CI download in `.github/workflows/ci.yml`, config `bins/client/Trunk.toml`).

**Supported targets:**
- Native: Linux, macOS, Windows (client); Linux container for server.
- WASM: `wasm32-unknown-unknown` for `smutje-protocol` and `smutje-client`.
- Mobile: `bins/client/src/platform.rs` contains `cfg(target_os = "android")` / `"ios"` stubs, but there are no Android/iOS project files, Gradle/Xcode build definitions, or mobile CI jobs in the repository.

## Frameworks

**Core:**
- axum 0.8.9 - HTTP server, REST routing, WebSocket upgrades (`bins/server/src/app.rs`, `bins/server/src/routes/ws.rs`). Features: `ws`, `macros`.
- tower 0.5.3 / tower-http 0.6.11 - Middleware stack: `TraceLayer`, CORS, static file serving with SPA fallback (`ServeDir`/`ServeFile`).
- sqlx 0.8.6 - Postgres access, migrations, JSON/chrono/uuid type mapping. Features: `runtime-tokio`, `tls-rustls`, `postgres`, `uuid`, `chrono`, `json`, `migrate`, `macros`. No compile-time SQL (`query!` macros are not used).
- eframe 0.37.0 / egui 0.37.0 - Client GUI. `eframe` features `persistence`, `glow`; `egui_extras` feature `image`.
- ewebsock 0.8.0 - Client WebSocket transport; native builds enable `tls` (`bins/client/Cargo.toml`).
- reqwest 0.12.28 - Outbound HTTP for providers, auth, MCP, tools, and the client. Workspace features: `json`, `rustls-tls`, `stream`; the WASM client uses browser fetch (`json` only).
- tokio-tungstenite 0.26.2 - WebSocket client in the dev CLI (`bins/devcli/src/ws.rs`).

**Testing:**
- Built-in `cargo test` harness (unit tests inline per module, integration tests in `*/tests/`).
- testcontainers 0.27.3 + testcontainers-modules 0.15 (Postgres) - Storage and server integration tests (`crates/storage/tests/postgres.rs`, `bins/server/tests/api.rs`).
- `http-body-util` 0.1 and `tower` `util` - In-process axum request testing.
- Mock binaries: `bins/mock-llm` (OpenAI-compatible endpoint), `bins/mock-auth` (OIDC + GitHub + AT Protocol authorization server), `bins/mock-mcp` (stdio MCP server).
- No nextest, proptest, or criterion in the workspace.

**Build/Dev:**
- `rustfmt` with `max_width = 100` (`rustfmt.toml`); `clippy` with `-D warnings` in CI.
- cargo-deny via `deny.toml` (license allowlist, advisory ignores, crates.io-only sources).
- Docker BuildKit / Podman build from `deploy/Containerfile`.
- GitHub Actions CI in `.github/workflows/ci.yml`.
- Traefik v3.3 for TLS termination in `deploy/docker-compose.traefik.yml`.
- systemd Quadlet unit in `deploy/quadlet/smutje.container`.

## Key Dependencies

**Critical:**
- `axum` 0.8.9 - Server HTTP/WebSocket surface.
- `tokio` 1.54.1 - Async runtime, process spawning, signals, broadcast hub. Features: `macros`, `rt-multi-thread`, `net`, `signal`, `sync`, `time`, `process`, `fs`, `io-util`.
- `sqlx` 0.8.6 - All persistence; Postgres is the only configured backend.
- `reqwest` 0.12.28 + rustls - All outbound HTTP; no OpenSSL dependency.
- `serde` 1.0.229 / `serde_json` 1.0.154 - Protocol and persistence serialization.
- `eframe` / `egui` 0.37.0 - Desktop and web client.
- `ed25519-dalek` 2.2.0 - AT Protocol DPoP keypairs and proofs (`crates/auth/src/dpop.rs`).
- `aes-gcm` 0.10.3 - AES-256-GCM encryption of provider secrets at rest (`crates/storage/src/crypto.rs`).
- `sha2` 0.10.9 - Token hashing and development key derivation.
- `uuid` 1.26.1 - Entity identifiers; `v4` enabled only in native crates, not in `smutje-protocol`.
- `chrono` 0.4.45 - Timestamps; `clock` enabled only outside `smutje-protocol`.

**Infrastructure:**
- `tower-http` 0.6.11 - Trace, CORS, filesystem static serving.
- `toml` 0.9.12 - Server and auth TOML parsing.
- `json5` 0.4.1 - JSONC config parsing (`opencode.jsonc`).
- `serde_yaml_ng` 0.10.0 - Markdown frontmatter parsing.
- `globset` 0.4.21 / `ignore` 0.4.34 - Config globs, file walking, permission matching.
- `portable-pty` 0.9.0 - Native PTY sessions, non-WASM only.
- `vt100` 0.18.1 - Terminal screen emulation, WASM-safe.
- `ropey` 1.6.1 - Editor text buffer.
- `tree-sitter` 0.25.10 / `tree-sitter-rust` 0.24 - Native-only Rust syntax highlighting behind the `tree-sitter` feature of `smutje-editor`.
- `fuzzy-matcher` 0.3.7 / `diffy` 0.4.2 - Fuzzy finding and diff rendering.
- `globset`, `regex` 1.13.1 - Built-in grep/glob tools.
- `base64` 0.22.1, `rand` 0.8.8, `url` 2.5.8, `flate2` 1.1.11 - Protocol/auth/utility support.

**Specified but not dependencies yet:**
- `jj-lib` - Not used. `crates/sync` drives the `jj` CLI (tested against 0.34.0) instead; see the module docs in `crates/sync/src/lib.rs`.
- Wasmtime / `deno_core` - Not used; `crates/plugins` is a Phase 1 stub.
- SQLite driver - Not enabled; `sqlx` is built with `postgres` only.
- Native AWS Bedrock (SigV4) and Google Vertex (ADC) adapters - Not implemented; only OpenAI-compatible + Anthropic.
- `models.dev` metadata client - Not implemented.

## Configuration

**Environment:**
- Runtime settings come from environment variables, optionally preceded by a TOML file at `SMUTJE_CONFIG` (`bins/server/src/config.rs`).
- `.env.example` documents deployment defaults; `.env` exists in the working tree but is gitignored (contents not inspected).
- Compose interpolates `.env` explicitly via `docker compose --env-file .env -f deploy/docker-compose.yml`.
- `.env` values feed `DATABASE_URL`, `SMUTJE_*`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `RUST_LOG`, and deployment-only `SMUTJE_DOMAIN`/`ACME_EMAIL`.
- Auth providers and allowlists live in a separate TOML file referenced by `SMUTJE_AUTH_CONFIG` (`crates/auth/src/config.rs`).
- OpenCode-compatible config is discovered from `~/.config/opencode/opencode.json[c]`, project `opencode.json[c]`, project `.opencode/agent/`, and `.opencode/command/` (`crates/config/src/loader.rs`).
- Provider secrets can also be stored through `PUT /api/v1/providers/{id}/credentials`, encrypted at rest.

**Build:**
- `Cargo.toml` - Workspace members, shared dependency versions, lint levels.
- `Cargo.lock` - Reproducible dependency set; container builds use `--locked`.
- `rust-toolchain.toml` - Channel 1.95.0, `rustfmt` + `clippy`, `wasm32-unknown-unknown`.
- `rustfmt.toml` - Edition 2024, 100-column width, field-init/try shorthand.
- `deny.toml` - AGPL-compatible license allowlist, advisory ignores, crates.io-only source policy.
- `bins/client/Trunk.toml` - WASM build (`index.html` → `dist/`, serve on 127.0.0.1:8081).
- `deploy/Containerfile` - Multi-stage `rust:1.95-slim-bookworm` → `debian:bookworm-slim`, non-root uid/gid 10001, `/data` volume, `/healthz` healthcheck.
- `deploy/docker-compose*.yml`, `deploy/podman-compose.yml`, `deploy/quadlet/smutje.container` - Deployment manifests.
- `.github/workflows/ci.yml` - fmt, clippy, test, wasm, cargo-deny, compose/agent/handoff/cross-machine/MCP/LSP/sync/auth/web/editor E2E jobs.

## Workspace Layout

- `crates/`: `protocol`, `config`, `providers`, `agent`, `tools`, `mcp`, `lsp`, `sync`, `auth`, `storage`, `sandbox`, `editor`, `terminal`, `debug`, `plugins`, `forge`.
- `bins/`: `server`, `client`, `devcli`, `mock-mcp`, `mock-auth`, `mock-llm`.
- `default-members = ["bins/server", "bins/devcli"]` in the root `Cargo.toml`.
- `crates/protocol` is WASM-safe by policy: no tokio, no filesystem, no native-only dependencies (`crates/protocol/src/lib.rs`).
- `crates/debug`, `crates/plugins`, and `crates/forge` are Phase 1 stubs with no dependencies.

## Code Quality / Supply Chain

- Workspace lints forbid `unsafe_code` and deny `dbg_macro`, `todo`, `unimplemented`, and undocumented unsafe blocks (`Cargo.toml`).
- Every source file starts with `// SPDX-License-Identifier: AGPL-3.0-or-later`; project license is AGPL-3.0-or-later (`LICENSE`).
- `cargo-deny` permits AGPL/GPL/LGPL/MPL/Apache/MIT/BSD/ISC and similar licenses, and denies unknown registries or git sources (`deny.toml`).
- Advisory ignores are documented inline: testcontainers' tar dependency, `unsafe-libyaml` via `serde_yaml_ng`, and eframe/accesskit's split zbus crates.
- CI enforces `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, wasm builds, and `cargo-deny check`.

## Platform Requirements

**Development:**
- Rust 1.95.0 via rustup, with `wasm32-unknown-unknown`, `rustfmt`, `clippy`.
- `mbx` wrapper for all Cargo commands; `target/` is an mbx cache symlink.
- PostgreSQL 16 (local container or service) for server tests; alternatively a Docker/Podman socket for testcontainers.
- Rootless Podman preferred, Docker as fallback, for sandboxed command execution.
- `jj` 0.34.x and `git` for sync tests and project sync.
- `trunk` 0.22.1 for the web client; `rust-analyzer` (and optionally `typescript-language-server`, `pyright-langserver`, `gopls`, `clangd`) for LSP features.
- Container runtime + compose plugin for the E2E scripts in `scripts/`.

**Production:**
- Single OCI image built from `deploy/Containerfile`, run as uid/gid 10001 with `/data` as the persistent volume.
- PostgreSQL 16 (`postgres:16-alpine` in compose, `postgres:16` in CI).
- Optional Traefik v3.3 in front for HTTPS, Let's Encrypt (TLS-ALPN-01), HTTP→HTTPS redirect, HSTS, and WebSocket proxying.
- Docker or rootless Podman; the sandbox needs access to the container runtime, preferably via the rootless Podman socket (`$XDG_RUNTIME_DIR/podman/podman.sock`).
- The slim runtime image ships only `ca-certificates` and `curl`; `jj`, `git`, language servers, and local MCP commands must be added to a derived image.
- A stable base64 32-byte `SMUTJE_ENCRYPTION_KEY` is required in production for secrets at rest.

---

*Stack analysis: 2026-11-16*
