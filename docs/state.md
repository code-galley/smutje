<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Smutje — Current State (handoff for another model)

_Last updated: 2026-11-16 · 465 workspace tests passing_

This document is the fastest way to load the repository into context. Read it
first, then `AGENTS.md`, `docs/spec.md`, `docs/ui-design.md`,
`docs/decisions.md`, and `docs/progress.md`. The spec is the long-term product
contract and `docs/ui-design.md` is the visual one; this file is what is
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

Implemented: **Phases 1–7 and 9**. Phase 8 (debugger) is a stub; Phase 10
(mobile) is not started.

| Phase | Scope | State |
|---|---|---|
| 1 | Workspace, protocol, storage, axum server, WS event hub, devcli, deployment | Done |
| 2 | Agent loop, tools, permissions, providers | Done (Bedrock/Vertex and models.dev gaps) |
| 3 | MCP client + LSP manager/diagnostics | Done (remote MCP OAuth gap) |
| 4 | Jujutsu project sync | Done (wraps `jj` CLI; see deviations) |
| 5 | AT Proto + OIDC/GitHub auth, identities, devices, tokens | Done (ID-token verification gap) |
| 6 | egui desktop + web clients, branding, static hosting | Done (desktop executor embedding gap) |
| 7 | Editor + terminal, LSP endpoints, PTY streaming | Done (UI/visual acceptance gap) |
| 8 | Debugger (DAP) | `crates/debug` is a stub |
| 9 | Executor handoff | Done (desktop client as executor proven by `scripts/cross-machine-e2e.sh`) |
| 10 | Mobile | Not started |

Outside the phase lists, `docs/ui-design.md` arrived as the UI contract and its
build order (§8) started: design tokens, the two themes, the shared component
library in `bins/client/src/ui/`, and a component gallery. The application icon
was rebuilt from the Smutje avatar. Earlier additions: spacing system,
Enter-to-send, optional/empty provider API keys, platform-default data
directory.

**Open tracks.** `docs/ui-design.md` §8 steps 2–7 (re-laying out the screens
against the mockups) and spec Phase 8 (the DAP debugger, untouched). The last
Phase 9 gap — a desktop client on another machine fetching the project — is
closed: the server serves the bare remote over Git smart HTTP and
`scripts/cross-machine-e2e.sh` runs the real client binary in `--executor`
mode against it.

## 3. Repository layout

```
crates/   protocol config providers agent tools mcp lsp sync auth storage
          sandbox editor terminal debug plugins forge
bins/     server client devcli mock-auth mock-mcp mock-llm
docs/     spec.md ui-design.md decisions.md progress.md state.md releasing.md
deploy/   Containerfile, compose (Docker/Podman), Traefik, Quadlet
scripts/  e2e.sh agent-e2e.sh mcp-e2e.sh lsp-e2e.sh sync-e2e.sh
          auth-e2e.sh web-e2e.sh editor-e2e.sh
          branding.sh bundle-macos.sh
assets/   branding (artboard + app icon SVGs, PNG/ICNS renditions)
tests/    fixtures for scripted mock providers
```

Crate status:

- **Implemented:** `protocol`, `config`, `providers`, `agent`, `tools`, `mcp`,
  `lsp`, `sync`, `auth`, `storage`, `sandbox`, `editor`, `terminal`, `server`,
  `client`, `devcli`, `mock-auth`, `mock-mcp`, `mock-llm`.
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

### Executors (`bins/server/src/{executors,handoff}.rs`, `bins/client/src/executor/`)

Registration is in-memory, keyed by device: an executor is live only while
connected, so a restart correctly forgets every device. Assignment lives in
`sessions.executor_device_id`, so it survives. `POST /executors/register` and
`/heartbeat` return the sessions the server believes the executor owns; a
reaper retires anything silent past `SMUTJE_EXECUTOR_TIMEOUT` (45s) and, with
`SMUTJE_EXECUTOR_FALLBACK` on, moves its sessions back to the server with a
warning that the working copy came from the last checkpoint.

`handoff.rs` runs pause → push → migrate → start → resume, appending a
`handoff_progress` event per step so a reconnecting controller replays what it
missed. `turn.rs` declines to run a session assigned to a live remote executor.

The desktop client's executor role (`bins/client/src/executor/`, native-only)
registers, heartbeats at a third of the timeout, and runs assigned sessions
through `HttpAgentStore`/`HttpPermissionBroker` against the executor ingest
API, so a remote turn lands in the same event log as a local one. Every ingest
route requires a device-bound token, a live registration, and that the session
is assigned to that device. Provider keys come from `GET /executors/secrets`
per turn and are held in memory. `smutje-client --executor` runs the same role
without a window, configured from `SMUTJE_SERVER`/`SMUTJE_TOKEN`/
`SMUTJE_DATA_DIR`.

The server serves each project's bare remote over Git smart HTTP
(`/api/v1/projects/{id}/git/...`), delegating the protocol to `git
upload-pack`/`receive-pack --stateless-rpc`. Git clients authenticate with HTTP
Basic using the access token as the password. The executor clones from there
into `<data dir>/executor/<project>` and fetches on later turns; its token
reaches Git through `GIT_CONFIG_*` so it is never written into a repository
config.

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
responsive narrow tabs, emblem/favicon. Composer sends on Enter, Shift+Enter
newline.

`theme.rs` carries the `docs/ui-design.md` §2 tokens: one `Colors` field per
token, a separate `Syntax` code palette, presence colours, radii, chrome sizes.
Two palettes — `Dark` ("Galley Night", default) and `Light` ("Galley Day") —
plus `System`; old `artboard`/`artboard_dark` settings load as aliases. A unit
test holds every text token to 4.5:1 on its ground in both themes.

`bins/client/src/ui/` is the §3 component library, one module per component,
each a data struct with a `show(ui, colors)` method and no application state.
`ui::Gallery` draws them all from fixtures and opens from the command palette
("Component gallery"), and `ui::gallery::tests` runs that gallery through real
headless egui frames in both themes and at phone width — the layout smoke test
for the whole widget set.

The shell's chrome is now the components: `TopBar` (wordmark, breadcrumb,
palette button, presence stack, view buttons), `StatusBar` (executor pill plus
borrowed `StatusItem` facts), and `Sidebar` (projects, sessions with a state
sub-line, pinned dashed "+ New session"). The **screens inside** that chrome —
chat stream, context panel, editor, terminal — have not been re-laid out
against §4/§9 yet; they use the new tokens but the old layout.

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

Build commands go through **`mbx`**, not plain `cargo`: `target/` is a symlink
into mbx's cache and the Cargo shim is not installed, so plain `cargo` runs
outside mbx's accounting and its gc can evict the live target directory
mid-build (observed on 2026-11-11).

```sh
# local server (requires Postgres; data dir defaults to platform path)
docker run --rm -d --name smutje-db -e POSTGRES_USER=smutje \
  -e POSTGRES_PASSWORD=smutje -e POSTGRES_DB=smutje -p 5432:5432 postgres:16-alpine
DATABASE_URL=postgres://smutje:smutje@localhost:5432/smutje \
SMUTJE_DEV_TOKEN=dev-token mbx run -p smutje-server

# desktop client
mbx run -p smutje-client

# the same client as a headless executor (no window, env-configured)
SMUTJE_SERVER=http://127.0.0.1:8080 SMUTJE_TOKEN=<device-token> \
SMUTJE_DATA_DIR=/var/lib/smutje-executor mbx run -p smutje-client -- --executor

# web client
(cd bins/client && trunk build --dist dist)   # trunk 0.22.1
SMUTJE_WEB_DIR=bins/client/dist mbx run -p smutje-server

# agent/protocol checks
mbx fmt --all
mbx clippy --workspace --all-targets -- -D warnings
mbx test --workspace                        # 465 tests
mbx build -p smutje-protocol --target wasm32-unknown-unknown
mbx build -p smutje-client --target wasm32-unknown-unknown
mbx deny check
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
- `scripts/handoff-e2e.sh` — executor registration, a session move with its
  step sequence, the ingest claim boundary, secrets, and the reaper's fallback.
  Build commands honour `$CARGO`, so `CARGO=mbx scripts/handoff-e2e.sh` works
  locally while CI keeps plain cargo.
- `scripts/cross-machine-e2e.sh` — starts the server, a mock model endpoint,
  and the desktop client in `--executor` mode with its own data directory,
  then moves a session mid-session and checks the clone, the answer, and that
  the answered session is not handed out again. Needs jj 0.34; the same
  `CARGO=mbx` convention applies.

Not acceptance scripts, but worth knowing:

- `scripts/branding.sh` — regenerates the icon renditions from
  `assets/branding/*.svg` (librsvg + ImageMagick; `.icns` needs macOS).
- `scripts/bundle-macos.sh` — builds `target/macos/Smutje.app` so the Dock
  shows the real icon.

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

- `mbx test --workspace` — **465 passed, 0 failed** (2026-11-16).
- `mbx fmt --all` clean, `clippy --workspace --all-targets -D warnings` clean,
  wasm32 protocol/client clean.
- `mbx deny check` — advisories/bans/licenses/sources ok (documented ignores:
  dev-only `astral-tokio-tar`, `unsafe-libyaml`, and eframe UI crates
  `ttf-parser`/`zbus` split crates).
- The agent/MCP/LSP/sync/auth/web/editor/handoff/cross-machine scripts pass
  locally (rust-analyzer 1.95, jj 0.34 in `.tools/`, ignored by git; trunk
  0.22.1 for the web build). The compose e2e last passed before the Phase 7 UI
  changes; the CI `e2e` job is the authoritative run for the current image.

## 8. Known limitations / traps

- Visual browser+desktop acceptance is not automated; UI behavior is covered by
  reducer/unit tests, compile checks, and web hosting e2e. The component
  gallery is the manual check for the widget set.
- The icon renditions in `assets/branding` are committed build output of
  `scripts/branding.sh`; editing a PNG by hand will be overwritten. Edit the
  SVG and re-run the script (needs librsvg, ImageMagick, and `iconutil` for the
  `.icns`).
- `with_icon` does nothing on macOS. The Dock icon only appears when running
  `Smutje.app` from `scripts/bundle-macos.sh`.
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
- `target/` is mbx-managed; it prunes itself (`mbx gc`, `mbx stats`). Do not
  run `cargo clean` — use `mbx clean` if a workspace really needs resetting.
- `.env` created from `.env.example` is container-oriented; for local runs keep
  `SMUTJE_DATA_DIR` empty.

## 9. Next

Two tracks, in this order unless the priority changes:

### A. `docs/ui-design.md` §8 steps 2–7 (in progress)

Step 1 (tokens, components, gallery) is done. What remains:

1. Session view (§4.1) and Agent chat (§4.2) rebuilt on the components and
   wired to the event stream. §9.1/§9.2 and Appendix A hold the mockups. The
   chat stream should move onto `ToolLine`/`ToolCard`/`ShellBlock`/`TaskCard`/
   `ThinkingBlock`/`TodoList`/`PermissionPrompt`/`Composer`, which exist and
   are unused outside the gallery.
3. Settings (§4.5) with the Form/JSON toggle and scope control, and First run
   (§4.6).
4. Editor and terminal (§4.3): presence carets, hunk toolbar, hover cards.
5. Executor switcher and handoff (§4.4) — this needs Phase 9 to mean anything.
6. Phone screens (§4.7–§4.9) — Phase 10.
7. Accessibility pass (AccessKit roles and labels on every custom widget) and
   bundled JetBrains Mono with complex-script shaping.

### B. Phase 8 (Debugger, DAP)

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

After Phase 8: Phase 10 mobile. Phase 9 (executor migration, capability
heartbeats, secrets delivery, the cross-machine run) is done.
Cross-cutting: OpenCode plugin host, Git forges, backups, cost limits,
notifications, sharing/multiplayer, secrets, release packaging, text
shaping/accessibility/translations.

## 10. Reading order for a new model

1. This file.
2. `AGENTS.md` (rules and required checks).
3. `docs/spec.md` (the product contract).
4. `docs/ui-design.md` (the visual contract; §8 is the build order).
5. `docs/decisions.md` (why things are the way they are, deviations).
6. `docs/progress.md` (phase checklists, verification, gaps).
7. Code: `crates/protocol/src/lib.rs` → `bins/server/src/{lib,app,state,turn}.rs`
   → `crates/agent/src/run.rs` → relevant crate. For UI work:
   `bins/client/src/theme.rs` → `bins/client/src/ui/` → `ui_main.rs`.

Before changing anything: run the check suite in §5, keep changes phase-scoped,
add tests, update `docs/progress.md`/`docs/decisions.md`, and preserve SPDX
headers and the AGPL license.
