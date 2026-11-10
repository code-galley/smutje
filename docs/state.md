<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Smutje — Current State (handoff for another model)

_Last updated: 2026-11-10 · HEAD `df337ff` · 373 workspace tests passing_

This document is the fastest way to load the repository into context. Read it
first, then `AGENTS.md`, `docs/spec.md`, `docs/decisions.md`, and
`docs/progress.md`. The spec is the long-term contract; this file is what is
actually built, how it fits together, and what remains.

## 1. What Smutje is

A self-hostable coding-agent harness written entirely in Rust. An axum server
holds projects, users, sessions, and history. egui/eframe clients run on desktop
and in the browser (wasm32) and can steer the same session; capable nodes or the
server execute the agent loop. Projects are Jujutsu repos synced through the
server. It is compatible with OpenCode assets: config, agents, commands,
providers, permissions, MCP, LSP, and (eventually) plugins.

License: **AGPL-3.0-or-later**. Every source/manifest has an SPDX header.
Dependencies are enforced with `cargo-deny`.

## 2. Status

Implemented: **Phases 1–7**.

| Phase | Scope | State |
|---|---|---|
| 1 | Workspace, protocol, storage, axum server, WS event hub, devcli, deployment | Done |
| 2 | Agent loop, tools, permissions, providers | Done (Bedrock/Vertex and models.dev gaps) |
| 3 | MCP client + LSP manager/diagnostics | Done (remote MCP OAuth gap) |
| 4 | Jujutsu project sync | Done (wraps `jj` CLI; see deviations) |
| 5 | AT Proto + OIDC/GitHub auth, identities, devices, tokens | Done (ID-token verification gap) |
| 6 | egui desktop + web clients, branding, static hosting | Done (desktop executor embedding gap) |
| 7 | Editor + terminal, LSP endpoints, PTY streaming | Done (UI/visual acceptance gap) |
| 8 | Debugger (DAP) | **Next — `crates/debug` is a stub** |
| 9 | Executor handoff | Not started |
| 10 | Mobile | Not started |

Recently added outside the phase lists: Smutje artboard branding + `Artboard` /
`Artboard Dark` themes, spacing system, Enter-to-send, optional/empty provider
API keys, platform-default data directory.

## 3. Repository layout

```
crates/   protocol config providers agent tools mcp lsp sync auth storage
          sandbox editor terminal debug plugins forge
bins/     server client devcli mock-auth mock-mcp
docs/     spec.md decisions.md progress.md state.md releasing.md
deploy/   Containerfile, compose (Docker/Podman), Traefik, Quadlet
scripts/  e2e.sh agent-e2e.sh mcp-e2e.sh lsp-e2e.sh sync-e2e.sh
          auth-e2e.sh web-e2e.sh editor-e2e.sh
assets/   branding (artboard SVG/PNGs)
tests/    fixtures for scripted mock providers
```

Crate status:

- **Implemented:** `protocol`, `config`, `providers`, `agent`, `tools`, `mcp`,
  `lsp`, `sync`, `auth`, `storage`, `sandbox`, `editor`, `terminal`, `server`,
  `client`, `devcli`, `mock-auth`, `mock-mcp`.
- **Stubs:** `debug` (Phase 8), `plugins` (Phase 9/plugin phase), `forge`
  (Git forge integration section).

`crates/protocol` is the shared wire model and **must always compile for
wasm32** (no tokio/filesystem/native deps). Everything cross-process uses its
types.

## 4. Architecture

### Server (`bins/server`)

- `axum` REST under `/api/v1`, one WebSocket event stream per session, plus a
  dedicated terminal WebSocket.
- `AppState` holds: `PgStore`, `EventHub` (tokio broadcast), settings, dev user,
  tools, `ServerAgentStore`, `ServerPermissionBroker`, `MemoryTodoStore`,
  `SecretCipher`, mock provider, `ToolingCache` (MCP/LSP per project), sync
  service, `AuthService`/`AuthClient`, `TerminalRegistry`.
- Postgres via sqlx; migrations embedded and run at startup. Schema:
  users/devices/projects/sessions/messages/event_log (0001),
  provider_credentials (0002), identities/auth_tokens/auth_states + device
  revocation (0003), nullable provider secrets (0004).
- Event log is global `bigserial`; clients resume with `after=<event_id>`.
  WebSocket connects: client hello (protocol version) → server hello →
  replay from DB → live broadcast with dedupe. Subscribe happens before replay.
- Agent turns are spawned on user messages (`turn.rs`) when a model is
  configured. A turn loads OpenCode config, builds providers/tools, fetches and
  rebases jj, runs the loop, checkpoints/pushes, and emits `sync_checkpoint`.
- Per-project `ToolingCache` starts MCP clients and an `LspManager` lazily and
  reuses them for the process lifetime. Editing `opencode.json` needs a restart.
- Terminal registry spawns PTYs through the sandbox's interactive command,
  keeps a 1 MiB drop-oldest scrollback buffer, and streams base64 output/input
  over `/projects/{id}/terminals/{id}/ws` (no hello frame on this socket).
- Workspaces and repos live under `SMUTJE_DATA_DIR` (default platform data dir:
  `~/Library/Application Support/smutje` on macOS, `~/.local/share/smutje` on
  Linux; compose uses `/data`). Empty env var = default. Init errors name the
  directory.

### Protocol (`crates/protocol`)

Ids (`UserId`, `ProjectId`, `SessionId`, `MessageId`, `PartId`, `DeviceId`,
`TerminalId`, `EventId`), domain models, `Part`/`Message`, `Event`/`EventPayload`
(message/tool/part deltas, usage, compaction, file diff, sync checkpoint,
permission prompts/resolution, session/executor updates), REST DTOs, auth
session/device DTOs, provider/model DTOs, sync DTOs, editor/LSP DTOs, terminal
frames, WS handshake and `PROTOCOL_VERSION = 1`.

### Storage (`crates/storage`)

`PgStore` implements repository traits: users, projects, sessions, messages
(+part updates), events, provider credentials (AES-256-GCM), identities,
devices, hashed access/refresh tokens with rotation, single-use auth states.
SQL is runtime-checked; builds need no database.

### Agent (`crates/agent`)

- Streaming loop: system prompt (agent markdown + AGENTS.md/instruction globs),
  model call, `part_delta` events, tool execution, tool result messages, usage
  events, repeat until stop; empty assistant message + `message_updated`.
- Context budget and summarising compaction (`session_compacted`).
- Permission engine: OpenCode action/glob rules, longest match, broker prompts,
  first answer wins, session memory, timeout auto-deny.
- Subagents via `task`; `AgentStore`/`PermissionBroker` traits keep it free of
  HTTP/DB. Appends LSP diagnostics to edit tool results.
- Emits `file_diff` events for live edit display; does not overwrite open
  editor buffers silently.

### Providers (`crates/providers`)

`Provider` trait (list models, stream chat with tools, token estimate),
`ProviderRegistry`, OpenAI-compatible adapter (OpenAI, Azure, Ollama/LM
Studio/vLLM, OpenRouter, Groq, DeepSeek, xAI, Mistral, Gemini-compatible),
native Anthropic Messages adapter, scripted `MockProvider`, SSE decoding, cost
helpers. **No native Bedrock/Vertex; no models.dev fetch.** Model metadata comes
from `opencode.json`, provider model lists, or conservative defaults.

### Tools (`crates/tools`)

read, write, edit, multiedit, patch, list, glob, grep (ignore-aware), bash
(sandbox), webfetch, todoread/todowrite, task; root-confined paths (`.jj`/`.git`
blocked), output limits, JSON-schema registry, shared `FileDiagnostic` /
`DiagnosticsProvider`.

### Sandbox (`crates/sandbox`)

`Sandbox` trait: exec with timeout/output caps, cwd jailing, and
`interactive_command()` for terminals. Local backend (development fallback) and
Podman/Docker container backend (workspace bind mount, network off by default).
Server uses a container only when `SMUTJE_SANDBOX_IMAGE` is set; otherwise warns
and runs locally.

### MCP (`crates/mcp` + `bins/mock-mcp`)

OpenCode `mcp` config, stdio and streamable HTTP transports, initialize/tools
list/call, SSE parsing, server-request replies, timeouts. Tools namespaced
`mcp__<server>__<tool>` and merged into the per-turn registry; permission engine
applies. Remote OAuth not implemented (static headers/tokens work).

### LSP (`crates/lsp`)

Lazy per-project manager: Content-Length framing, initialize/didOpen/didChange,
diagnostics collection, hover/definition/references/completion/rename/format,
PATH-probed defaults (rust-analyzer, typescript-language-server,
pyright-langserver, gopls, clangd), OpenCode `lsp` overrides. Server exposes
`/projects/{id}/lsp/{completion,hover,definition,references,rename,format,diagnostics}`;
protocol positions are 0-based. Live rust-analyzer tests pass.

### Sync (`crates/sync`)

**Deviation:** wraps the `jj` CLI (tested 0.34.0), not `jj-lib`, because
high-level snapshot/rebase/push live in unstable `jj-cli`. All VCS usage stays in
this crate. API: init with remote, clone, open, snapshot, diff/range, change log,
conflicts, checkpoint (local/pushed), fetch, rebase, push, undo/op restore,
large-file scan. Server remote is a bare Git repo under `data_dir/repos/<id>.git`.
Git import seeds the remote before repointing `origin` (fetching an empty remote
would drop the cloned history).

### Auth (`crates/auth`)

OIDC authorization-code + PKCE (discovery, endpoint overrides, userinfo),
GitHub OAuth2, AT Proto OAuth (handle/DID/PDS discovery, protected-resource/AS
metadata, PAR, PKCE, Ed25519 DPoP, `getSession`), allowlists, provider config
from TOML. **Gaps:** ID-token signatures are not verified (userinfo is trusted
over TLS); AT tokens are discarded after `getSession`; live browser flow not
automated (mock AS in tests).

Server: login/link/callback/refresh/logout/me/device endpoints, encrypted
single-use login state, opaque access + rotating refresh tokens (hashed),
device revocation, per-user project/provider scoping. Web login uses
`app_redirect` + one-time `login_code` exchanged at `/auth/exchange`. The static
dev token remains accepted when configured (legacy/local development).

### Client (`bins/client`)

One eframe/egui codebase, native + wasm32. Reducer-driven state; HTTP via
reqwest + poll-promise; event WS via ewebsock. Screens: login (token/provider),
projects/sessions, streaming chat (text/reasoning/tool cards/diffs/permissions/
todos/usage), files + editor (tabs, LSP completion/hover/definition/rename/
format/diagnostics, fuzzy finder, Vim subset, hunk accept/reject, agent-edit
reload), jj log, terminal panel (VT rendering, input/resize/replay), settings
(account/devices/providers/models/theme/editor/terminal), command palette,
responsive narrow tabs, `Artboard`/`Artboard Dark` themes, emblem/favicon.
Composer sends on Enter, Shift+Enter newline.

**Client gaps:** desktop is controller-only (no embedded executor); project
upload missing (new + Git URL import exist); editor text mirror/undo trade-offs,
no split panes/project-wide search/visual Vim; terminal viewport only (no
scrollback scrolling). See `docs/progress.md` Phase 6/7.

### Deployment (`deploy/`)

Multi-stage Containerfile (non-root, slim), Docker/Podman compose, Traefik
configs/overlay, Quadlet unit, `.env.example`. The runtime image does **not**
ship `jj`, `git`, language servers, or the built web client; set
`SMUTJE_WEB_DIR`, mount assets, or extend the image. Compose defaults
`SMUTJE_SYNC=0`.

## 5. Key commands

```sh
# local server (requires Postgres; data dir defaults to platform path)
docker run --rm -d --name smutje-db -e POSTGRES_USER=smutje \
  -e POSTGRES_PASSWORD=smutje -e POSTGRES_DB=smutje -p 5432:5432 postgres:16-alpine
DATABASE_URL=postgres://smutje:smutje@localhost:5432/smutje \
SMUTJE_DEV_TOKEN=dev-token cargo run -p smutje-server

# desktop client
cargo run -p smutje-client

# web client
(cd bins/client && trunk build --dist dist)   # trunk 0.22.1
SMUTJE_WEB_DIR=bins/client/dist cargo run -p smutje-server

# agent/protocol checks
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                      # 373 tests
cargo build -p smutje-protocol --target wasm32-unknown-unknown
cargo build -p smutje-client --target wasm32-unknown-unknown
cargo deny check
```

On macOS with Rancher Desktop, export
`DOCKER_HOST=unix://$HOME/.rd/docker.sock` for testcontainers and compose.

Acceptance scripts (each starts throwaway Postgres/server unless noted):

- `scripts/e2e.sh` — compose build + create project/session/message + WS replay.
- `scripts/agent-e2e.sh` — mock LLM: read/write, permission prompts, file verify,
  live `file_diff`.
- `scripts/mcp-e2e.sh` — local stdio MCP tool call with permission.
- `scripts/lsp-e2e.sh` — real rust-analyzer diagnostics after an edit.
- `scripts/sync-e2e.sh` — two executors converge, forced conflict resolves, Git
  import.
- `scripts/auth-e2e.sh` — mock OIDC + AT Proto login, linking/merge, shared
  project, refresh rotation, device revocation, logout.
- `scripts/web-e2e.sh` — trunk build, serve wasm, SPA fallback, favicon/emblem.
- `scripts/editor-e2e.sh` — diagnostics, completion, formatting, PTY command.

CI jobs in `.github/workflows/ci.yml`: fmt, clippy, tests (Postgres service),
wasm, cargo-deny, compose e2e, agent/mcp/lsp/sync/auth/web/editor e2e. LSP/web
jobs install rust-analyzer/trunk; sync installs jj 0.34.

## 6. Configuration (summary)

`SMUTJE_*` env/TOML: listen, database URL, dev token/user, event buffer, data
dir, model, mock script, sandbox image, permission timeout, auto-approve
(dev only), encryption key, sync on/off + jj/git binaries + max file bytes,
auth config path/public URL/token TTLs, web dir, CORS origins, allowed
redirects. Provider keys (`OPENAI_API_KEY`, `ANTHROPIC_API_KEY`,
`SMUTJE_OLLAMA_BASE_URL`, etc.) or stored credentials. Auth providers live in a
TOML file (`SMUTJE_AUTH_CONFIG`). See `.env.example`.

Data-dir note: an empty `SMUTJE_DATA_DIR` uses the platform path; a
container-oriented `/data` on a desktop causes a read-only error (now reported
with the offending path).

## 7. Verification snapshot

- `cargo test --workspace` — **373 passed, 0 failed**.
- `cargo fmt` clean, `clippy -D warnings` clean, wasm32 protocol/client clean.
- `cargo deny check` — advisories/bans/licenses/sources ok (documented ignores:
  dev-only `astral-tokio-tar`, `unsafe-libyaml`, and eframe UI crates
  `ttf-parser`/`zbus` split crates).
- The agent/MCP/LSP/sync/auth/web/editor scripts pass locally (rust-analyzer
  1.95, jj 0.34, trunk 0.22.1 in `.tools/`, ignored by git). The compose e2e last
  passed before the Phase 7 UI changes; the CI `e2e` job is the authoritative
  run for the current image.

## 8. Known limitations / traps

- Visual browser+desktop acceptance is not automated; UI behavior is covered by
  reducer/unit tests, compile checks, and web hosting e2e.
- `crates/protocol` must stay wasm-safe; adding tokio/native deps there breaks CI.
- All jj access must remain in `crates/sync`; use `Sandbox` for process
  spawning; no project commands outside the sandbox.
- `sync_status` exposes host workspace/remote paths (dev-only convenience; gate
  under real auth).
- Dev bearer token is still accepted when configured; production should unset.
- OIDC ID-token signatures unverified; AT Proto tokens not persisted.
- Editor: `String` mirror + rope buffer means egui undo is bypassed; disjoint
  edits in one frame collapse; completion does not replace the typed prefix.
- Terminal: viewport only, approximate bold, container PTY untested beyond
  command construction.
- Tooling/MCP/LSP caches live for the process; config changes need a restart.
- `target/debug` grows fast (wasm+egui); if linking fails with “No space left”,
  remove `target/debug/incremental` (safe) or run `cargo clean`.
- `.env` created from `.env.example` is container-oriented; for local runs keep
  `SMUTJE_DATA_DIR` empty.

## 9. Next: Phase 8 (Debugger, DAP)

`crates/debug` is an empty stub. Planned contract (from `docs/spec.md`):

- DAP client: launch/attach adapters inside the sandbox (CodeLLDB/lldb-dap,
  debugpy, js-debug, Delve), configurable adapters.
- Launch configs in project `opencode.json`, import VS Code `launch.json`.
- UI: breakpoints (conditional/logpoints), toolbar, call stack, variables/watch,
  debug console; remote from web/phone.
- Agent tools: start/stop, set/clear breakpoints, step, read stack/variables,
  evaluate; permission engine default ask for start/evaluate.
- Debug sessions follow executor on handoff (Phase 9).

Suggested order: protocol DTOs/events → `crates/debug` DAP transport/client with
a mock adapter test → sandbox adapter launch → server endpoints/registry →
client panel → agent tools → e2e script → docs.

After Phase 8: Phase 9 handoff (executor migration, capability heartbeats,
secrets delivery) and Phase 10 mobile. Cross-cutting: OpenCode plugin host, Git
forges, backups, cost limits, notifications, sharing/multiplayer, secrets,
release packaging, text shaping/accessibility/translations.

## 10. Reading order for a new model

1. This file.
2. `AGENTS.md` (rules and required checks).
3. `docs/spec.md` (full contract; Phase 8 next).
4. `docs/decisions.md` (why things are the way they are, deviations).
5. `docs/progress.md` (phase checklists, verification, gaps).
6. Code: `crates/protocol/src/lib.rs` → `bins/server/src/{lib,app,state,turn}.rs`
   → `crates/agent/src/run.rs` → relevant crate.

Before changing anything: run the check suite in §5, keep changes phase-scoped,
add tests, update `docs/progress.md`/`docs/decisions.md`, and preserve SPDX
headers and the AGPL license.
