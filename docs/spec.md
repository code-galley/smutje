# Smutje – Phased Spec

## Overview

Smutje (German for a ship's cook) is a self-hostable coding-agent harness written entirely in Rust. A central server (deployable via Docker) hosts projects, users, and sessions. Clients built with egui/eframe run on desktop, web (WebAssembly), and mobile (Android first, iOS later). Any client can control a session; capable clients (desktop) or the server itself can act as the **executor** that runs the agent loop and tools. Projects sync between server and executors using Jujutsu (jj). The harness stays compatible with OpenCode's general assets: config files, agents, commands, provider definitions, tools, permissions, MCP, and LSP setup.

## Goals

- 100% Rust: server, clients, shared libraries. Web client compiles to WASM.
- Compatible with OpenCode assets (opencode.json / opencode.jsonc, AGENTS.md, custom agents and commands in .opencode/, provider config, permission rules, MCP server config, LSP config).
- Seamless device handoff: pick a different executor in the UI and the project and session move there automatically.
- Multi-user, multi-device with AT Protocol and OpenID Connect login.
- Support all major LLM providers plus arbitrary OpenAI-compatible endpoints.

## License

The project is licensed under AGPL-3.0-or-later.

- Every crate carries the license in Cargo.toml and SPDX headers in source files.
- Dependencies must be AGPL-compatible (e.g. MIT, Apache-2.0, BSD, MPL-2.0, GPL-3.0); enforce with cargo-deny in CI.
- Because the server is network-facing, the web client and server expose a link to the corresponding source as AGPL section 13 requires.

## Non-Goals (v1)

- Running OpenCode's own server; we only consume its asset formats.
- Built-in voice or video calls between collaborators.
- Feature parity with a full IDE (e.g. an extensions marketplace) in v1.

## Architecture

**Roles**

- **Server**: source of truth for users, devices, projects (jj repos), sessions, and message history. Can also act as an executor.
- **Executor**: any node (server or desktop client) running the agent loop, tools, LSP, and MCP servers against a local working copy.
- **Controller**: any client UI that views and steers a session. Phone and web are typically controllers only.

**Transport**: HTTPS REST for CRUD, plus a WebSocket per client for live events (token streaming, tool calls, file diffs, presence, executor status). Messages are versioned and serialized with serde (JSON on the wire; optionally MessagePack later).

**System overview**

Every device connects outward to the server through Traefik, so desktops work behind home routers without open ports; the server relays events and holds the authoritative jj repos.

```mermaid
flowchart TB
  subgraph Controllers
    Phone["Phone app"]
    Web["Browser (WASM)"]
  end
  Traefik["Traefik (HTTPS)"]
  subgraph Server["Server (Docker or Podman)"]
    API["axum REST + WebSocket hub"]
    DB[("Postgres")]
    Repo[("jj repos")]
    SExec["Server executor + sandboxes"]
  end
  subgraph Desktop["Desktop executor"]
    Agent["Agent loop"]
    Sandbox["Podman sandbox: tools, LSP, MCP"]
    WC[("jj working copy")]
  end
  LLM["LLM providers"]
  Phone -->|WebSocket| Traefik
  Web -->|WebSocket| Traefik
  Agent -->|outbound WebSocket| Traefik
  Traefik --> API
  API --- DB
  API --- Repo
  SExec --- Repo
  WC <-->|jj sync| Repo
  Agent --> Sandbox
  Agent --> WC
  Agent -->|model calls| LLM
  SExec -->|model calls| LLM
```

**Executor handoff**

Moving a session from the server to the desktop, triggered from the phone.

```mermaid
sequenceDiagram
  participant P as Phone
  participant S as Server
  participant A as Server executor
  participant D as Desktop
  P->>S: Move session to desktop
  S->>A: Pause after current step
  A->>S: jj snapshot and push
  S->>D: Take over session
  D->>S: jj pull and restore state
  D->>D: Start sandbox, LSP, MCP
  D-->>S: Session resumed
  S-->>P: Live events from desktop
```

**Cargo workspace layout**

- `crates/protocol` – shared types: API DTOs, event enums, session/message model, versioning. Must compile to wasm32.
- `crates/config` – OpenCode-compatible config loader and merger (global, project, env).
- `crates/providers` – LLM provider trait and adapters.
- `crates/agent` – agent loop, tool registry, permission engine, context/compaction.
- `crates/tools` – built-in tools (read, write, edit, patch, glob, grep, list, bash, webfetch, todo, task/subagent).
- `crates/mcp` – MCP client (stdio and streamable HTTP).
- `crates/lsp` – LSP client manager, diagnostics feed for the agent.
- `crates/sync` – jj integration wrapper and sync protocol.
- `crates/auth` – AT Proto OAuth, generic OIDC, sessions, device tokens.
- `crates/storage` – persistence (Postgres via sqlx by default; SQLite optional).
  - `crates/sandbox` – container runtime abstraction (rootless Podman default, Docker fallback), per-project images, network permission gating.
  - `crates/editor` – Zed-like editor core: rope buffer, tree-sitter, LSP bridge, keymaps incl. Vim mode.
  - `crates/terminal` – VT emulation and PTY sessions inside the sandbox, with a streaming protocol for remote controllers.
    - `crates/debug` – Debug Adapter Protocol client, adapter registry, and agent debug tools.
      - `crates/plugins` – plugin hook API, Wasmtime host for WASM plugins, deno\_core host with the OpenCode plugin shim.
- `crates/executor` – runtime that hosts an agent session on a node.
- `bins/server` – axum-based server binary.
- `bins/client` – eframe app; targets native desktop, wasm32 web, Android, iOS.

## Key Technology Choices

- Async runtime: tokio (native), wasm-bindgen-futures (web).
- Server: axum, tower, tokio-tungstenite or axum WebSockets.
- GUI: egui/eframe; egui\_extras for tables; syntax highlighting via syntect (native) or a WASM-friendly highlighter.
- HTTP client: reqwest (works native and WASM).
- VCS: jj-lib pinned to an exact version and wrapped behind `crates/sync` because its API is not yet stable; Git backend so repos remain plain Git.
- Storage: sqlx + Postgres (SQLite optional).
- Serialization: serde, serde\_json, json5/jsonc parser for OpenCode configs.
- Logging: tracing.

## Sandboxing

Every project runs its shell commands, builds, tests, LSP servers, and local MCP servers inside its own isolated container, on every executor (server and desktop alike).

- Default runtime: rootless Podman. Fallback: Docker, selectable by the admin (server) or user (desktop) in config.
- `crates/sandbox` wraps the runtime behind a trait (create, start, exec with streaming output, stop, remove, mount workspace), so Podman and Docker are interchangeable.
- Per-project image: each project chooses its own image or Dockerfile via the project config; if none is set, a default image with common toolchains (Rust, Node, Python, Git) is used.
- The project's jj working copy is bind-mounted into the container; nothing else from the host is exposed.
- Resource limits (CPU, memory, disk, process count) configurable per project. Network access is off by default; the agent can request it through a dedicated tool, which always triggers an "ask" permission prompt to the user on connected controllers. Approval can be scoped to a single command, the session, or permanently for the project, and is revocable in the UI.
- Containers are created lazily, reused across a session, and torn down or paused when idle.
- On handoff, the target executor builds or pulls the same image so the environment is identical on every device.
- Web and mobile clients never run sandboxes; they are controllers only.

## Offline Behaviour

Agents never stop because a device went offline; work continues and everything reconciles on reconnect.

- Controller offline (e.g. phone loses signal): the agent keeps running its current task on the executor until it finishes, then waits for the next user message. Permission prompts stay pending until a controller reconnects, with an optional configurable timeout that auto-denies.
- Reconnect: controllers resume from their last seen event id and replay missed events (messages, tool calls, diffs) from the server's event log.
- Executor offline from the server (e.g. desktop loses connection): the executor keeps working locally, buffers events and jj operations, and syncs them to the server when back online. Conflicts with changes made elsewhere are recorded as jj conflicts and surfaced in the UI.
- While an executor is offline, the server marks the session as "executor offline" and blocks handoff to another device until it returns, unless the user forces a handoff from the last checkpoint.

## Look and Feel

The UI sits between a terminal app and a polished GUI: monospace-first, dense, keyboard-driven, but with real panels, smooth scrolling, and touch support.

- Agent view modeled closely on OpenCode: same message structure, tool call rendering, diff presentation, todo display, agent/mode indicator, and status line.
- Themes: light and dark built in, plus custom themes. OpenCode's JSON theme format is loaded directly, so existing OpenCode themes work unchanged; a theme can follow the system light/dark setting.
- Configurability mirrors OpenCode: keybindings (OpenCode keybind config honored), leader key, fonts and sizes, toggles for showing tool details, reasoning, timestamps, and token usage, and scroll/diff display options.
- Layout: resizable, collapsible panels (chat, file tree, diff, jj log, sandbox output) with saved layouts per device class (desktop, web, phone).
- Command palette and slash commands available on every platform.
- UI settings live in the OpenCode-compatible config and sync per user, with per-device overrides.

**Fonts**

- First-class font support everywhere (UI, agent view, editor, terminal), each with its own configurable font family, size, weight, and line height.
- Load system fonts and user-supplied font files (TTF/OTF/WOFF2 on web) with fallback chains.
- Programming ligatures, Nerd Font / Powerline glyphs, full emoji (color), CJK and right-to-left scripts.
- egui's built-in text renderer lacks ligatures and complex shaping, so text rendering uses a shaping engine (cosmic-text or parley with rustybuzz/swash) integrated into egui; evaluate both in Phase 6 and record the decision in docs/decisions.md.
- Sensible bundled defaults (e.g. a monospace font with ligatures plus a Nerd Font symbols fallback) so it looks good out of the box on every platform.

**Devices: Executor and Controllers**

- Always-visible device indicator in the status bar: shows the current executor (device name, platform, online state, load) and how many controllers are connected.
- Quick switcher, opened by clicking the indicator, a keybinding, or the command palette, and by one tap on mobile: lists capable executors (server and online desktops) with status, so the session can be moved in one action. Triggers the handoff flow from Phase 9, with progress shown inline.
- Controllers panel: lists every device currently connected to the session (this device highlighted), with platform, last activity, and which one answered the last permission prompt; lets the user disconnect a device or revoke its token.
- Recently used executors pinned at the top of the switcher; offline devices shown greyed out with last-seen time.

**Desktop Layout (draft)**

&#91;embedded content: desktop layout · sidebar, chat, context panel, editor/terminal, status bar\]

Projects and sessions on the left, the agent chat in the centre, files, diffs and the jj log on the right, editor and sandbox terminal below, and the status bar with the executor switcher along the bottom.

**Phone Layout (draft)**

&#91;embedded content: phone layout · chat, diff review, executor switcher sheet\]

One panel at a time with a bottom tab bar; the executor chip in the header opens the switcher as a bottom sheet, and permission prompts get large Allow/Deny buttons.

**Settings**

- Categories in a left-hand list (a full-screen list on phones): Account and devices; Providers and models; Agents and permissions; MCP and LSP; Sandbox; Appearance (themes, fonts); Keybindings; Notifications and budgets.
- Each category has a form view and a toggle to edit the underlying OpenCode-compatible JSON directly, with schema validation and inline errors; both views stay in sync.
- Search bar across all settings.
- Scope selector per setting where it applies: user (synced everywhere), project, or this device only; overridden values are marked.

&#91;embedded content: settings screen · Providers and models selected\]

The Form/JSON toggle sits top right of every category; the scope line under the title decides where a change is saved.

## Editor and Terminal

The client includes a built-in code editor inspired by Zed and an integrated terminal, both working on the project as it lives on the current executor.

**Editor (Zed-like)**

- Rope-based buffer (ropey), tree-sitter syntax highlighting and code folding, multi-cursor and multi-selection, fuzzy file finder, project-wide search, split panes and tabs.
- LSP features via `crates/lsp` running in the sandbox: diagnostics, completion, hover, go to definition, references, rename, format on save.
- Agent-aware: agent edits appear live in open buffers; inline diffs of agent changes with accept/reject per hunk; send a selection to the agent as context.
- Optional Vim keybindings; keymaps and editor settings configurable like the rest of the UI.
- Edits go through the sync layer: on the executor directly, from remote controllers (web, phone) as diffs via the server; jj snapshots capture them like agent edits.
- Mobile: simplified editing with touch selection and a toolbar for common actions.

**Terminal**

- Integrated terminal panel(s) using a Rust VT emulator (e.g. alacritty\_terminal) rendered in egui.
- Each terminal opens a shell inside the project's sandbox container, so it sees exactly what the agent sees, including the same network rules.
- Terminals on remote executors stream over the WebSocket, so they work from web and phone too.
- Multiple terminals per project, persistent across reconnects (scrollback kept on the executor).
- Option to share a terminal's recent output with the agent as context.

## Deployment

The server ships as an OCI image that runs equally well under Docker and Podman, with Traefik as the reverse proxy.

- Multi-stage Dockerfile/Containerfile producing a slim server image that also serves the WASM web client.
- Docker: `docker-compose.yml` with the server, a persistent volume for data and repos, and a Postgres service as the default database (SQLite supported for lightweight single-user setups).
- Podman: equivalent `podman-compose` file plus Quadlet systemd units for rootless hosts.
- Traefik examples for both: container labels for routing, automatic HTTPS via Let's Encrypt, WebSocket support, HTTP-to-HTTPS redirect, security headers, and an optional static `traefik.yml` / dynamic config file.
- Sandbox runtime from the server container: the server talks to the host's container runtime through a mounted socket (rootless Podman socket preferred, Docker socket as fallback); the deployment docs explain the security trade-offs of each.
- Example `.env` file for domain, OAuth/OIDC settings, encryption key, and runtime selection.
- Health and readiness endpoints wired into compose healthchecks and Traefik.

## Git Forge Integration

Projects connect to remote forges so work can be cloned, pushed, and turned into pull requests from any client.

- Supported forges: GitHub, GitLab, Forgejo, Gitea, and Tangled (AT Protocol based; reuse the user's AT Proto identity where possible).
- `crates/forge` defines a common trait (auth, clone, push, list/create/update pull requests, comments, CI status) with one adapter per forge; self-hosted instances configured by base URL.
- Pushing uses jj's Git backend: agent changes are squashed/described into clean commits on a bookmark before push.
- Forge credentials (OAuth apps or personal access tokens) stored encrypted per user, never exposed inside sandboxes unless explicitly allowed.
- Agent permissions for forge actions (push, create PR, comment, merge) are configurable per project via the permission engine: allow, ask, or deny. Default is ask.
- UI: project settings for linked remotes, a PR panel showing open PRs and CI status, and one-click "create PR from this session".

## Backups

The server backs up daily by default and keeps 30 days of backups, both configurable.

- Scheduled Postgres dumps plus snapshots of the repo/data volume, taken consistently together.
- Targets: local directory or S3-compatible storage (AWS S3, MinIO, Backblaze B2, etc.); optional encryption at rest.
- Retention policy configurable (default: daily, 30 days).
- `server backup` and `server restore <id>` CLI commands, plus a backup status view for admins in the UI.
- Restore tested in CI against a fresh deployment.

## Cost Limits

Spending is capped with a warning first and a hard limit after.

- Budgets configurable per user and per project, over a daily, weekly, or monthly period, using cost data from models.dev pricing and provider usage reports.
- Warning threshold (default 80% of budget): notifies all connected controllers and shows a banner; the agent keeps working.
- Hard limit (100%): the agent finishes the current model response, then stops and refuses new model calls until the user raises the limit, approves a one-time overrun, or the period resets.
- Per-session cost meter in the UI and a usage dashboard by user, project, provider, and model.
- Admins can set server-wide caps that users cannot exceed.

## Notifications

Users get push notifications on their devices when something needs them, even if no client is open.

- Events: agent finished a task, permission prompt waiting (incl. network access and forge actions), cost warning or limit reached, executor went offline, sync conflict, handoff completed.
- Channels: Web Push for the browser, UnifiedPush (e.g. a self-hosted ntfy) for Android, APNs for iOS, optional FCM; native OS notifications on desktop.
- Actionable notifications: approve or deny a permission prompt directly from the notification where the platform allows.
- Per-user and per-project settings for which events notify which devices; quiet hours.

## Plugins

Two plugin runtimes share one hook API: WebAssembly plugins as the native system, and an embedded JavaScript/TypeScript runtime for existing OpenCode plugins.

- `crates/plugins` defines the hook API: session and message events, before/after tool execution (can modify or block), custom tools, custom commands, permission decisions, and config extension.
- WASM plugins run in Wasmtime using the component model (WIT interfaces), written in Rust or any language that targets WASI; capability-based access to files, network, and secrets, declared in a manifest and approved by the user.
- JS/TS plugins run in an embedded runtime (deno\_core) loaded from the same places OpenCode looks (`.opencode/plugin/`, global config dir, npm packages listed in config), with a shim that implements OpenCode's plugin API so existing plugins work unchanged.
- Plugins run on the executor, inside or alongside the project's sandbox, and follow the session on handoff.
- UI: a Plugins category in settings to list, enable, disable, and configure plugins, showing each plugin's granted capabilities.
- Compatibility tests run a set of popular OpenCode plugins in CI.

## Session History and Branching

Every session keeps a full, searchable history, and any point can be branched with its code state restored via jj.

- Each agent turn records the jj operation id at its end, linking conversation and code state.
- Timeline view: scroll through messages, tool calls, and diffs; jump to any turn; see the files changed per turn.
- Branch from any turn: creates a new session with the conversation up to that point and a new jj change rooted at that turn's code state; the original session is untouched.
- Revert to a turn within the same session (undo agent work) via the jj operation log, with confirmation.
- Full-text search across all sessions and projects (Postgres full-text search), filterable by project, date, agent, and model.
- Session export (Markdown and JSON) and import, compatible with OpenCode's session sharing format where possible.

## First-Run Onboarding

A short wizard gets a new user from login to a working agent session.

1. Sign in with AT Proto or an OIDC provider (server URL first on native clients).
2. Add a first provider: pick from the list or enter an OpenAI-compatible base URL; the key is tested with a tiny request.
3. Check the sandbox runtime on this device (rootless Podman, else Docker) and offer install help if missing; skipped on web and phone.
4. Create or import a first project (new, Git URL, or forge repo) and pick its sandbox image.
5. Optional: import existing OpenCode config and themes, choose a theme, enable notifications.

Every step can be skipped and revisited from settings; admins get an extra first-run step for server-wide settings.

## Accessibility and Translations

The UI ships in English and German and is usable with a screen reader and keyboard alone.

- Screen readers via egui's AccessKit integration on desktop, web, and mobile; every control labelled, agent output announced politely as it streams.
- Full keyboard navigation with visible focus; no action reachable only by mouse or gesture.
- High-contrast themes, respect for system reduced-motion and text-scaling settings, and colour never the only signal (diff lines also marked with + and −).
- Translations with Fluent (fluent-rs) files per language; English and German at launch, community languages via pull requests; the UI language follows the system unless set in settings.
- CI checks for missing translation keys and runs AccessKit tree snapshot tests on key screens.

## Sharing and Multiplayer

Projects can be shared with other users, and several people can steer the same session together.

- Invite by AT Proto handle, DID, or email (OIDC identities); invitations can be revoked.
- Roles per project: Viewer (watch sessions, read code), Editor (chat with the agent, edit code, approve permissions), Admin (also settings, executors, sharing, budgets). Owner is an Admin who cannot be removed.
- Multiplayer sessions: all participants see the same live stream; any Editor can send messages. Messages sent while the agent is busy go into a shared, visible queue in order, and each message shows its author.
- Presence: avatars of who is in the session, what they are viewing, and who is typing; cursors in the editor and terminal shown per user.
- Permission prompts go to all Editors; the first answer wins and is attributed in the history.
- Costs are attributed to the project's budget and the user who sent each message.
- Executor choice and handoff require Admin.

**Real-time co-editing**

- Open buffers are CRDT documents (Loro or yrs, decided in Phase 7 and noted in docs/decisions.md), so several people and the agent can type in the same file at once, Zed-style, with per-user cursors and selections.
- The executor hosts the authoritative CRDT state for open files; the server relays updates to remote participants.
- Agent edits are applied as CRDT operations, so they merge with human typing instead of overwriting it.
- Saved file contents land in the working copy and are snapshotted by jj like any other edit; closed files fall back to the normal diff sync.
- Follow mode: jump to and follow another participant's (or the agent's) cursor.

## Project Secrets

Secrets are stored encrypted on the server, injected into the sandbox as environment variables, and kept out of the agent's view.

- Per-project secrets (key/value), optionally scoped per environment (e.g. dev, test); editable by project Admins, names visible to Editors, values never shown after saving.
- Encrypted at rest with the server's key (envelope encryption; optional external KMS or Vault later).
- Delivered to the executor only over the authenticated channel, held in memory, and injected into sandbox processes as env vars; never written into the repo or jj history.
- Redaction: secret values are masked in tool output, terminal streams sent to the model, logs, session exports, and notifications before they leave the executor.
- The agent sees only secret names, and can request a secret's use in a command through the permission engine (default: allow use, never reveal).
- Import from a local .env file during setup, with a warning to keep .env in .gitignore.

## Updates and Versioning

Clients and server negotiate a protocol version on connect; compatible older clients keep working and are nudged to update.

- Semantic versioning for releases; a separate integer protocol version in `crates/protocol` with a minimum supported version advertised by the server.
- Handshake: on connect the client sends its protocol version; the server answers compatible, compatible-but-outdated (banner with update link), or incompatible (blocking screen with update instructions).
- Protocol changes are additive within a major version (new optional fields, new event types ignored by old clients).
- Web client: always served by the server, so it always matches.
- Desktop: built-in auto-updater with signed update packages (e.g. self\_update or a Velopack-style updater), with a setting to defer.
- Mobile: updates through app stores or F-Droid / direct APK; the compatibility banner links there.
- Server upgrades run database migrations automatically, with a pre-upgrade backup.

## Release Packaging

Every release is built and published by CI to all channels from one tagged commit.

- Server: multi-arch OCI images (amd64, arm64) on GitHub Container Registry, signed with cosign, plus SBOM.
- Desktop via GitHub Releases: Linux (AppImage, .deb, .rpm, Flatpak), macOS (signed and notarized .dmg, universal binary), Windows (signed MSI/MSIX installer); auto-update feeds published alongside.
- Android: Google Play (AAB) and F-Droid (reproducible build, no proprietary dependencies; UnifiedPush instead of FCM), plus a signed APK on GitHub Releases.
- iOS: Apple App Store via App Store Connect, TestFlight for betas.
- Release notes generated from commit history; checksums and signatures published for every artifact.
- Signing keys stored as CI secrets; release workflow documented in docs/releasing.md.

## Phase 1 – Workspace, Protocol, Core Server

**Scope**

- Set up Cargo workspace, CI (fmt, clippy, tests, wasm32 build check for protocol and client).
- Define protocol types: User, Device, Project, Session, Message, Part (text, tool call, tool result, file diff, reasoning), Event, ExecutorStatus.
- axum server with health endpoint, REST skeleton, WebSocket event hub, Postgres storage and migrations (SQLite kept compatible).
- Temporary dev auth (single static token) to be replaced in Phase 4.
- Dockerfile (multi-stage, slim runtime image) and Docker Compose and Podman deployment files with Traefik reverse proxy examples (see Deployment).

**Acceptance**

- `docker compose up` starts the server; a test client can create a project and session and receive events over WebSocket.

**Phase 1 task list** (in order; each task ends with fmt, clippy, and tests green)

- [ ] 1\. Create the Cargo workspace with all crates and both binaries as empty stubs, a flat `crates/` layout, shared lints, and `rust-toolchain.toml`.
- [ ] 2\. Set up CI: fmt, clippy with warnings as errors, tests, a wasm32 build check for `protocol` and `client`, and cargo-deny for licenses (AGPL-compatible only).
- [ ] 3\. Add AGPL-3.0-or-later LICENSE, SPDX headers, README, and docs/decisions.md.
- [ ] 4\. Define protocol types in `crates/protocol`: ids, User, Device, Project, Session, Message, Part variants, Event enum, ExecutorStatus, protocol version constant; serde round-trip tests.
- [ ] 5\. `crates/storage`: sqlx with Postgres, migrations for users, devices, projects, sessions, messages, and an event log; repository traits and integration tests against a Postgres test container.
- [ ] 6\. `bins/server`: axum app with config from env and file, tracing, health and readiness endpoints, graceful shutdown.
- [ ] 7\. REST endpoints: create/list/get projects and sessions, post a message (stored only, no agent yet).
- [ ] 8\. WebSocket event hub: subscribe per session, broadcast new events, resume from last event id after reconnect.
- [ ] 9\. Temporary dev auth: one static bearer token from env, applied to REST and WebSocket; marked for removal in Phase 5.
- [ ] 10\. Protocol version handshake on WebSocket connect (compatible, outdated, incompatible).
- [ ] 11\. Containerfile (multi-stage, slim, non-root) and docker-compose with server, Postgres, Traefik labels, volumes, and healthchecks; podman-compose equivalent; example .env.
- [ ] 12\. A small CLI test client in `bins/devcli` that creates a project and session, posts a message, and prints live events.
- [ ] 13\. End-to-end test: compose up, run devcli, assert events arrive and survive a reconnect.

Done when all boxes are ticked and the Phase 1 acceptance check passes.

## Phase 2 – Agent Loop, Tools, Permissions, Providers

**Agent loop**

- Streaming conversation loop: build context, call model, stream tokens, execute tool calls, feed results, repeat until stop.
- System prompt assembly including AGENTS.md and project instructions.
- Context management: token counting per model, automatic compaction/summarization near the limit.
- Agents and modes compatible with OpenCode (e.g. build and plan agents, custom agents from markdown files with frontmatter), subagents via a task tool.
- Custom slash commands loaded from OpenCode command files.

**Cancelling a turn**

- `POST /api/v1/sessions/{session_id}/cancel` signals a running turn to stop cooperatively. It answers `204 No Content` when a turn was running and `409 Conflict` with `{"code":"no_turn", …}` when none was.
- Cancellation is additive and changes no wire format: the session returns to `SessionStatus::Idle`, there is no `cancelled` status, and the protocol version does not change.
- Output already streamed stays in the transcript. The partial assistant message is committed as it stood, and no `Agent error:` reply is appended; a cancel is not a failure.
- Every permission prompt pending for that session resolves to `DenyOnce`, so a turn parked in the broker unblocks and observes its cancellation.

**Tools**

- Built-ins: read, write, edit, multi-edit/patch, list, glob, grep (ripgrep-style via the grep and ignore crates), bash (with timeout and output limits), webfetch, todo read/write, task.
- Tool registry with JSON-schema definitions shared with providers.

**Permissions**

- OpenCode-compatible permission rules per tool: allow, ask, deny, with pattern matching for bash commands and paths.
- "Ask" permissions are routed to all connected controllers as an event; first approval wins; decisions can be remembered for the session.

**Providers**

- `Provider` trait: list models, stream chat with tools, count tokens, report usage and cost.
- Native adapters: Anthropic, OpenAI (Chat and Responses), Google Gemini/Vertex, AWS Bedrock, Azure OpenAI, Mistral, xAI, DeepSeek, Groq, OpenRouter.
- Generic OpenAI-compatible provider configured exactly as in OpenCode: provider id, base URL, API key or env var, model list and options. Covers Ollama, LM Studio, vLLM, and others.
- Model metadata (context size, pricing, capabilities) pulled from models.dev with local cache and config overrides.
- API keys stored server-side, encrypted at rest, scoped per user.

**Acceptance**

- From a CLI test harness, an agent session on the server can read and edit files in a project, ask for a permission, and complete a task using at least Anthropic, OpenAI, and an Ollama endpoint.

## Phase 3 – MCP and LSP

**MCP**

- MCP client supporting local (stdio) and remote (streamable HTTP/SSE) servers, configured via OpenCode's `mcp` config section.
- MCP tools merged into the tool registry with namespacing; subject to the same permission engine.
- MCP servers run on the current executor; remote MCP OAuth handled where required.

**LSP**

- LSP client manager that auto-detects languages and launches configured servers (rust-analyzer, typescript-language-server, pyright, gopls, etc.), honoring OpenCode's `lsp` config.
- After every edit, collect diagnostics and feed errors back to the agent in the tool result.
- Optional tools exposing go-to-definition, references, and hover to the agent.
- LSP and MCP processes run only on executors with process spawning (server, desktop), never in WASM.

**Acceptance**

- Agent edits a Rust file, receives rust-analyzer diagnostics, fixes the error. An MCP tool from config is callable with permission prompts.

## Phase 4 – Sync with Jujutsu

**Model**

- Each project on the server is a jj repo with a Git backend. Executors hold their own jj working copies.
- jj automatically snapshots the working copy, so agent edits become changes without manual commits. The user's real Git history stays clean: agent work happens on dedicated changes/bookmarks that the user can squash, describe, and push.
- Live sync: while an agent runs, the executor streams lightweight file diffs to the server for real-time display on controllers.
- Checkpoint sync: at turn boundaries and on handoff, the executor snapshots and pushes jj operations/changes to the server; the server is authoritative.
- Conflicts are recorded as first-class jj conflicts instead of blocking; the UI surfaces them and the agent can be asked to resolve them.
- Undo per agent turn via jj operation log.

**API**

- `crates/sync` exposes a stable internal interface: init, clone, snapshot, push, pull, diff, list changes, restore. All jj-lib calls live behind it.
- Large or binary files: size limits and ignore rules respecting .gitignore.

**Acceptance**

- Two executors working on the same project converge through the server; a forced conflict is shown in the UI and resolvable.

## Phase 5 – Authentication and Accounts

- AT Protocol OAuth login: handle resolution, DID document and PDS discovery, PAR, PKCE, DPoP, as per the AT Proto OAuth spec. The user's DID is the stable account identifier.
- Generic OpenID Connect providers (Google, GitHub via OAuth, Keycloak, Authentik, etc.) configured by the server admin.
- One unified identity model: a user can link several identities.
- Each device gets its own revocable device token after login; refresh tokens with rotation.
- Device registry: name, platform, capabilities (can execute, has shell, LSP available), last seen.
- Authorization: projects owned by users; optional sharing with other users later.
- Admin config for allowed login providers and optional allowlist of DIDs or domains.

**Acceptance**

- A user logs in with a Bluesky handle on desktop and with OIDC on web, links both identities, and sees the same projects.

## Phase 6 – egui Clients: Desktop and Web

**Shared UI (single codebase)**

- Login screen (AT Proto handle or OIDC provider picker).
- Project list and creation (new, import from Git URL, upload).
- Session view: streaming chat, tool call cards, inline diffs, permission prompts, todo list, token and cost meter.
- File tree and read-only file viewer with syntax highlighting and diff view.
- jj change log view with undo and conflict indicators.
- Settings: providers and API keys, models, agents, MCP, LSP, permissions (editing OpenCode-compatible config).
- Responsive layout that adapts to phone-sized screens for later reuse.

**Desktop**

- Native eframe build for Linux, macOS, Windows.
- Embeds the executor runtime so the desktop can run sessions locally.

**Web**

- wasm32 build via trunk; served by the server binary as static assets.
- Controller only (no local execution), all networking over fetch and WebSocket.

**Acceptance**

- Same session visible and steerable simultaneously from desktop and browser with live streaming.

## Phase 7 – Editor and Terminal

**Scope**

- Implement the Zed-like editor and integrated terminal described in Editor and Terminal, for desktop and web.
- New crates: `crates/editor` (buffer, tree-sitter, LSP bridge, keymaps incl. Vim mode) and `crates/terminal` (VT emulation, PTY inside the sandbox, streaming protocol).
- Remote editing and terminal streaming through the server for controllers that are not the executor.
- Agent integration: live agent edits in open buffers, hunk accept/reject, send selection or terminal output to the agent.

**Acceptance**

- On the web client, open a file from a desktop-executed project, edit it with completions from rust-analyzer, run `cargo test` in a terminal inside the sandbox, and see the agent's concurrent edits appear live.

## Phase 8 – Debugger

**Scope**

- Debugger built on the Debug Adapter Protocol (DAP); adapters run inside the project's sandbox: CodeLLDB or lldb-dap for Rust/C/C++, debugpy for Python, js-debug for Node, Delve for Go; more via config.
- Launch configurations stored in the project config (OpenCode-style JSON), with import of VS Code launch.json.
- UI: breakpoints (incl. conditional and logpoints) in the editor gutter, a debug toolbar (continue, step over/in/out, restart, stop), call stack, variables and watch panels, debug console; works remotely from web and phone via the server.
- Agent tools: start/stop a debug session, set and clear breakpoints, step, read the stack and variables, evaluate expressions. All go through the permission engine (default: ask for start and evaluate).
- Debug sessions follow the executor on handoff (restarted on the new executor from the same launch config).

**Acceptance**

- The agent reproduces a failing test under the debugger, sets a breakpoint, inspects a variable, and fixes the bug, while the user watches the same debug session live in the web client.

## Phase 9 – Executor Handoff

- Every session has exactly one active executor; shown in the UI with a device picker listing online, capable devices plus the server.
- Handoff flow: controller requests move → current executor finishes or pauses the current step → snapshot and push via jj → server marks session as migrating → target executor pulls, restores session state (messages, todos, permission memory) → starts MCP and LSP → session resumes.
- If the current executor is offline, the server uses the last checkpoint and warns about possibly lost live edits.
- Executor heartbeats and capability reporting; automatic fallback to server execution if an executor disappears mid-task (configurable).
- Secrets: API keys delivered to executors only over authenticated channels and held in memory.

**Acceptance**

- Start a task on the server from the phone UI, switch the executor to the desktop mid-session, and the task continues on the desktop with no lost changes.

## Phase 10 – Mobile

- Android: eframe via android-activity, built with cargo-apk or xbuild; controller role, optional lightweight executor later.
- iOS: eframe/winit iOS target with manual Xcode project wrapping; controller role.
- Mobile UX: touch-friendly layouts, soft keyboard handling, background reconnect, push-style notifications for permission prompts if feasible.
- OAuth login via system browser and deep-link redirect.

**Acceptance**

- From an Android phone: log in with AT Proto, open a project, choose desktop as executor, approve a permission prompt, and watch live diffs.

## Cross-Cutting Requirements

- Security: TLS required outside localhost, encrypted secrets at rest, per-user sandboxing of project directories, mandatory per-project sandbox containers on every executor (see Sandboxing).
- Observability: structured tracing logs, per-session usage and cost records.
- Testing: unit tests per crate, integration tests with a mock provider, end-to-end sync and handoff tests.
- Compatibility tests: load real-world OpenCode config samples and verify parsing.
- Documentation: README per crate, deployment guide for Docker, configuration reference.

## Instructions for the Coding Agent

- Work phase by phase; do not start a phase before the previous phase's acceptance criteria pass.
- Keep `crates/protocol` WASM-compatible at all times; never add native-only dependencies there.
- Keep all jj-lib usage inside `crates/sync`; pin its version exactly.
- Prefer small, reviewable commits with tests; run fmt, clippy, and tests before finishing each task.
- When OpenCode compatibility is ambiguous, follow OpenCode's documented config schema and note assumptions in docs/decisions.md.

## AGENTS.md

Place this file at the repository root; it is what the coding agent reads first.

```markdown
# AGENTS.md

## Project
A self-hosted, all-Rust coding-agent harness: an axum server (Docker/Podman, Postgres, Traefik) plus egui/eframe clients for desktop, web (WASM), Android, and iOS. Compatible with OpenCode config, agents, commands, themes, permissions, MCP, LSP, and plugins. Full spec: docs/spec.md.

## How to work
- Work phase by phase from docs/spec.md. Never start a phase before the previous phase's acceptance check passes.
- Within a phase, follow its task list in order; tick tasks in docs/progress.md as you finish them.
- Keep changes small and focused; one task per change, with tests.
- Before finishing any task run: cargo fmt --all, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace, and the wasm32 check for protocol and client.
- Record every non-obvious decision or assumption in docs/decisions.md (date, decision, reason).
- If the spec is ambiguous, follow OpenCode's documented behavior and note the assumption; if still unclear, stop and ask.

## Rules
- Rust only. No new languages except the JS plugin shim inside crates/plugins.
- crates/protocol must always compile to wasm32: no tokio, no filesystem, no native-only deps.
- All jj-lib usage lives in crates/sync, with an exact pinned version.
- All container runtime calls live in crates/sandbox; support rootless Podman first, Docker as fallback.
- Never run project commands outside the sandbox.
- Postgres is the default database; keep SQLite working where the spec says so.
- Dependencies must be AGPL-3.0-compatible; cargo-deny must pass.
- Every source file starts with: // SPDX-License-Identifier: AGPL-3.0-or-later
- Never log, print, or commit secrets or API keys; use the redaction helpers.
- Protocol changes are additive within a major version; bump the protocol version when needed.
- Flat workspace layout: crates/<name> and bins/<name>, nothing nested.

## Layout
crates/: protocol, config, providers, agent, tools, mcp, lsp, sync, auth, storage, sandbox, editor, terminal, debug, plugins, forge
bins/: server, client, devcli
docs/: spec.md, decisions.md, progress.md, releasing.md

## Testing
- Unit tests per crate; integration tests use a mock LLM provider and a Postgres test container.
- Never call real LLM APIs in CI.
```
