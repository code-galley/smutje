---
last_mapped_commit: fda2c939e8ea1ac9736351d75812daf054e70418
last_mapped_at: 2026-11-16
---
# External Integrations

**Analysis Date:** 2026-11-16

## Integration Overview

| Integration | Direction | Protocol | Implementation |
|---|---|---|---|
| LLM providers | Outbound | HTTPS + SSE | `crates/providers/src/openai.rs`, `crates/providers/src/anthropic.rs` |
| MCP servers | Outbound | stdio JSON-RPC, streamable HTTP | `crates/mcp/src/transport.rs` |
| Language servers | Outbound (child process) | LSP over stdio | `crates/lsp/src/manager.rs` |
| OIDC / GitHub login | Bidirectional | OAuth 2.0 / OIDC + PKCE, redirect callbacks | `crates/auth/src/oidc.rs` |
| AT Protocol login | Bidirectional | OAuth + PAR + PKCE + DPoP, HTTPS discovery | `crates/auth/src/atproto.rs` |
| PostgreSQL | Outbound | sqlx / TCP | `crates/storage/src/lib.rs` |
| Podman / Docker | Outbound (CLI) | `podman`/`docker` CLI | `crates/sandbox/src/container.rs` |
| Jujutsu + Git | Outbound (CLI) | `jj`/`git` CLI, HTTP(S) remotes | `crates/sync/src/repo.rs` |
| Git smart HTTP | Inbound | Git HTTP protocol | `bins/server/src/routes/git.rs` |
| Traefik / Let's Encrypt | Inbound + outbound (ACME) | HTTP/TLS | `deploy/docker-compose.traefik.yml` |
| GitHub Actions | Build/CI | CI runner | `.github/workflows/ci.yml` |

No generic webhook integration, message queue, object storage, cache service, or metrics backend is present.

## APIs & External Services

### LLM Providers

All provider IDs are used as the prefix in `provider/model` references (`crates/providers/src/lib.rs`, `ModelRef::parse`).

| Provider ID | Adapter | Base URL | Auth | Environment variable |
|---|---|---|---|---|
| `openai` | OpenAI-compatible | `https://api.openai.com/v1` | `Authorization: Bearer` | `OPENAI_API_KEY` |
| `azure` | OpenAI-compatible | `AZURE_OPENAI_ENDPOINT` (caller-supplied) | `api-key` header | `AZURE_OPENAI_API_KEY`, `AZURE_OPENAI_ENDPOINT` |
| `anthropic` | Anthropic Messages | `https://api.anthropic.com` | `x-api-key` + `anthropic-version: 2023-06-01` | `ANTHROPIC_API_KEY` |
| `openrouter` | OpenAI-compatible | `https://openrouter.ai/api/v1` | Bearer | `OPENROUTER_API_KEY` |
| `groq` | OpenAI-compatible | `https://api.groq.com/openai/v1` | Bearer | `GROQ_API_KEY` |
| `deepseek` | OpenAI-compatible | `https://api.deepseek.com/v1` | Bearer | `DEEPSEEK_API_KEY` |
| `xai` | OpenAI-compatible | `https://api.x.ai/v1` | Bearer | `XAI_API_KEY` |
| `mistral` | OpenAI-compatible | `https://api.mistral.ai/v1` | Bearer | `MISTRAL_API_KEY` |
| `gemini` | OpenAI-compatible | `https://generativelanguage.googleapis.com/v1beta/openai` | Bearer | `GEMINI_API_KEY` or `GOOGLE_API_KEY` |
| `ollama` | OpenAI-compatible | `http://localhost:11434/v1` by default | None | `SMUTJE_OLLAMA_BASE_URL`, `OLLAMA_BASE_URL`, or `SMUTJE_ENABLE_OLLAMA=1` |
| custom | OpenAI-compatible | OpenCode config or stored credential `base_url` | Bearer / `api-key` / none | Provider-specific |
| `mock` | Scripted in-process | None | None | `SMUTJE_MOCK_SCRIPT` points at a JSON script |

**Wire details:**
- OpenAI-compatible adapter calls `GET <base>/models` and `POST <base>/chat/completions` with SSE streaming (`crates/providers/src/openai.rs`).
- Anthropic adapter calls `GET <base>/models` and `POST <base>/v1/messages` with SSE; default `max_tokens` is 4096 (`crates/providers/src/anthropic.rs`).
- API keys are never placed in URLs; custom headers are supported through `OpenAiCompatConfig.headers`.
- Per-model context windows default to 128k for OpenAI-compatible, 200k for Anthropic, 32k for Ollama (`crates/providers/src/lib.rs`).
- Cost is computed locally from per-million input/output pricing when configured; no external pricing service is called.

**Provider configuration precedence** (`bins/server/src/providers_setup.rs`):
1. Environment variables.
2. Credentials stored per user in Postgres (`provider_credentials`), decrypted with `SecretCipher`; these override the environment.
3. `provider` entries from the OpenCode-compatible config (`opencode.json` / `opencode.jsonc`), registered last and therefore winning.

**Credential storage:**
- `PUT /api/v1/providers/{id}/credentials` and `DELETE /api/v1/providers/{id}/credentials` (`bins/server/src/routes/providers.rs`).
- Secrets are encrypted with AES-256-GCM as `nonce (12 bytes) || ciphertext || tag` (`crates/storage/src/crypto.rs`).
- Key source: base64 32-byte `SMUTJE_ENCRYPTION_KEY`; development fallback derives SHA-256 from `SMUTJE_DEV_TOKEN`.
- Local OpenAI-compatible endpoints may be stored with a base URL and no key (`0004_optional_provider_secrets.sql`).

**Custom endpoints:**
- `SMUTJE_OPENAI_BASE_URL` redirects the `openai` provider to LM Studio, vLLM, or another OpenAI-compatible gateway.
- `SMUTJE_ANTHROPIC_BASE_URL` points the Anthropic adapter at a proxy or compatible gateway.
- OpenCode `provider.<id>.options.base_url` / `api` and `options.api_key` / `options.headers` create arbitrary OpenAI-compatible providers.

**Test endpoints:**
- `bins/mock-llm` serves `GET /v1/models` and `POST /v1/chat/completions` (default bind `127.0.0.1:19003`), configured by `MOCK_LLM_BIND`, `MOCK_LLM_MODEL`, `MOCK_LLM_REPLY`.
- `MockProvider` in `crates/providers/src/mock.rs` replays scripted turns in-process for unit and server tests.

**Not integrated:** Native AWS Bedrock (SigV4), Google Vertex (ADC), and `models.dev` metadata are not implemented (`docs/progress.md`, "Open follow-ups").

### Model Context Protocol (MCP)

**Implementation:** `crates/mcp/` (`client.rs`, `transport.rs`, `config.rs`).

**Transports:**
- Local: newline-delimited JSON-RPC over a child process's stdin/stdout. Command array, extra environment, and optional `cwd` (`crates/mcp/src/transport.rs`).
- Remote: streamable HTTP `POST` with `Accept: application/json, text/event-stream`; handles both JSON and SSE responses, and echoes `Mcp-Session-Id` when the server provides it.

**Configuration:** `mcp` object in the project's OpenCode config (`opencode.json` / `opencode.jsonc`). Entries support `type: "local" | "remote"`, `command`, `environment`, `cwd`, `url`, `headers`, `enabled`, `timeout`, `startupTimeout` (`crates/mcp/src/config.rs`).
- Default request timeout 30 s; startup handshake timeout 20 s.
- Remote authentication is static headers or a bearer token. OAuth discovery, dynamic registration, and refresh are explicitly not implemented (`crates/mcp/src/lib.rs`).

**Tool exposure:** MCP tools are namespaced as `mcp__<server>__<tool>` and merged into the agent tool registry; calls go through the permission engine (`crates/mcp/src/adapter.rs`).
- Test server: `bins/mock-mcp` speaks stdio MCP for integration tests.
- Acceptance script: `scripts/mcp-e2e.sh`.

### Language Server Protocol (LSP)

**Implementation:** `crates/lsp/` (manager, protocol framing, URI mapping, agent tools).

**Transport:** JSON-RPC over a child process's stdio, started lazily per language (`crates/lsp/src/manager.rs`).

**Built-in servers** (`crates/lsp/src/config.rs`):
| ID | Command | Extensions |
|---|---|---|
| `rust-analyzer` | `rust-analyzer` | `.rs` |
| `typescript` | `typescript-language-server --stdio` | `.ts`, `.tsx`, `.js`, `.jsx` |
| `pyright` | `pyright-langserver --stdio` | `.py` |
| `gopls` | `gopls` | `.go` |
| `clangd` | `clangd` | `.c`, `.h`, `.cc`, `.cpp`, `.hpp` |

**Configuration:** `lsp` object in OpenCode config; overrides command, extensions, environment, `initializationOptions`, `diagnosticsTimeoutMs`, and `enabled`. Default diagnostics timeout is 8 s.
- Executables must exist in the executor environment; nothing is downloaded or installed.
- Agent tools: `lsp_hover`, `lsp_definition`, `lsp_references`; diagnostics are injected after edits (`crates/lsp/src/tools.rs`).
- Editor API: `POST /api/v1/projects/{project_id}/lsp/{completion,hover,definition,references,rename,format,diagnostics}` (`bins/server/src/routes/editor.rs`).
- Acceptance script: `scripts/lsp-e2e.sh`; integration test `crates/lsp/tests/rust_analyzer.rs`.

### Authentication Providers

Configuration is a TOML file referenced by `SMUTJE_AUTH_CONFIG` (`crates/auth/src/config.rs`).

**Generic OpenID Connect:**
- Discovery from `<issuer>/.well-known/openid-configuration`; explicit authorization/token/userinfo endpoints skip discovery (`crates/auth/src/oidc.rs`).
- Authorization-code flow with PKCE and state; default scopes `openid profile email`.
- Identity claims are read from the provider's `userinfo` endpoint over TLS.
- ID-token signatures/JWKS are **not** verified (`docs/progress.md`).

**GitHub OAuth 2.0:**
- `kind = "github"` uses fixed endpoints: `https://github.com/login/oauth/authorize`, `https://github.com/login/oauth/access_token`, `https://api.github.com/user`.
- Default scopes `read:user user:email`; verified primary email fetched from `/emails` when userinfo lacks an email.

**AT Protocol:**
- Handle resolution via `https://<handle>/.well-known/atproto-did` or a configured `handle_resolver_url` template.
- DID resolution: `did:plc` → `https://plc.directory/did:plc:<id>`; `did:web` → `<host>/.well-known/did.json` or `<host>/<path>/did.json`; overridable with `did_resolver_url`.
- Authorization-server metadata discovered from `/.well-known/oauth-authorization-server` (with protected-resource fallback); PDS discovered from the DID document service entry or `pds_url`.
- Uses pushed authorization requests (PAR), PKCE, and Ed25519 DPoP proofs (`crates/auth/src/dpop.rs`); default scope `atproto`.
- Calls the PDS `getSession` endpoint to obtain handle/email, then drops the AT Protocol access/refresh tokens (`crates/auth/src/atproto.rs`).
- Client metadata is served at `GET /oauth/client-metadata.json`; `client_id` normally points at that public URL. `SMUTJE_PUBLIC_URL` must match the public HTTPS origin.

**Allowlists** (`Allowlist` in `crates/auth/src/config.rs`):
- `atproto_dids`, `atproto_domains`, `oidc_emails`, `oidc_domains`. Empty lists allow all; any non-empty list restricts the corresponding provider kind.

**Test authorization server:** `bins/mock-auth` hosts an OIDC provider under `/oidc`, a GitHub-style provider under `/github`, and an AT Protocol authorization server plus minimal PDS under `/at` and `/pds` (`bins/mock-auth/src/lib.rs`). Acceptance script: `scripts/auth-e2e.sh`.

### Container Runtime (Sandbox)

**Implementation:** `crates/sandbox/src/container.rs`, selected in `bins/server/src/sandbox_setup.rs`.

- Detects `podman` first, then `docker`, by running `<binary> --version`. Podman is the preferred/fallback logical default.
- Runs project commands through the runtime CLI (`run`/`exec`/`rm`); container name `smutje-<project-id>`.
- Image comes from `SMUTJE_SANDBOX_IMAGE`; if unset, commands run in the local working copy with a development warning.
- If container startup fails, the server logs a warning and falls back to `LocalSandbox`.
- Terminals use the same sandbox's `interactive_command()` (e.g. `sh` or `podman exec -it ...`) through `portable-pty`.
- When the server itself runs in a container, the host runtime socket must be mounted: Podman socket preferred (`$XDG_RUNTIME_DIR/podman/podman.sock`, `CONTAINER_HOST=unix:///run/podman/podman.sock`) over `/var/run/docker.sock` (`deploy/README.md`, `deploy/quadlet/smutje.container`).

### Version Control / Project Sync

**Implementation:** `crates/sync/` (CLI wrapper) and `bins/server/src/sync_service.rs`.

- Uses the `jj` binary, tested against 0.34.0 (`TESTED_JJ_VERSION`), plus `git` for bare remote creation. `jj-lib` is intentionally not used.
- Per-project authoritative bare Git repository: `<SMUTJE_DATA_DIR>/repos/<project-id>.git`.
- Per-executor jj working copy: `<SMUTJE_DATA_DIR>/projects/<project-id>` on the server executor.
- Operations: `jj git init`/`clone`, snapshot, diff, change log, checkpoint, fetch/rebase, push, undo/operation restore, conflict detection, large-file checks (`crates/sync/src/repo.rs`).
- HTTP(S) remote authentication is passed through `GIT_CONFIG_*` environment variables so tokens are not written to repository config (`SyncConfig.http_auth_header`).
- Enable/disable: `SMUTJE_SYNC`; binary paths via `SMUTJE_JJ_BINARY` / `SMUTJE_GIT_BINARY`; large-file threshold `SMUTJE_MAX_FILE_BYTES`.
- Server default when unset is enabled (`bins/server/src/config.rs`); compose files default `SMUTJE_SYNC=0` because the slim image lacks `jj`/`git`.

**Git smart HTTP (inbound):**
- `GET /api/v1/projects/{project_id}/git/info/refs`
- `POST /api/v1/projects/{project_id}/git/git-upload-pack`
- `POST /api/v1/projects/{project_id}/git/git-receive-pack`
- Implemented by spawning `git upload-pack` / `git receive-pack` in stateless-RPC mode (`bins/server/src/routes/git.rs`).
- Auth accepts the normal bearer token, or HTTP Basic with the access token as the password (Git clients cannot send bearer headers) (`bins/server/src/auth.rs`).

### Git Forge Integrations

`crates/forge/src/lib.rs` is a Phase 1 stub. No GitHub/GitLab/Forgejo/Gitea/Tangled API client, OAuth app, pull-request, or issue integration exists yet.

### Web Fetch Tool

- `webfetch` tool in `crates/tools/src/webfetch.rs` performs arbitrary HTTP(S) GET requests.
- Timeout 30 s; body capped at 1 MB; text output capped at 100 KB; `User-Agent: smutje/0.1`.
- HTML is converted to text; `format` may be `text`, `html`, or `markdown`.
- Any egress filtering or URL allowlist must be supplied externally (network policy or proxy); the tool itself allows any `http`/`https` URL.

### Plugin Host

`crates/plugins/src/lib.rs` is a Phase 1 stub. The spec calls for a Wasmtime component host and an OpenCode JS plugin shim, but no Wasmtime/`deno_core` dependency or plugin loader exists.

## Data Storage

**Databases:**
- PostgreSQL 16 is the only database backend.
  - Connection: `DATABASE_URL` (default `postgres://smutje:smutje@localhost:5432/smutje`; compose uses the `postgres` host).
  - Client: `sqlx` 0.8 with `PgPool` (max 10 connections) in `crates/storage/src/lib.rs`.
  - Migrations: embedded via `sqlx::migrate!("./migrations")` from `crates/storage/migrations/`.
  - Tables: `users`, `devices`, `projects`, `sessions`, `messages`, `event_log`, `provider_credentials`, `identities`, `auth_tokens`, `auth_states`.
  - JSONB stores message parts, device capabilities, and author metadata; timestamps are `timestamptz`.
- SQLite is **not** implemented despite being listed as optional in `docs/spec.md`; `sqlx` has only the `postgres` feature enabled (`Cargo.toml`, `docs/progress.md`).
- Test database: testcontainers Postgres (`crates/storage/tests/postgres.rs`) or `TEST_DATABASE_URL` in CI.

**File Storage:**
- Local filesystem only, rooted at `SMUTJE_DATA_DIR` (platform data dir by default, `/data` in compose).
- `projects/` holds working copies; `repos/` holds bare Git repositories.
- No S3, MinIO, B2, or other object storage integration; no upload endpoint.

**Caching:**
- No external cache/Redis.
- Live session events use an in-process `tokio::sync::broadcast` hub with capacity `SMUTJE_EVENT_BUFFER` (default 1024); durable replay comes from the Postgres `event_log` table (`bins/server/src/routes/ws.rs`).

**Event Stream:**
- `GET /api/v1/sessions/{session_id}/events` for REST replay.
- `WS /api/v1/sessions/{session_id}/events/ws` for replay-then-live streaming with protocol handshake; bearer token may be supplied as `?token=`.
- Terminal I/O uses `WS /api/v1/projects/{project_id}/terminals/{terminal_id}/ws`.

## Authentication & Identity

**Application auth model:**
- Opaque access and refresh tokens issued by the server after an OIDC/GitHub/AT Protocol login (`bins/server/src/auth_service.rs`).
- Tokens are stored hashed with SHA-256 (`auth_tokens.token_hash`); refresh tokens rotate on use.
- Tokens are bound to a device record; `DELETE /api/v1/devices/{device_id}` revokes the device and its tokens.
- TTLs: `SMUTJE_ACCESS_TOKEN_TTL` (3600 s), `SMUTJE_REFRESH_TOKEN_TTL` (2592000 s), `SMUTJE_AUTH_STATE_TTL` (600 s).
- Login state is encrypted at rest in `auth_states` and single-use.
- Identities are keyed by `(provider, subject)` and linked to users; explicit link flows exist at `/api/v1/auth/link/atproto/start` and `/api/v1/auth/link/oidc/{provider}/start`.
- Web login can return a one-time code to an allowed redirect; `POST /api/v1/auth/exchange` converts it into tokens (`SMUTJE_ALLOWED_REDIRECTS`).
- Deprecated development fallback: `SMUTJE_DEV_TOKEN` static bearer token mapping to `SMUTJE_DEV_USER`. It is accepted alongside real tokens and should be unset in production.

**Endpoints:**
- Unauthenticated: `GET /api/v1/auth/providers`, `POST /api/v1/auth/atproto/start`, `POST /api/v1/auth/oidc/{provider}/start`, `GET /api/v1/auth/callback/atproto`, `GET /api/v1/auth/callback/oidc/{provider}`, `POST /api/v1/auth/refresh`, `POST /api/v1/auth/exchange`, `GET /oauth/client-metadata.json`.
- Authenticated: `/api/v1/auth/me`, `/api/v1/auth/logout`, `/api/v1/devices`, link starts.
- All business routes are scoped to the authenticated user; Git endpoints also accept HTTP Basic.

**TLS/transport:**
- Outbound TLS uses rustls (`reqwest` `rustls-tls`; `sqlx` `tls-rustls`). No OpenSSL dependency.
- Inbound TLS is expected to terminate at Traefik; the server itself binds plain HTTP on `SMUTJE_LISTEN` (default `0.0.0.0:8080`).

## Monitoring & Observability

**Error Tracking:**
- None. No Sentry, Rollbar, or equivalent integration.

**Logs:**
- `tracing` + `tracing-subscriber` with `EnvFilter`; default filter `smutje_server=info,tower_http=info,info`, compact format without targets (`bins/server/src/main.rs`).
- `RUST_LOG` overrides the filter (compose defaults to `info`).
- HTTP requests are traced by `tower_http::trace::TraceLayer` (`bins/server/src/app.rs`).
- Logs go to stdout/stderr and are collected by the container runtime (compose logs, journald for Quadlet).
- No metrics endpoint, OpenTelemetry exporter, or Prometheus integration.

**Health:**
- `GET /healthz` – liveness, unauthenticated.
- `GET /readyz` – readiness, checks PostgreSQL with `SELECT 1`, unauthenticated.
- Container healthchecks call `/healthz` with `curl` (`deploy/Containerfile`, compose files, Quadlet unit).

## CI/CD & Deployment

**Hosting:**
- Self-hosted OCI container plus PostgreSQL. Reference deployment is Docker Compose (`deploy/docker-compose.yml`) or rootless Podman (`deploy/podman-compose.yml`), optionally behind Traefik v3.3 (`deploy/docker-compose.traefik.yml`, `deploy/traefik/`).
- systemd Quadlet unit (`deploy/quadlet/smutje.container`) references `ghcr.io/smutje-dev/smutje-server:latest` with `AutoUpdate=registry`; the image is not published by any workflow currently in the repository.
- Compose volumes: `smutje-data` (`/data`) and `smutje-postgres-data`; Traefik volume `smutje-traefik-letsencrypt` (`acme.json`).
- Traefik obtains Let's Encrypt certificates via TLS-ALPN-01, redirects HTTP→HTTPS, sets HSTS and security headers, and proxies WebSockets (`deploy/docker-compose.traefik.yml`, `deploy/traefik/dynamic/smutje.yml`).

**CI Pipeline:**
- GitHub Actions workflow `.github/workflows/ci.yml`, triggered on pushes to `main` and pull requests.
- Jobs:
  - `fmt` – `cargo fmt --all -- --check`.
  - `clippy` – `cargo clippy --workspace --all-targets -- -D warnings`.
  - `test` – `cargo test --workspace` with a `postgres:16` service and `TEST_DATABASE_URL`; installs `jj` 0.34.0.
  - `wasm32` – builds `smutje-protocol` and `smutje-client` for `wasm32-unknown-unknown`.
  - `deny` – `EmbarkStudios/cargo-deny-action` with `deny.toml`.
  - `e2e` – `scripts/e2e.sh` compose smoke test; uploads compose logs on failure.
  - `agent-e2e`, `handoff-e2e`, `cross-machine-e2e`, `mcp-e2e`, `lsp-e2e`, `sync-e2e`, `auth-e2e`, `web`, `editor-e2e` – scripted acceptance suites; several install `jj` 0.34.0 and/or `trunk` 0.22.1.
- No workflow publishes containers, signs images, creates releases, or deploys to a hosting environment. `docs/releasing.md` describes a planned multi-arch GHCR/cosign/SBOM release process.

**Test/mock services:**
- Postgres service container in CI; testcontainers locally.
- `bins/mock-auth`, `bins/mock-llm`, `bins/mock-mcp`, and the scripted provider fixture `tests/fixtures/mock-agent.json`.
- All LLM calls in CI use mocks; no real provider API keys are required.

## Environment Configuration

**Server / database:**
- `DATABASE_URL`, `POSTGRES_USER`, `POSTGRES_PASSWORD`, `POSTGRES_DB` (compose only).
- `SMUTJE_CONFIG` (optional TOML file), `SMUTJE_LISTEN`, `SMUTJE_DEV_TOKEN`, `SMUTJE_DEV_USER`, `SMUTJE_EVENT_BUFFER`.
- `SMUTJE_DATA_DIR`, `RUST_LOG`.

**Agent / sandbox:**
- `SMUTJE_MODEL`, `SMUTJE_MOCK_SCRIPT`, `SMUTJE_SANDBOX_IMAGE`.
- `SMUTJE_PERMISSION_TIMEOUT`, `SMUTJE_EXECUTOR_TIMEOUT`, `SMUTJE_EXECUTOR_FALLBACK`, `SMUTJE_AUTO_APPROVE`.
- `SMUTJE_ENCRYPTION_KEY`.

**Providers:**
- `OPENAI_API_KEY`, `SMUTJE_OPENAI_BASE_URL`.
- `ANTHROPIC_API_KEY`, `SMUTJE_ANTHROPIC_BASE_URL`.
- `SMUTJE_OLLAMA_BASE_URL`, `OLLAMA_BASE_URL`, `SMUTJE_ENABLE_OLLAMA`.
- `OPENROUTER_API_KEY`, `GROQ_API_KEY`, `DEEPSEEK_API_KEY`, `XAI_API_KEY`, `MISTRAL_API_KEY`, `GEMINI_API_KEY`, `GOOGLE_API_KEY`.
- `AZURE_OPENAI_API_KEY`, `AZURE_OPENAI_ENDPOINT`.

**Sync:**
- `SMUTJE_SYNC`, `SMUTJE_JJ_BINARY`, `SMUTJE_GIT_BINARY`, `SMUTJE_MAX_FILE_BYTES`.

**Authentication:**
- `SMUTJE_AUTH_CONFIG` (TOML path), `SMUTJE_PUBLIC_URL`.
- `SMUTJE_ACCESS_TOKEN_TTL`, `SMUTJE_REFRESH_TOKEN_TTL`, `SMUTJE_AUTH_STATE_TTL`.

**Web client hosting:**
- `SMUTJE_WEB_DIR` (built trunk `dist/` directory; SPA fallback at `/`).
- `SMUTJE_CORS_ORIGINS` (comma-separated origins for a separately hosted web client).
- `SMUTJE_ALLOWED_REDIRECTS` (comma-separated prefixes for login-code redirects).

**Deployment overlay:**
- `SMUTJE_DOMAIN` / `DOMAIN`, `ACME_EMAIL` (Traefik/Let's Encrypt).
- `CONTAINER_HOST` (rootless Podman socket path for the Quadlet unit, when enabled).

**Test helpers:**
- `MOCK_LLM_BIND`, `MOCK_LLM_MODEL`, `MOCK_LLM_REPLY` (`bins/mock-llm`).
- `TEST_DATABASE_URL` (storage tests bypass testcontainers).
- `SMUTJE_E2E_URL`, `SMUTJE_E2E_TIMEOUT` (`scripts/e2e.sh`).

**Secrets location:**
- `.env` in the repository root (gitignored; present in the working tree). Values are not reproduced here.
- Container/compose environment; `~/.config/smutje/smutje.env` for the Quadlet unit.
- Auth client secrets live in the TOML file referenced by `SMUTJE_AUTH_CONFIG`.
- Provider API keys may live in the encrypted `provider_credentials` table; the encryption key is `SMUTJE_ENCRYPTION_KEY` or the development fallback derived from `SMUTJE_DEV_TOKEN`.
- Traefik ACME account/certificate material lives in the `smutje-traefik-letsencrypt` volume (`/letsencrypt/acme.json`).
- CI uses repository/environment secrets; no secrets are committed by the workflow itself.

## Webhooks & Callbacks

**Incoming:**
- `GET /api/v1/auth/callback/atproto` – AT Protocol OAuth redirect.
- `GET /api/v1/auth/callback/oidc/{provider}` – OIDC/GitHub OAuth redirect.
- `GET /oauth/client-metadata.json` – public AT Protocol client metadata document.
- `POST /api/v1/auth/exchange` – web login one-time code exchange (not a provider callback).
- Git smart HTTP ref advertisement and pack endpoints (request/response, not webhooks).
- WebSocket endpoints for session events and terminals (persistent connections, not webhooks).
- No generic incoming webhook receiver (no GitHub/GitLab/CI webhook route).

**Outgoing:**
- None. The server does not register or deliver webhooks. Outbound HTTP is limited to provider, auth, MCP, and `webfetch` calls, plus Git/jj remote operations initiated by an executor.
- Traefik performs ACME HTTP/TLS challenges to Let's Encrypt; the application itself has no outbound notification integration.

## Integration Gaps and Constraints

- **MCP OAuth:** Not implemented; remote MCP servers must accept static headers/tokens (`crates/mcp/src/lib.rs`, `docs/progress.md`).
- **OIDC hardening:** ID-token signatures are not verified; claims come from the `userinfo` endpoint over TLS. JWKS validation is a tracked gap.
- **Provider coverage:** No native Bedrock/Vertex adapters and no `models.dev` metadata fetch; context windows and pricing come from config, provider listings, or defaults.
- **SQLite:** Not implemented; `crates/storage` is Postgres-only.
- **Forge/debugger/plugins:** `crates/forge`, `crates/debug`, and `crates/plugins` are stubs with no external clients.
- **Sandbox default:** A container sandbox is used only when `SMUTJE_SANDBOX_IMAGE` is set; otherwise tools run directly in the working copy.
- **Runtime image contents:** The production image ships only `ca-certificates` and `curl`; `jj`, `git`, language servers, and local MCP commands require a derived image.
- **No external observability:** No metrics, tracing export, error tracking, or log aggregation integration is built in.

---

*Integration audit: 2026-11-16*
