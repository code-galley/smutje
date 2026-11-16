---
last_mapped_commit: fda2c939e8ea1ac9736351d75812daf054e70418
last_mapped_at: 2026-11-16
---
<!-- refreshed: 2026-11-16 -->
# Codebase Structure

**Analysis Date:** 2026-11-16

## Directory Layout

```text
smutje/
├── Cargo.toml              # Flat workspace: 16 crates + 6 bins, shared deps, lints
├── Cargo.lock
├── AGENTS.md               # Working rules (mbx, layer rules, SPDX)
├── deny.toml               # cargo-deny license/ban policy (AGPL-compatible deps)
├── rustfmt.toml            # edition 2024, max_width 100, shorthand imports
├── rust-toolchain.toml     # 1.95.0 + rustfmt/clippy + wasm32 target
├── README.md
├── assets/branding/        # App icons and SVG art (embedded into the client)
├── bins/
│   ├── server/             # axum app, routes, services, executor registry
│   ├── client/             # egui/eframe app (desktop + wasm) + native executor
│   ├── devcli/             # protocol-level CLI client for e2e scripts
│   ├── mock-llm/           # OpenAI-compatible deterministic model
│   ├── mock-mcp/           # stdio MCP server for tests
│   └── mock-auth/          # OIDC + AT Proto test authorization server
├── crates/
│   ├── protocol/           # wire types; wasm32-safe
│   ├── config/             # OpenCode-compatible config loading
│   ├── providers/          # LLM provider trait + adapters
│   ├── tools/              # built-in agent tools + registry
│   ├── sandbox/            # local/container command execution
│   ├── agent/              # agent loop, permissions, context, subagents
│   ├── storage/            # Postgres store, repos, migrations, secret cipher
│   ├── auth/               # OIDC / AT Proto protocol client
│   ├── sync/               # jj CLI wrapper (only place jj is called)
│   ├── lsp/                # LSP manager, diagnostics, LSP tools
│   ├── mcp/                # MCP client + tool adapter
│   ├── editor/             # UI-agnostic editor core
│   ├── terminal/           # VT screen + codec + native PTY
│   ├── plugins/            # stub (Wasmtime host + JS shim later)
│   ├── forge/              # stub (GitHub/GitLab/Forgejo/Gitea/Tangled)
│   └── debug/              # stub (DAP debugger)
├── deploy/                 # Containerfile, compose, quadlet, Traefik config
├── docs/                   # spec.md, ui-design.md, decisions.md, progress.md, state.md
├── scripts/                # e2e and packaging shell scripts
├── tests/fixtures/         # mock LLM/MCP/LSP fixture configs
├── .github/workflows/      # CI: fmt, clippy, test, wasm, deny, compose smoke
├── .planning/codebase/     # GSD codebase maps (this document)
├── .tools/                 # Local jj binary used by tests
└── .env.example            # Documented configuration surface (do not read .env)
```

## Directory Purposes

**`crates/protocol/`:**
- Purpose: The single source of truth for REST DTOs, WS frames, event payloads, domain models, ids, and protocol version.
- Contains: `api.rs`, `auth.rs`, `editor.rs`, `event.rs`, `executor.rs`, `ids.rs`, `model.rs`, `provider.rs`, `sync.rs`, `terminal.rs`, `wire.rs`, `lib.rs`.
- Key files: `crates/protocol/src/lib.rs` (re-exports + `PROTOCOL_VERSION`), `crates/protocol/src/event.rs` (event enum), `crates/protocol/src/wire.rs` (handshake/compatibility), `crates/protocol/src/model.rs` (Project/Session/Message/Part).

**`crates/config/`:**
- Purpose: Discover and merge global + project OpenCode config into `LoadedConfig`.
- Contains: `lib.rs`, `loader.rs`, `markdown.rs`, `types.rs`.
- Key files: `crates/config/src/loader.rs`, `crates/config/src/types.rs` (`Config`, `LoadedConfig`, `AgentDefinition`, `PermissionRule`), `crates/config/src/lib.rs` (`builtin_agents`, `expand_command`).

**`crates/providers/`:**
- Purpose: Transport-agnostic chat request/stream model plus concrete LLM adapters.
- Contains: `lib.rs` (`Provider`, `ProviderRegistry`, `ModelRef`, `SseDecoder`), `openai.rs`, `anthropic.rs`, `mock.rs`, `sse.rs`.
- Key files: `crates/providers/src/lib.rs`, `crates/providers/src/openai.rs` (family constructors `openai`, `ollama`, `openrouter`, `groq`, `mistral`, `xai`, `deepseek`, `azure`, `gemini`).

**`crates/tools/`:**
- Purpose: Built-in model tools, sandbox-backed bash, path safety, todo state, diagnostics bridge.
- Contains: one module per tool plus `registry.rs`, `paths.rs`, `diagnostics.rs`.
- Key files: `crates/tools/src/lib.rs` (`Tool`, `ToolContext`, `ToolOutput`, `TodoStore`), `crates/tools/src/registry.rs` (`ToolRegistry::builtin`), `crates/tools/src/paths.rs`.

**`crates/sandbox/`:**
- Purpose: The only place container runtimes and local process execution are invoked.
- Contains: `lib.rs` (`Sandbox` trait, `ExecRequest`/`ExecOutput`), `local.rs`, `container.rs`, `process.rs`.
- Key files: `crates/sandbox/src/lib.rs`, `crates/sandbox/src/container.rs` (`ContainerRuntime::{Podman,Docker}`).

**`crates/agent/`:**
- Purpose: The streaming agent loop, context compaction, permission rules, system prompt, subagents.
- Contains: `lib.rs`, `run.rs`, `context.rs`, `permissions.rs`, `prompt.rs`, `store.rs`, `error.rs`.
- Key files: `crates/agent/src/run.rs` (`AgentRuntime`, `AgentLoop`, `LoopSettings`), `crates/agent/src/permissions.rs`, `crates/agent/src/store.rs` (`AgentStore` trait).

**`crates/storage/`:**
- Purpose: Durable state; Postgres via sqlx with repository traits and embedded migrations.
- Contains: `lib.rs` (core repos + `PgStore`), `auth.rs` (identity/device/token repos), `crypto.rs` (`SecretCipher`), `error.rs`, `migrations/`.
- Key files: `crates/storage/src/lib.rs`, `crates/storage/src/auth.rs`, `crates/storage/migrations/0001_init.sql`, `0002_provider_credentials.sql`, `0003_auth.sql`, `0004_optional_provider_secrets.sql`.

**`crates/auth/`:**
- Purpose: Browser-facing OIDC/AT Proto flows, PKCE, DPoP, allowlists; turns callbacks into `Identity`.
- Contains: `lib.rs`, `oidc.rs`, `atproto.rs`, `dpop.rs`, `config.rs`, `util.rs`, `error.rs`.

**`crates/sync/`:**
- Purpose: Jujutsu integration and project sync primitives over the `jj` CLI.
- Contains: `lib.rs` (`SyncConfig`, `TESTED_JJ_VERSION`), `repo.rs` (`JjRepo`, `init_bare_remote`), `diff.rs`.

**`crates/lsp/` and `crates/mcp/`:**
- Purpose: External tool servers, adapted into the agent tool registry.
- Contains: `crates/lsp/src/{manager,config,protocol,tools,uri}.rs`; `crates/mcp/src/{client,transport,jsonrpc,sse,config,adapter,error}.rs`.
- Key files: `crates/lsp/src/lib.rs`, `crates/mcp/src/adapter.rs` (`McpToolAdapter`, `register_mcp_tools`).

**`crates/editor/` and `crates/terminal/`:**
- Purpose: UI-agnostic editing and terminal models that the wasm client can use.
- Contains: `crates/editor/src/{buffer,cursor,diff,fuzzy,keymap,language,store,vim}.rs`; `crates/terminal/src/{buffer,codec,screen,pty}.rs`.

**`crates/plugins/`, `crates/forge/`, `crates/debug/`:**
- Purpose: Reserved crates with `Phase 1 stub` module docs; implementations arrive in their owning phases.
- Contains: `lib.rs` only.

**`bins/server/src/`:**
- Purpose: axum surface and orchestration.
- Contains:
  - `main.rs` (entry), `lib.rs` (module list + `build_app` re-export), `app.rs` (router, middleware, CORS, static hosting)
  - `state.rs` (`AppState`, `EventHub`, `DEV_USER_ID`)
  - `routes/` (one module per resource: `auth`, `editor`, `events`, `executors`, `files`, `git`, `health`, `messages`, `meta`, `permissions`, `projects`, `providers`, `sessions`, `sync`, `terminal`, `ws`)
  - services: `turn.rs`, `handoff.rs`, `executors.rs`, `sync_service.rs`, `tooling.rs`, `terminals.rs`, `providers_setup.rs`, `sandbox_setup.rs`, `auth_service.rs`, `agent_support.rs`, `commands.rs`, `mock.rs`
  - `config.rs` (`Settings`), `error.rs` (`ApiError`), `auth.rs` (token middleware)
- Key files: `bins/server/src/app.rs`, `bins/server/src/state.rs`, `bins/server/src/turn.rs`, `bins/server/src/routes/mod.rs`.

**`bins/client/src/`:**
- Purpose: egui app shell, screens, shared widgets, API/WS clients, native executor.
- Contains:
  - `main.rs` (native + wasm entry), `app.rs` (`ClientApp`), `state.rs` (persisted prefs + view state), `reducer.rs` (`SessionState` event folding), `theme.rs` (tokens/colours), `task.rs` (wasm/native async), `platform.rs`, `api.rs`, `live.rs`
  - screens: `ui_main.rs`, `ui_session.rs`, `ui_editor.rs`, `ui_terminal.rs`, `ui_settings.rs`, `ui_login.rs`, `ui_executor.rs`, `ui_context.rs`, `editor_util.rs`, `components.rs`
  - widgets: `ui/` (`primitives`, `composer`, `message`, `tool_card`, `tool_line`, `shell_block`, `thinking_block`, `todo_list`, `task_card`, `permission_prompt`, `progress_steps`, `tabs`, `top_bar`, `sidebar`, `status_bar`, `mode_toggle`, `executor_option`, `jj_log_item`, `gallery`)
  - native executor: `executor/mod.rs`, `runtime.rs`, `headless.rs`, `turn.rs`, `control.rs`, `store.rs`
- Key files: `bins/client/src/main.rs`, `bins/client/src/app.rs`, `bins/client/src/ui/mod.rs`, `bins/client/src/executor/mod.rs`.

**`bins/devcli/src/`:**
- Purpose: Scriptable client that speaks the real protocol for end-to-end tests.
- Contains: `main.rs`, `api.rs`, `ws.rs`, `events.rs`, `url.rs`, `e2e.rs`, `agent_e2e.rs`, `terminal_e2e.rs`.

**`bins/mock-llm`, `bins/mock-mcp`, `bins/mock-auth`:**
- Purpose: Deterministic service doubles used by integration tests and `scripts/*.sh`.
- Contains: `lib.rs` + `main.rs` (mock-llm/mock-auth), `main.rs` (mock-mcp) plus `tests/`.

**`deploy/`:**
- Purpose: Production and dev deployment.
- Contains: `Containerfile`, `Containerfile.dockerignore`, `docker-compose.yml`, `docker-compose.override.yml`, `docker-compose.traefik.yml`, `podman-compose.yml`, `quadlet/smutje.container`, `traefik/` (static + dynamic), `README.md`.

**`docs/`:**
- Purpose: Product and process contracts.
- Contains: `spec.md` (authoritative phases), `ui-design.md` (visual contract, §8 build order), `decisions.md` (decision log), `progress.md` (task ticks + test counts), `state.md` (handoff snapshot), `releasing.md`.

**`scripts/`:**
- Purpose: Reproducible manual and CI acceptance runs.
- Contains: `e2e.sh`, `agent-e2e.sh`, `auth-e2e.sh`, `mcp-e2e.sh`, `lsp-e2e.sh`, `sync-e2e.sh`, `editor-e2e.sh`, `handoff-e2e.sh`, `cross-machine-e2e.sh`, `web-e2e.sh`, `bundle-macos.sh`, `branding.sh`.

## Key File Locations

**Entry Points:**
- `bins/server/src/main.rs`: Server process bootstrap.
- `bins/server/src/app.rs`: `build_app` router (also used by integration tests).
- `bins/client/src/main.rs`: Desktop, web, and `--executor` entry.
- `bins/devcli/src/main.rs`: Dev CLI subcommands.
- `bins/mock-llm/src/main.rs`, `bins/mock-mcp/src/main.rs`, `bins/mock-auth/src/main.rs`: Test doubles.

**Configuration:**
- `Cargo.toml`: Workspace members, shared dependency versions, lints.
- `rust-toolchain.toml`, `rustfmt.toml`, `deny.toml`: Toolchain, formatting, dependency policy.
- `bins/server/src/config.rs`: `Settings` (env-driven server configuration).
- `crates/config/src/loader.rs`: OpenCode config discovery/merge.
- `.env.example`: Documented environment surface (never read `.env`).
- `.github/workflows/ci.yml`: fmt, clippy, test (Postgres service + jj), wasm, deny, compose smoke.

**Core Logic:**
- `crates/agent/src/run.rs`: Agent loop and turn semantics.
- `crates/agent/src/permissions.rs`: Rule matching and broker bridge.
- `crates/agent/src/context.rs`: Token budget and compaction.
- `crates/tools/src/registry.rs`: Which tools exist.
- `crates/sandbox/src/lib.rs`: Command execution contract.
- `crates/storage/src/lib.rs`: Durable state contract and SQL.
- `bins/server/src/turn.rs`: Glues config → providers → tools → agent → sandbox.
- `bins/server/src/handoff.rs`: Session migration between executors.
- `bins/server/src/routes/ws.rs`: Replay + live event streaming.
- `bins/client/src/reducer.rs`: Event → view state.
- `bins/client/src/live.rs`: WS handshake, resume cursor, redaction.

**Testing:**
- `crates/agent/tests/agent_loop.rs`, `crates/config/tests/config.rs`, `crates/storage/tests/postgres.rs`, `crates/auth/tests/flows.rs`, `crates/sync/tests/sync.rs`, `crates/lsp/tests/rust_analyzer.rs`
- `bins/server/tests/api.rs`, `bins/server/tests/executors.rs`
- `bins/mock-auth/tests/flow.rs`, `bins/mock-mcp/tests/roundtrip.rs`
- `tests/fixtures/`: `mock-agent.json`, `mock-lsp.json`, `mock-mcp.json`
- Unit tests live in `#[cfg(test)] mod tests` at the bottom of the module they test.

## Naming Conventions

**Files:**
- Rust modules: `snake_case.rs`, one concept per file (`permissions.rs`, `handoff.rs`).
- Server handlers: `routes/<resource>.rs`, module declared in `bins/server/src/routes/mod.rs`.
- Client screens: `ui_<screen>.rs` at crate root (`ui_session.rs`, `ui_settings.rs`).
- Client widgets: `ui/<component>.rs` named after the widget (`tool_card.rs` → `ToolCard`).
- Crates: `crates/<domain>/` with package name `smutje-<domain>`; bins: `bins/<name>/` with package name `smutje-<name>`.
- Stubs are marked with `Phase N stub` in the module doc.

**Functions:**
- `snake_case`; handler functions are verbs matching the endpoint (`create`, `list`, `get`, `delete`, `respond`).
- Service functions describe the action (`maybe_start`, `run_turn`, `move_session`, `get_or_init`, `spawn_reaper`).
- Constructors `new`, fallible builders `from_*`/`try_*`; pure helpers are `#[must_use]` where appropriate.
- Trait methods are verb phrases (`load_messages`, `append_event`, `ask`, `stream`, `run`).

**Variables:**
- `snake_case`; ids are typed newtypes (`ProjectId`, `SessionId`, `EventId`) rather than raw `Uuid`/`i64` outside storage boundaries.
- State fields on `AppState`/`ClientApp` are nouns; pending async work uses a `_pending` suffix (`messages_pending`, `sessions_pending`).

**Types:**
- `PascalCase`; trait names are capability nouns (`Provider`, `Sandbox`, `Tool`, `AgentStore`, `PermissionBroker`, `DiagnosticsProvider`).
- Request/response DTOs end in `Request`/`Response`; lists end in `List` (`SessionList`, `ExecutorList`).
- Errors are `<Domain>Error`; results alias to crate `Result` in domain crates.

## Where to Add New Code

**New Feature (end-to-end):**
- Protocol types: `crates/protocol/src/api.rs` (DTOs) or `event.rs` (new event payload), then update `crates/protocol/src/lib.rs` re-exports if needed.
- Durable state: trait + SQL in `crates/storage/src/lib.rs` (and a migration in `crates/storage/migrations/`).
- Server logic: a service module in `bins/server/src/` (e.g. `bins/server/src/<feature>.rs`) registered in `bins/server/src/lib.rs`.
- HTTP surface: `bins/server/src/routes/<resource>.rs` + route in `bins/server/src/app.rs`.
- Client: call in `bins/client/src/api.rs`, fold in `bins/client/src/reducer.rs`, render in the relevant `bins/client/src/ui_*.rs`.
- Tests: unit tests beside the code; integration in `bins/server/tests/api.rs` or the owning crate's `tests/`.

**New Agent Tool:**
- Implementation: new file in `crates/tools/src/<tool>.rs` implementing `Tool`, registered in `crates/tools/src/registry.rs::builtin()` and re-exported from `crates/tools/src/lib.rs`.
- Permission default: `crates/config/src/types.rs` / `crates/config/src/lib.rs`.
- External-server tool (MCP/LSP): adapt in `crates/mcp/src/adapter.rs` or `crates/lsp/src/tools.rs` and register via `bins/server/src/tooling.rs`.

**New LLM Provider:**
- Adapter: `crates/providers/src/<provider>.rs` implementing `Provider` and re-export it from `crates/providers/src/lib.rs`.
- Wiring: `bins/server/src/providers_setup.rs` (env + stored credentials) and credential validation in `bins/server/src/routes/providers.rs`.

**New UI Component:**
- Widget: `bins/client/src/ui/<component>.rs`, declared in `bins/client/src/ui/mod.rs`; keep it state-free with `show(...)` + `#[must_use]` helpers, and add it to `bins/client/src/ui/gallery.rs` for visual testing.
- Screen: `bins/client/src/ui_<screen>.rs` with `impl ClientApp` methods; wire it from `bins/client/src/app.rs`.

**New Server Route:**
- Handler: `bins/server/src/routes/<resource>.rs`; declare in `bins/server/src/routes/mod.rs`; add to the `protected` router in `bins/server/src/app.rs` (public routes go on the outer router before `.merge(protected)`).

**New Crate:**
- Create `crates/<name>/` with `Cargo.toml` (`name = "smutje-<name>"`, `version.workspace = true`, `[lints] workspace = true`), register in `Cargo.toml` `members` and `[workspace.dependencies]`, and start `src/lib.rs` with the SPDX header + `#![forbid(unsafe_code)]`.

**Utilities:**
- Cross-crate shared logic belongs in the narrowest domain crate that owns it, not in `bins/*`.
- Filesystem path safety: `crates/tools/src/paths.rs`.
- Base64/frame codecs: `crates/terminal/src/codec.rs`.
- Async spawning (client): `bins/client/src/task.rs`.

## Special Directories

**`target/`:**
- Purpose: Build output.
- Generated: Yes.
- Committed: No. It is a symlink into the `mbx` cache; never run `cargo clean` (use `mbx clean`).

**`crates/storage/migrations/`:**
- Purpose: sqlx migration set, applied by `PgStore::migrate()` at startup and in tests.
- Generated: No.
- Committed: Yes. Add a new numbered file; never edit an applied migration.

**`tests/fixtures/`:**
- Purpose: JSON configuration for mock LLM/MCP/LSP used by e2e scripts.
- Generated: No.
- Committed: Yes.

**`.tools/`:**
- Purpose: Local `jj` binary + license for sync tests (avoids a system dependency).
- Generated: No.
- Committed: Yes.

**`.planning/`:**
- Purpose: GSD planning artifacts, including this codebase map.
- Generated: Yes (by tooling).
- Committed: Per project policy.

**`assets/branding/`:**
- Purpose: Icons/art; the 256 px icon is embedded via `include_bytes!` in `bins/client/src/main.rs`.
- Generated: Partly (by `scripts/branding.sh`).
- Committed: Yes.

**`.env` / `.env.example`:**
- Purpose: Server and client environment configuration.
- Generated: `.env` is local only; `.env.example` is committed documentation.
- Committed: `.env.example` only. Never read or quote `.env` contents.

---

*Structure analysis: 2026-11-16*
