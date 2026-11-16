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

## Phase 2 — Agent Loop, Tools, Permissions, Providers

- [x] Streaming agent loop: context assembly, model call, token/reasoning
      deltas, tool calls, tool results, repeat until stop; empty assistant
      message + `part_delta` + `message_updated` events; usage events.
- [x] System prompt assembly with agent prompt, environment block, and
      instructions (AGENTS.md and configured globs).
- [x] Context management: per-model budget, estimate, compaction by
      summarisation with a `session_compacted` event, recent tail preserved.
- [x] Agents/modes from OpenCode config and markdown frontmatter (built-in
      `build` and read-only `plan`); subagents through the `task` tool.
- [x] Custom slash commands loaded from `.opencode/command/*.md` and expanded
      (`$ARGUMENTS`) when a user message is stored.
- [x] Built-in tools: read, write, edit, multiedit, patch, list, glob, grep,
      bash (sandboxed), webfetch, todoread, todowrite, task; root-confined
      paths, `.gitignore`-aware walking, output limits.
- [x] Tool registry exposing JSON-schema definitions to providers, filtered by
      the agent's tool allowlist.
- [x] Permissions: OpenCode rule shape (action or glob patterns, longest match),
      `ask` routed to controllers as `permission_asked`, first answer wins,
      session/allowed-always memory, timeout auto-deny.
- [x] Provider trait: list models, streaming chat with tools, token estimate,
      usage/cost. OpenAI-compatible adapter (OpenAI, Azure, Ollama, LM Studio,
      vLLM, OpenRouter, Groq, DeepSeek, xAI, Mistral, Gemini's OpenAI-compatible
      endpoint) plus a native Anthropic Messages adapter and a scriptable mock.
- [x] Provider registry with env, stored-credential, and `opencode.json`
      configuration; stored API keys encrypted with AES-256-GCM.
- [x] Sandbox trait with a local development backend and a Podman/Docker
      container backend; bash executes through it.
- [x] End-to-end acceptance harness: `devcli agent-e2e` seeds a file, answers
      permission prompts, and verifies the edit against the mock provider;
      `scripts/agent-e2e.sh` runs it with Postgres and the server.

**Acceptance (Phase 2):** a CLI harness runs an agent session that reads and
edits files in a project, asks for permission, and completes the task.

Verified on 2026-11-09:

- `cargo test --workspace` — 156 tests, 0 failed (protocol 16, providers 45,
  config 13, sandbox 13, tools 17, agent 12 + 3 integration, storage 7 + 6,
  server 10 + 7, devcli 7).
- `scripts/agent-e2e.sh` — pass: two permission prompts answered through the
  REST API, file verified as `hello from the agent`.
- `cargo deny check` — advisories, bans, licenses, sources ok.
- Live Ollama acceptance (2026-11-09): the server ran with
  `SMUTJE_MODEL=ollama/deepseek-v4.1-flash:cloud` and
  `SMUTJE_OLLAMA_BASE_URL=http://127.0.0.1:11434/v1`; `devcli agent-e2e`
  observed the real model call `read`, `list`, and `edit`, answered four
  permission prompts, and verified `hello.txt` contains
  `hello from the agent`. This exercises the OpenAI-compatible adapter against
  a real endpoint. Anthropic and OpenAI were validated by unit tests for
  request/stream shapes only (no credentials in CI); run the same command with
  their keys to repeat the live check.

### Deviations and gaps (recorded in docs/decisions.md)

- Native AWS Bedrock (SigV4) and Google Vertex (ADC) adapters are **not
  implemented**; use their OpenAI-compatible gateways or an OpenAI-compatible
  proxy for now. This is the main Phase 2 scope gap.
- `models.dev` metadata fetching is **not wired**; context/pricing come from
  `opencode.json`, provider model listings, or conservative defaults.
- The executor uses the container sandbox only when `SMUTJE_SANDBOX_IMAGE` is
  set; otherwise it runs in the project working copy and logs a development
  warning. The mandatory-sandbox rule needs a deployment-side default image.
- Agent-level `permission` overrides in markdown are parsed but the loop uses the
  global/config permission set; merging is deferred.
- Slash commands expand their template but do not switch the command's
  `agent`/`model` fields yet.
- Permission memory is process-local and session-scoped; project-wide
  persistence arrives with the auth/project model.
## Phase 3 — MCP and LSP

- [x] MCP client with stdio (spawn + newline JSON-RPC) and streamable HTTP
      (JSON or SSE responses, `Mcp-Session-Id`) transports.
- [x] `mcp` config parsing from OpenCode config (`local` command arrays and
      `remote` URLs/headers), disabled servers skipped, failures isolated.
- [x] MCP `initialize`/`initialized`, paginated `tools/list`, `tools/call`,
      result/error mapping, server-request replies, timeouts.
- [x] Tool namespacing `mcp__<server>__<tool>`, JSON-schema adapters merged into
      the tool registry, subject to the permission engine (default ask).
- [x] LSP manager: lazy start of configured/default servers, PATH probing,
      initialize/didOpen/didChange, publishDiagnostics collection, hover,
      definition, references, shutdown.
- [x] Default servers: rust-analyzer, typescript-language-server, pyright,
      gopls, clangd; overrides/additions/disable via OpenCode `lsp` config.
- [x] Diagnostics appended to every successful write/edit/multiedit/patch tool
      result; `lsp_hover`, `lsp_definition`, `lsp_references` agent tools.
- [x] Per-project tooling cache so MCP and LSP processes are reused across
      turns; MCP/LSP only run in native executors.

**Acceptance (Phase 3):** the agent edits a Rust file, receives rust-analyzer
diagnostics, fixes the error; an MCP tool from config is callable with
permission prompts.

Verified on 2026-11-09:

- `cargo test --workspace` — 209 tests, 0 failed (protocol 16, providers 45,
  config 13, sandbox 13, tools 18, agent 16, storage 13, server 17, devcli 7,
  mcp 33, lsp 18).
- `scripts/mcp-e2e.sh` — pass: namespaced `mcp__mock__echo` called through a
  permission prompt, `echo: hello mcp` observed in the tool result.
- `scripts/lsp-e2e.sh` — pass: a write to `src/lib.rs` produced a tool result
  containing `Language server diagnostics` from real rust-analyzer.
- `cargo test -p smutje-lsp --test rust_analyzer` — pass with rust-analyzer
  installed (1.35s), clean skip when absent.
- `cargo deny check` — advisories, bans, licenses, sources ok.

### Deviations and gaps

- Remote MCP OAuth discovery/authorization is **not implemented**; remote
  servers use static headers/bearer tokens from config. This is the main Phase 3
  gap.
- Diagnostics are collected synchronously after each edit with a configurable
  timeout (default 8s), which can add latency; a push-based UI feed is deferred.
- Tooling (MCP connections, LSP servers) is cached per project for the server
  process lifetime; editing `opencode.json` requires a restart to take effect.
- The LSP live test and e2e skip cleanly when `rust-analyzer` is unavailable.

## Phase 4 — Sync with Jujutsu

- [x] `crates/sync` stable interface: init with remote, clone, open, snapshot,
      diff, diff range, change log, conflicts, checkpoint (local and pushed),
      fetch, rebase, push, undo, operation id/restore/list, conflict-resolved
      check, and large-file scanning.
- [x] Authoritative server remote per project (bare Git repo) plus a jj working
      copy per executor; project creation initialises both.
- [x] Per-turn sync: fetch + rebase onto the remote bookmark before the agent
      runs; snapshot, describe, bookmark, and push after the turn; jj `new`
      keeps one change per turn.
- [x] Live lightweight file diffs streamed as `file_diff` events after every
      edit while the agent runs.
- [x] Conflicts are first-class: detected after rebase, surfaced in
      `sync_status` and `sync_checkpoint` events, resolved by editing the file
      (jj clears the conflict on snapshot) and pushing the resolution.
- [x] Undo per turn (`jj undo`) and operation restore; change log and diff
      endpoints; large/binary file handling and `.gitignore`-aware limits.
- [x] REST: `GET /projects/{id}/sync`, `/sync/diff`; `POST /sync/snapshot`,
      `/sync/checkpoint`, `/sync/fetch`, `/sync/undo`.
- [x] devcli sync/file commands and a two-executor conflict/resolution e2e.

**Acceptance (Phase 4):** two executors working on the same project converge
through the server; a forced conflict is shown and resolvable.

Verified on 2026-11-09:

- `cargo test --workspace` — 237 tests, 0 failed (includes 20 sync unit tests
  and 6 sync integration tests that ran against jj 0.34.0).
- `scripts/sync-e2e.sh` — pass: server base checkpoint, second executor clone +
  push, server fetch/rebase produced a conflict on `f.txt`, resolution cleared
  it, checkpoint pushed, and the second executor saw `resolved` at
  `main@origin`.
- `scripts/agent-e2e.sh`, `scripts/mcp-e2e.sh`, `scripts/lsp-e2e.sh` — pass
  with sync enabled; the agent e2e additionally asserts live `file_diff`
  events.
- `cargo deny check` — advisories, bans, licenses, sources ok.

### Deviations and gaps

- **jj CLI instead of jj-lib.** High-level operations (snapshot, rebase, push)
  live in unstable `jj-cli`, so `crates/sync` wraps the pinned/tested `jj`
  0.34.0 binary and uses `git init --bare` for the server remote. All VCS calls
  still live behind `crates/sync`. This is the main Phase 4 deviation.
- The server's `sync_status` exposes host workspace/remote paths (dev auth
  only) so the CLI harness can clone the authoritative repo; remove or gate
  this before Phase 5 auth.
- Sync operations open the repository per request; there is no long-lived jj
  handle. Jj itself snapshots automatically, and the per-turn checkpoint is
  the durable boundary.
- Conflict resolution uses the working-copy content (no interactive merge
  tool); binary conflicts are reported but not auto-resolved.
- Large files are reported by the status endpoint, not blocked.
- Jj is required only when `SMUTJE_SYNC` is on; compose defaults it off and the
  runtime image does not ship `jj`.

## Phase 5 — Authentication and Accounts

- [x] AT Protocol OAuth: handle/DID resolution (HTTPS well-known + configurable
      resolver), DID document/PDS discovery, authorization-server metadata, PAR
      with PKCE and `dpop_jkt`, authorization redirect, DPoP-bound token
      exchange (Ed25519), `com.atproto.server.getSession`, issuer check.
- [x] Generic OIDC authorization-code + PKCE flow (discovery, endpoint
      overrides, token exchange, userinfo) and a GitHub OAuth2 variant
      (`/user`, `/user/emails`).
- [x] Unified identities: `identities(provider, subject)` linked to users;
      login finds or creates a user; explicit linking merges a one-identity,
      project-less account, otherwise returns 409.
- [x] Allowlists for AT DIDs/handle domains and OIDC emails/domains; provider
      config from a TOML file.
- [x] Device registry: per-login devices (name/platform/capabilities), last
      seen, active list, revocation that also revokes tokens.
- [x] Opaque access + rotating refresh tokens, hashed at rest (SHA-256), with
      configurable lifetimes; refresh rotation revokes the previous token.
- [x] Login state stored encrypted (AES-GCM), single-use, TTL-bound; PKCE
      verifier and DPoP key never leave the server in plaintext.
- [x] Device-token middleware replaces the dev token as the primary auth path
      (dev token remains an explicit fallback); project/session/message/file/
      provider/sync endpoints are scoped to the authenticated user.
- [x] Endpoints: providers, AT/OIDC starts + link starts, callbacks, refresh,
      logout, me, devices, revoke, AT client metadata.
- [x] Mock OIDC + AT Protocol authorization server and a full acceptance script.

**Acceptance (Phase 5):** a user logs in with an AT Protocol handle on desktop
and OIDC on the web, links both identities, and sees the same projects.

Verified on 2026-11-09:

- `cargo test --workspace` — 265 tests, 0 failed (auth 17, mock-auth 3,
  storage 21 incl. identity/token/state repositories).
- `scripts/auth-e2e.sh` — pass: OIDC login created user A with a project; AT
  Proto login created user B; linking the AT identity to A merged the empty
  account; `/auth/me` showed 2 identities and 2+ devices; the linked account
  saw A's project; refresh rotated; the old refresh token was rejected; device
  revocation and logout invalidated tokens.
- `scripts/agent-e2e.sh`, `mcp-e2e.sh`, `lsp-e2e.sh`, `sync-e2e.sh` — pass with
  device auth middleware in place (dev-token fallback).
- `cargo deny check` — advisories, bans, licenses, sources ok.

### Deviations and gaps

- OIDC ID-token signatures are **not verified**; identity claims come from the
  provider's `userinfo` endpoint over TLS. JWKS/ID-token validation is a
  follow-up.
- The real Bluesky browser flow is not automated; acceptance uses the mock AT
  Protocol authorization server. All discovery/PAR/DPoP/token calls are real
  code paths, but a live handle requires a public HTTPS client URL and a human
  authorizing in a browser.
- AT Protocol access/refresh tokens are used for `getSession` and then dropped;
  persisting them for future PDS operations is deferred.
- Account merging only applies when the source account has exactly one identity
  and no projects; other conflicts return 409.
- Admin configuration is a TOML file (no settings UI yet).
- The dev bearer token remains accepted when configured; production deployments
  should unset it.

## Phase 6 — egui Clients: Desktop and Web

- [x] Shared egui/eframe client crate builds natively and to wasm32 from one
      codebase; eframe persistence stores server URL/token/theme/selection.
- [x] Login: server URL + bearer token (dev token or device token), provider
      buttons for OIDC/GitHub/AT Proto, web login-code redirect + exchange;
      native opens the system browser and accepts a pasted token.
- [x] Projects and sessions: list/create/switch, optional Git URL import,
      session creation and status.
- [x] Session view: streaming text/reasoning, tool-call cards with input and
      result, unified diffs with line numbers and +/− markers, compaction
      marker, permission prompt cards with all decisions, todo panel, live
      token/cost meter, composer (Ctrl/Cmd+Enter).
- [x] Files: lazy tree, directory navigation, read-only viewer with a
      deterministic syntax highlighter; diff tab.
- [x] jj panel: change log with bookmarks/conflict badges, checkpoint, fetch,
      undo (confirmed), conflicts surfaced.
- [x] Settings: account/identities, device revocation, provider credentials
      (masked, never echoed), model list, theme, font size, reasoning/compact
      diff toggles, connection editor, read-only config note.
- [x] Responsive shell: resizable left/right panels, dense status bar with
      connection/live/controller state and usage, command palette, toasts;
      narrow-screen bottom-tab layout with larger targets.
- [x] Server: SPA static hosting with fallback, configurable CORS, web login
      code exchange, project file tree, Git repository import.
- [x] Branding: artboard assets in `assets/branding`, circular emblem on the
      login/empty states and sidebar, favicon + boot splash in the web shell,
      and an optional `Artboard` cream/navy/rust theme.
- [x] trunk build, web e2e, and CI jobs for the web client.

**Acceptance (Phase 6):** the same session is visible and steerable from the
desktop client and a browser with live streaming.

Verified on 2026-11-10:

- `cargo test --workspace` — 282 tests, 0 failed (client 14: reducer, live
  frame parsing, diff/highlight helpers).
- `trunk build` (wasm32) — success (`dist/index.html`, wasm + JS bootstrap).
- `scripts/web-e2e.sh` — pass: the Rust server serves the built client at `/`
  and the SPA fallback for unknown routes.
- `scripts/auth-e2e.sh` — pass including the `app_redirect`/`login_code`
  exchange used by the web client.
- `scripts/sync-e2e.sh` — pass including Git repository import into a new
  project (tree verified).
- `cargo fmt`, `clippy -D warnings`, wasm32 build, `cargo deny` — green.

### Deviations and gaps

- The desktop binary is **controller-only**; embedding the executor runtime in
  the desktop app is deferred (the status bar says `CTRL-ONLY`/`NO EXECUTOR`).
- Project upload is not implemented; new projects and Git URL import are.
- The file viewer uses a deterministic keyword/string/number highlighter rather
  than syntect/tree-sitter to keep the wasm build small and reliable.
- Native provider login opens the browser and still requires pasting the
  returned token; the full redirect/exchange loop is implemented for the web.
- A graphical/GPU acceptance run (desktop window + browser side by side) was
  not possible in this headless environment. Multi-client live streaming is
  covered by the event hub + reducer tests and the existing CLI e2e; the manual
  check is `cargo run -p smutje-client` plus the served web build.
- Advanced text shaping (ligatures/CJK/RTL) and the cosmic-text/parley decision
  remain open; the client uses egui's default text renderer for now.

## Phase 7 — Editor and Terminal

- [x] `crates/editor`: rope buffer with undo/redo and change reporting,
      selections/multi-cursor sets, unified-diff hunks with accept, fuzzy
      matching, keymap + Vim normal/insert subset, open-tab store, deterministic
      line highlighter and a feature-gated tree-sitter Rust highlighter; default
      build is wasm-safe.
- [x] `crates/terminal`: wasm-safe vt100 screen (colours/attrs/cursor/title),
      drop-oldest scrollback ring buffer with byte offsets, base64 codec, and a
      native `portable-pty` wrapper (write/resize/kill/exit) target-gated out of
      wasm. Sandbox gained `interactive_command()` (local `sh`, container
      `podman/docker exec -it -w … sh`) so PTYs stay behind the sandbox
      abstraction.
- [x] LSP extensions: completion, rename, and formatting with capability
      tracking and pure conversion parsers; live rust-analyzer completion and
      formatting tests.
- [x] Server: editor endpoints for completion/hover/definition/references/
      rename/format/diagnostics, owned and path-jailed; terminal registry with
      project-scoped create/list/delete, PTY output broadcast, scrollback replay,
      and a terminal WebSocket carrying input/resize/close and output/exit.
- [x] Client editor: per-file tabs, dirty/save/close, line numbers, current-line
      highlight, syntax highlighting (tree-sitter native, fallback on wasm),
      completion popup, hover, definition/references, rename, format, diagnostics
      gutter/problems, fuzzy file finder, Vim toggle, send-selection-to-agent,
      agent-edit stale Reload/Keep bar, and per-hunk Accept/Reject in the diff tab.
- [x] Client terminal: desktop bottom panel and narrow tab, multiple terminals,
      WS streaming and replay, VT rendering with colours/attrs/cursor, keyboard
      and paste input, debounced resize, create/list/delete, send-output-to-agent.
- [x] Settings toggles for Vim mode, format on save, diagnostics, completion,
      and terminal font size; responsive tabs with 44 px touch targets.
- [x] `scripts/editor-e2e.sh` and CI job.

**Acceptance (Phase 7):** on the web client, open a file from a
desktop-executed project, edit it with rust-analyzer completions, run
`cargo test` in a sandbox terminal, and see agent edits live.

Verified on 2026-11-10:

- `cargo test --workspace` — 368 tests, 0 failed (backend 346, client 22).
- `scripts/editor-e2e.sh` — pass: rust-analyzer diagnostics for a broken Rust
  file, completion after `s.` returning String methods, formatting edits, and a
  PTY command (`echo $((6*7))` -> `42`) over the terminal WebSocket.
- `trunk build` (wasm) and `scripts/web-e2e.sh` — pass with the editor/terminal
  bundle served by the Rust server.
- `cargo fmt`, `clippy -D warnings`, wasm32 client build, `cargo deny` — green.

### Deviations and gaps

- The visual end-to-end run (web editor + completion popup + terminal + live
  agent edits side by side) was not possible headlessly; server-side LSP and PTY
  behavior is covered by `editor-e2e.sh`, and the client compiles/serves.
- Editor UI: the text widget keeps a `String` mirror and applies minimal
  replacements to the rope; egui's own undo is bypassed in favour of
  `Buffer` undo/redo. Disjoint edits in one frame collapse into one replacement.
  Line numbers are logical (wrapped visual lines can drift), there is no
  horizontal scrolling, and completion inserts without replacing the typed
  prefix. Split panes and project-wide search are not implemented.
- Vim supports Normal/Insert only; Visual mode is not wired.
- Terminal is viewport-only (no scrollback scrolling), bold is approximated,
  wide/CJK glyph alignment is best-effort, and container PTY execution is
  untested beyond command construction (local PTY is covered).
- Project switching discards unsaved editor buffers without a prompt.
- Per-hunk Reject keeps the hunk listed; it only leaves the buffer untouched.

## Design system — `docs/ui-design.md` §8 step 1

The UI design handoff landed in the repository as `docs/ui-design.md` and is now
the visual contract. Its build order starts with tokens and shared components.

- [x] Theme tokens (§2.1, §2.4): `Colors` carries one field per design token,
      `Syntax` is a separate code palette, and `PRESENCE`/`PRESENCE_CURSOR`
      hold the participant colours. Radii (§2.3) and chrome sizes are named
      constants.
- [x] Two themes: `Dark` ("Galley Night", the default) and `Light`
      ("Galley Day"); `System` follows the OS. The earlier `Artboard` and
      `Artboard Dark` choices are folded into them with serde aliases.
- [x] Contrast floor: every text token is asserted at 4.5:1 against the ground
      it is drawn on, in both themes.
- [x] Shared components (§3) in `bins/client/src/ui/`, one module each:
      primitives (status dot, avatar, chip, tag chip, pill, keycap, card,
      accent card, inset bar, diff counts), `ToolLine`, `ToolCard`,
      `ShellBlock`, `TaskCard`, `ThinkingBlock`, `TodoList`,
      `PermissionPrompt`, message headers and blocks, `Composer`, `Tabs`,
      `ModeToggle`, `JjLogItem`, `ExecutorOption`, `ProgressSteps`.
- [x] Component gallery (§7) drawing every component and every builder variant
      from fixtures, opened from the command palette.
- [x] Existing screens moved onto the tokens where the mapping is exact: chrome
      sizes, editor gutter and syntax colours, hunk Accept/Reject buttons, the
      expanded credential form.
- [x] `TopBar`, `StatusBar`, and `Sidebar` as components (§3), and the shell
      draws itself through them: wordmark with the accent cursor block,
      breadcrumb, command-palette button, overlapping presence stack, executor
      pill, and session rows with a state sub-line ("running on desktop",
      "waiting for you", "done · yesterday").
- [ ] Screens §4.1–§4.9 re-laid out against the mockups in §9.
- [ ] JetBrains Mono bundled (§2.2); egui's Hack is used in both families.
- [ ] Ligature/complex-script shaping (§2.2) and the AccessKit pass (§7).

**Application icon.** `assets/branding/smutje-app-icon.svg` is the avatar
cropped to a bust on a navy rounded-square tile, rendered by
`scripts/branding.sh` into PNG renditions, a favicon, an apple-touch-icon, and
`smutje.icns`. The desktop binary embeds the 256 px PNG as its window icon;
`scripts/bundle-macos.sh` wraps the binary in `Smutje.app` because winit
ignores window icons on macOS.

Deviations from §3/§9.1, with reasons, are in `docs/decisions.md`: the project
picker became a breadcrumb, the panel toggles stayed in the bar, a "+" sits
beside the PROJECTS label, and the executor pill does not open a switcher until
Phase 9.

Verified on 2026-11-11 (build commands run through `mbx`):

- `mbx test --workspace` — 411 tests, 0 failed (60 in the client).
- `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings` clean.
- `mbx build -p smutje-client --target wasm32-unknown-unknown` — success.
- The gallery lays out every component in both themes and at phone width
  (headless egui frames, `ui::gallery::tests`).
- Icon renditions reviewed at 16/32/64/128/512 px and on light and dark
  grounds; the desktop client was launched and the Galley Night palette
  confirmed on screen.

## Phase 9 — Executor Handoff

Built out of spec order at the user's request; Phase 8 (debugger) is still a
stub and nothing here depends on it.

- [x] Executor registry: in-memory registration keyed by device, carrying
      capabilities, reported runtime facts, load, and claimed sessions.
- [x] Heartbeats and capability reporting: `POST /executors/register`,
      `POST /executors/heartbeat`. The reply carries the sessions the server
      believes the executor owns, so a missed assignment self-corrects.
- [x] `SMUTJE_EXECUTOR_TIMEOUT` (default 45s) and a reaper that retires silent
      executors at half that interval.
- [x] Automatic fallback to server execution, configurable with
      `SMUTJE_EXECUTOR_FALLBACK` (default on). Off, a session stays pinned to
      its device and waits.
- [x] `GET /executors`: the server executor first, then live devices, then
      known-but-offline devices with their last-seen time. Controller-only
      devices are never offered.
- [x] Handoff flow: `POST /sessions/{id}/executor` runs pause → push → migrate
      → start → resume, persisting a `handoff_progress` event per step so a
      reconnecting controller replays what it missed. A failed push leaves the
      session where it was.
- [x] Offline-executor moves use the last checkpoint and warn that unpushed
      edits are not included.
- [x] Secrets: `GET /executors/secrets` serves provider credentials to a
      registered executor's device token only; `ProviderSecret` redacts its key
      in `Debug`.
- [x] `turn.rs` declines to run a session assigned to a live remote executor.
- [x] Client: executor switcher (§4.4) on the status-bar pill and the command
      palette, with the handoff step list and warnings.
- [x] Executor ingest API: append message, update message, append event, set
      status, and a blocking permission prompt. Every route requires a
      device-bound token, a live registration, and that the session is assigned
      to that device.
- [x] Desktop executor: `bins/client/src/executor/` registers, heartbeats at a
      third of the server timeout, and runs assigned sessions through
      `HttpAgentStore` / `HttpPermissionBroker`. Native-only; the browser build
      says plainly that it cannot be an executor.
- [x] Settings → Executor: a switch, the registration state, and the detected
      runtime (podman/docker/jj/git).
- [x] **Cross-machine execution.** `GET /projects/{id}/git/info/refs` plus
      `git-upload-pack` and `git-receive-pack` serve each project's bare remote
      over the authenticated API, delegating the protocol to `git
      --stateless-rpc`. Git clients authenticate with HTTP Basic (the access
      token as the password) and get a `WWW-Authenticate` challenge on 401.
- [x] Credentials never reach disk: `SyncConfig::http_auth_header` is passed to
      Git through `GIT_CONFIG_*`, setting `http.extraHeader` for that process
      only. The e2e asserts the token is absent from a clone's config.
- [x] The executor clones from the server instead of assuming a shared path;
      its workspace moved to `<data dir>/executor/<project>` so it cannot
      silently reuse the server's working copy.
- [x] Acceptance: start on the server, move to the desktop mid-session, and
      continue there. `scripts/cross-machine-e2e.sh` runs the real desktop
      client binary in `--executor` mode with its own data directory (the
      closest stand-in for a second machine available on one host), a mock
      model endpoint, and a server that answers the first message; it then
      moves the session, checks the executor cloned the project over the API
      into its own workspace, that the second answer reached the same event
      log, and that the answered session is not handed out again.
- [x] Live verification: `scripts/handoff-e2e.sh` passes against a running
      server. It found that the five ingest routes were never registered (a
      `cargo fmt` reflow had silently voided the edit that added them), that
      sessions are created at `POST /api/v1/sessions`, and two script bugs.
- [x] `scripts/handoff-e2e.sh` and a `handoff e2e` CI job: signs in twice
      through the mock OIDC server for two device-bound tokens, registers an
      executor, moves a session onto it, checks the recorded step sequence,
      writes as the executor, proves a second executor and the dev token
      cannot, fetches secrets, then stops heartbeating and watches the reaper
      hand the session back with its warning.

Verified on 2026-11-11:

- `mbx test --workspace` — 448 tests, 0 failed. The 15 executor integration
  tests run against a real Postgres: registration guards, listing, the full
  step sequence, the vanished-executor fallback with warning, fallback
  disabled, the secrets guard, and the ingest claim boundary.
- `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings` clean.
- `mbx build -p smutje-client --target wasm32-unknown-unknown` — the executor
  role is excluded from the browser build and it still compiles.

Verified on 2026-11-16 (cross-machine acceptance, `--executor` mode):

- `CARGO=mbx scripts/cross-machine-e2e.sh` — pass. The desktop client
  registered, the session moved with all four handoff steps, the executor
  cloned the project over the API into `<executor data dir>/executor/<project>`
  (outside the server's data directory) including the checkpointed
  `hello.txt`, the second answer reached the controller's event log, and the
  model was called exactly twice across several heartbeats. With the previous
  assignment query the same script failed after five duplicate executor
  answers, which is the defect the fix removes.
- `CARGO=mbx scripts/handoff-e2e.sh` — pass with the new work-list semantics:
  a pending user message is assigned, an answered session is not.
- The full run also caught a latent bug in the existing
  `ingest_is_refused_without_a_device_token` test: its `session_updated`
  payload was `null`, so serde rejected the request with 422 before the
  handler could refuse the token. The test now sends a real session, and the
  handler's 400 is what is asserted.
- `auth_states_are_single_use_and_expire` was flaky against Postgres: it
  compared a nanosecond `Utc::now()` against the microsecond value the database
  round-trips. The test now truncates to microseconds before inserting.
- `mbx test --workspace` — 465 tests, 0 failed (adds the storage assignment
  test and four mock-LLM tests).
- `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings`,
  `mbx build -p smutje-protocol --target wasm32-unknown-unknown`,
  `mbx build -p smutje-client --target wasm32-unknown-unknown`, `mbx deny
  check` — clean.

### Deviations and gaps

- True second hardware is still not available in CI: the "other machine" is a
  second process with its own data directory on the same host. The network
  path is real (the executor clones over Git smart HTTP), the filesystem path
  is not shared, but a genuinely separate host has not been exercised.
- The executor's workspace is cloned with jj, so an executor machine needs
  `jj` and `git`; a headless executor still runs `probe_runtime` for the
  switcher's detail line.
- A failing executor turn leaves the user message unanswered, so the next
  heartbeat retries it. There is no backoff yet.

## Open follow-ups

- SQLite support for `crates/storage` (schema translation, second migration set,
  sqlx pool abstraction) — deferred from Phase 1, tracked for Phase 5.
- Web client assets and the AGPL source link are added with the egui client in
  Phase 6; the deployment README already documents the requirement.
- Real authentication, device registry, and permissions replace the Phase 1
  development token and fixed user in Phases 2–5.
- Remote MCP OAuth (discovery, dynamic registration, refresh) is deferred until
  the identity flow exists; static headers/tokens work today.
- Tooling cache invalidation when `opencode.json` changes or a project is
  deleted is a follow-up.
- Project sync paths exposed by the dev API should be gated now that real auth
  exists (currently any authenticated user can see their own project's paths).
- Native Bedrock/Vertex adapters and `models.dev` metadata remain the Phase 2
  provider gaps.

