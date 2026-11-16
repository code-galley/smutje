---
last_mapped_commit: fda2c939e8ea1ac9736351d75812daf054e70418
last_mapped_at: 2026-11-16
---
<!-- refreshed: 2026-11-16 -->
# Architecture

**Analysis Date:** 2026-11-16

## System Overview

Smutje is a single Cargo workspace that builds one server, one multi-target client, a dev CLI, and three test doubles. It is a self-hostable coding-agent harness: durable server state + event log, a transport-agnostic agent loop, and egui clients that can act as thin controllers or as remote executors.

```text
┌──────────────────────────────────────────────────────────────────────────┐
│                    Clients (bins/client, bins/devcli, wasm)              │
│  UI screens `ui_*.rs` → reducer `reducer.rs` → state `state.rs`          │
│  HTTP `api.rs` + WS `live.rs`   |   native executor `executor/`          │
└───────────────┬────────────────────────────────────┬─────────────────────┘
                │ REST /api/v1 (Bearer/device token) │ WS events
                ▼                                    ▼
┌──────────────────────────────────────────────────────────────────────────┐
│                         Server (bins/server)                             │
│  Router `app.rs` → handlers `routes/` → services `turn.rs`,              │
│  `handoff.rs`, `sync_service.rs`, `tooling.rs`, `terminals.rs`           │
│  Shared state `state.rs` (AppState + EventHub broadcast)                  │
└───────┬──────────────┬───────────────┬──────────────┬────────────────────┘
        │              │               │              │
        ▼              ▼               ▼              ▼
┌──────────────┐ ┌────────────┐ ┌────────────┐ ┌──────────────────────────┐
│ smutje-agent │ │ smutje-    │ │ smutje-    │ │ smutje-storage (Postgres)│
│ loop, ctx,   │ │ providers  │ │ tools      │ │ repositories + migrations│
│ permissions  │ │ openai/    │ │ builtin +  │ │ smutje-auth (OIDC/AT)    │
│              │ │ anthropic  │ │ sandbox    │ │ smutje-sync (jj CLI)     │
└──────┬───────┘ └─────┬──────┘ └─────┬──────┘ └──────────────────────────┘
       │               │              │
       └───────────────┴──────────────┴──────────────┐
                                                      ▼
                              ┌─────────────────────────────────────────┐
                              │ smutje-protocol (wire types, wasm-safe) │
                              │ config, lsp, mcp, editor, terminal      │
                              └─────────────────────────────────────────┘
```

There is no dependency injection framework. Composition happens in two places: `bins/server/src/state.rs` (`AppState::assemble`) and `bins/server/src/turn.rs` (`run_turn`), which builds a `smutje_agent::AgentRuntime` per turn from the loaded config, provider registry, tooling cache, and sandbox.

## Component Responsibilities

| Component | Responsibility | File |
|-----------|----------------|------|
| Workspace manifest | Flat crate/bin membership, shared deps, workspace lints | `Cargo.toml` |
| Wire protocol | DTOs, events, frames, ids, protocol version; must build for wasm32 | `crates/protocol/src/lib.rs` |
| Config | OpenCode-compatible discovery/parse/merge of config, agents, commands, permissions | `crates/config/src/lib.rs` |
| Providers | `Provider` trait, streaming model, OpenAI-compatible + Anthropic + mock adapters | `crates/providers/src/lib.rs` |
| Tools | `Tool` trait, built-in tool set, `ToolRegistry`, todo store, diagnostics trait | `crates/tools/src/lib.rs` |
| Sandbox | `Sandbox` trait, local + container (Podman/Docker) execution | `crates/sandbox/src/lib.rs` |
| Agent | Streaming agent loop, compaction, permission engine, subagents | `crates/agent/src/lib.rs` |
| Storage | Postgres `PgStore`, repository traits, migrations, secret cipher | `crates/storage/src/lib.rs` |
| Auth | OIDC + AT Protocol flows, PKCE, DPoP, allowlist | `crates/auth/src/lib.rs` |
| Sync | Jujutsu `jj` CLI wrapper and sync operations | `crates/sync/src/lib.rs` |
| LSP | Language-server manager, diagnostics provider, LSP tools | `crates/lsp/src/lib.rs` |
| MCP | stdio + streamable HTTP MCP client and tool adapter | `crates/mcp/src/lib.rs` |
| Editor | Rope buffer, selections, diff, syntax, keymap, vim (UI-agnostic) | `crates/editor/src/lib.rs` |
| Terminal | VT screen/buffer/codec (wasm-safe) + native PTY | `crates/terminal/src/lib.rs` |
| Plugins / Forge / Debug | Phase stubs | `crates/plugins/src/lib.rs`, `crates/forge/src/lib.rs`, `crates/debug/src/lib.rs` |
| Server | axum app, WS hub, executor registry, turn + handoff services | `bins/server/src/lib.rs` |
| Client | egui app, API/WS clients, reducer, UI widget library, native executor | `bins/client/src/main.rs` |
| Dev CLI | Protocol-level integration driving the real server | `bins/devcli/src/main.rs` |
| Mocks | Mock LLM/MCP/auth servers for tests | `bins/mock-llm`, `bins/mock-mcp`, `bins/mock-auth` |

## Pattern Overview

**Overall:** Ports-and-adapters (hexagonal) layered workspace with an event-sourced session log.

**Key Characteristics:**
- Every cross-boundary capability is a trait with at least two implementations: `Sandbox` (local/container), `Provider` (openai/anthropic/mock), `AgentStore` (server/agent test), `PermissionBroker` (server/allow-all/deny-all), `DiagnosticsProvider` (LSP/none), `TodoStore` (memory), and the `*Repository` traits in `crates/storage`.
- The domain crates (`agent`, `tools`, `providers`, `sandbox`) never import axum, sqlx, or the server. The server adapts them (`bins/server/src/agent_support.rs`, `bins/server/src/tooling.rs`).
- `smutje-protocol` is the only crate everything at the edge may share and is constrained to wasm-compatible dependencies.
- Session history is durable (Postgres event log) and live (process-local `tokio::sync::broadcast`). Live delivery is best-effort; replay is authoritative.
- One agent loop implementation runs in three places: the server (`bins/server/src/turn.rs`), the native desktop executor (`bins/client/src/executor/turn.rs`), and headless executor mode (`bins/client/src/executor/headless.rs`).

## Layers

**Protocol layer:**
- Purpose: Define every byte that crosses a process/machine boundary.
- Location: `crates/protocol/src/`
- Contains: `api.rs` REST DTOs, `event.rs` event payloads, `wire.rs` WS handshake, `model.rs` domain models, `executor.rs` executor/handoff DTOs, `ids.rs` newtypes, `sync.rs`, `terminal.rs`, `editor.rs`, `auth.rs`, `provider.rs`.
- Depends on: `serde`, `chrono`, `uuid` only (no tokio, no fs).
- Used by: every other crate and bin, including the wasm client.

**Domain layer:**
- Purpose: Behaviour independent of transport and persistence.
- Location: `crates/agent`, `crates/tools`, `crates/providers`, `crates/sandbox`, `crates/config`, `crates/editor`, `crates/terminal`, `crates/auth`, `crates/sync`, `crates/lsp`, `crates/mcp`.
- Contains: traits, pure logic, protocol adapters.
- Depends on: `smutje-protocol` plus focused third-party crates.
- Used by: server, client executor, and each other (`lsp`/`mcp` depend on `tools`; `tools` depends on `sandbox`; `agent` depends on `config`, `providers`, `sandbox`, `tools`).

**Persistence layer:**
- Purpose: Durable users, projects, sessions, messages, events, credentials, auth artifacts.
- Location: `crates/storage/src/`
- Contains: `PgStore` implementing `UserRepository`, `ProjectRepository`, `SessionRepository`, `MessageRepository`, `EventRepository`, `ProviderCredentialRepository`, `IdentityRepository`, `DeviceRepository`, `TokenRepository`, `AuthStateRepository`; `SecretCipher`; embedded migrations in `crates/storage/migrations/`.
- Depends on: `smutje-protocol`, `sqlx` (Postgres, runtime-checked queries).
- Used by: server only.

**Application layer (server):**
- Purpose: HTTP/WS surface, orchestration, executor lifecycle, auth middleware.
- Location: `bins/server/src/`
- Contains: `app.rs` router, `routes/*` handlers, `turn.rs`, `handoff.rs`, `executors.rs`, `sync_service.rs`, `tooling.rs`, `terminals.rs`, `auth_service.rs`, `agent_support.rs`, `state.rs`.
- Depends on: every domain crate plus storage.
- Used by: `bins/server/src/main.rs` and integration tests (`bins/server/tests/`).

**Presentation layer (client):**
- Purpose: Immediate-mode UI and native executor role.
- Location: `bins/client/src/`
- Contains: `app.rs` shell, `ui_*.rs` screens, `ui/` widget components, `reducer.rs`, `state.rs`, `api.rs`, `live.rs`, `platform.rs`, `task.rs`, `executor/`.
- Depends on: `protocol`, `editor`, `terminal`; native-only also `agent`, `config`, `providers`, `sandbox`, `sync`, `tools`.
- Used by: `bins/client/src/main.rs` (native + wasm).

## Data Flow

### Primary Request Path: user message → agent turn → streamed events

1. Client posts `POST /api/v1/sessions/{id}/messages` via `Api::post_message` in `bins/client/src/api.rs`.
2. `routes::messages::create` expands slash commands (`bins/server/src/commands.rs`), stores the message, emits `MessageCreated`, and calls `turn::maybe_start` (`bins/server/src/routes/messages.rs:96`).
3. `bins/server/src/turn.rs` guard: skip if no model, skip if the session is assigned to a live executor, then mark the session active in `AppState::active_sessions`.
4. `run_turn` loads session/project, ensures the workspace, loads OpenCode config via `ConfigLoader::new(workspace).load()`, builds the provider registry (`providers_setup.rs`), initializes per-project MCP/LSP tooling (`tooling.rs`), prepares jj sync, and constructs the sandbox (`sandbox_setup.rs`).
5. It assembles an `AgentRuntime` and calls `AgentLoop::run` (`crates/agent/src/run.rs`).
6. The loop streams `StreamEvent`s from `Provider::stream`, emitting `PartDelta` events per token; on completion it persists assistant parts (`MessageUpdated`) and executes any tool calls through `ToolRegistry` + `Sandbox`, appending a `Tool` role message; it repeats until no tool calls or `max_steps`.
7. `ServerAgentStore` (`bins/server/src/agent_support.rs`) writes every message/event to Postgres and publishes the event to `EventHub` (`bins/server/src/state.rs`).
8. WebSocket subscribers in `routes/ws.rs` replay from `after` in pages of 500 events, then forward live broadcasts; the client folds them in `bins/client/src/reducer.rs` and renders from `bins/client/src/ui_session.rs`.

### Tool Permission Flow

1. `PermissionEngine::check` resolves the tool + patterns against `PermissionConfig` (`crates/agent/src/permissions.rs`).
2. `Ask` calls `PermissionBroker::ask`; the server implementation `ServerPermissionBroker` persists a `PermissionAsked` event, publishes it, and waits for a controller answer with a timeout/auto-approve fallback.
3. The client renders `ui/permission_prompt.rs` and answers `POST /api/v1/sessions/{id}/permissions/{request_id}` (`routes/permissions.rs`); first answer wins.

### Executor / Handoff Flow

1. A native client enables "act as executor" (`bins/client/src/executor/runtime.rs`) or starts `smutje-client --executor` (`bins/client/src/executor/headless.rs`); it registers with `POST /api/v1/executors/register`.
2. It heartbeats on a timer; `bins/server/src/executors.rs` tracks live executors in memory, computes `Online`/`Busy`/`Offline` from heartbeats vs `Settings::executor_timeout`, and a reaper moves stranded sessions back to the server.
3. Session assignment is durable (`Session::executor_device_id`). `turn::maybe_start` refuses to run a session assigned to an online executor; the executor sees the assignment on its heartbeat and runs the same `AgentLoop` locally (`bins/client/src/executor/turn.rs`).
4. Moving a session between executors goes through `bins/server/src/handoff.rs`: pause, snapshot/push via jj sync, mark migrating, target pulls, resume — each step broadcast as `HandoffProgress`.

### Sync Flow

- `bins/server/src/sync_service.rs` owns server-side bare remotes and jj operations; the client drives `routes/sync.rs` (`status`, `snapshot`, `checkpoint`, `fetch`, `undo`, `diff`).
- All jj invocation is isolated in `crates/sync`; the crate shells out to the `jj` binary rather than linking `jj-lib` (documented in `crates/sync/src/lib.rs`).
- Git smart HTTP endpoints (`routes/git.rs`) let a remote executor clone/push the project.

### Terminal Flow

- `POST /api/v1/projects/{id}/terminals` starts a PTY inside the project sandbox (`bins/server/src/terminals.rs`, `crates/terminal/src/pty.rs`).
- `routes/terminal.rs` streams base64 frames over a WebSocket with `after` resume via a ring buffer; the client decodes with `crates/terminal/src/codec.rs` and renders `TerminalScreen` (`bins/client/src/ui_terminal.rs`).

**State Management:**
- Server: `AppState` is cloned per request (all fields `Arc`); durable truth in Postgres, live fan-out in `EventHub`.
- Client: single `ClientApp` struct plus pure `SessionState` in `reducer.rs`; async work is `poll_promise::Promise` polled once per frame (`task.rs`), never blocking the UI thread.

## Key Abstractions

**`AgentStore`:**
- Purpose: The agent loop's persistence boundary.
- Examples: `bins/server/src/agent_support.rs` (`ServerAgentStore`), `crates/agent/tests/agent_loop.rs` (`MemoryStore`).
- Pattern: async trait; methods append/update messages, append events, set session status, load history.

**`PermissionBroker`:**
- Purpose: Ask a human, without knowing about websockets.
- Examples: `ServerPermissionBroker` (`bins/server/src/agent_support.rs`), `AllowAllBroker`/`DenyAllBroker` (`crates/agent/src/permissions.rs`).

**`Provider`:**
- Purpose: Stream chat completions and tool calls.
- Examples: `crates/providers/src/openai.rs` (OpenAI-compatible family incl. ollama, openrouter, groq, mistral, xai, deepseek, azure, gemini), `crates/providers/src/anthropic.rs`, `crates/providers/src/mock.rs`.

**`Tool`:**
- Purpose: A model-invocable capability with JSON schema.
- Examples: `crates/tools/src/{read,write,edit,multiedit,patch,grep,glob_tool,list,bash,webfetch,todo,task}.rs`, `crates/lsp/src/tools.rs`, `crates/mcp/src/adapter.rs`.

**`Sandbox`:**
- Purpose: Run commands with uniform timeout/env/output semantics.
- Examples: `crates/sandbox/src/local.rs`, `crates/sandbox/src/container.rs` (rootless Podman preferred, Docker fallback, `detect_runtime` in `bins/server/src/sandbox_setup.rs`).

**Repository traits:**
- Purpose: Keep the server dependent on behaviour, not Postgres.
- Examples: all in `crates/storage/src/lib.rs` and `crates/storage/src/auth.rs`, implemented by `PgStore`.

**Event model:**
- Purpose: The single ordered log a controller replays and folds.
- Examples: `crates/protocol/src/event.rs` (`MessageCreated`, `MessageUpdated`, `PartDelta`, `PermissionAsked`, `PermissionResolved`, `HandoffProgress`, `ExecutorStatusChanged`, `Usage`, `SessionCompacted`, `FileDiff`, `SyncCheckpoint`).

## Entry Points

**Server binary:**
- Location: `bins/server/src/main.rs`
- Triggers: `smutje-server` process (container or bare).
- Responsibilities: tracing init, `Settings::load`, `AppState::init` (connect + migrate), spawn executor reaper, `build_app`, bind `Settings::listen`, graceful shutdown.

**Server library:**
- Location: `bins/server/src/app.rs` (`build_app`)
- Triggers: integration tests and embedding.
- Responsibilities: router assembly, auth middleware on protected routes, CORS, static web hosting fallback.

**Desktop/client binary:**
- Location: `bins/client/src/main.rs`
- Triggers: `smutje-client`, `smutje-client --executor`, or wasm bootstrap on `#smutje-canvas`.
- Responsibilities: eframe window (or canvas), `ClientApp::new`, headless executor dispatch.

**Dev CLI:**
- Location: `bins/devcli/src/main.rs`
- Triggers: developer scripts and `scripts/*-e2e.sh`.
- Responsibilities: exercise REST/WS/protocol flows against a real server (`e2e.rs`, `agent_e2e.rs`, `terminal_e2e.rs`).

**Mock services:**
- Location: `bins/mock-llm/src/main.rs`, `bins/mock-mcp/src/main.rs`, `bins/mock-auth/src/main.rs`
- Triggers: integration tests, `tests/fixtures/*.json`, `scripts/agent-e2e.sh`, `auth-e2e.sh`, `mcp-e2e.sh`.
- Responsibilities: deterministic OpenAI-compatible model, stdio MCP server, OIDC/AT Proto auth server.

## Architectural Constraints

- **Wasm boundary:** `crates/protocol` and `crates/editor` and the non-PTY parts of `crates/terminal` must compile for `wasm32-unknown-unknown`. No tokio, no filesystem, no native-only deps in `crates/protocol`. The client gates native code with `#[cfg(not(target_arch = "wasm32"))]` (`bins/client/src/main.rs`, `Cargo.toml` target sections).
- **Process/threading:** Tokio multi-thread runtime on the server and native client (`bins/client/src/task.rs`). The client UI never blocks: all I/O is a polled `Promise`. CPU-ish work that touches sync APIs uses `tokio::task::spawn_blocking` (e.g. config loading in `turn.rs`).
- **Global state:** `EventHub` broadcast channel and `ExecutorRegistry` are process-local by design (server restart forgets live executors; durable assignment lives in Postgres). `AppState::active_sessions` is a `std::sync::Mutex<HashSet<SessionId>>` guard against concurrent turns. `TaskTool` uses a subagent depth counter.
- **Unsafe code:** forbidden workspace-wide (`#![forbid(unsafe_code)]` in every crate, `unsafe_code = "forbid"` in `Cargo.toml`).
- **Layering:** domain crates must not depend on `axum`, `sqlx`, or `bins/*`. `crates/sync` is the only place that may call `jj`. `crates/sandbox` is the only place that may call container runtimes.
- **Protocol compatibility:** additive changes within major version; `PROTOCOL_VERSION`/`MIN_SUPPORTED_PROTOCOL_VERSION` in `crates/protocol/src/lib.rs`, negotiated in `wire.rs` and enforced in `routes/ws.rs`.
- **Storage:** SQL uses runtime-checked `sqlx::query` so the workspace builds without a live database. Postgres is default; SQLite remains a documented gap.
- **License/tooling:** every source file starts with `// SPDX-License-Identifier: AGPL-3.0-or-later`; all Cargo commands go through `mbx` (see `AGENTS.md`).

## Anti-Patterns

### Adding a native dependency to the protocol crate

**What happens:** Reaching for `tokio`, `std::fs`, `reqwest`, or `portable-pty` inside `crates/protocol`.
**Why it's wrong:** The wasm client links this crate; the `wasm32` check in CI (`mbx build -p smutje-protocol --target wasm32-unknown-unknown`) and the browser build break.
**Do this instead:** Keep DTOs data-only in `crates/protocol/src/*`; put transport/process code in the owning crate and gate native modules like `crates/terminal/src/lib.rs` does for `pty`.

### Putting business logic in HTTP handlers

**What happens:** A handler in `bins/server/src/routes/` orchestrating provider setup, agent loops, or jj operations inline.
**Why it's wrong:** Handlers become untestable without HTTP, and the same flow must also run from the executor and from tests.
**Do this instead:** Handlers validate + authorize and delegate to a service (`turn::maybe_start`, `handoff::move_session`, `sync_service::SyncService`, `tooling::ToolingCache`) as `routes/messages.rs`, `routes/executors.rs`, and `routes/sync.rs` do.

### Networking or egui types inside the reducer

**What happens:** Calling the API or referencing `egui::Ui` from `bins/client/src/reducer.rs`.
**Why it's wrong:** The reducer is deliberately pure so event folding is unit-testable without a server or window (see its module docs).
**Do this instead:** Keep `reducer.rs` operating on `smutje_protocol` types only; do I/O in `api.rs`/`live.rs`, draw in `ui_*.rs`/`ui/*`.

### UI components reading application state

**What happens:** A widget in `bins/client/src/ui/` reaching into `ClientApp`.
**Why it's wrong:** Components must be reusable across session view, editor, and phone layouts and drawable from fixtures by the gallery (documented in `bins/client/src/ui/mod.rs`).
**Do this instead:** Pass data in and return a result from `show(...)`; put pure label/colour logic in `#[must_use]` helpers beside the component.

### Bypassing the sandbox for project commands

**What happens:** Calling `std::process::Command` or `tokio::process::Command` on workspace files from new tool code.
**Why it's wrong:** It breaks the spec rule that project commands run inside the sandbox and diverges timeout/output semantics.
**Do this instead:** Go through `smutje_sandbox::Sandbox` as `crates/tools/src/bash.rs` does; the server selects local vs container in `bins/server/src/sandbox_setup.rs`.

## Error Handling

**Strategy:** Typed errors at crate boundaries, `anyhow` in binaries/services, protocol-level error envelope for HTTP.

**Patterns:**
- Per-crate `thiserror` enums: `AgentError`, `ProviderError`, `StorageError`, `AuthError`, `SyncError`, `McpError`, `TerminalError`, `EditorError`.
- Server handlers return `Result<_, ApiError>`; `bins/server/src/error.rs` maps `StorageError` and hides internal details (`Internal` logs, never returns).
- Domain crates return `Result` and never panic on user input; tests assert error paths.
- Startup uses `anyhow::Context` for readable failures (`bins/server/src/main.rs`).
- Background turn failures append an `Agent error:` reply and reset session status rather than leaving it Active (`bins/server/src/turn.rs`).

## Cross-Cutting Concerns

**Logging:** `tracing` + `tracing-subscriber` `EnvFilter` on the server (`bins/server/src/main.rs`); no `println!` in library code; stderr-truncation and `<redacted>` handling for secrets (`crates/protocol/src/executor.rs`, `bins/client/src/live.rs`).

**Validation:** Path traversal is centralized in `crates/tools/src/paths.rs` for tools and in `routes/files.rs` for editor endpoints; request validation happens in handlers before service calls.

**Authentication:** `auth::require_token` middleware (`bins/server/src/auth.rs`) accepts Bearer, `?token=` (for WebSockets), and HTTP Basic (for Git clients). Sessions/devices/tokens are managed by `auth_service.rs` over `crates/auth` + storage; provider API keys are encrypted with `SecretCipher`.

**Configuration:** Server settings come from env (`bins/server/src/config.rs`); project behavior comes from OpenCode-compatible files merged by `crates/config`.

---

*Architecture analysis: 2026-11-16*
