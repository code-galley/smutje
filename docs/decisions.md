<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Decisions

Every non-obvious decision and assumption is recorded here with its date and
reason, as required by `AGENTS.md`. Newest entries are appended at the bottom.

## 2026-11-09 — Workspace layout and package names

Crates live flat under `crates/<name>` and binaries under `bins/<name>`, as the
spec requires. Package names are prefixed with `smutje-` (`crates/protocol` is
the package `smutje-protocol`) so that crates can be published on crates.io
later without colliding with generic names such as `protocol` or `config`. Paths
stay as specified.

## 2026-11-09 — Toolchain and edition

The workspace uses Rust edition 2024 and pins `rust-toolchain.toml` to 1.95.0
with `rustfmt`, `clippy`, `rust-src`, and the `wasm32-unknown-unknown` target.
Pinning makes the container build, CI, and developer machines identical; the
target is pre-installed so the wasm checks cannot be forgotten.

## 2026-11-09 — Protocol crate must stay WASM-safe

`crates/protocol` depends only on `serde`, `serde_json`, `uuid` (std + serde,
without `v4`) and `chrono` (std + serde, without `clock`). UUID generation and
`Utc::now()` are only enabled by native crates, so the protocol crate compiles
for `wasm32-unknown-unknown` without JavaScript glue.

## 2026-11-09 — Version negotiation semantics

`PROTOCOL_VERSION` is `1` and `MIN_SUPPORTED_PROTOCOL_VERSION` is `1`. A peer
below the minimum or above the server's version is classified `incompatible`; a
peer between the minimum and the current version is `outdated` but accepted; an
exact match is `compatible`. The server never guesses at a future client's
frames, and the client shows an update screen on `incompatible`.

## 2026-11-09 — Session events: global id, subscribe-before-replay

`event_log.id` is a `bigserial` primary key, so ids are monotonic across all
sessions and a session's replay stream is a contiguous subsequence. On connect
the server subscribes to the broadcast hub *before* reading the database, then
replays from `after`, and drops live events with `id <= last_sent`. This avoids
both gaps and duplicates at the replay/live boundary, including when a client
lags and the server has to replay again.

## 2026-11-09 — Phase 1 development authentication

Until Phase 5 lands, one static token (`SMUTJE_DEV_TOKEN`, default `dev-token`)
protects all `/api/v1` routes. It is accepted as an `Authorization: Bearer`
header and, for the WebSocket only, as a `token` query parameter, because
browsers cannot set headers on a WebSocket handshake. All requests map to a
single fixed development user (`00000000-0000-0000-0000-000000000001`), which
keeps data stable across container restarts. The comparison runs over all bytes
to avoid an obvious length/early-exit timing signal, but this is explicitly not
a production authentication scheme.

## 2026-11-09 — Server configuration

Settings are read from an optional TOML file (`SMUTJE_CONFIG`) and then from
environment variables, with environment variables winning. The file rejects
unknown keys so typos surface immediately. The default listen address is
`0.0.0.0:8080` because the container is expected to run behind Traefik or a
compose port mapping; the default database URL matches
`deploy/docker-compose.yml`.

## 2026-11-09 — Storage scope in Phase 1

`crates/storage` ships a Postgres implementation (`PgStore`) behind repository
traits (`UserRepository`, `ProjectRepository`, `SessionRepository`,
`MessageRepository`, `EventRepository`). SQL is written with runtime-checked
`sqlx::query` calls, so building and testing never need a live database or
`DATABASE_URL`, and the binary embeds its migrations with
`sqlx::migrate!`.

**Deviation:** the phase scope mentions “SQLite kept compatible”. Phase 1 only
implements Postgres. The schema avoids Postgres-only data types where possible,
but `uuid`, `timestamptz`, `jsonb`, and `bigserial` need translation, so SQLite
needs a second migration set and a separate sqlx pool type. That work is
deferred to Phase 5 (storage hardening) and tracked in `docs/progress.md`; the
trait boundary already keeps it contained.

## 2026-11-09 — Integration tests use testcontainers, with a graceful skip

Storage and server integration tests use `TEST_DATABASE_URL` when present and
otherwise start a throwaway `postgres` container through testcontainers. If
neither a URL nor a reachable Docker socket exists, the tests print a skip
message and pass rather than failing. CI always sets `TEST_DATABASE_URL` with a
service container, so the skip path is never what CI relies on. Locally on
macOS with Rancher Desktop set `DOCKER_HOST=unix://$HOME/.rd/docker.sock`.

## 2026-11-09 — Client binary is a stub until Phase 6

`bins/client` contains only an empty `main`, but it is built for
`wasm32-unknown-unknown` in CI from Phase 1 onward. Adding the eframe dependency
and the real UI happens in Phase 6; keeping the target in the matrix from day
one catches accidental native-only additions early.

## 2026-11-09 — License policy

The project is AGPL-3.0-or-later. `deny.toml` allows AGPL, GPL-3.0, LGPL-3.0,
MPL-2.0, Apache-2.0, MIT, BSD, ISC, Unicode, Zlib, CC0, Unlicense, and OpenSSL
licences, which covers the planned dependency tree while excluding
incompatible licences. `cargo-deny` runs in CI with `unknown-registry` and
`unknown-git` denied. Because the server is network-facing, the web client and
deployment docs must expose the source link required by AGPL section 13; the
`deploy/README.md` documents this and the web UI link is added in Phase 6.

## 2026-11-09 — MSRV 1.95 and cargo-deny exceptions

The workspace declares `rust-version = "1.95"` to match the pinned toolchain.
This was raised from 1.85 because `cargo-deny` flagged `time < 0.3.47`
(RUSTSEC-2026-0009, stack exhaustion on RFC 2822 parsing) and the patched
release declares a newer MSRV; the MSRV-aware resolver refused to upgrade while
the workspace claimed 1.85. The toolchain was already pinned to 1.95.0, so
nothing about the supported compiler actually changed.

`cargo-deny` now passes all four checks. Two dependency decisions support that:

- `testcontainers` was upgraded from 0.23 to 0.27 (with
  `testcontainers-modules` 0.15) because 0.23 pulled `tokio-tar`, which has
  RUSTSEC-2025-0111 (PAX header smuggling, CVE-2025-62518) and no safe upgrade.
  The 0.27 line uses `astral-tokio-tar` and `bollard` 0.20 (which also drops the
  unmaintained `rustls-pemfile`). Test code is the only consumer.
- `astral-tokio-tar` carries an unmaintained advisory, RUSTSEC-2026-0440. It is
  ignored in `deny.toml` with a reason: it is a dev-only transitive dependency
  of `testcontainers`, never part of the server image, and only reads images
  the test harness itself starts. The ignore is revisited when `testcontainers`
  changes tar implementation again.
- `CDLA-Permissive-2.0` was added to the license allow list for
  `webpki-roots`; it is a permissive data license and AGPL-compatible.

## 2026-11-09 — Phase 2: provider coverage and model metadata

Providers are split into one OpenAI-compatible adapter plus one native Anthropic
adapter. The OpenAI-compatible adapter covers OpenAI, Azure OpenAI, Ollama,
LM Studio, vLLM, OpenRouter, Groq, DeepSeek, xAI, Mistral, and Gemini's
OpenAI-compatible endpoint because they share the chat-completions wire format,
including streaming tool calls. Anthropic gets a native Messages adapter because
its content blocks and SSE event types differ enough to warrant one.

**Gap:** native AWS Bedrock (SigV4) and Google Vertex (ADC) adapters are not
implemented. Both need cloud-specific signing/token flows and model discovery;
the OpenAI-compatible adapter can reach them through a gateway. This is the
largest Phase 2 scope deviation and is tracked in `docs/progress.md`.

**Gap:** `models.dev` metadata is not fetched. Model metadata comes, in order,
from `opencode.json` `provider.*.models`, from the provider's model-list
endpoint, and finally from conservative defaults (128k context, 8k output). The
resolver synthesises metadata when a provider cannot list models offline, so a
configured model id always works. Wiring models.dev with a cache is a natural
follow-up once budgets and cost dashboards land.

## 2026-11-09 — Phase 2: streaming, persistence, and the event log

A model call creates an empty assistant message first, streams `part_delta`
events, then replaces its parts and emits `message_updated`. Tool-call parts and
a separate `tool` role message (with `tool_result` parts) follow. This keeps
controllers responsive, lets the event log replay a partially streamed turn, and
matches OpenCode's message/part model closely enough for the Phase 6 UI. Usage
is emitted as a `usage` event per model call, and compaction emits
`session_compacted`.

Conversation compaction summarises older messages with the same model, keeps
the most recent messages, and injects the summary into the system prompt for the
rest of the turn. The full history stays in storage (and therefore in the event
log); only the model context is shortened. Compaction never splits off every
message: at least the latest user message is kept.

## 2026-11-09 — Phase 2: permissions

Rules use OpenCode's shape: each tool maps to an action or to a map of glob
patterns to actions. When several patterns match, the longest pattern wins; no
match means `ask`. `ask` routes a `permission_asked` event to all controllers
and waits on a broker; the first answer wins (REST or WebSocket), and the session
status flips to `waiting_for_permission` and back. `allow_session`/`deny_session`
(and the `always` variants) are remembered in process memory for the session;
project-wide persistence is deferred because there is no project settings store
yet.

**Gap:** per-agent `permission` blocks in markdown are parsed but the loop uses
the server/config rule set. Merging agent rules over project rules belongs with
the Phase 5 settings work.

## 2026-11-09 — Phase 2: sandbox usage and the development fallback

`crates/sandbox` provides both a local process backend and a Podman/Docker
container backend. The executor starts a container when `SMUTJE_SANDBOX_IMAGE`
is set (Podman preferred, Docker fallback) and otherwise runs tools in the
project working copy with an explicit warning. The spec makes sandboxing
mandatory on every executor; the local mode exists so development and CI do not
require a running container runtime, and deployments should set
`SMUTJE_SANDBOX_IMAGE`. The project workspace is a bind mount, so file tools
operate on the same tree the container sees; only `bash` goes through the
sandbox trait.

## 2026-11-09 — Phase 2: secrets at rest

Provider API keys are encrypted with AES-256-GCM before storage
(`provider_credentials`, migration 0002). The key comes from
`SMUTJE_ENCRYPTION_KEY` (base64, 32 bytes) or, for development, is derived from
`SMUTJE_DEV_TOKEN`; rotating that token makes previously stored keys
undecryptable. Decrypted keys live only in memory in the provider registry for
the duration of a turn.

## 2026-11-09 — Phase 2: mock provider and acceptance harness

CI must never call a real LLM, so the server can load a scripted
`MockProvider` from `SMUTJE_MOCK_SCRIPT`. The script is a JSON list of turns
containing text, reasoning, tool-call, usage, and finish steps. `devcli
agent-e2e` creates a project, seeds a file through the development file API,
posts a user message, answers permission prompts over REST, and verifies the
agent's edit. `scripts/agent-e2e.sh` runs the whole flow with a throwaway
Postgres. The same `agent-e2e` command can target a real provider when the mock
script is unset.

## 2026-11-09 — Phase 2: markdown frontmatter parser

Agent and command frontmatter uses YAML via `serde_yaml_ng`, which depends on
the archived `unsafe-libyaml` (RUSTSEC-2024-0449). The advisory is ignored
because only local, user-authored agent/command files are parsed, never remote
input; the parser is confined to `crates/config`. Replacing it with a safe-Rust
YAML parser is a cleanup item.

## 2026-11-09 — Phase 3: MCP transports, namespacing, and auth

MCP servers are configured from OpenCode's `mcp` object (kept in
`Config.extra`). Local servers spawn a child process and speak newline-delimited
JSON-RPC over stdio; remote servers POST JSON-RPC to a streamable-HTTP endpoint
and accept either a JSON body or an SSE stream, carrying `Mcp-Session-Id`
forward. Requests time out, failures are isolated per server, and server-initiated
requests are answered (`ping` with an empty result, everything else with
`-32601`) so a misbehaving server cannot hang the client.

Tool names are namespaced as `mcp__<server>__<tool>` (lowercase, punctuation
replaced with `_`) to avoid collisions with built-ins and between servers. The
adapter maps protocol failures to a tool-level error result so the model sees
the failure instead of the turn aborting; the permission engine sees the
namespaced name and defaults to `ask`.

**Gap:** remote MCP OAuth discovery, dynamic client registration, and token
refresh are not implemented. Configured headers/static bearer tokens cover
self-hosted and API-key servers; OAuth needs the Phase 4/5 identity flow to be
useful.

## 2026-11-09 — Phase 3: LSP lifecycle and diagnostics

Language servers start lazily on the first request for a file whose extension
matches a configured/default server, and only when the executable is found on
PATH. The manager sends `initialize` (root URI = project workspace), `initialized`,
`didOpen` for the first version, and full-text `didChange` afterwards. Servers
are kept for the process lifetime in a per-project cache, matching how editors
keep them warm; editing `opencode.json` currently requires a server restart.

Diagnostics are push notifications, so after an edit the manager polls its
diagnostic map for up to `diagnosticsTimeoutMs` (default 8s) until a non-empty
set for the current version arrives. `FileDiagnostic` lives in `smutje-tools`
(with a `DiagnosticsProvider` trait), which lets the agent append diagnostics
without depending on the LSP crate; the LSP crate implements the trait and also
ships the `lsp_hover`/`lsp_definition`/`lsp_references` tools. The trade-off is
that edits block on the first diagnostic publish (rust-analyzer can take a
couple of seconds on a cold cache); a future streaming diagnostics feed will
remove that latency for the UI while keeping the tool-result snapshot.

The default server list is conservative and PATH-probed: rust-analyzer,
typescript-language-server, pyright-langserver, gopls, and clangd. Unknown
config entries can add servers; `enabled: false` removes them.

## 2026-11-09 — Phase 3: tooling cache

MCP clients and LSP managers are cached per project in the server's
`ToolingCache`, so connections survive across turns and sessions of the same
project. Turn construction builds a fresh `ToolRegistry` around the cached
clients (`builtin + MCP adapters + LSP tools`), which keeps per-agent tool
filtering and permission prompts intact while avoiding process churn. Cache
invalidation on config change/project deletion is a follow-up.

## 2026-11-09 — Phase 4: jj CLI behind `crates/sync` (instead of jj-lib)

The spec asks for jj-lib pinned to an exact version. In practice the high-level
operations the product needs (working-copy snapshot, rebase, bookmark/push,
operation log) live in the `jj-cli` crate rather than `jj-lib`, whose API is
explicitly unstable and version-coupled. `crates/sync` therefore wraps the `jj`
binary behind the same stable interface and records the tested version
(`TESTED_JJ_VERSION = "0.34.0"`), warning on mismatch rather than failing. The
server remote is a bare Git repository created with `git init --bare`, which jj
can push to/fetch from directly.

This preserves the important boundary (all VCS usage is inside `crates/sync`,
nothing else shells out to jj) but does not use jj-lib. Revisit if jj-lib grows
stable high-level operations or if process spawning becomes undesirable on a
target platform.

## 2026-11-09 — Phase 4: repository layout and checkpoint cadence

Each project has an authoritative bare repo at
`<data_dir>/repos/<project-id>.git` and one jj working copy per executor. The
server executor's copy is `<data_dir>/projects/<id>`, the same directory the
file tools and agent workspace use, so edits need no copying. A jj repository is
initialised lazily per project and the first checkpoint pushes the `main`
bookmark.

A turn fetches and rebases onto `main@origin` before the model runs, then after
the turn snapshots, writes a checkpoint description, moves `main`, pushes, and
creates a fresh empty change with `jj new`. That gives one reviewable change per
agent turn, a durable sync boundary, and an operation-log entry behind
`sync undo`. Live updates during a turn use lightweight `file_diff` events
computed from before/after file contents rather than running jj after every
keystroke; jj remains the durable store.

Conflicts are detected after the rebase (`jj resolve --list`) and reported in
`sync_status` and `sync_checkpoint`. Jj clears a conflict when the working-copy
content becomes a single version, so the resolution flow is: edit the file (with
normal tools/agent), snapshot, verify `conflicts` is empty, checkpoint/push. No
interactive merge tool is invoked; binary conflicts stay reported.

## 2026-11-09 — Phase 5: token and device model

Authentication issues two opaque tokens per login: a short-lived access token
and a longer-lived refresh token. Only the SHA-256 hash is stored
(`auth_tokens.token_hash`); the plaintext exists only in the response. Refresh
rotation revokes the presented refresh token and issues a new pair, recording
`rotated_from`. Access and refresh tokens are bound to a device row; revoking a
device revokes all of its tokens, and `last_seen_at` is touched on every
authenticated request. Lifetimes default to 1h/30d and are configurable.

A deprecated single static bearer token (`SMUTJE_DEV_TOKEN`) is still accepted
and maps to the fixed development user. It is kept because existing CLI/e2e
tooling and local development depend on it; production deployments should unset
it and use the login endpoints. Device tokens are checked first in the
middleware unless the value equals the dev token.

Login state (PKCE verifier, DPoP private key, target provider endpoints, device
info, optional link target) is serialized and encrypted with AES-GCM before
being stored in `auth_states`; states are single-use and expire after 10 minutes.
This keeps the DPoP key and PKCE verifier server-side while allowing a stateless
callback.

## 2026-11-09 — Phase 5: AT Protocol OAuth and DPoP

The AT Protocol flow resolves handles via `https://<handle>/.well-known/atproto-did`
(or a configured resolver template for tests), reads the DID document to find the
`#atproto_pds` service, discovers the authorization server metadata from the PDS
or a configured override, and uses PAR with PKCE S256 and `dpop_jkt`. The
authorization URL embeds `client_id` and `request_uri`. The token exchange sends
an Ed25519 DPoP proof (`typ=dpop+jwt`, JWK in the header, `htm`/`htu`/`jti`/`iat`)
and the callback validates the returned `iss` against the stored authorization
server. Identity comes from `com.atproto.server.getSession` with a second DPoP
proof carrying `ath` = SHA-256(access token).

The client is public (`token_endpoint_auth_method=none`) and its metadata is
served at `/oauth/client-metadata.json`; a real deployment needs a public HTTPS
URL for that document and the redirect URI. The mock authorization server used
by `scripts/auth-e2e.sh` implements the same endpoints so the full flow is
tested without a browser.

**Gap:** DPoP nonce challenges and AT Proto token refresh are not implemented
(the access token is used for `getSession` and then discarded). OAuth client
metadata is static, not dynamically registered.

## 2026-11-09 — Phase 5: OIDC identity and linking semantics

OIDC uses the authorization-code flow with PKCE, state, and nonce. Discovery
provides the endpoints unless the admin config overrides them; GitHub is handled
as an OAuth2 provider with fixed endpoints and an email lookup. Identity claims
come from the `userinfo` endpoint with the access token. **ID-token signatures
are not verified** in this phase — the trust anchor is TLS to the issuer plus
userinfo; adding JWKS validation is a follow-up.

Identities are unique per `(provider, subject)`. Login finds the identity or
creates a user with it. An explicit link request carries the target user id in
the encrypted login state: if the identity is new it is linked; if it belongs to
another account, the accounts are merged only when the source has exactly one
identity and no projects (the empty account is deleted). Otherwise the link is
rejected with 409 so data is never silently merged. Allowlists (AT DID/handle
domain, OIDC email/domain) are checked before any account is created or linked.

## 2026-11-10 — Phase 6: client architecture

The client is one eframe/egui binary compiled natively and to wasm32. A small
reducer owns all session state and applies protocol events; UI code only reads
that state and dispatches actions, which keeps streaming, permission, diff, and
usage behaviour unit-testable without a window. HTTP goes through `reqwest`
(native rustls, browser fetch) wrapped in `poll-promise`, and live events use
`ewebsock` on both targets. The UI never blocks on I/O; promises are polled from
the eframe update loop.

The client is controller-only in this phase. The spec also asks the desktop
build to embed the executor runtime; that is deferred because the executor
lifecycle (sandbox, LSP/MCP, jj sync, handoff) is still server-hosted. The status
bar makes the role explicit (`CTRL-ONLY`, `NO EXECUTOR`/`SERVER EXEC`).

## 2026-11-10 — Phase 6: web login, hosting, and CORS

The browser client is served by the Rust server from `SMUTJE_WEB_DIR` with SPA
fallback, so the web app and API share an origin. A separately hosted dev build
can use `SMUTJE_CORS_ORIGINS` (comma-separated, `*` allowed for local dev).

Provider login normally ends at the server callback, which returns JSON. For
the browser, the client passes `app_redirect`; the server allows only prefixes
listed in `SMUTJE_ALLOWED_REDIRECTS` or under `SMUTJE_PUBLIC_URL` (plus
localhost), stores the completed session behind a single-use encrypted code, and
redirects with `?login_code=...`. `POST /api/v1/auth/exchange` redeems it. This
avoids putting tokens in the URL or requiring a custom scheme. Native clients
open the system browser and accept a pasted token in this phase; a loopback
redirect listener is a follow-up.

Static hosting uses `ServeDir` with `ServeFile(index.html)` as the fallback, so
unknown non-API paths return the SPA. Project import accepts a Git URL when
project sync is enabled: the server clones with jj, seeds the authoritative bare
remote with the imported bookmark *before* repointing `origin` (fetching an
empty remote first would drop the only reference to the cloned history), then
checkpoints normally.

## 2026-11-10 — Phase 6: rendering and highlighting

The file viewer uses a small deterministic highlighter (keywords, strings,
numbers, comments) instead of syntect/tree-sitter. Syntect's native regex path
adds a large dependency and binary-size and wasm risk, and the spec's advanced
shaping decision (cosmic-text vs parley) is still open. The UI is monospace-first
by design, so this keeps the wasm artifact reliable; richer highlighting can be
swapped behind the viewer without touching state or networking.

Ligature/CJK/RTL shaping, Nerd Font fallback bundles, and the shaping-engine
evaluation remain open items from "Look and Feel".

## 2026-11-10 — Phase 6: branding and the Artboard theme

The chef artboard lives in `assets/branding` as SVG plus rendered PNGs (full
artboard, 320 px circular emblem, 128 px icon, 64 px favicon). The README uses
the full artboard; the client embeds only the emblem PNG at compile time
(`egui::include_image!`) so native and wasm builds need no runtime asset paths.
The web shell copies the favicon and emblem into the trunk output and uses them
for the tab icon and the pre-wasm boot screen.

The palette is navy `#14213d`, cream `#f4f1ea`, rust `#b7410e`, and a muted
blue-grey for hairlines. `Artboard` is a third theme choice (alongside Dark,
Light, and System) with cream backgrounds, white surfaces, navy text, and rust
accents; secondary text is darkened so it stays readable. Diff/error/selection
colours keep non-colour signals (+/− glyphs, labels) and Dark/Light are
unchanged. The emblem is sized square with linear filtering to avoid distortion.

## 2026-11-10 — Phase 7: editor core and highlighting

`crates/editor` is UI-agnostic and wasm-safe: ropey buffers with change
reporting and undo/redo, selection/multi-cursor sets, diffy-based hunks,
fuzzy matching, a keymap plus a small Vim normal/insert implementation, and a
tab store. Syntax highlighting uses a deterministic token classifier by default
(works on wasm) and a tree-sitter Rust highlighter behind the native
`tree-sitter` feature. The tree-sitter runtime is pinned to 0.25 because
`tree-sitter-rust` 0.24 emits ABI 15, which the 0.24 runtime rejects; the
grammar crate has no runtime dependency of its own.

The client keeps a `String` mirror for the egui text widget and applies a
minimal replacement to the rope buffer when the mirror changes. egui's undo is
suppressed in favour of `Buffer` undo/redo; multiple disjoint edits in one frame
collapse into one replacement, and visual-line alignment for wrapped lines is
best-effort. This trade-off avoids writing a custom text-edit widget in this
phase; the buffer remains the source of truth for save, dirty state, hunks, and
external reloads.

## 2026-11-10 — Phase 7: terminal architecture

Server-side terminals are PTYs spawned through the sandbox abstraction:
`Sandbox::interactive_command()` returns the argv (local `sh`, or
`podman/docker exec -i -t -w <workspace> <container> sh`), and
`crates/terminal` wraps it with `portable-pty`. The executor keeps a per-project
registry with a 1 MiB drop-oldest raw output buffer (absolute byte offsets) and
a broadcast channel; a controller WebSocket receives terminal info, optional
scrollback replay, live base64 output, and exit frames, and sends base64 input,
resize, and close. Terminal sockets do not repeat the generic event-stream
hello; they are a separate, session-oriented protocol.

`crates/terminal` also exposes a wasm-safe vt100 screen used by both the server
and the browser client. The client reconnects with `after=0` and rebuilds the
screen from replay, and renders only the viewport in this phase (scrollback
scrolling, bold weights, and perfect wide-glyph alignment are follow-ups).

## 2026-11-10 — Phase 7: LSP endpoints and editor semantics

The editor talks to language servers only through the executor's
`/api/v1/projects/{id}/lsp/*` endpoints. Protocol positions are 0-based (LSP
convention); the existing `LspManager` hover/definition/references API is
1-based, so the server converts explicitly. Diagnostics are converted from the
tool-oriented 1-based `FileDiagnostic` into editor ranges. Completion, rename,
and formatting return capability-aware empty results when a server does not
advertise them.

Agent edits arrive as `file_diff` events. Open buffers are never overwritten
silently: a stale banner offers Reload or Keep mine, and the Diff tab computes
hunks between the buffer and disk so each hunk can be accepted into the buffer
or left alone. Rejecting a hunk keeps it visible; it does not rewrite the file.

## 2026-11-10 — Data directory defaults and read-only launch environments

The server originally defaulted `SMUTJE_DATA_DIR` to `./data`, which fails when
the binary is launched from a read-only working directory (observed with an
external launcher) or when a container-oriented `.env` sets `/data` on macOS.
The default is now the platform data directory
(`dirs::data_local_dir()/smutje`, falling back to a temp directory), and an
empty `SMUTJE_DATA_DIR` is treated as unset. Initialisation errors now name the
directory and tell the operator to set `SMUTJE_DATA_DIR` to a writable path.
Compose still passes `/data` explicitly and mounts a volume there.

## 2026-11-10 — UX follow-ups: Artboard Dark, Enter to send, optional keys

`Artboard Dark` is a fifth theme choice using the brand palette inverted:
deep navy background, lighter navy surfaces, cream text, a brightened rust
accent, and separate add/delete/warning colours that keep the +/− glyphs and
labels. It uses egui's dark preference while Dark/Light/Artboard/System are
unchanged.

The session composer sends on plain Enter; Shift+Enter inserts a newline and
Ctrl/Cmd+Enter remains a send shortcut. The newline egui inserts for Enter is
trimmed before sending, and Enter is left to egui while an IME composition is
active.

Provider credentials now allow a missing API key: the credential row's secret is
nullable (migration 0004), `PUT /providers/{id}/credentials` accepts an empty
key, and an explicit base URL with no key registers a no-auth OpenAI-compatible
provider (Ollama-style). The client sends `api_key: null`, explains that keys are
optional for local/no-auth providers, and keeps the existing delete flow for
removing a credential.

## 2026-11-11 — Application icon from the Smutje avatar

The desktop client shipped with no window icon at all, and the web shell's tab
icon was the circular emblem. The application icon is now one mark everywhere:
`assets/branding/smutje-app-icon.svg`, the avatar cropped to a bust on a navy
rounded-square tile.

Decisions behind it:

- The tile is a plain rounded rectangle at a 22.37% corner radius rather than a
  sampled superellipse. The difference is invisible below 256 px, and a
  rounded-rect keeps the SVG hand-editable, which the brand source should stay.
- The `>_` on the hat band is drawn as two stroked paths instead of a `<text>`
  element, so renderers need no JetBrains Mono. The artboard SVG still uses
  text; it is only ever rendered where that font is available.
- The shoulders are wider than the artboard's and tucked under the chin so they
  reach the tile edges at the crop line. The artboard's collar is cropped by a
  circle; in a square it left navy wedges in the bottom corners.
- A hairline inner rim in a lighter navy keeps the tile's silhouette readable
  on a dark dock or wallpaper, where the navy ground would otherwise dissolve.
- `docs/ui-design.md` §5.2 lists three icon sketches with "porthole prompt" as
  the favourite. The avatar bust was chosen instead because the avatar is the
  mark people already associate with Smutje; §5.2's shape rule (dark rounded
  square, ≈22% radius) still holds.

Renditions are generated by `scripts/branding.sh` (librsvg + ImageMagick +
`iconutil`) and committed, so builds and CI need none of those tools. The
desktop binary embeds the 256 px PNG and sets it with `ViewportBuilder::with_icon`.
winit ignores that on macOS, so `scripts/bundle-macos.sh` assembles
`Smutje.app` with `smutje.icns`; running the bare binary from a terminal still
shows the generic icon, which is expected rather than a bug.

## 2026-11-11 — Design tokens: Galley Night and Galley Day

`docs/ui-design.md` (added to the repository as the UI contract) fixes the
palette, so `bins/client/src/theme.rs` was rebuilt around its token names:
every field of `Colors` is one token from §2.1/§2.4 with `.` replaced by `_`.
Call sites were renamed mechanically (`surface` → `bg_panel`, `muted` →
`text_muted`, `add`/`del` → `success_fg`/`danger_fg`, and so on) so a token in
the document maps to exactly one field.

The five theme choices collapse to three. `Artboard` and `Artboard Dark` were a
draft of the same two palettes the design document specifies, so they are now
`Light` ("Galley Day") and `Dark` ("Galley Night"); `ThemeChoice` carries serde
aliases for the old names so settings written by earlier builds still load. Dark
is the default.

§2.4 fixes the light theme's grounds, ink, and accent and asks for diff and
status colours above 4.5:1 on white; the remaining light tokens were derived
here. `text_tokens_meet_contrast_floor` checks every text token against the
ground it is used on, in both themes, so a future accent swatch cannot quietly
break one. Two values moved during that check: light `text_faint` darkened to
`#5f6778` (it failed on the cream app ground), and presence slot 3 darkened to
`#99601f` (white initials failed on it).

Syntax highlighting is now its own palette (`Syntax`) rather than being derived
from UI tokens; reusing the UI accent for keywords put the agent's colour on
ordinary code. Avatar ink is picked from the fill's luma, not from the theme,
because presence colours are the same in both themes — except the agent badge,
which takes `accent_on`.

## 2026-11-11 — The component library and its gallery

`bins/client/src/ui/` holds the widget set from `docs/ui-design.md` §3, one
module per component as §7 asks. Each is a data struct with a `show` method
taking the resolved palette; none of them read application state, so the same
component serves the session view, the agent chat, the editor, and the phone
layouts. Pure logic (label and colour selection, counting, truncation) sits in
`#[must_use]` helpers beside each component and is unit tested without a render
pass.

`ui::Gallery` draws every component from fixtures and is opened from the
command palette ("Component gallery"). It is a dialog rather than a route: it
is a design tool, not part of a workflow. It also exercises every builder
variant, which is what keeps `clippy -D warnings` honest about the library
having no dead ends.

Existing screens were moved onto the new tokens where the mapping was exact
(chrome sizes, the editor gutter and syntax colours, the hunk Accept/Reject
buttons, the expanded credential form). Re-laying out the screens to match §4
is the next step and has not been done.

## 2026-11-11 — The shell chrome becomes components

`TopBar`, `StatusBar`, and `Sidebar` (`docs/ui-design.md` §3) now exist in
`bins/client/src/ui/` and the shell draws itself through them instead of
hand-rolling each bar. The components take borrowed data and return an action
enum, so they keep the "no application state" rule the rest of the library
follows; the shell gathers the strings first (`StatusFacts`) because the
components borrow `&str`.

Changes the design forced, and why:

- **The project picker is gone.** §9.1's bar carries a breadcrumb, not a
  combo box, and projects are chosen in the sidebar. Clicking any crumb before
  the session opens the sidebar, which is where that choice now lives. On
  narrow layouts the sidebar is the Sessions tab, so nothing becomes
  unreachable.
- **The session status chip left the top bar.** The sidebar row's second line
  and the status bar both carry session state; a third copy in the bar was
  noise.
- **Panel toggles stayed.** §3 does not list them, but LEFT/RIGHT/TERM/REFRESH/
  SET are real controls with nowhere else to go, so `TopBar` takes a
  `buttons` list and the shell passes them. §4.3's bar carries view-specific
  controls too ("Following Ana", "Back to chat"), so this fits the pattern.
- **A "+" sits beside the PROJECTS label.** §3's sidebar only pins
  "+ New session"; creating a project still has to be possible.
- **The connection state kept four values.** The old `connection_style` had
  online/checking/offline/not-connected and the design's bar has none of them;
  collapsing to a boolean would have lost "checking" and "not connected", so it
  became a `StatusTone` mapping and moved into the status bar's left group.
- **The executor pill does not open a switcher yet.** The switcher is §4.4 and
  needs Phase 9; clicking it explains that rather than doing nothing.

Presence is the viewer plus the agent. The server does not report session
membership, so a real presence stack waits for sharing/multiplayer; the
component already takes a list, so only the data source is missing.

The dashed "+ New session" outline is painted as four dashed lines around the
button's rect: egui frames have no dashed stroke, and a dashed rounded rect is
not worth a custom shape at this size.

## 2026-11-11 — Phase 9: executor registry, handoff, and secrets

Built out of spec order at the user's request: Phase 8 (the debugger) is still
a stub. Nothing in Phase 9 depends on it.

**Registration is in-memory, assignment is in the database.** An executor is
live only while it is connected, so a server restart correctly forgets every
device and runs sessions itself. What must survive a restart — the device row,
its last-seen time, and `sessions.executor_device_id` — was already persisted,
so Phase 9 needed no migration. The registry holds capabilities, reported
runtime facts, load, and the sessions each executor claims.

**Liveness is a heartbeat, not a socket.** `POST /executors/heartbeat` returns
the sessions the server believes the executor owns, so an executor that missed
an assignment converges on the server's view without a separate channel.
`SMUTJE_EXECUTOR_TIMEOUT` (default 45s) decides when a silent executor is
retired; the reaper runs at half that interval.

**Executors authenticate as devices.** A token bound to a device is what proves
an executor may claim work, so there is no separate executor credential. The
development bearer token has no device and therefore cannot register one — a
real constraint, and the reason the integration tests drive the registry
directly for the device-bound paths.

**Fallback is configurable.** `SMUTJE_EXECUTOR_FALLBACK` (default on) moves a
vanished executor's sessions back to the server and emits a warning saying the
working copy came from the last checkpoint. Disabled, the session stays pinned
to its device and waits, which is what an operator pinning work to one machine
expects. Both paths are tested.

**Handoff progress is persisted, not just broadcast.** Each step is appended to
the event log, so a controller that reconnects mid-handoff replays the steps it
missed instead of seeing a frozen list. A move that cannot push the working
copy fails loudly and leaves the session where it was rather than stranding it
half-moved.

**Secrets.** `GET /executors/secrets` returns provider credentials to a
registered executor's device token only, and `ProviderSecret` has a hand-written
`Debug` that redacts the key so a stray `{:?}` cannot leak it. A controller
asking for secrets is refused.

**Not built yet: the remote executor itself.** The server now tracks, assigns,
and reclaims executors, and `turn.rs` declines to run a session assigned to a
live device. Nothing claims that work on the other side: the desktop client is
still controller-only. Until it embeds the agent loop, moving a session to a
device parks it. The spec's acceptance check — start on the server, move to the
desktop mid-session, watch it continue — therefore does not pass yet.

## 2026-11-11 — Phase 9: the desktop executor

The second half of Phase 9: a desktop client that registers, heartbeats, and
runs the sessions the server assigns it.

**The loop talks to the same database, through HTTP.** `HttpAgentStore`
implements the agent crate's `AgentStore` over a new executor ingest API
(append message, update message, append event, set status), so everything a
remote turn writes lands in the one event log and controllers see it exactly as
they see a local turn. No second code path for rendering, replay, or history.

**The claim check is the authorisation boundary.** Every ingest route requires
a device-bound token, a live registration, *and* that the session is assigned
to that device. A reassigned or retired executor therefore stops being able to
write the moment the server changes its mind, which is what makes "exactly one
active executor" safe rather than merely conventional.

**Permission prompts stay on the server.** `HttpPermissionBroker` posts to a
blocking endpoint that delegates to the existing `ServerPermissionBroker`, so
the prompt is broadcast once, the first answer still wins, and a remote tool
call waits exactly like a local one. A prompt that cannot reach a controller
denies rather than defaulting to yes.

**Secrets are fetched per turn and never stored.** The provider registry is
built from `GET /executors/secrets` into memory and dropped with the turn.

**Heartbeat cadence is a third of the server's timeout**, so one lost request
never retires a working executor; a unit test pins that relationship.

**Assignment is pull-only.** The heartbeat response is the complete list of
sessions this device owns: new ones start a turn, removed ones are forgotten.
The executor never assigns itself work, so there is no split-brain to resolve.

**The role is native-only.** `smutje-agent`, `tools`, `sandbox`, `providers`
and `config` are `cfg(not(target_arch = "wasm32"))` dependencies of the client,
and the executor modules with them. The browser build keeps compiling and the
settings page says plainly that a browser cannot be an executor.

**Known limitation: the executor uses a local workspace path.** It resolves the
project directory the same way the server does (`SMUTJE_DATA_DIR`, else the
platform data dir), so a server and an executor on one machine share the
working copy and the handoff is real. A *different* machine has no way to fetch
the code: Phase 4 put the jj remote in a bare repo on the server's filesystem
and nothing serves it over HTTP. Cross-machine execution needs git-over-HTTP
(or an equivalent), which is not built. The spec's acceptance check — phone →
desktop across machines — is therefore still not met, while same-machine
handoff is.

## 2026-11-11 — What the handoff e2e caught that the unit tests did not

`scripts/handoff-e2e.sh` drives a real executor over HTTP against a live
server. Its first full run found a bug no in-process test had: **the five
executor ingest routes were never registered in the router.** An earlier edit
to `app.rs` had matched text that `cargo fmt` subsequently reformatted, so the
replacement silently did nothing, and the handlers sat there unreachable.

Worse, the integration test written to cover those routes
(`ingest_is_refused_without_a_device_token`) passed throughout. Removing a
route from the router by hand does not make that test fail, even when it
asserts on the handler's own error text — so in the test harness an unmatched
path does not produce the 404 a live server returns. The test is kept and now
asserts on the handler's wording rather than only a status, but **the e2e is
the guard that actually proves these routes are wired**, and a route added
without an e2e step covering it is effectively untested.

Two smaller bugs the same run found: sessions are created at `POST
/api/v1/sessions` with `project_id` in the body, not under the project path;
and a shell heredoc plus a here-string both claim stdin, so the here-string won
and Python tried to execute the JSON. The script's `json` helper now prints the
offending body instead of a decoder traceback, which is what made the remaining
failures obvious in one run each.

## 2026-11-11 — Git over HTTP closes the cross-machine gap

Phase 4 put each project's authoritative repository in a bare repo on the
server's filesystem, so only an executor sharing that machine could reach it.
`bins/server/src/routes/git.rs` now serves it over the same authenticated API
as everything else: `info/refs`, `git-upload-pack`, `git-receive-pack`.

**The protocol is delegated to Git.** The handlers run `git upload-pack` and
`git receive-pack` in `--stateless-rpc` mode and stream bytes; nothing here
parses a pack. The only wire format we write is the pkt-line service header
that `--advertise-refs` omits. A request names its service through a query
parameter, and anything that is not one of the two known services is refused
before it can reach an argument list.

**Git clients authenticate with HTTP Basic**, because they cannot send a
bearer token. The access token is the password and the username is ignored.
The 401 for a `/git/` path carries a `WWW-Authenticate` challenge so a client
consults its credential helper instead of failing outright; other endpoints
keep the plain 401.

**The token never reaches disk.** `SyncConfig::http_auth_header` is passed to
Git through `GIT_CONFIG_COUNT` / `GIT_CONFIG_KEY_0` / `GIT_CONFIG_VALUE_0`,
which sets `http.extraHeader` for that process only — jj runs `git` as a
subprocess for remote work, so the header applies to clone, fetch, and push
alike. Putting credentials in the remote URL would have been simpler and would
have written the token into the repository config of every clone. The e2e
asserts the token is absent from the clone's config.

**The executor clones instead of assuming a path.** Its workspace moved to
`<data dir>/executor/<project>` so it can no longer accidentally share the
server's working copy, which was hiding the gap. First use clones from
`<server>/api/v1/projects/<id>/git`; later turns fetch and rebase.

Verified in `scripts/handoff-e2e.sh`: a real `git clone` of a live project
over the API returns the repository, an unauthenticated request gets 401, and
a bogus service name gets 400. The script now runs with `SMUTJE_SYNC=1` so a
bare remote exists to serve.

## 2026-11-16 — Heartbeats assign work, not ownership

A heartbeat response used to carry every session assigned to the device.
Because the client's `claim_assignments` starts a turn for every assigned
session it is not already running, a finished turn looked like new work on the
very next beat: the agent loop re-answered the latest user message, appended
another assistant message, and did it again. The cross-machine run showed five
duplicate answers in six seconds before its "one call per message" assertion
failed.

`list_sessions_for_executor` stays what the reaper needs — ownership, in every
state. A second query, `list_sessions_awaiting_turn`, filters to sessions whose
newest message is from the user and is what `assignments()` now returns. A new
user message re-arms an answered session, which is exactly the semantics an
executor needs.

The alternative — having the client remember which sessions it has already
served — puts the truth in the wrong place: a controller that reconnects, or a
second executor taking over, would not know. The latest-message rule is visible
in one query and survives both.

Known limitation: a turn that fails leaves the user message last, so the next
heartbeat retries it with no backoff. Accepted for now; a failure counter
belongs with the retry policy, not with assignment.

## 2026-11-16 — A headless executor and a mock model make Phase 9 testable

The last Phase 9 item needed a desktop client acting as an executor on another
machine. Two things stood in the way of running it in CI: the client only
started its executor role from the settings screen, and an executor builds its
provider registry from stored credentials, so the server's scripted mock
provider is invisible to it.

`smutje-client --executor` runs the same `ExecutorHandle` without a window.
Configuration is environment only (`SMUTJE_SERVER`, `SMUTJE_TOKEN`,
`SMUTJE_EXECUTOR_MAX_SESSIONS`, `SMUTJE_DATA_DIR`) so a token never appears in
a process listing. This is a durable capability, not a test shim: a machine
without a display can now serve sessions.

`bins/mock-llm` is an OpenAI-compatible endpoint that streams one reply and
counts its calls. It is a test fixture, but it lives as a binary because the
executor is a separate process and cannot share the in-process `MockProvider`;
the existing `mock-auth` and `mock-mcp` binaries set the same precedent. The
`{call}` placeholder in its reply lets a test tell the server's answer from the
executor's.

`scripts/cross-machine-e2e.sh` wires both together. The "other machine" is a
second process with its own data directory on the same host — the network path
is real (Git smart HTTP), the filesystem is not shared, but a genuinely
separate host is still unexercised and is recorded as a gap.

Two smaller traps surfaced while wiring it:

- jj needs `user.name`/`user.email` before it will create or push a change.
  The script writes a `JJ_CONFIG` file and exports it, as `sync-e2e.sh` already
  does; without it, project sync setup fails and the checkpoint push is
  rejected with "no author and/or committer set".
- `CARGO=mbx scripts/...` exported `CARGO` to every child, and mbx resolves its
  own cargo from `$CARGO` — so mbx invoked itself and failed with
  "metadata probing failed". Both handoff and cross-machine scripts now keep
  the wrapper in a private `cargo_cmd` variable and `unset CARGO`.

## 2026-11-16 — GSD plans current work; the spec stays the product contract

Three documents could each claim to say what to build next: `docs/spec.md`
(product contract, phases 1–10), `docs/progress.md` (the record of phases 1–9,
all shipped) and now `.planning/ROADMAP.md` (GSD's plan for the UI-contract
milestone). The user chose one driver: the GSD roadmap governs current work,
the spec remains the contract for what the product is, and `progress.md` is
history.

`AGENTS.md` is amended accordingly. Its first rule no longer says "work phase
by phase from spec.md" — that instruction produced the shipped phases and
would now conflict with the roadmap. GSD's phase numbers are milestone-scoped
and start at 1, so a bare "Phase 1" is ambiguous: the roadmap says "Phase 1"
and the history says "spec phase 1". The roadmap states this explicitly.

The `.planning/` tree is committed (codebase map, research, PROJECT.md,
REQUIREMENTS.md, ROADMAP.md, STATE.md) because `commit_docs` is on and the
planning is worth reviewing in history alongside the code.

## 2026-11-16 — §2.2's shaping requirement is met by egui, not by a new library

`docs/ui-design.md` §2.2 asked for "ligatures and complex shaping" to be
provided by a text-shaping library integrated with egui. That sentence is
corrected rather than implemented: epaint 0.37 already shapes through
`harfrust`, so ligatures, kerning and complex-script shaping arrive with the
framework, and no shaping crate is added. A parallel pipeline would have cost
more than it bought — `cosmic-text` and `parley` each replace `Galley`, and
with it AccessKit's text nodes and epaint's `char_index ↔ x` mapping that the
editor's caret and the frame tests depend on.

The design document now states what the code does. This is a correction of an
obsolete requirement, not a new decision about how text is rendered.

## 2026-12-01 — Two ways to get the fixed client to the Pi (Pi-build + buildx)

The app repo ships only the server image (`deploy/Containerfile` is server-only);
there was no aarch64 path in the client CI. The user confirmed the client runs
on the **Pi via SSH (`uconsole`)**, not `piai`, and asked for **both** delivery
routes. Two was decided; both are prepared.

## 2026-12-01 — The glow fallback's unterminated-string root cause

The `--glow` / `SMUTJE_USE_GLOW=1` native glow fallback (wgpu-over-EGL default,
glow-on-GGLx second launch path) was wired into `bins/client/src/main.rs`. On
launch it compiled with a cascade of 14 lexer errors (`prefix glow`, `prefix
executor`, `unknown start of token: \`, `binary float literal`, `E0765 unterminated
double quote string`, …), yet the committed baseline and the glow edits' bytes
rendered clean. The cause was **one dropped byte**, not a bad string: the glow
edit's `#[cfg(not(target_arch = "wasm32"))]` attribute at line 162 lost its
closing quote byte `0x34` after `wasm32`, so `#[cfg(not(target_arch = "wasm32))]]`
became `#[cfg(not(target_arch = "wasm32))` — an unterminated string literal.

In the Rust lexer a `//` inside an open string eats the closing quote and the
newline, and here the missing quote left `"wasm32` open straight through the
glow helper. Its closing quote landed on line 168's `argument == "--glow"` quote,
so rustc read `--glow` as a prefixed literal (`prefix glow`); every later quoted
token (`--executor`, `smutje-panic`, the CSS `--glow`, `#0b0e10`, `1.5`, the
test's `Some("1")`) was read as string content or a re-opened string, which is
the whole cascade and the `E0765` at the file's end. The `--glow` line 168 was a
red herring — byte-clean in isolation — because the fault opened upstream.

**How it was found:** line-oriented scanners missed it (they do not track the
`//`-inside-string trap, line-continuations, or raw-string hashes, and a
cross-line CSS string fooled them). A true char-by-char state machine that models
the `//` trap and tracks the string *currently open at EOF* pinned the open
string to the line-10 attribute and, by comparing committed vs. current, showed
the differential: every other `#[cfg(...)]` attribute had two quotes, only the
glow one had one. A byte dump confirmed offset 31 was `)` (`0x41`) where the
closing `"` (`0x34`) should have been.

**How it was fixed:** the `edit` tool canonicalizes typographic variants and
re-rendered the one-quote form as two quotes, so its `oldString`/`newString`
pair kept collapsing to "identical". The fix was a direct byte replacement with
Python (`open(...).read()` → mutate the line → `write`), which writes exact
bytes with no normalization: line 162 went from 34 bytes / one quote to 35 bytes /
two quotes. The whole workspace then compiled.

**Gate:** `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings`,
`mbx test --workspace`, and the wasm32 check all pass. The client wasm builds
through `trunk build --release` (target `wasm32-unknown-unknown`); the `bins/server`
`build.rs` freshness gate — embeds `bins/client/dist` and panics when a bundle
input is newer than `dist/index.html` — requires a `trunk build` after any client
edit to un-stale the bundle, which is the designed refresh loop. Protocol is
`smutje-protocol` (the crate is `crates/protocol`), wasm-safe, and its check passes.

The glow fallback is native-only (`#[cfg(not(target_arch = "wasm32"))]`), so the
browser build still compiles and the settings page keeps its "a browser cannot be
an executor" line. Launch the `uconsole` aarch64 binary normally (wgpu-EGL); invoke
`--glow` or `SMUTJE_USE_GLOW=1` only if the compositor denies EGL.

**The decisive host facts (verified over SSH on `uconsole`):** it is a Raspberry
Pi CM5 Lite running **X11 (`Xorg :1`), not Wayland** — so the wlEGL logic is
X11/EGL, and `GL`-only still removes the Vulkan contention. Xorg holds
`renderD128` as master with kitty as an EGL/GL helper (no competing executor).
The `aarch64-unknown-linux-gnu` target is **installed** and the `target/` dir is
a **71G warm cache** with **336G disk** — the Pi-build is fast and incremental,
and there is no Xcode SDK-license gate on Linux (unlike the macOS host, where
`cc-rs` exit-69 blocks the native test/release).

**Route A — Pi-build (native glibc to match the Pi):** `mbx build -p smutje-client
--release --target aarch64-unknown-linux-gnu` on `uconsole`. `mbx` is installed
there; the target is already added; the warm cache makes it quick. This builds
the `GL`-only client (Fix 1 clamp + Fix 2 EGL selector + Fix 3 backend
exclusion, all on `origin/main`) directly on the Pi, so no Xcode gate.

**Route B — off-host buildx (`deploy/Containerfile.client`):** mirrors the server
image. `rust:1.95-slim-trixie` builder with `build-essential perl` (+ a
`gcc-aarch64-linux-gnu` safety net so glibc arm64 cross-links work on an x86
qemu host), `rustup target add` for `aarch64-unknown-linux-gnu` and `wasm32`,
trunk builds the web bundle (`bins/client/dist`) for the server's `build.rs` +
the web path, then `cargo build --release --locked -p smutje-client --target
aarch64-unknown-linux-gnu`. A trixie-slim runtime stage installs the display
stack (Mesa `libegl1/libgl1/libgles2`, Wayland/X11 `libxkbcommon0`, fonts) and
ships the native binary + web bundle, run as the fixed `10001` uid. `docker
buildx build --platform linux/arm64 -f deploy/Containerfile.client .` is the
command.

**Why not just one route:** the Pi-build is the faithful glibc binary with no
gate, but it depends on the Pi's time and disk; the buildx Containerfile lets
the Mac/CI build without touching the Pi. Both are prepared; the user chose both.
The container's entrypoint runs the client *on a display host* (it is not
served), so the container only *produces* the binaries — the Pi runs them.

**Carried forward:** the exact client CLI arg/schema for the connection target
(`SMUTJE_SERVER_URL`) is unverified in code; the container passes it as an arg at
launch. And the Pi's `libEGL`/`libGL` soname was not confirmed by `ldconfig`
(grep only matched xkbcommon/wayland) — verify the Mesa GL/EGL runtime libs are
installed before launch.

## 2026-12-01 — The client routes through composited EGL (wlEGL), excluding exclusive Vulkan

The Raspberry Pi client's second failure after the device-limit clamp was
`Wgpu(RequestDeviceError(..., Core(Device(Lost))))`, not a `LimitsExceeded`. A
`Device(Lost)` means the GPU device was lost — on Linux that is the render
node being taken away by the "master" holding it. On the Pi the wlroots
compositor (`labwc`, PID 863) holds `/dev/dri/renderD128` as master; a second
standalone wgpu device request (Vulkan *or* EGL) is evicted. We confirmed on the
host with `fuser` that only the compositor held the render node — no competing
`--executor` pod, no game, no browser.

**The decisive fact:** `egui_wgpu::WgpuSetupCreateNew`'s default instance has
`backends: PRIMARY | GL`, where `PRIMARY` is Vulkan. wgpu enumerates adapters
across every enabled backend, and a Vulkan probe talks to `/dev/dri` directly —
no display handle is used on Vulkan — so it is the *instance* probing Vulkan
first that triggers the eviction. Our earlier `native_adapter_selector` (prefer
EGL) picked the EGL adapter, but the instance still probed Vulkan first. The
`wgpu` docs confirm the composited path rule: on GLES the `InstanceDescriptor`
`display` handle is *required*, and it must be identical on the instance and the
surface; on Vulkan it is "unused". eframe injects the event loop's `OwnedDisplay
Handle` into the setup's `display_handle` field whenever it is `None`, and the
`egui_wgpu::Painter` creates its surface from the same window handle — so the
wlEGL path is internally consistent once Vulkan is gone.

**The fix:** force the instance onto `Backends::GL | Backends::GLES`
(OpenGL ES via EGL on Wayland, desktop OpenGL via GLx on X11 as a fallback,
*no* `PRIMARY`/Vulkan). This makes the instance enumerate only EGL, which
presents through the injected display handle, so there is one uncontended
device. The display handle is deliberately left `None` so eframe injects it (we
verified the trait is auto-implemented for `OwnedDisplayHandle`, and that
`WgpuConfiguration::default()` leaves it empty). The device-limit clamp and the
EGL selector are retained. The renderer is named `eframe::Renderer::Wgpu`
explicitly.

**Why not a `create_new` closure:** the `CreateNew` struct's `instance_descriptor`
is a plain `wgpu::InstanceDescriptor` (a `backends` field, not a closure), and
`display_handle` is injected at creation time — so mutating the `backends` field
is the single, controllable knob. A closure would have been a second,
harder-to-test path.

**Verified:** clippy clean, the `wasm32-unknown-unknown` web build unaffected
(the real CI gate — the native test binary and release build are gated on this
macOS host by the Xcode SDK license (`cc-rs` exit-69), which only started after
the first run; the earlier `make gate` passed because the target cache was warm).
The unverified step left for the next run is `mbx test --workspace` on native.

**Known limitation (carried forward):** how the user rebuilds the aarch64 Pi
client today — the app repo ships only the server image, and there is no
aarch64 path in the client CI (`deploy/Containerfile` is server-only). Two
options remain: build off-host via `docker buildx --platform linux/arm64`
(mirroring the server image — needs a client containerfile), or build on the Pi
itself with `mbx build -p smutje-client --release --target aarch64-unknown-linux-gnu`
(the Xcode gate is absent on Linux).

## 2026-11-16 — No Nerd Font and no CJK face; four NL faces carry every weight

The client bundles exactly four static JetBrains Mono NL faces — Regular (400),
Medium (500), Bold (700) and Italic — compiled in with `include_bytes!` beside
their `OFL.txt`. There is **no Nerd Font symbols face and no CJK face**: D-09
and FOUND-04 forbid both, and the glyph probe (recorded below) is what decides
whether the browser's own rasterizer leaves a real gap.

egui 0.37's `FontId` has no weight field, so each weight is a named
`FontFamily::Name` of its own. Only Regular leads `Proportional` and `Monospace`
— all four faces cover the same 1363 codepoints, so prepending a second one
would leave the chain stuck on the head — with egui's own `Hack` kept directly
behind it because `↻` and several box-drawing glyphs live there and in no NL
face. Every named family then repeats the *complete* proportional tail
(`Ubuntu-Light`, `egui-icons`, then the platform provider on native or the
browser's rasterizer on web), because a `FontFamily::Name` chain does not
inherit from `Proportional`. Italic is its own family with one entry point,
`TypeScale::italic`, so reasoning text uses a real italic face rather than the
tessellator shear `RichText::italics()` produces.

Subsetting the four faces stays a recorded optimisation with its own recipe; it
is not part of this decision. What the four faces cost the wasm build is the
next entry.

## 2026-11-16 — The accent is user-configurable this milestone

The accent question was deferred to this phase and is settled here: it is
runtime-configurable, not fixed. `Colors::with_accent(swatch, is_dark)` takes
one of three named swatches (Rust, Ember, Clay) and returns a whole `Colors`
with exactly four fields replaced — `accent`, `accent_tint`, `accent_tint_text`
and `accent_on` — and every other field byte-identical. `Persisted::accent`
stores the choice, with a lenient deserializer so an unknown or absent value
degrades to Rust instead of costing the token; the gallery paints a swatch row
so the API is exercised before Phase 6 builds the settings control, and
SETTINGS-06 ("theme, accent and body size") therefore stands unamended.

No algorithmic darkening: each swatch carries an explicit hex per theme,
documented as a table in `docs/ui-design.md` §2.1 and measured by the contrast
loop across three swatches × two themes × four text grounds. Three design values
could not clear 4.5:1 and were replaced, not shipped: dark Clay `#D96A38`
replaces `#C9562A`, light Ember `#A84418` replaces `#F08A4B`, and light Clay
`#9C4418` replaces `#C9562A`. The tightest measured ratio in the shipped table
is 4.52 (dark Clay on `bg.raised`), so every value is above the floor rather
than at it. `accent_on` is derived by rule — whichever of the theme's `bg.app`
and white clears 4.5:1 on that accent — then pinned per (swatch, theme), so a
wrong constant fails a test instead of being recomputed per frame.

## 2026-11-16 — The type ramp is a TypeScale read once per screen

FOUND-03 names the API as `theme::text(weight, size)`. What shipped is
`TypeScale::text(Weight, Role)`, with the scale obtained once per surface from
`theme::type_scale(ui.ctx())`. "Size" is a token from the closed `Role` list
rather than a number, and the resolution needs a base that only the current
frame knows: a role's size is `base × ratio` rounded, and its line height is
that size × the role's ratio, so a `(weight, size)` signature would either take
a size computed from nowhere or take the base as a second argument at every call
site.

A process-global base was rejected for a second reason: tests run in parallel
and two `egui::Context`s in one test binary would race on it. The scale rides
the context instead (`Id::unique` — `Id::new` is deprecated in 0.37), which
costs one lookup per surface and keeps `ui/` free of literals. The deviation is
wording plus signature; the requirement — three real weights, call sites naming
tokens — is met.

## 2026-11-16 — The glyph probe reports bundled coverage, and the browser decides

FOUND-12 is proved by a runtime probe, not a wasm test harness: one constant
(`theme::fonts::GLYPH_CLASSES`, eight code-point classes) drives a first-frame
line, the browser console, the gallery header and two native tests. The line
always ends `(bundled faces only; browser rasterises the gaps)`, because
`Fonts::has_glyphs` asks only the bundled chain — eframe's wasm build installs
no font provider, so a `—` in the line is *not* evidence of visible tofu.

That is why the visual question is answered by a browser observation at 1440 and
390 (recorded as phase evidence), not by the line. Native tests probe a bare
`epaint::text::Fonts` built from `font_definitions()`, which is the same chain
`has_glyphs` sees on wasm, so the asserts cannot diverge from the runtime line.
The fixture uses single-scalar code points and no ZWJ sequence, because
`has_glyphs` iterates `char`s and would check a composed emoji point by point.

## 2026-11-16 — No affordance draws a glyph no bundled face carries

The probe found that `⟳` (U+27F3) is carried by no bundled face and by no
fallback in the tail, while the neighbouring reload button already drew `↻`
(U+21BB), which `Hack` covers. The session screen's narrow reconnect button now
draws the same `↻`, and hover text keeps "Reconnect" distinct from "Reload
messages" — inventing a second uncovered glyph to keep the two visually
different would have traded a legible distinction for a tofu box.

The `refresh-alt` class stays in the fixture, so the probe still reports the gap
it was created to report. This is a one-glyph fix, not a font change: no face
was added.

## 2026-11-16 — A wasm panic paints its own `<pre>`, not the boot splash

A wasm panic used to write to the console and leave a blank canvas. The hook now
formats `smutje panicked\n\n{PanicHookInfo}` and paints it into a full-page
`<pre id="smutje-panic">` at `z-index: 3`, as well as the console.

The boot splash could not host the message: `#boot` carries no `z-index` and
sits behind the canvas, which is at `z-index: 1`, so text written into it is
invisible in exactly the case the hook exists for. The hook therefore removes
`#boot` and appends its own node above the canvas — one explanation rather than
a splash behind a message. It installs first, before the canvas lookup in the
wasm `main`, so a failure in the DOM lookups is still visible; the payload is
`PanicHookInfo` and nothing else (no environment, argv, token or request data),
and it reaches the page through `set_text_content`, never `innerHTML`.

## 2026-11-16 — The phone step rides the applied-theme key until Phase 2 owns layout

`apply` adds one point to the body-size preference when
`theme::is_phone_width(ctx)` is true (viewport narrower than 600 px), which is
where the design's 14 px phone body comes from at the default 13. That is a
width boolean, not a `LayoutClass`: Phase 2 owns the layout class and the
frame-test harness, and inventing a second classification now would have to be
undone there.

The boolean is part of the applied-theme key — `(choice, size × 10, accent,
is_phone_width)` — because `apply` consumes it: without it a 599 → 601 px
crossing would keep the phone body size until some other input changed. It is a
named function rather than an inline viewport read so the key and `apply` cannot
disagree about the threshold. When Phase 2 introduces `LayoutClass`, the
predicate moves behind it and the key keeps its shape.

## 2026-11-16 — Spacing is named by value, and the §2.3 table is closed

`theme::space` now carries all thirteen §2.3 rungs as `P2` … `P48`, and the
semantic names `XXS`/`XS`/`SM`/`MD`/`LG`/`XL` are deleted crate-wide in the same
change, so the compiler enumerated every call site instead of a tree carrying
two naming schemes. A call site reads the same number the design table prints,
which makes a wrong rung visible at review time rather than at render time.

The table is closed in one go: `radius::LARGE` (16), `radius::SHEET` (20) and
`size::PHONE_BUTTON` (48) land as constants now, drawn once in the gallery, so
no later phase reopens `theme.rs` for a number. "No rung ships unused" is
enforced, not asserted: `every_spacing_rung_is_used` walks `ui/` for each rung
and the gallery draws every new constant, so a constant with no call site is a
test failure rather than a `dead_code` allow.

## 2026-11-16 — This phase migrated the shapes, not the screens

Scope boundary for anything later phases inherit: only `.strong()` call sites in
`ui/`, the wordmark's literal size and the tessellator italic were migrated onto
roles; `.small()`, `.monospace()` and `.heading()` still resolve through egui's
style map, which `apply` now derives from the scale, so their sizes are already
the ramp's even though their call sites do not name a role. Only `ui/` and the
gallery use the numeric spacing rungs; screen files keep their own numbers until
the phase that rewrites each screen.

The alternative — rewriting all six screen files here — was rejected because
those files are re-laid-out against §4 in Phases 3–9 and a migration now would be
thrown away. Nothing here forbids a screen from adopting roles early; nothing
here pretends it already has.

## 2026-11-16 — Preserved: syntax and presence colours do not follow the accent

Recorded because making the accent user-configurable invites the assumption
that everything accent-shaped follows it. It does not. The agent is always
`accent`; syntax highlighting keeps its own palette (`Syntax`), because reusing
the UI accent for keywords would paint ordinary code in the agent's colour; and
presence colours are fixed per participant and identical in both themes. The
2026-11-11 decisions on these stand unamended.

## 2026-11-16 — Preserved: the terminal's font size stays outside the prose ramp

`terminal_font_size` sizes a character grid, has its own 9–20 range and is not a
product of the body-size preference. It is deliberately not unified with the
type scale: a terminal that reflowed its columns because someone preferred
larger prose would be a different feature, not a token. The two controls stay
separate, and the settings screen says so beside them.

## 2026-11-16 — JetBrains Mono NL faces: what they cost

The client bundles **four full JetBrains Mono NL faces** — Regular, Medium, Bold
and Italic, the four `assets/fonts/*.ttf` files committed in this phase — rather
than subsets of them. Subsets would be roughly four times smaller but add a
pinned font-generation step and a subsetting recipe to the licence obligations;
full faces need no generation step, keep the provenance trivial (upstream files,
`OFL.txt` beside them) and the OFL permits either. The cost of that choice is
measured, not estimated:

| Figure | Bytes | Source |
|---|---|---|
| Release `.wasm` before this phase | 15,375,696 | `mbx build -p smutje-client --target wasm32-unknown-unknown --release`, measured before any phase work (`01-RESEARCH.md`) |
| Release `.wasm` after this phase | **16,262,700** | the same command, measured for this entry |
| Delta | **+887,004 (+5.77 %)** | 16,262,700 − 15,375,696 |
| gzip -9 delta of the four faces alone | 410,264 | compressing the four `.ttf` files in isolation (`01-RESEARCH.md`); not the delta of the build |
| brotli -q11 delta of the four faces alone | 342,352 | the same isolation measurement |

The measured build delta is 47,540 bytes larger than the four faces' 839,464 raw
bytes, because it also contains the rest of this phase's client code: the type
scale, the gallery, the glyph probe and the wasm panic hook. So 887,004 is the
whole phase's wasm cost and an upper bound on the fonts' share; the four faces
alone are 839,464 raw. What a browser downloads is the compressed figure, which
is why the two isolation numbers are quoted beside the build delta rather than
added to it.

Subsetting stays a **separately recorded optimisation, not a requirement**: if
the served size ever matters, the recipe is `pyftsubset` with
`--no-hinting --desubroutinize` over Latin, punctuation, arrows and geometric
shapes — measured in the research at ~53,504 bytes per face, ~210 KB for four —
and it would be a new entry here with its licence text amended, not a change of
policy applied silently.

## 2026-11-17 — Logo refresh: one bust mark, one geometry source

The user supplied a new mark and asked for a full rebrand. It replaces the
round-faced, full-body chef with an angular bust: rectangular peach face with
ear tabs, square white toque whose band carries `>_`, rust blush, navy
moustache, white shoulders with a rust neckerchief.

- The mark is a bust, so the artboard no longer shows a body, apron, ladle, or
  striped shirt. Those elements are removed from `ui-design.md` §5.3 rather
  than redrawn, because there is no supplied geometry for them and inventing
  one would drift from the delivery.
- The circular badge from the delivery is the emblem (`smutje-emblem.svg`,
  rendered to a 320 px avatar) and is what the client embeds and the web shell
  shows at boot. The application icon stays a navy rounded square: platform
  icon grids expect a square, and a full-bleed disc reads as a floating badge
  in a dock. The same bust sits on the existing tile and hairline rim.
- `>_` is stroked geometry in the emblem and the icon, not `<text>`, so no
  renderer needs JetBrains Mono. The artboard uses `<text>` only for the
  wordmark, the label, the terminal copy, and the captions.
- `smutje-emblem.png` is now rendered from a committed SVG source instead of
  being exported by hand, and `scripts/branding.sh` also renders
  `smutje-artboard.png` from its SVG, so every committed rendition has a
  reproducible source.
- `scripts/branding.sh` assembles `smutje.icns` itself from PNG payloads (with
  the 824/1024 Big Sur inset) instead of shelling out to macOS `iconutil`. The
  old branch left a stale `.icns` whenever the script ran off macOS, which
  would have shipped the previous logo in the macOS bundle.

Deviations taken while re-authoring the mark, all deliberate:

- Bust strokes are navy `#14213d`; the delivery used `#0b1222`, which is off
  the palette and visually indistinguishable at these sizes.
- The emblem drops the delivery's inner safe-area mask, which cut the bust
  10 px above the disc edge, and clips to the circle only, so the shoulders
  and neckerchief bleed to the bottom arc.
- The app icon's shoulders are widened to reach the tile edges below the neck;
  otherwise the bottom corners stay navy. All other bust geometry is 1:1.
- The 40 px rendition keeps a stroked `>_` instead of the delivery's rust
  stripe, so the prompt still reads in a favicon.
- The artboard's old white card is gone and its captions are rewritten: the
  previous copy described the apron, stripes, and ladle that no longer exist.

`ui-design.md` §5.2/§5.3 and the first-run wireframe now describe the bust;
`README.md`'s alt text follows the new mark.

## 2026-11-17 — Escape has one job

D-27 says Esc dismisses the topmost modal and nothing else, so it cannot drop
a half-typed form or a running turn. The handler now reads the key with
`input.consume_key(Modifiers::NONE, Key::Escape)` rather than
`input.key_pressed`, so the event is removed and no focused widget underneath
also reacts to the same press. It closes the command palette first, then the
single open `Dialog`, and never navigates: it does not call `Router::go`, does
not clear the composer, does not call `close_session`, and leaves
`selected_session`, `terminal.open`, `left_open` and `right_open` untouched.

- The client has exactly one `Dialog` slot, so the open dialog *is* the
  topmost modal and "topmost" needs no stack. That is why the branch can stay
  a two-way check instead of consulting z-order.
- The palette is an overlay above the dialog and therefore closes first; a
  second press reaches the dialog.
- `egui::Modal` adoption is deliberately deferred. It would implement the same
  dismissal, but with one `Dialog` slot it adds nothing yet, and moving the
  four dialogs onto a shared shell is work for the phase that owns them —
  Phase 4 owns the permission prompt's modal form, which is the first one that
  genuinely needs a modal surface. Migrating piecemeal would leave two modal
  vocabularies live at once.

## 2026-11-17 — One layout class, two breakpoints

D-28 makes `LayoutClass::from_width` the only width fact the shell knows. The
panel thresholds that disagreed with each other are collapsed into it: the
720 px literal in `main_ui` is **gone**, `theme::is_phone_width` now delegates so
the 600 boundary has one owner, and the login body's 620 px branch resolves
through the class because that body owns the whole window.

- **The 720 → 900 move is user-visible.** Between 720 and 900 px the context
  panel is no longer inline: it is the tab strip plus an overlay, exactly as
  D-29 and D-31 describe. The acceptance step is a manual pass at
  900 → 860 → 800 → 760 → 700 → 690 px with a session open, confirming nothing
  is unreachable, the strip reopens the panel, the breadcrumb still walks back,
  and no panel content is clipped. It is recorded here because no automated
  frame test can judge "nothing is clipped".
- **Why a strip plus an `egui::Area` overlay, not `Panel::show_collapsible`.**
  `show_collapsible` collapses the panel to a drag handle, and a handle cannot
  carry the four-tab strip D-29 requires — the panel would be closed with no
  visible control to reopen it. The overlay is an `Area` anchored `RIGHT_TOP`
  under the top bar at `Order::Foreground`, and its frame keeps
  `theme::radius::LARGE`, so the floating panel still reads as the same surface
  as the docked one. It is driven by its own `context_overlay_open`, which
  starts `false`: reusing `right_open` (default `true`) would float the panel
  over the main column on the very first compact frame.
- **Why `egui::Modal` was not adopted here.** The Escape entry above records
  the deferral; it still holds. The overlay is non-blocking by design — D-31
  wants the panel reachable *beside* the main column, not a scrim over it — and
  with one `Dialog` slot there is still no modal stack for `Modal` to model.
  Phase 4's permission prompt is the first surface that needs one.
- **What stays content-local, and why.** These measure the space a component
  has, not the window, so re-anchoring them to the class would make a component
  choose its desktop layout inside a narrow column:
  - `ui_main.rs` project overview, 560 px — the session cards' title/actions row.
  - `ui_settings.rs`, 640 px — the category nav column, now measured on
    `ui.available_width()` because the settings body is a route inside the
    central panel and the viewport would report the desktop width.
  - `ui_session.rs`, 540 px and 520 px — the session header and the composer's
    action row.
  - the `clamp()` widths in `ui_main.rs` / `ui_context.rs` — dialog and panel
    body widths derived from the space actually available.

## 2026-11-17 — One diff vocabulary

D-32 makes `ui/diff.rs` the only place a unified patch is parsed and painted.
The row model is `DiffRow { kind, old_no, new_no, text }` over exactly five
kinds — `Context`, `Add`, `Del`, `Hunk`, `File` — and there is no sixth.

- **`Note` is gone.** The old kind carried two unrelated things:
  `\ No newline at end of file` and the `N unchanged lines` placeholder. Both
  are unnumbered `Context` rows now (`old_no` and `new_no` are `None`), and both
  paint muted and italic. Dropping the row's `sign` field follows from the same
  closure: the kind *is* the prefix, so a marker takes a space prefix where it
  used to take `\` or `…`. The text still says what the row is.
- **Hunk state is the remaining counts, not "the next `@@`".** A `@@ -a,b +c,d @@`
  header sets the cursors to `a`/`c` and the remaining counts to `b`/`d`
  (a missing count defaults to 1; `,0` is legal). Inside a hunk the first
  character alone decides, because `-- foo` is a deletion of `- foo`, not a
  `--- ` file header. When both counts reach zero the hunk is over, so a second
  file numbers itself from its own header and cannot borrow the first file's
  cursors.
- **A binary patch stops.** `Binary files … differ` emits one `File` row and
  the parser returns, so a binary patch never claims hunks. `diff --git`,
  `index`, the extended headers, `--- `/`+++ `, `/dev/null` and any stray line
  outside a hunk are `File` rows, never grey numbered context.
- **`show_patch` is a convenience, not the API.** `parse` and `show` are the
  row API D-32 fixes; the five present call sites take the one line
  `show_patch(ui, text, compact, colors)`. The editor's hunk view (plan 05) owns
  rows already, so it uses the row path and therefore paints no "more lines"
  note — the truncation count comes from the parser, and compaction cannot
  change it.

## 2026-11-17 — One component vocabulary

D-34 retires `components.rs` in this phase. The module is **deleted, not
frozen**: a frozen module with an empty body invites the next screen to reach
back into it, and FOUND-11 says "migrated rather than duplicated". Its last five
helpers moved into `ui/primitives.rs` — `dot`, `status_chip`, `emblem`,
`brand_strip`, `clickable_row` — and their call sites were repointed in the same
change. The six widget helpers had already moved there, and the pure formatters
live in `ui/text.rs`; no helper has a second copy anywhere.

- **`dot` keeps a raw `Color32`, not a `StatusTone`.** Its six call sites pass
  `theme::presence` colours, `colors.warning` and `colors.text_faint`; mapping
  them onto the five tones would collapse information the caller already knows.
  The design's rule is that a dot always carries its word, and the word is
  already a parameter.
- **`clickable_row`'s role and label are Phase 9's (A11Y-03).** It is the only
  helper here the gallery does not draw — the jj log in `ui_context.rs` is its
  single user — so the tall-capture label assertion cannot cover it. Inventing a
  label parameter now would guess at the text; the custom-painted hit-target
  sweep is the phase that owns it.
- **`emblem`'s image path gained one `..`.** `include_image!` resolves relative
  to the file that contains the macro, and `ui/primitives.rs` sits one directory
  deeper than `components.rs` did, so the path is four segments up now. A wrong
  depth is a compile error, which is why it is recorded here rather than trusted.
- **The scan is rooted at `src/` with an empty allowlist.** Eight of the ten
  migrated call sites lived outside `ui/`, so a `ui/`-rooted walk would have
  missed most of the surface. The needle is assembled with `concat!` and the
  test asserts its own source carries none of it whole; the walk refuses a
  result over fewer than 20 files so a wrong root cannot pass vacuously. There
  is no allowlist: one without a plan that removes it is a permanent hole.
- **The phase-closing gallery gate is two tests, not one.** `Gallery::show`
  wraps its groups in a `ScrollArea`, and a clipped `Label` paints nothing, so
  one size cannot do both jobs: `the_gallery_draws_every_component_in_both_themes`
  sweeps every group title in a 6000 px capture and checks the same tree's
  controls are labelled, while `the_gallery_lays_out_at_the_design_sizes` lays
  the gallery out at 1440×900 and 390×844 in both themes and asserts only the
  above-fold heading. A below-fold signature in the second test would fail on a
  correct tree.

## 2026-11-17 — The transcript is one derived item list

D-38, D-39, D-40 and D-43 make `chat_stream` the phase's real deliverable: one
pure mapping from `SessionState` to the rows the transcript paints. The screen
consumes it and never walks `messages` for a tool result of its own.

- **`chat_stream::items` is egui-free and is the only mapping.** The module's
  imports are `std`, `chrono`, the protocol and `reducer` — no egui, no frame —
  so it is unit-tested headlessly (`items_follow_the_order_of_the_parts`,
  `every_part_variant_reaches_an_item`) and Phase 5 must consume it unchanged;
  a fork is a defect, not a refactor.
- **The item key is the part id, and a commit merges by id.** The agent rebuilds
  `[Reasoning, Text, ToolCall…]` at commit (`crates/agent/src/run.rs:262-282`)
  while the client's parts sit in first-delta order, so `reducer::upsert`'s
  commit arm merges by id instead of replacing the vector.
  `a_streamed_part_and_its_commit_share_an_item_key` asserts the key is
  byte-identical across the commit, and
  `a_commit_preserves_the_client_order_and_keeps_every_id` asserts nothing
  reorders.
- **A streamed part's kind can flip at commit.** `PartDelta` carries no kind, so
  a reasoning delta is created as `Part::Text`; the commit replaces it with
  `Part::Reasoning` at the same id and position.
  `a_streamed_part_and_its_commit_share_an_item_key` asserts the flip from
  `Prose` to `Thinking`. Fixing it needs a part-kind field on `PartDelta` — a
  protocol change, which this milestone forbids — so the flip is accepted, not
  papered over.
- **An orphan result is an item at its arrival position.**
  `an_orphan_result_keeps_its_position_between_its_neighbours` asserts the index,
  not the presence: a result whose call id is absent paints as
  `StreamItem::OrphanResult` exactly where it arrived, rather than being hidden
  or attached to a call it does not belong to.
- **The user's own message is a `Prose` item.** D-43 makes `role` the only
  difference between a user message and an agent paragraph, so both sides of the
  conversation are one flat ordered list (`items_follow_the_order_of_the_parts`).

## 2026-11-17 — Markdown by hand, with a deliberate superset

D-42 ships no markdown dependency: `ui/markdown.rs` parses the documented subset
itself, and everything outside it takes the parser's default arm.

- **No markdown dependency ships.** The subset is line-oriented and "an
  unsupported block never disappears" is cheapest as our own `Pre` default;
  `pulldown-cmark` 0.13.6 (MIT, wasm-clean) remains the documented fallback if
  the parser ever proves too small (`03-RESEARCH.md` Fact 2).
- **An unsupported block renders as preformatted and never disappears.**
  Tables, images, HTML blocks, footnotes, horizontal rules and reference-link
  definitions all become `Block::Pre`, and
  `a_table_image_html_footnote_rule_and_reference_definition_all_become_pre`
  plus the `no_input_line_is_lost` property test hold that line.
- **ATX headings are supported although §4.1 does not list them.** Agent prose
  uses `###` constantly and painting it literally reads as a bug; the criterion
  is a floor, not a ceiling
  (`atx_headings_carry_their_level_and_inline_text`).
- **Links are painted as styled text with no opener.** `Span::Link` keeps its
  destination (`ui/markdown.rs:61-66`) and the painter colours and underlines
  the label (`ui/markdown.rs:997-1008`) without calling `open_url`; a link that
  cannot open is an absent affordance, not a fake one. The destination is not
  yet shown on hover — that arrives with the opener, not before it.
- **One colour table, in `theme`.** `theme::syntax_for` is the only syntax
  palette (`theme.rs:469`); `ui_editor.rs`'s private copy is deleted and its
  call site imports the theme's (`ui_editor.rs:1325`), so a fence and the editor
  cannot disagree about what a keyword looks like
  (`a_fence_paints_at_least_two_colours`).

## 2026-11-17 — The todo list is a panel; todo calls draw no row

D-41 and research assumption A4 put the todo list in chrome. A checklist is a
state snapshot, not something that happened at a moment on the timeline.

- **`todowrite`/`todoread` emit no transcript item.** The list is the current
  state, and a row that resolves into nothing is noise; `chat_stream::items`
  skips both tools and
  `todo_tools_emit_no_row_and_their_result_is_not_an_orphan` proves their result
  is not promoted to an orphan either.
- **The list lives in a `ContextTab::Todo` panel, not above the transcript.**
  `ui_context.rs` maps the reducer's status strings through
  `ui/todo_list::TodoItem::from_status`
  (`the_todo_tab_is_on_the_strip`, `a_populated_panel_draws_the_list`), so the
  transcript stays history and the panel stays current.
- **A cancelled item maps to `Done`.** The component has three states and a
  cancelled item is closed, so the header cannot say "1 of 3" over two
  struck-through rows (`a_cancelled_item_counts_as_done`); the four-way status
  distinction stays in `reducer::TodoItem.status` for a later phase that needs
  it.

## 2026-11-17 — No ModeToggle in the chat header

Research assumption A7: §4.1 draws a build/plan segmented control in the session
header, and this phase does not.

- **§4.1 draws one and this phase does not.** `Session.agent` is create-only
  this milestone (SESSION-11 is deferred), so a segmented control would change
  nothing; an inert control is exactly the lying control the milestone's
  Out-of-Scope table rejects.
- **The agent name stays in the meta line.** `ui_session.rs:168-175` prints
  `agent · model · N events` — a fact about the session rather than a control
  that pretends to change it (`the_header_reports_the_last_checkpoint`).

## 2026-11-17 — The header's change id is four characters, with no ellipsis

Research assumption A3, implemented as `ui::text::short_change(id, width)`. This
is a deliberate deviation from the design's truncation habit.

- **§4.1 prints `kxqz`, so the header passes width 4.** §9.1's shorter form
  agrees, and `ui_session.rs:149` is the one call carrying the header's width.
- **The jj log's ten characters lose their trailing ellipsis.** An opaque handle
  is not a sentence, and two different truncations of one change read as two
  changes; `short_change` takes the first `width` characters and appends nothing
  (`a_short_change_counts_characters`).
- **One helper, so the header and the log cannot disagree.** Both call
  `ui::text::short_change`, and `the_jj_log_and_the_header_agree_on_the_prefix`
  asserts the four-character form is a prefix of the ten-character one.

## 2026-11-17 — The transcript's activity signal is the server's status chip

SESSION-06. The phase deletes an inferred suffix and puts the server's own facts
in the header instead.

- **The inferred `· streaming` suffix is deleted.** The predicate it used was
  true only before the first token and false while text arrived (it required
  every part to be empty); `ui_session.rs:165-175` now paints only the
  server-reported status chip, so an idle finished turn shows no activity text
  (`an_idle_finished_turn_paints_no_activity`).
- **`is_streaming()` now means "the server is mid-message".** `reducer.rs:259-261`
  returns `streaming && status == Active`; `PartDelta` sets it
  (`a_part_delta_marks_the_session_streaming`), `MessageUpdated` and
  `SyncCheckpoint` clear it (`a_committed_message_clears_streaming`,
  `a_checkpoint_ends_the_stream`), and its one consumer is a still-streaming
  thinking block's default open state
  (`a_streaming_thinking_block_opens_and_a_finished_one_does_not`). It is not a
  typing indicator and is not painted as one.
- **The header prints `turn N · jj <change>` only when a checkpoint exists.** No
  `turn 0`, no em dash: both the counter and the last checkpoint's change id are
  required (`the_header_reports_the_last_checkpoint`,
  `a_session_without_a_checkpoint_paints_no_turn_label`).
- **`turn N` counts completed turns.** Research assumption A2, recorded because
  it is a locked reading with an off-by-one risk: `checkpoints` increments on
  `SyncCheckpoint` (`checkpoints_count_every_checkpoint`), so while a turn
  streams the header shows the last finished turn rather than counting ahead.
  The alternative (`checkpoints + 1` while streaming) was rejected because it
  guesses at a turn that may fail, and SESSION-06 says "from the last
  checkpoint".

## 2026-11-17 — The composer advertises only what exists

The roadmap's copy fix, and a deliberate deviation from `docs/ui-design.md:135`.

- **`esc interrupt` is gone.** There is no cancel route this milestone
  (SESSION-10 is deferred), so the keycap promised an action nothing performs;
  the remaining hints are `tab switch agent` and `ctrl+p commands`.
- **`! for shell` is gone.** The composer has no shell-escape path, so the
  agent-chat placeholder now reads `Ask, or type / for commands, @ for files`.
- **The design line stays as history and this entry is the record of the
  deviation.** `docs/ui-design.md:135` still documents both hints; the roadmap
  note overrides the design here, and `AGENTS.md` requires the deviation be
  written down rather than silently applied.
- **The unit test now asserts absence plus one surviving hint.**
  `the_agent_chat_prompt_advertises_no_shell_escape_or_interrupt` asserts three
  absences and that `@ for files` survives, so a deletion alone cannot satisfy
  it; `git grep` finds neither removed string under `bins/client/src`.

## 2026-11-17 — A subagent call is a ToolCard, not a TaskCard

Research Pattern 1. The `task` tool's row resolves to the generic tool card, and
`TaskCard` stays in the gallery.

- **`TaskCard` needs a tool count the protocol does not carry.** Its meta line
  reads "subagent · general · 3 tools"; the protocol's `ToolCall` and
  `ToolResult` have no such count, and printing "0 tools" would be a fabricated
  fact.
- **The `task` tool renders as a `ToolCard` with the result text.**
  `chat_stream::presentation` maps `task` to `Presentation::Card` alongside the
  edit family (`presentation_resolves_by_tool_and_result`), which is what the
  client can actually show.
- **`TaskCard` stays in the gallery and comes back when the protocol reports the
  count** (`ui/gallery.rs`), so the component is not deleted and no second copy
  of it is written here.



## 2026-11-18 — The settled permission card is bounded by the turn

SESSION-04: an answered prompt settles in place instead of vanishing, and the
list of settled cards lives in `SessionState` rather than in a toast.

- **The record keeps the prompt.** `ResolvedPermission` carries
  `{ prompt, decision, decided_by }`. Criterion 1 is about the *resolved
  prompt* showing who decided, so dropping the prompt would leave the card
  without its title, tool or reason — a toast would satisfy the letter and lose
  the screen.
- **`SyncCheckpoint` clears the list.** The replay order is
  `… Asked, Resolved, …, SyncCheckpoint`, so at most the current turn's answers
  survive. Without the clear, reopening a long session would pin every prompt
  ever answered above the composer and push the input off the screen.
- **The decider is an honest absence, not a fabricated "you".** The event
  carries `decided_by`, but `bins/server/src/routes/permissions.rs` drops the
  `AuthContext` before `broker.resolve`, so today the server always sends
  `None`. This milestone allows no server work; the status line therefore prints
  the decision plus "who is not reported" for `(None, Some(decision))` rather
  than attributing another editor's answer to this user.
- **The optimistic answer is volatile.** `ClientApp.permission_answers` shows
  the local decision between the click and the event (a slow round trip must not
  look like an ignored click). It is never persisted — another editor may have
  answered first (`any_editor: true`) — and `PermissionResolved` always wins.
- **The button set is the server's.** `PermissionPrompt::choices` feeds the
  component from `PermissionPrompt.choices`; compact keeps the first allowing
  and the first denying entry *from that list*, so a phone prompt cannot offer a
  grant the server never asked for.

## 2026-11-18 — The frame harness can press modifiers, type, drag and measure

SESSION-09 / Wave 0: the four capabilities every later Phase-4 assertion needs,
and the probe result the panel plan depends on.

- **`press_with` is the one implementation and `press` is its `NONE` case.**
  egui matches modifiers *logically*, so the old hardcoded `Modifiers::NONE`
  made Shift+Enter impossible to press — exactly the half of SESSION-05 the
  composer gets wrong. The pass count stays three (focus lands on the frame
  after the key) and no release event is sent, because `consume_key` /
  `key_pressed` are edge-triggered on the press.
- **`rect_of` is the primitive; `label_center` is its centre.** The
  label-or-value filter and the topmost tie-break exist once. Bounds rather
  than a centre is what makes "≥ 44 px tall" and "above the status bar"
  assertions instead of estimates.
- **`tab_until_focused` is a `Harness` method.** Screen tests in other modules
  need the walk; the alternative was copying a loop per module.
- **`drag` is proven against the shipped right panel.** The probe renders
  `mid_stream` at 1440×900, drags the real `Panel::right` splitter 80 px and
  asserts the `FILES` chip moved by most of it and still exists. Plan 07 can
  therefore drive a resize through `drag`; the `egui::PanelState` /
  `insert_persisted` injection was the fallback and is not needed. `drag`
  itself is five passes (press → midpoint → target → release → settle)
  because a panel reads the previous frame's resize response.
- **`type_text` sends one `Event::Text` pass into the already-focused field.**
  Per-character key synthesis would test egui's text pipeline rather than the
  composer's key decision; the focused-field precondition is documented and
  covered by a probe that fails if the text goes nowhere.

## 2026-11-18 — A mid-turn message is queued in the client, and `Active` alone means "busy"

SESSION-05 / plan 04-04. The server cannot honour a post made during a turn:
`POST /messages` stores and publishes immediately, then calls `maybe_start`,
which returns without a turn when one already runs (`bins/server/src/turn.rs`),
and `run_turn` keeps a message snapshot taken once. The queue therefore lives in
the client, and these are the decisions that make it correct rather than
plausible.

- **`status == Active` queues unconditionally.** `is_streaming()` is set only by
  `PartDelta` and cleared by `MessageUpdated`, so it is `false` for the whole
  pre-first-token window and for every inter-step gap — a running tool, a
  provider call — while a turn is very much running. Narrowing the queue gate to
  "Active and streaming" (the research's own sketch) would post into exactly the
  gaps that strand the message. `WaitingForPermission` queues for the same
  reason; an *unknown* session sends, because `SessionState::status()` defaults
  to `Active` and reading "metadata has not arrived" as "busy" would queue a
  message nothing could ever flush.
- **The flush keys on a bumped `SyncCheckpoint`, with an `Idle` fallback.** The
  checkpoint is published after the turn's whole work; `Idle` is appended inside
  `run_turn` and `active_sessions.remove` runs after it returns, so the
  checkpoint plus one poll is the earliest moment a post cannot race the
  removal. A failed turn leaves no checkpoint, so an observed idle session is
  the fallback.
- **One message per turn needs both a re-armed `armed_at` and a deadline.** The
  frame after a flush is still `Idle` for a frame or two, so the fallback alone
  would post the second queued message into the turn the first one just started.
  `armed_at = checkpoints` moves the baseline, and `awaiting_turn_until =
  now + TURN_START_GRACE_SECS` (5 s) blocks the fallback on those frames. The
  deadline is a **liveness bound, not a timing assumption about the model**:
  `maybe_start` starts nothing when the project has no model configured while
  the POST still succeeds, and a bare flag would then wedge the queue for the
  life of the session. It is cleared when `Active`/streaming is observed or when
  the deadline passes, and a failed queued send clears it too.
- **Drafts are per session and volatile.** `ClientApp.composers` holds the draft
  beside the queue; `close_session` saves, `select_session` restores. Nothing is
  persisted: a restart loses the draft, which is what "a draft per session"
  means, and putting unpublished text in the settings blob would put the user's
  unfinished words on disk in plaintext.
- **A complete `/name` closes its popup.** The popup reopens on the accepted
  name, and its own Enter accepts it forever, so a keyboard submit of
  `/settings` could never happen. `suggestions_for` drops a command whose name
  exactly equals the query word; an unknown `/name` still falls through to the
  send path, because the server expands a leading-slash command with arguments
  itself.

## 2026-11-18 — Panel geometry: `Persisted` is the truth, egui memory is a cache

SESSION-08 / plan 04-07. Mounting the resizable panels with the size they had
last time, and making a collapse survive a restart.

- **The class is the id salt; the terminal also salts on its role.** `PanelState`
  is keyed by `parent_ui.scope_id().with_salt(id_salt)`
  (`egui-0.37.0/src/containers/panel.rs:974-976`), so a single id per panel let a
  width dragged at Desktop decide what Compact opened at. `LayoutClass` derives
  `Hash` (plan 06) precisely so it can be part of that tuple.
- **`Persisted` beats a stale `PanelState` only because the first frame evicts
  it.** eframe writes the whole egui `Memory` to disk every 30 s and reloads it,
  and `Panel::outer_size` prefers a stored `PanelState` over `default_size`
  (`panel.rs:1112-1125`) — so without the eviction a persisted value would never
  apply on a machine that had ever dragged a panel (research Pitfall 9). The
  eviction runs once, for every class and both roles, keyed by the same salt
  helpers the panels mount with.
- **The write-back is gated on this panel's own splitter, a strictly-in-range
  size, and a >0.5 pt difference.** A clamped frame — a window too small for the
  panel, a panel mid-animation — is not something the user chose, and persisting
  it would silently shrink the saved layout (T-04-21, corrected by 04-16 T2).
  Only `dragged()` while the pointer holds the handle, or `drag_stopped()` on the
  release frame egui recomputes the size on, lets a frame be saved; a press
  anywhere else in the app cannot. `Panel::show` returns the body's response, not
  the handle's, so `panel_is_being_resized` reads it back by the same salt the
  panel mounted with (`RESIZE_ID_SALT`). An `observed` that is not strictly inside `size_range`
  is refused as well, so a drag that ends clamped at the edge is not stored.
  `dirty_persist` is set on every write, because `persist_if_dirty` is the only
  path to disk. `ui_main::tests::a_click_on_a_clamped_panel_does_not_overwrite_the_stored_width`
  pins the clamp case: 760 stored, a 900 px window, one click anywhere,
  `Persisted` still 760.
- **A panel's frame shrinks to its content, so the body must fill it.** `Frame::show`
  returns the content's rect, not the `max_rect`, so a short body collapsed the
  terminal panel to `size_range.min` (measured: 120 px) no matter what
  `default_size` said. `ui.set_min_height(ui.available_height())` in the panel
  body is what makes the persisted height observable at all — the test that
  could not see a 40 px difference is why this is recorded.
- **`theme::terminal_height` is the initial `PanelLayout` value, not the runtime
  default.** Reading it at the mount site would make `Persisted.terminal`
  unreadable and the field dead; the role is used only to build the salt and to
  document which §2.3 constant the initial value came from.
- **`left_open` stays out of `PanelPrefs`, and `bottom_tab` stays volatile.**
  SESSION-08's verbs are the context and bottom panels; the left panel was never
  one of them. `bottom_tab` is view state like `right_tab`, and `select_project`
  does not reset `right_tab` either, so it does not reset this one.
- **The bottom panel has no Debug tab, and Problems names its scope.** There is
  no debugger until spec Phase 8, and a tab that opens an empty pane is the lying
  control the milestone's Out of Scope table rejects. The Problems list is built
  only from `EditorTabState.diagnostics`, says "for open files", and is read-only
  — the click-to-focus path belongs to the editor's own strip, where the target
  is on screen.
- **`severity_style` was widened, not copied.** It became `pub(crate)` so the
  gutter and the Problems list share one severity-to-colour table; the
  alternative (moving it and `severity_label` into `editor_util`) was the same
  one edit with more churn.

## 2026-11-18 — The phone touch floor is one style step plus an enumerable list

SESSION-09 / plan 04-08. Making the session screen usable with a thumb at
390×844, and proving it from the AccessKit tree rather than by eye.

- **The floor is `style.spacing.interact_size.y`, taken only at phone width.**
  egui 0.37 derives a stock `Button`'s, `TextEdit`'s and `Checkbox`'s
  `min_size.y` from that one value (`default_style.rs:98`, `:160`, `:180`), and
  `theme::apply` already re-runs when the 600 px boundary is crossed
  (`app.rs` keys `applied_theme` on `is_phone_width`). The x component stays 24
  and no role's row height changes: this is §2.3's hit-target rule, not the
  density step D-30 rules out, and a unit test asserts both halves (44 at 390,
  24 at 1440) so it cannot become an unconditional change.
- **What the style step cannot reach is fixed one by one.** `.small_button`
  carries `min_size: Vec2::ZERO` in egui's small class, and a hand-painted rect
  or a `Frame` that only `.interact()`s never consults the style at all.
  `primitives::touch_min_size` is the helper those call sites share. The walk in
  `ui/screen_tests.rs` is the authority on whether the list is complete — it is
  what found the avatars.
- **A badge is a `Label`, not a `Button`.** `Avatar` allocated with
  `Sense::click` and announced `Role::Button`, so the phone walk reported 24–28
  px "buttons" (message avatars, the top bar's presence stack) that a thumb was
  never meant to hit. Filtering them out of the walk would have hidden the next
  one; the fix is to stop declaring a picture an input. `Role::Label` keeps the
  accessible name and `Sense::hover` keeps the hover text.
- **The phone status bar is one touch target tall with no vertical inset.** §2.3's
  30 px is the desktop's; a 30 px bar (44 − 2×2 px of frame margin = 40 px of
  content) cannot host the 44 px executor pill. The top bar keeps its 48 px but
  drops the 4 px vertical margin for the same reason.
- **The pill's accessible node is the band, not the capsule.** A `Frame` response
  reports the ~20 px it drew; growing that response's rect would change nothing
  in AccessKit, because the node's bounds come from the widget rect registered
  with the context. So at phone width the pill is drawn inside a
  `TOUCH_TARGET`-tall scope and the node and click sense hang on the scope.
- **The composer's reference rect is its `TextInput`, and that has a limit.**
  Both phone assertions measure `rect_of("Message")`, as the plan specifies.
  Measured consequence worth knowing: the jump-to-latest overlay is anchored to
  the scroll viewport and sits ~51 px above that rect on the permission-pending
  chrome, so a 16 px arithmetic slip lands inside the transcript and the overlap
  assertion would not see it. It does catch any control that actually reaches the
  input (verified by placing the overlay on it), which is the defect the
  criterion names.
- **The walk's non-vacuity floor is a measured number, not a guess.** 22 checked
  nodes on the Chat tab and 16 on the Sessions tab at the time of writing; the
  assertion demands 20 and 14 so an unrelated row leaving the viewport is not
  flaky while a collapsed tree still fails. Only `ScrollBar` and `Splitter` are
  excluded, by name — research Pitfall 7 is a walk that also drops what it cannot
  measure.

## 2026-11-18 — A settled permission card names the decision, and the decider only when the event does

SESSION-04 / criterion 1, and the one requirement sentence this milestone cannot
fully satisfy. The card is right; the server is the half that is missing, and a
later reader has to know the absence is deliberate.

- **"Shows who decided" cannot be fully satisfied without a server change.**
  `bins/server/src/routes/permissions.rs:17-33` drops the `AuthContext` before
  `broker.resolve`, so nothing on the wire can carry a decider and today's
  server has **never** sent a name. This milestone's Out of Scope table forbids
  the server work, so the absence is recorded rather than papered over.
- **The card prints the decision always and the name only when present.**
  `ui::permission_prompt::status_line` returns `"{decision} · who is not
  reported"` for `(None, Some(decision))`. Its predecessor was the `(None, _)`
  arm that said "waiting" for an answered prompt — a lie —
  `a_settled_prompt_with_no_named_decider_does_not_say_waiting` pins it, and
  `ui::screen_tests::the_session_states_draw_at_desktop_and_phone_width` adds
  the frame-level absence assertion.
- **The fix is one field the wire already carries.** `EventPayload::PermissionResolved`
  has `decided_by: Option<Author>` and the reducer already stores it; a later
  milestone only has to pass the `AuthContext`'s user into `broker.resolve`, and
  the screen needs no change at all.
- **Answering optimistically shows the local decision until the event lands.**
  `ClientApp.permission_answers` keeps the click visible across a slow round
  trip, is never persisted (another editor may have answered first —
  `any_editor: true`), and `PermissionResolved` always wins.
  `ui::screen_tests::the_permission_answer_settles_the_card` drives the click,
  the map and the settled card in one test.
- **The settled list is cleared at `SyncCheckpoint`.** The replay order is
  `… Asked, Resolved, …, SyncCheckpoint`, so at most the current turn's answers
  survive a reopened session; research Pitfall 5 is the alternative — every
  prompt ever asked pinned above the composer.

## 2026-11-18 — The terminal is 168 px in the session and 230 in the editor

SESSION-08 / §2.3's correction of the shipped 280. The roadmap calls the height
out; the code had one constant for a panel that serves two screens.

- **§2.3 says 168 / 230 and the code said 280.** `theme::size::TERMINAL_SESSION`
  and `TERMINAL_EDITOR` are the numbers now, and `ui_main.rs` mounts the session
  panel at `theme::terminal_height(TerminalRole::Session)`.
  `theme::tests::the_terminal_defaults_are_the_designs` asserts both and asserts
  they differ.
- **The height is keyed on a `TerminalRole`, not on a single constant.** One
  `Panel::bottom` serves both screens, so a single number would shrink the
  editor's terminal to the session's (research Pitfall 10).
- **The editor's mount does not exist yet.** The editor is a context-panel tab
  and Phase 8 owns its screen, so the `Editor` arm is a decided number and a
  decided salt that no call site uses until then —
  `ui_main::tests::the_panel_salts_differ_per_class_and_role` is what keeps it
  real in the meantime.
- **The role is part of the panel's id.** `terminal_panel_salt(class, role)`
  feeds `Panel::bottom`'s salt, so the editor's remembered size cannot collide
  with the session's even though both are bottom panels.

## 2026-11-18 — Panel geometry is persisted per device class, and `Persisted` is the truth

SESSION-08 / research Fact 3, option A. "Resizable, collapsible, the same size
after a restart, per device class" — the missing word was *per class*, and the
missing data was the booleans.

- **egui's `Memory` already survives a restart.** eframe's `persistence` feature
  writes the whole memory blob every 30 s and reloads it at startup, so
  "persisted" was never the missing part; one id shared by Desktop and Compact
  was.
- **The size lives in `Persisted` anyway.** egui warns that `PanelState`'s serde
  shape may change with a version bump, and a frame test cannot read egui's
  memory — `state::tests::panel_prefs_round_trip_per_class` and
  `a_blob_with_a_short_panels_object_loads` pin the schema and its leniency.
- **The first frame removes the stale `PanelState`s.** `Panel::outer_size`
  prefers a stored state over `default_size` (`panel.rs:1112-1125`), so without
  the eviction the new field would look dead on any machine that had ever
  dragged a panel (research Pitfall 9). `ui_main.rs`'s `evict_panel_states` runs
  once, keyed by the same salt helpers the panels mount with.
- **A write-back happens only on this panel's own drag.** A clamped frame — a
  window too small for the panel, a panel mid-animation — is not a size the user
  chose, so `write_back_panel_size` gates on the splitter's `dragged()` /
  `drag_stopped()` response and on an `observed` size strictly inside
  `size_range`, plus the >0.5 pt difference, and `dirty_persist` is what makes
  `persist_if_dirty` reach disk (T-04-21; corrected by 04-16 T2 — the original
  gate was `pointer.any_down()`, which could not tell a clamp from a click
  anywhere in the window. See the 2026-11-20 entry and
  `ui_main::tests::a_click_on_a_clamped_panel_does_not_overwrite_the_stored_width`).
- **The collapse booleans are ours and are now persisted per class.** They were
  not persisted at all before; `PanelPrefs` carries `right_open` and
  `terminal_open`, and `ui::screen_tests::a_collapsed_panel_is_not_mounted`
  asserts the flag reaches the mount decision.

## 2026-11-18 — The queue is client-side, and it flushes on the checkpoint

SESSION-05's queue clause / research Fact 5, with one correction to it. The
server has no queue: `POST /messages` stores and publishes, then `maybe_start`
returns "message left for the next turn" and nothing re-checks
(`bins/server/src/turn.rs:37-46`), so a mid-turn post is stored, shown and never
answered.

- **The submit decision asks whether the session is known, not what `status()`
  says.** `SessionState::status()` defaults to `Active`, so reading "metadata has
  not arrived" as "busy" would queue a message nothing could ever flush (research
  Pitfall 3). `app::send_plan` sends when `known` is false;
  `an_idle_session_does_not_queue` and `a_queued_message_is_not_posted` pin the
  two ends.
- **`Active` alone means "turn running".** The research's sketch queued only on
  `Active && (streaming || send_pending)`, but `is_streaming()` is set by
  `PartDelta` and cleared by `MessageUpdated`, so it is false in the
  pre-first-token window and in every inter-step gap while a turn is very much
  running. `send_plan` queues on `Active` or `WaitingForPermission` alone
  (`an_active_session_queues_between_steps`, T-04-31).
- **The flush keys on `SyncCheckpoint`, with an idle failed turn as fallback.**
  The checkpoint is published after the turn's whole work, and `poll_session`
  runs before `live.poll` folds the frame's events, so a flush fires on the poll
  after the checkpoint was folded — by which time `active_sessions.remove` (after
  `run_turn` returns, `turn.rs:59`) has happened. **Named rather than assumed
  away:** a removal slower than one poll could still let a flush post into a
  finishing turn; the message stays visible in the queue only when the POST
  fails, and the manual "queue across a real turn" row in `04-VALIDATION.md` is
  that check.
- **A post that starts no turn must not wedge the queue.** `maybe_start` starts
  nothing when no model is configured (`turn.rs:21-23`) while the POST succeeds,
  so the guard is `TURN_START_GRACE_SECS`'s deadline, not a sticky flag —
  `a_post_that_starts_no_turn_does_not_wedge_the_queue`.
- **One message per flush, popped before the post and pushed back on failure.**
  Re-arming `armed_at = checkpoints` moves the baseline so the second message
  waits for the next turn; a failed send returns to the front
  (`the_front_of_the_queue_flushes_first`, `a_failed_queued_send_returns_to_the_front`,
  `the_flush_never_fires_into_a_live_turn_or_a_just_flushed_frame`).
- **The author shown is the one the client owns.** `QueuedMessage` carries the
  display name and the device the client knows; another editor's mid-turn
  message is not given an invented "pending" flag the server never sent
  (`ui::screen_tests::the_queued_message_names_its_author`, whose negative half
  proves the notice is not always-on chrome).

## 2026-11-18 — Enter is decided by exact modifiers, and the submit shortcut belongs to the composer

SESSION-05's first clause / research Fact 1. `consume_key(Modifiers::NONE, Enter)`
matches *logically*, so Shift+Enter sent, and the `ends_with('\n')` pop was dead
code hiding it.

- **The fix is an exact test before the widget.** `ui::composer::classify`
  inspects the raw `Event::Key` events and matches `modifiers.is_none()`, leaving
  `TextEdit`'s `return_key` to insert the newline for Shift+Enter
  (`enter_without_a_popup_submits`, and the Shift+Enter frame case). The pop is
  deleted, so the Shift+Enter assertion is real rather than satisfied by a
  stripped newline.
- **The global Cmd/Ctrl+Enter is gone.** It fired from any screen, and
  `ui::tests::no_enter_shortcut_in_handle_shortcuts` is a source scan that fails
  if `Key::Enter` — or a `consume_shortcut` that could swallow it — returns to
  `app::handle_shortcuts` (T-04-16). Cmd/Ctrl+Enter is a composer-local modifier
  now, so the same key cannot send while the user types in the editor.
- **The IME guard stays.** A `Preedit` with text, or a `Commit`, in the same
  frame means the Enter belonged to a composition, so the composer returns
  `Ignore` and leaves the platform's composition alone; the manual IME row in
  `04-VALIDATION.md` is the only place the harness cannot follow.
- **The popup gate is last frame's `is_open`.** egui documents a one-frame lag on
  its popup, so the Enter that *opens* the mention list still belongs to the
  field (`an_open_popup_owns_enter`).

## 2026-11-18 — The mention popup is egui's, and its sources are already in the client

SESSION-05's `@` and `/` clause / research Facts 2 and 7. A hand-rolled popup is
where the Shift+Enter bug comes back.

- **`egui::CompletionPopup` ships in the pinned egui.** It consumes keys only
  while open and only with exact modifiers, keeps focus in the field, anchors
  above a composer, and accepts by replacing the word range — so one widget
  serves `@` and `/` (`typing_a_mention_and_pressing_enter_accepts_it`,
  `shift_enter_does_not_accept_the_mention`).
- **`@` candidates are the loaded tree plus the paths the session has touched.**
  `editor_util::project_paths` walks the loaded directories and
  `editor_util::mention_paths` adds `session.live_diffs`' keys and the edit
  family's `path` arguments, so a file the agent just touched is mentionable
  without expanding its directory
  (`editor_util::tests::mention_paths_adds_what_the_session_touched`).
- **The empty state says "no *loaded* file matches".** There is no project-wide
  search endpoint — `GET /projects/{id}/tree` returns one directory — and
  claiming one would be false (`an_unmatched_mention_says_what_it_searched`).
- **`/` is a projection of `palette_actions`, never a second list.**
  `ui_main::slash_commands` derives the names from the same command kinds the
  palette dispatches, and `every_slash_command_has_a_dispatched_action` requires
  a handled `PaletteActionKind` for every advertised name.
- **An unknown `/name` is still posted as text.** The server expands a leading
  slash command against the project's config (`bins/server/src/commands.rs`), so
  the popup is honest and lossless, not restrictive — and a complete `/name`
  closes its own popup, or its Enter could never reach the composer
  (`slash_of_matches_only_a_bare_command_name`).

## 2026-11-18 — The phone step raises one number, and the chrome grows to hold it

SESSION-09 / research Fact 6, and two deviations from §2.3's fixed desktop
geometry, recorded as deviations.

- **`style.spacing.interact_size.y` becomes 44 at phone width.** egui 0.37
  derives every stock `Button`, `TextEdit` and `Checkbox` minimum from it, so one
  site covers the widget set; `theme::tests::the_touch_floor_is_a_phone_step`
  asserts 44 at 390 and 24 at 1440, so it cannot become an unconditional density
  change (D-30).
- **`.small_button` is exempt by egui's own style**, and a hand-painted rect or a
  `Frame` that only `.interact()`s never consults the style at all —
  `primitives::touch_min_size` is the helper those call sites share.
- **The phone status bar is `TOUCH_TARGET` tall, not §2.3's 30 px.** This is a
  **deviation from the design**: a 30 px bar cannot host a 44 px executor pill,
  so the bar grows and the top bar drops its 4 px vertical margin. Both are
  scoped to phone width; desktop keeps §2.3's heights.
- **The walk is the authority on the list's completeness.** It excludes
  `ScrollBar` and `Splitter` by name and asserts a minimum number of checked
  nodes, so it cannot pass on a frame that measured nothing (research Pitfall 7);
  `ui::screen_tests::every_phone_hit_target_meets_the_touch_floor` is that walk,
  and it found the avatars (`Avatar` now announces `Role::Label`, not
  `Role::Button`).
- **The composer's clear space is asserted against two bounds** — the tab strip's
  reported rect and the arithmetic from the two mounted bar heights — so a
  composer under the tab strip fails rather than passing a bound of
  `844 − TOUCH_TARGET` (`ui::screen_tests::the_composer_sits_above_the_chrome`,
  `nothing_overlaps_the_composer`).

## 2026-11-18 — Focus is a one-shot request, and ids are salted by screen, session and class

The roadmap's note, and the reason two mounted session views can be tested at
all.

- **`FocusRequest { target, token }` replaces `focus_composer`.** A bool cannot
  say *which* composer, and six writers made the last one win; `take_focus`
  compares the token so a request is consumed exactly once
  (`ui::tests::no_retired_focus_bool_left` is the source scan).
- **The token makes it one-shot; the target makes it screen-scoped.**
  `FocusTarget::SessionComposer` is the variant this phase adds, and
  `composer_id(session)` is the id the focus assertion compares against.
- **The composer panel, the composer widget and the transcript are salted by
  session**, and the panels by class and role — the harness disables egui's
  id-clash warning, so a collision is silent rather than loud
  (`the_panel_salts_differ_per_class_and_role`).
- **Two mounted session views keep independent focus and scroll.**
  `ui::screen_tests::two_mounted_session_views_keep_focus_and_scroll_apart`
  mounts two apps in one frame: A's focus lands on A's composer and not B's, the
  wheel over A's column moves A and leaves B's offset untouched, and each
  composer paints its own draft.
- **The mention popup is deliberately not in `owns_escape`.** It closes itself
  without consuming, and adding it would stop Escape closing the palette first
  (`app.rs`'s Escape tests).

## 2026-11-18 — The bottom panel has two tabs, and Problems only knows about open files

§4.1's third tab is an absence, recorded as a deviation.

- **There is no Debug tab.** §4.1 lists one, the debugger arrives with spec
  Phase 8, and a tab that opens an empty pane is the lying control the
  milestone's Out of Scope table rejects.
  `ui::screen_tests::the_bottom_panel_offers_terminal_and_problems` asserts
  exactly Terminal and Problems.
- **Problems lists the open editor tabs' diagnostics.**
  `EditorTabState.diagnostics` is the only source, and the empty state says "for
  open files" because nothing aggregates project-wide diagnostics — a bare "no
  problems" would claim a completeness the client cannot see
  (`ui::screen_tests::the_problems_list_is_wired_to_the_open_tabs`).
- **The tab strip is the whole vocabulary.** Two names, two bodies; the negative
  half of the frame test proves the Problems empty state does not paint while
  Terminal is selected, so the strip cannot become always-on chrome.
- **`severity_style` was widened, not copied.** It became `pub(crate)` so the
  gutter and the Problems list share one severity-to-colour table — the
  alternative (moving `severity_label` into `editor_util`) was the same edit with
  more churn.

## 2026-11-20 — A fresh session is idle, and `Active` means a turn is in flight

SESSION-05 / plans 04-11 and 04-13. The invariant `04-UAT.md` test 13 broke, and
that phase 4 broke by making `Active` load-bearing: a status is a fact about a
turn, so a session that has never run one is `Idle`.

- **The status is written at creation, never inherited.**
  `PgStore::create_session` names the column and binds
  `status_to_str(SessionStatus::Idle)`, and migration `0005` also moves the
  column default to `idle`, because a lifecycle value must not come from a schema
  default. Both halves are asserted independently
  (`create_session_writes_idle_explicitly`), so a forgotten column cannot
  silently reintroduce `Active`.
- **Every reader already agreed; the writer did not.** The composer chip, the
  sidebar row, `is_streaming`, `send_plan`'s decision, the flush gate and
  `devcli`'s completion wait all read `Active` as "in flight", while
  `migrations/0001_init.sql` defaulted a new session to it. The enum's doc
  comment described the odd reading out and is corrected in
  `crates/protocol/src/model.rs` — a comment change only: no wire change, no
  additive requirement, no protocol version bump.
- **The client rule is correct and stays untouched.** `Active` alone queues even
  when nothing streams (T-04-31, `docs/decisions.md` `:1521-1546` and
  `:1747-1789`). A `streaming` gate strands the pre-first-token window and every
  inter-step gap, so the fix belongs where the invariant was broken; `send_plan`'s
  behaviour is unchanged and `an_idle_session_does_not_queue`,
  `an_active_session_queues_between_steps` and
  `the_send_decision_covers_every_branch` pass unmodified.
- **A restart is part of the invariant.** `PgStore::reset_orphaned_sessions` runs
  at the top of `AppState::assemble`, before `active_sessions` and the permission
  broker exist, and returns server-executed sessions from `active`,
  `waiting_for_permission` and `migrating` to `idle`
  (`a_restart_does_not_leave_a_server_session_busy`).
- **Device-assigned sessions are never rewritten.** Their executor owns the
  status and may still be running them, so the reset and the migration's backfill
  share one predicate, `executor_device_id IS NULL`; `handoff::reclaim_sessions`
  is what repairs those, on reap.
- **The migration's backfill is the same statement run once.** Deployment day is
  healed by `0005`, every later boot by the code copy; the code copy is the
  tested one, and each comment points at the other.
- **This one was phase 4's.** Plan 04-04 (`444a38f`) added `SendPlan::Queue`;
  phase 3 posted the first message directly, which is why the wedge appeared in
  this UAT and not before.

## 2026-11-20 — An accepted turn is marked active before it starts

SESSION-05 / plan 04-12. `maybe_start`'s window, and why it is a correctness
problem rather than a latency one.

- **Acceptance is the moment, not the agent loop.** `maybe_start` inserts into
  `active_sessions` and spawns, while `run_turn` spends seconds on config,
  providers, tooling, sync and the sandbox before `AgentLoop::run` publishes
  `Active`. In that window the client sees `Idle`, sends, and `maybe_start`
  refuses the message it will never re-read.
- **The write publishes, so a connected client hears it.** It goes through
  `ServerAgentStore::set_session_status`, which appends and publishes
  `SessionUpdated`; writing `state.store` directly would leave the feed stale.
  `an_accepted_turn_is_marked_active_before_it_runs` reads the hub with
  `try_recv` and never awaits, so it asserts the ordering rather than a timing.
- **A failed write is logged and the turn still runs.** `AgentLoop::run` writes
  the same status before the first model call anyway, and losing a message over a
  status write would be worse than a short idle window.
- **The refusal paths stay status-neutral.** No model, an online remote executor,
  or an already-running turn leave the status alone; a session that never runs
  must stay idle (`project_session_message_flow`), and a real turn's
  idle → active → idle loop is pinned from the event log
  (`a_turn_moves_the_session_from_idle_to_active_and_back`).

## 2026-11-20 — Selecting a session routes, including when it is already selected

FOUND-01 / plan 04-10, for `04-UAT.md` test 12. The CONVERSATIONS card's Open
button had two defects, and the route belongs in the method rather than at the
call sites.

- **Pre-existing, not a phase-4 regression.** The Open arm has never carried a
  route call since spec phase 6 (`6af4d84`, 2026-11-10); the sidebar arm worked
  only because it paired `select_session` with `router.go`. A reader who assumes
  this was a phase-4 regression will look in the wrong commit.
- **The route is the method's first statement** — before the already-selected
  guard. `select_session` early-returns for a session that is already selected,
  which is exactly the reported repro (the breadcrumb keeps `selected_session`,
  D-24), so a route call after the guard leaves the click with no field changed
  and no screen drawn (`the_conversation_open_button_opens_the_session`).
- **One writer per affordance.** `select_session` now routes for all four
  session-shaped call sites (Open, session created, startup restore, palette
  row), following `open_settings`; the sidebar's own `router.go` stays as a
  redundant, idempotent statement and the method's doc comment says so.
- **The palette's project row got its own call.** The project-shaped twin of the
  same omission; it is not centralised into `select_project` because the
  reconcile path calls that too, and a route from there would decide which screen
  a fresh start opens (`opening_a_session_from_the_palette_navigates`).
- **A restart now opens the restored session.** A deliberate, user-visible
  change: `reconcile_session` calls `select_session`, so a restart lands on the
  session screen instead of the project screen. Nothing persists a route, so
  nothing contradicts it, and this bullet is where a later reader finds the
  decision rather than the diff.

## 2026-11-20 — `chrono` stays, knowingly, with the migration tracked as its own phase

Gate finding at the close of phase 04. `mbx deny check` fails advisories on
RUSTSEC-2026-0543: `chrono 0.4.45` is unmaintained and **every** version is
affected, so there is no safe upgrade to take. Accepted with a documented ignore
rather than fixed here, because neither available remedy belongs in a UAT gap
closure.

- **This is the first `deny.toml` ignore that is not dev-only or GUI-transitive.**
  The five entries above it are `testcontainers`' tar implementation and the
  eframe/accesskit Linux at-spi split crates. `chrono` ships: it is a direct
  dependency of `crates/protocol`, `crates/storage`, `crates/sync`,
  `crates/agent`, `bins/server`, `bins/devcli` and `bins/client`. The ignore is
  therefore debt with a name, not a formality, and this entry is why it is
  visible.
- **It was invisible until this gate.** `04-VALIDATION.md` records that
  `cargo-deny` was not installed when phase 04 first closed, so the check had
  never actually run. Every earlier "gate green" claim in this phase's history
  predates the tool's availability; this is the first real advisory pass.
- **The fix is a wire change, not a dependency bump.** Both recommended
  alternatives (`jiff`, `time`) replace `chrono`'s `DateTime<Utc>` in
  `crates/protocol`'s message and event types, which is additive-rule territory
  under `AGENTS.md` and needs a protocol version bump plus a migration story for
  already-stored timestamps and any client holding a cached session. That is a
  phase, not a task.
- **Unmaintained is not vulnerable.** The advisory carries no CVE and no unsafe
  code claim; it is a maintenance signal. The risk accepted here is future
  unpatched bugs in time arithmetic, which is why the migration is tracked rather
  than dropped — see `.planning/phases/04-session-interaction-and-shell/deferred-items.md`.
- **A future reader should not re-litigate this by deleting the ignore.** If the
  migration lands, remove the entry in the same commit that removes the last
  `chrono` dependency; until then `mbx deny check` passing is the intended state.

## 2026-11-20 — The model is chosen on the session; a running turn keeps its own

SESSION-05 / SESSION-11 / inserted plan 04-15. The composer's model button had
shipped as a control that reported an action nobody handled, so the choice was
between deleting the affordance the design names (`docs/ui-design.md` §4.1) or
giving it the write path `ROADMAP.md`'s backlog already named
(`PATCH /sessions/{id}`). This records the second.

- **`sessions.model` is the one slot, and only a user writes it after
  creation.** `SessionRepository::set_session_model` is its only post-creation
  writer; the agent loop reads the row once per turn (`resolve_model_id` →
  `pick_model_id`) and never writes it, so a model that happens to run cannot
  overwrite a choice the user made.
- **The switch applies to the next turn, never the running one.** `run_inner`
  resolves the model once and reuses it for every step of that turn, and
  `run_turn` reloads the session when the next turn starts. That is the whole
  reason this needs no cancel route: changing the row mid-turn is inert until
  the turn ends. The picker says so in its own words — “Model for the next
  turn” — rather than leaving the user to infer it from a header that does not
  change.
- **The write goes through `ServerAgentStore`, like a status write.** A bare
  `PgStore` write would leave every other controller's feed stale, which the
  2026-11-20 status entry already made a rule. The row is authoritative and the
  `SessionUpdated` append is best-effort (warned, not fatal), matching
  `set_session_status`; the caller applies the returned row, so this controller
  does not depend on its own echo.
- **The body is double-optional: absent, `null` and a value are three different
  requests.** `UpdateSessionRequest { model: Option<Option<String>> }` with a
  local `double_option` deserializer: absent means “change nothing” (and the
  handler answers 400 rather than pretending to have done something), `null`
  clears back to the server default, a string sets it. A bare `Option<String>`
  cannot express the middle case, and “back to the default” is a real choice:
  the new-session dialog has offered it since 04-04.
- **Membership in the reported model list is not enforced.** An unknown
  `provider/model` is passed through, because `ProviderRegistry::resolve`
  synthesizes metadata for it and OpenCode accepts arbitrary qualified ids —
  validating here would invent a rule the provider layer does not have. Only
  whitespace is rejected, after trimming.
- **No protocol version bump.** `PROTOCOL_VERSION`'s own doc says added endpoints
  and optional fields alone do not require one, and no existing shape changed.
- **The selection is the session row; `last_model` is evidence, not the
  selection.** The header, composer chip and status bar read `Session.model`
  and print `server default` when it is `None`. `last_model` (the model of the
  last `Usage` event) survives only in the agent message header as `last ran
  …`, or `model not reported` when no turn has run. Before this, `last_model`
  stood in for the selection, so a session cleared to the default kept
  displaying the previous turn's model — a switch that visibly did nothing.
- **The picker is anchored on the design's model button, and its rows ask for
  the phone floor where they are drawn.** `ComposerAction` now carries the
  button's rect, so the popup hangs off the affordance rather than a new one;
  the rows are full-band, label-addressable, Tab-reachable and Space/Enter
  activatable, and their height comes from `primitives::touch_min_size` — the
  same reason `04-VERIFICATION.md` gap 1 exists, paid here instead of deferred.
- **Pulling SESSION-11 forward is a recorded scope amendment, not an oversight.**
  `ROADMAP.md`'s overview previously claimed no protocol or server work; it now
  names this one exception, and the backlog keeps the agent half and the
  `esc` interrupt. Leaving the lying button in place was the alternative, and
  this milestone's rule is that a control the backend cannot answer renders as
  an honest absence.

Known limitation, recorded in
`.planning/phases/04-session-interaction-and-shell/deferred-items.md` under
04-15: `maybe_start`'s guard is narrower than the resolution chain, so clearing
to “server default” on a server with no `SMUTJE_MODEL` stores the message and
starts nothing — the deliberate rule from 2026-11-18, unchanged here.

## 2026-11-20 — A permission is resolved by its event, never by its POST

SESSION-04 / `04-VERIFICATION.md` gap 3 (plan 04-16/T3). The answer POST's
success arm removed the prompt from `permissions`, but the reducer settles only
a prompt it still finds there, and `poll_session` polls that POST before
`live.poll` folds the event in the same frame — so the card could vanish one
frame before the event that titles it. UAT saw the event win 4/4 times, which
was the race being won, not the rule being enforced. The fix and its rule:

- **`PermissionResolved` is the sole authority for a permission's resolution.**
  The event moves the prompt into `resolved` with the decision, and the prompt
  is the only thing that can title the settled card. Nothing else may delete it.
- **The POST-success arm never deletes the prompt.** A 2xx is an acceptance, not
  a resolution. `permission_answers` still prunes on the prompt leaving
  `permissions`, but the event is now the only thing that removes it, so the
  optimistic answer lives exactly as long as the open card.
- **A lost event leaves the prompt open, not silently settled.** If the POST
  succeeds and the `PermissionResolved` never arrives, the prompt stays on
  screen with the user's own answer shown and no buttons. That is visible and
  recoverable; synthesising a settled card from the POST would fabricate a
  resolution the server never reported. A failed POST likewise removes nothing
  and keeps its toast — it is the only signal that the answer never left.
- **Pinned by `the_post_success_arm_leaves_the_prompt_for_the_event`**
  (`bins/client/src/ui/screen_tests.rs`): it drives a ready successful POST
  through `poll_session` first, then folds `PermissionResolved` through the same
  `SessionState::apply_payload_json` call `live.poll` makes, and asserts exactly
  one settled card carrying the decision, no open prompt, no answer button left,
  and the settled card still titled by the prompt's original text. The older
  `the_permission_answer_settles_the_card` keeps its job — the open-prompt click
  and the frame's settled copy — and cannot see this ordering.

## 2026-11-20 — A coverage walk measures a populated screen, per tab, by label

SESSION-09 / plan 04-16 T1+T1b. The 44 px phone floor had been "verified" twice by
a walk that visited two of seven tabs — and then, once it visited all seven, by a
walk whose Diff tab mounted no diff at all. Both times the test's name claimed
more than its body did.

- **Every `MobileTab` variant, both themes, per-tab non-vacuity.** The walk
  clicks each tab in the real strip (`click_phone_tab`; the strip is a horizontal
  `ScrollArea` and only consumes a *horizontal* wheel delta — the earlier
  vertical delta was a silent no-op, which is why `Terminal` looked unreachable)
  and asserts the app actually switched, so a tab that fails to mount cannot
  pass by contributing zero nodes.
- **The screen is populated before it is measured.** A diff card with hunks, a jj
  change and a reasoning block are seeded, because measuring an empty panel and
  calling it covered is how the tab escaped twice. Presence is asserted by label
  (`patch`, `Thinking`), not only by node count — a count cannot tell a diff card
  from a reload button.

- **The disclosures were already at the floor; the coverage was not.** Measured
  before fixing: every `CollapsingHeader` (`patch` ×2, `Thinking`) is 44 px at
  phone width because the phone theme sets `spacing.interact_size` and egui grows
  the header to it. No `primitives::disclosure` helper was added, because adding
  one would have been dead weight invented to fix a defect that did not exist.
  The sub-floor controls that *did* exist were the hand-drawn rows and
  `Button::small()` sites, each raised where it is drawn (file/dir rows 21 → 44,
  the reload/open/close buttons 23 → 44, including the desktop-only
  context-panel `×` fixed at the same drawing site).
- **What the walk does not measure is written down.** Diff line rows are one
  selectable label and reasoning prose lives inside its measured header, so
  neither is a target; the test doc says so rather than implying blanket
  coverage.

## 2026-11-20 — Queueing is arm-and-hold: the first enqueue arms the turn deadline

SESSION-05 / plan 04-16 T4. CR-03's double-Enter (send, then Enter again before
the POST resolves) queued the second message with `armed_at` set but no
`awaiting_turn_until`, so `flush_ready` saw `Idle` with no new checkpoint and the
idle fallback posted into the turn the first POST had just started; `maybe_start`
refused and the message was stored but never answered.

- **One rule, at the line that implements it:** whoever *first fills* the queue
  arms `awaiting_turn_until`, whichever arm of `send_plan` chose `Queue`. Later
  enqueues inherit the guard instead of refreshing it, mirroring `armed_at`, so
  the flush baseline cannot move under a running queue.
- **The guard is a liveness bound, not a block.** `observe_session` clears it
  when the turn goes live, and it expires on its own; the test proves both halves
  — nothing posts on the `Idle` frame, and the message still flushes once the
  turn's checkpoint arrives.
- **The queue gate was not narrowed to `streaming`** (that is T-04-31), and
  `send_plan`'s decisions are unchanged; only the arming moved.
- **A second door stays open and is named:** the queued-send *failure* arm clears
  the deadline on any `ApiError`, so an ambiguous failure (request delivered,
  response lost) can retry into the turn that POST started. Recorded in
  `deferred-items.md` under 04-16 rather than fixed here, because it is a second
  site with its own reproduction.

## 2026-11-21 — Focus mode unmounts the shell's side chrome, and that is an inference

The phase goal says "drop the surrounding chrome" (`.planning/ROADMAP.md` §Phase
5) and D-24 calls a full-screen destination a replacement, but `05-CONTEXT.md`
never says in so many words which panels go. An 880 px column beside a 300 px
sheet at 900 px leaves a sliver, so this is a judgement with tests rather than a
reading of the decision list.

- **One predicate, five mounts.** `ui_main.rs:49` sets `full_screen =
  self.router.screen() == Screen::AgentChat`; that one bool suppresses the left
  sidebar (`:126`), the right context panel (`:134`), the terminal (`:164`), the
  phone tab bar (`:70`) and the inline context strip and its overlay (`:213`,
  `:227`). The top bar stays because it carries the breadcrumb — the only exit
  (D-25) — and the status bar stays because it reports the server.
- **The absence is proved against a premise.**
  `the_compact_focus_frame_stacks_and_paints_no_context_strip` first shows
  `Screen::Session` at 800×900 painting `FILES` and a seeded-open `TODO` drawer,
  then asserts neither appears on `AgentChat`; without the premise the absence
  could pass because nothing had ever drawn there.
- **The geometry is the second witness.** `the_focus_column_is_clamped_and_centred`
  fails if the left panel is still mounted — its 40 px tolerance is stated so a
  route that kept the shell's sidebar (centre ≈ 690) cannot pass — and
  `the_focus_route_paints_no_panel_toggles` closes the other half: no control
  that would act on a panel this route does not mount.

## 2026-11-21 — Density is an argument to one painter, never a layout class

D-47 forbids a second walk and D-48 forbids a second style; a density that were
derived from width would have made the session screen compact by being narrow,
which D-30 refuses.

- **`Density::{Roomy, Compact}`** (`ui_session.rs:30-47`) is a `Copy` argument on
  `chat_items_ui`. Only two things read it: `row_gap()` (`space::P8` against
  `space::P4`) and the collapse decision in `tool_run_ui`. Type scale, roles,
  colours and the composer take no density argument, so compactness cannot leak
  into them.
- **Two call sites, one painter.** The session route passes `Density::Roomy`
  (`ui_session.rs:402`); the focus route passes `Density::Compact`
  (`ui_agent_chat.rs:254`). There is no `Density` on `ClientApp` to be set by a
  caller and forgotten.
- **Tests.** `a_compact_row_gap_is_tighter_than_the_roomy_one` fails if the two
  gaps coincide, and `the_session_route_keeps_its_roomy_card` fails if the default
  flips: `diff_card`'s body must paint on `Screen::Session` with nothing to click.

## 2026-11-21 — Only the two boxed presentations collapse, and `task` is exempt by name

D-49 says tool cards, tool lines and shell blocks render as one line in focus
mode, and that prose, thinking headers, task cards and the diff row keep their
shape. Read against `chat_stream::presentation`, that is three presentations and
one named exception — which is an ambiguity resolved by content, not preference.

- **A `Line` has nothing behind it.** `tool_run_ui` paints the full component for
  `Presentation::Line` at either density, so D-49's "tool lines become one-line
  summaries" is satisfied by leaving them alone; adding an expand affordance
  would invent a body that does not exist.
- **`task` is excluded by name, not by presentation.** `presentation("task", true)`
  is `Card`, so a presentation-only rule would have collapsed the subagent card —
  content this view exists to show. `collapses_in_compact`
  (`ui_session.rs:1326-1334`) asks `(tool, presentation)` and names `task`.
- **Tests.** `a_task_card_keeps_its_card_shape_in_compact_density` is the
  exception's proof; `a_click_on_a_collapsed_row_expands_the_full_component`
  covers the `Card` side (collapsed summary, click, the same component in place,
  click again), and the `Shell` side shares that branch.

## 2026-11-21 — A collapsed row's open state is an absolute egui id keyed by `ItemKey`, and dies with the process

D-50 and D-53 want per-row state that survives scrolling, a commit, a route
change and a session switch inside the process, and resets on relaunch.

- **Absolute, not route-salted.** `ui.make_persistent_id` is salted by the route
  root's `push_id(screen)`, which would key two routes' rows apart and lose the
  state on the very route change D-50 asks it to survive. Both rules use
  `egui::Id::unique(("focus-row-open", key))` (`ui_session.rs:1053`) and
  `Id::unique(("thinking-open", key))` (`ui_session.rs:900`) — `Id::new` is
  deprecated in egui 0.37 and is literally `Id::unique`.
- **Temp storage only.** Both use `get_temp`/`insert_temp`, and nothing in
  `state.rs` names either key: the value is never written to `Persisted`, so a
  relaunch begins with every block folded.
- **Tests.** `a_click_on_a_collapsed_row_expands_the_full_component` opens,
  closes and reopens inside one harness (a fresh harness would forget the state,
  which is the lifetime being asserted), and
  `a_relaunched_app_starts_with_every_thinking_block_collapsed` builds a new app
  over the same session and finds no remembered openness.

## 2026-11-21 — "Usage has arrived" is `total_tokens() > 0`, and the window belongs to the model that spent the tokens

D-45 bans an invented percentage, and a plausible one is easiest to invent after a
mid-session model change: `usage` from model A printed against model B's window is
a fact about neither.

- **One rule, no cross-fallback.** `model_window` (`ui/chat_sidebar.rs:107-141`)
  resolves `last_model` whenever `usage.total_tokens() > 0`, and the session
  selection only before any usage has arrived. A `last_model` that no longer
  resolves yields `None`, not the selection's window.
- **Both halves are required.** `context_label` (`ui/chat_sidebar.rs:157-163`)
  returns `context not reported` unless the window *and* a usage event resolve,
  and `context_rows` repeats the rule so the header and the sheet cannot disagree
  (D-51). A known window with no price says `cost not reported`
  (`cost_phrase`, `:253-259`) rather than `format_cost(None)`'s `$—` or `$0.000`.
- **The numerator was still wrong here, and verification found it.** This entry
  fixed the denominator (`last_model`'s window) while the numerator stayed the
  session-cumulative `usage` — so a switch to a *smaller* window still produced
  a plausible, larger percentage. 05-07 separates the accumulators; see the
  entry below. A percentage above 100 is now at worst one call's genuine
  overrun (its own doc says a call that overran reads `104 %`); what it can no
  longer be is a session sum divided by one model's window.
- **`$0.210` where §4.2 prints `$0.21`.** The third decimal is
  `ui::text::format_cost`'s (`ui/text.rs:31-37`), which every other cost in the
  client already uses; a second money formatter for one header would be exactly
  the drift this milestone keeps paying for, and the extra digit rounds the same
  number rather than claiming a different one.
- **Tests.** `context_label_says_not_reported_without_both_halves`,
  `model_window_follows_the_model_that_spent_the_tokens` (selection B,
  `last_model` A, usage > 0 → A's window), and
  `the_focus_header_reports_context_or_says_it_is_not_reported`, which pins the
  literal `42% · $0.210` inside the header band and a `not reported` frame with no
  `%` anywhere.

## 2026-11-21 — An empty live-diff map is `not reported`, and a reported state's dot carries §2.1's tone

Absence and presence are both claims, and this milestone bans a claim the system
cannot make: a blank where nothing changed reads as "no changes", and a red dot
beside "offline" reads as "failed".

- **An empty map is not evidence.** `live_diffs` is in-memory and per-turn, so a
  session whose changes were not streamed here looks identical to one that
  changed nothing. `modified_rows` (`ui/chat_sidebar.rs:234-249`) returns one
  `Row::not_reported()` rather than "no files changed".
- **The same rule drops two §4.2 rows.** Nothing reports an auto-compact
  threshold (the model's window is not it) and nothing reports a sandbox meta
  line, so both are absent rather than hard-coded — recorded in `context_rows`'
  own doc (`ui/chat_sidebar.rs:170-173`), with
  `the_sparse_focus_frame_prints_no_percentage` failing if a `0%` appears.
- **A dot is a live claim, so its tone is §2.1's.** `Offline` is
  `StatusTone::Idle`, **not** `Bad` (`running_rows`, `ui/chat_sidebar.rs:208-226`):
  §2.1 draws offline at `text.faint` and reserves `danger` for a failure; an
  executor that is simply not attached has not failed, and a red dot would say it
  had.
- **Tests.** `modified_rows_count_the_live_diffs`,
  `the_sparse_focus_fixture_has_nothing_to_report`,
  `running_rows_name_the_device_and_the_state` (all three executor states plus
  the tone each carries), and `the_blind_sections_carry_no_status_tone` for
  LSP/MCP and presence, whose rows are words with no dot painter at all.

## 2026-11-21 — The sheet stacks below the conversation below 900 px, not only below 600

The design says the sidebar "wraps below on narrow windows"; `05-CONTEXT.md`
fixes the 390 case (D-54) and leaves the breakpoint to planning. This is the
second inference, and the one most likely to be re-litigated.

- **One breakpoint, the shell's own.** `agent_chat_route`
  (`ui_agent_chat.rs:107-124`) asks `LayoutClass::from_width`, and only
  `Desktop` gets a `Panel::right`; `Compact` and `Phone` stack the sheet inside
  the transcript's `ScrollArea`. `router.rs:64` fixes 900 as the boundary and
  `layout_class_splits_at_600_and_900` pins 900 → `Desktop`.
- **Why not 600.** With a 300 px sheet mounted, a 900 px window leaves the column
  600 px — less than its 880 px clamp — so every width from 600 to 899 would
  carry a sheet that shrinks the conversation it describes. Stacking at the class
  boundary reuses D-28's derivation instead of inventing a threshold.
- **Tests.** `the_compact_focus_frame_stacks_and_paints_no_context_strip` asserts
  the 800×900 case is `LayoutClass::Compact` and the sheet sits at the composer's
  gutter; `the_sidebar_sits_right_of_the_column_at_desktop_and_below_it_at_phone`
  asserts beside at 1440 and below at 390.

## 2026-11-21 — The session-header control says `FOCUS` and is named "Focus mode"

D-44 needs a control in the session header, and the agent's discretion was "an
icon with an accessible name or a labelled control, as long as it meets the 44 px
floor at phone width".

- **Code.** `ui_session.rs:325-339`: a `.small()` button reading `FOCUS` with
  `.min_size(primitives::touch_min_size(ui))`, announced as `"Focus mode"` through
  `widget_info`, clicking through to `router.go(Screen::AgentChat)`. The visible
  word is short because the phone header already carries two reconnect controls
  and a status chip; the accessible name is the full phrase so the frame test and
  a screen reader address one control.
- **The second entry point stays the palette's.** `PaletteActionKind::AgentChat`
  (`ui_main.rs:1704`) already routed here; it is covered by `ui_main::tests` and
  named rather than duplicated.
- **Test.** `focus_mode_opens_from_the_session_header_and_escape_does_not_close_it`
  finds the control by its accessible name (`label_center("Focus mode")`) at both
  1440 and 390 and requires the click to land on `Screen::AgentChat`. Plan 05-06
  repaired its Escape half: `frame_ui` never calls `handle_shortcuts` (its owner
  is `eframe::App::ui`), so the press now drives `app.handle_shortcuts(ui.ctx())`
  first; with Escape temporarily wired to leave the route the test fails with
  `1440×900: Escape must not close focus mode … left: Session, right: AgentChat`.

## 2026-11-21 — §4.2's live status line ships from a call in flight, and that is not the claim SESSION-06 removed

`05-CONTEXT.md` never decided this row. The design draws "● Writing
docs/decisions.md…" at the end of the focus column, and Phase 5 paints it, so it
is recorded as a decision rather than left as a silent addition. Its source is
`chat_stream::in_flight` (`chat_stream.rs:407-447`): the newest `Part::ToolCall`
that no `Part::ToolResult` answers, that **no `Part::Text` or `Part::Reasoning`
has overtaken** (the flag resets on a newer call), and that belongs to a session
the server still reports `Active`. The prose clause is what stops a call left
unanswered by a finished turn from claiming the line at the start of the next
one.

- **The sentence is the call's own tool and target** (`activity_label`,
  `ui_agent_chat.rs:302-314`): `Writing <path>…` for the write family, `Reading
  <path>…` for `read`, `Running bash…` for a shell call (its command line is long
  and changes as the agent retries), and `Running <tool>…` when the input carries
  no usable target — never a path derived from anywhere else. Deliberately not
  `ui_session::tool_target`, whose tool-name fallback would turn an opaque input
  into `Writing edit…`.
- **One renderer, not two.** The row is `ui::message::live_status`
  (`ui/message.rs:123-135`), the gallery's "live status line with a pulsing dot":
  it paints the accent circle and the sentence in one call, and `activity_line`
  returns before either when the label is empty, so a dot without a sentence is
  unreachable. `phase` is the constant `0.25`, which lands on full accent through
  the component's own `0.45 + 0.55·|sin(phase·τ)|` — §4.2's pulse is motion, and
  A11Y-05 (Phase 9) owns motion and reduced motion.
- **Absence is painted by not painting.** Idle, between steps, completed,
  prose-only and waiting-for-permission frames draw neither the sentence nor the
  dot. Because `in_flight` is `None` while the session is
  `WaitingForPermission`, the line and a permission prompt can never co-exist,
  which is why it sits above the prompt in the composer panel.
- **Why this is not SESSION-06's removed `· streaming`.** That suffix was inferred
  *from streamed prose* — true before the first token, false while text arrived
  (the entry above, 2026-11-17). This line is derived from a part that exists on
  the wire (a call with no result) and gated on the server's `Active` status: a
  fact about a request, not a guess about typing.
- **Tests.** `an_activity_label_uses_the_tools_own_target_and_never_a_guess`
  (seven cases, including both `None` targets and an unknown MCP tool),
  `the_activity_line_names_the_tool_in_flight` (the dot is measured as exactly
  one non-text shape leaving with the sentence, and a newer `edit` call takes the
  line), `an_idle_or_prose_only_frame_paints_no_activity_line` (four frames; the
  shape delta in three, text-only in the permission frame because that frame
  mounts buttons), and
  `in_flight_is_only_a_call_no_result_answers_on_an_active_session` for the
  source's own rule.

## 2026-11-21 — The context figure is the last call's occupancy; the money is the session's spend

CHAT-02 / gap-closure plan 05-07, found by `05-VERIFICATION.md` (26/27). The
percentage had the right denominator and the wrong numerator: `SessionState.usage`
adds **every** `Usage` event, and the server emits one per provider call, so after
the mid-session model switch shipped in 04-15 the header divided model A's spent
tokens by model B's window. Every test passed because every fixture folded one
`Usage` event — the suite agreed with the bug.

- **Two accumulators, deliberately.** `SessionState.usage` adds (the session's
  spend, used by `spent $…` and the status bar's meter); `SessionState.last_usage`
  is **assigned** (`reducer.rs`'s `Usage` arm). A session's spend is a session
  fact; a call's context is a call fact, and mixing them is how a measurement
  becomes a fabrication.
- **Occupancy reads `last_usage`.** The header's percentage, the `X of Y tokens`
  row and the `% of window` row all take `last_usage.total_tokens()`;
  `model_window` resolves its denominator from the same event, so both halves
  describe one call. `context_percent` is pure over `(tokens, window)` so every
  call site must name its accumulator — a caller cannot silently pass the sum.
- **Money stays cumulative.** `spent $0.710` and the header's money half read
  `usage.cost_usd`. The two halves of `42% · $0.210` may come from different
  accumulators; a seam test pins that they do (`context_rows_keep_the_live_context_and_the_cumulative_cost_apart`).
- **A percentage above 100 now means this call overran its own window.** The fixture
  `focus_after_model_switch` (A 84k/200k, then B 5k/100k) prints `5% · $0.710`,
  and reverting the caller to the session sum prints `89% · $0.710` — the
  observed must-fail in `05-07-SUMMARY.md`.

## 2026-11-26 — A boot that heals a session also closes its open permission prompts

The permission broker holds pending prompts in memory only. `assemble` already
resets sessions a previous process left `active`, `waiting_for_permission` or
`migrating` to `idle`, deliberately silently (no `SessionUpdated` at boot), but
that reset alone leaves the event log with a `PermissionAsked` and no
`PermissionResolved`. A client replaying the log therefore paints a prompt card
whose answer the new process cannot find, so `POST …/permissions/{id}` returns
404 and the card sticks.

- **Boot healing now appends a `DenyOnce` resolution for every unresolved
  prompt** in a session it is about to reset. The turn is dead and the broker
  starts empty, so nothing can answer it; the resolution event is the only
  thing that can settle a replayed card. `DenyOnce` is the safe choice and what
  the broker itself falls back to when an answer is lost.
- **The scan runs before the reset, over the same predicate.** The new
  `PgStore::orphaned_session_ids` reads the still-mid-turn ids before
  `reset_orphaned_sessions` flips them to `idle`. Both predicates, and the
  one-shot migration, must change together.
- **No hub publish from the repair.** `assemble` runs before any controller can
  subscribe, and the database event log is what a replay reads. The status
  reset itself still publishes nothing; that decision is unchanged.
- **A 404 on the answer route is the client's "no longer pending".** The card
  and its optimistic answer are dropped and an info toast says so, instead of
  the generic answer-failure toast that leaves the user retrying a prompt no
  process is holding. This also covers a prompt that timed out on the server
  before any restart.

The residual is by design: a prompt cannot survive a restart, so the answer the
user was about to give is lost and the tool call is denied. Recorded in
`.planning/phases/04-session-interaction-and-shell/deferred-items.md`.

### 2026-11-26 — A healed log must record the status, and the candidate query is a filter

The first cut of the boot repair above appended only `PermissionResolved`, but
the client replays `SessionUpdated`, not the session row. A session whose log
ended at an old `SessionUpdated(waiting_for_permission)` still looked like it was
waiting after the card disappeared, and `flush_ready` kept queueing new messages
forever. The repair now appends a `SessionUpdated` carrying the current
(post-reset) row for every session where it closed at least one prompt, so a
replay ends at the true `idle`.

- **The scan must also see sessions that are already `idle`.** `orphaned_
  session_ids` only knows active/waiting/migrating rows, which misses legacy
  state and any future path that idles a session without settling its prompt.
  `PgStore::dangling_permission_ask_session_ids` adds the rows whose most recent
  permission event is an ask, and the boot path unions the two sets.
- **The window query is a candidate filter, not the source of truth.** Asks are
  sequential, so "newest permission event is an ask" is the cheap necessary
  condition. The per-session event scan (keeping only genuinely unresolved
  requests) is still the authority; a false positive costs one scan and appends
  nothing.
- **The cost, honestly:** one window query over `event_log` per boot, then one
  full event-log scan per candidate session. The second is the same scan the
  original repair already did for orphaned rows.
- **The repair stays idempotent.** After the first boot the newest permission
  event is the appended resolution and the row is `idle`, so a second boot
  appends neither a resolution nor a status.
- **Still no hub publish.** This remains a boot-time log append; `assemble`
  runs before any controller can subscribe.

## 2026-11-26 — Permission prompts are transcript rows; D-41's prompt placement is superseded by directive

D-41 (`.planning/phases/03-session-transcript/03-CONTEXT.md`) drew open,
user-actionable state as chrome: the pending permission prompt was pinned
between the transcript and the composer, outside the `ScrollArea`, on the
reason that "the one thing a user must answer cannot be something they have to
hunt for". The user has overridden that explicitly — prompts should appear
inline from now on — so this is a deliberate change to a recorded decision,
not a regression. What stands of D-41: history is items (as amended by D-43),
and the todo list stays a context-panel snapshot. Only the prompt's placement
changes. `docs/ui-design.md` never stated the pinned behaviour; §6 already
says prompts "appear inline in chat on every controller", so the screen is now
consistent with the contract and the visual language is untouched.

- **The prompt sits with the tool call it interrupts.**
  `chat_stream::items` emits a `StreamItem::Permission` immediately after the
  part it interrupted, so the order is a property of the item list rather than
  of a second painter (this superseded the first implementation, where
  `permission_rows_ui` appended the rows after every message). Open prompts come
  from `session.permissions` with their anchors, settled cards from
  `session.resolved`, and a prompt whose anchored part is gone falls back to the
  transcript's end. `last_rect` follows the last painted row, prompt rows
  included, so `stick_to_bottom` and the jump control behave as they do for
  messages. The pinned call and its D-41 comment are deleted; exactly one prompt
  paints.
- **"Cannot hunt for it" is answered by the scroll contract, not by pinning.**
  At the bottom, `stick_to_bottom(true)` keeps the newest rows — the prompt
  among them — in view the way streamed tokens always have. Scrolled up, the
  jump control is the way back, and its target now ends at the prompt.
- **A prompt never arms the reader's jump flag.** The choice then was arming
  `jump_to_latest` when a prompt appears versus leaving the jump control; the
  recorded rules pick the second. D-27, as recorded, governs Esc and modals
  only — no scroll rule exists under it — but UI-design §6's "controller
  reconnect replays missed events without a visible jump" and SESSION-07's
  stick-only-when-already-at-bottom contract both govern ordinary content. A
  prompt's own arrival reveals itself once (amended below, same day); the
  jump flag stays the user's control.
- **Answers dispatch after the pass, not during paint.** The rows painter
  collects picks and `session_view` posts them once the scroll area has let
  `self` go — the same frame the click landed on, with `permission_answers`
  showing the optimistic card as before.
- **The diagnostic stays chrome.** "The executor is waiting for a permission
  answer that is not in this stream." keeps its notice-banner slot, the
  composer panel is untouched, and the "N permission(s) pending" status label
  beside it stays. The trade-off, named honestly: scrolled up, the floating
  jump control can now overlap prompt-card content near the viewport's bottom
  right instead of floating beside chrome — the overlay has always floated
  over transcript rows, so this is the existing behaviour reaching more rows,
  not a new one.
- **The frame guard inverted.** `a_pending_permission_stays_out_of_the_scroll_area`
  — written to catch exactly this move — is now
  `a_pending_permission_paints_as_the_transcripts_final_row`: the prompt
  paints below the newest stream row, above the composer, exactly once
  (`Role::Label`-counted, since egui files one paint as both a `Label` and a
  `TextRun` node), at 1440×900 and 390×844 in both themes.

### 2026-11-26 — An arriving ask is the one arrival that moves the view, and the landing is instant

Same-day follow-up from the same user: inline was the right slot, but the ask
"do[es] not appear at the bottom of the chat and stay in the position they
should have been in" — a prompt must be *brought* to the bottom of the chat
when it arrives. Measured before fixing, on a transcript taller than the
viewport (mid_stream plus 40 notes, view 240 pt up at 1440×900): after the ask
arrived the recorded offset was unchanged (5615.94 → 5615.94), the ask's title
did not paint below the fold, and only a stub AccessKit node registered at a
position past the scroll clip — so the row was exactly where it belonged and
the viewport simply never went to it.

- **The reveal is per-visit, armed once.** `ClientApp::reveal_arm` keeps the
  open request ids the transcript has shown for the selected session
  (`transcript_prompts_seen`); an id not seen there arms a pending reveal that
  rides the pass to the transcript's end, aligned to the bottom. Ordinary
  stream rows and settled cards never arm it — SESSION-07's stick-only
  contract and the jump control still govern them. The arm is once per id, so
  a reader who scrolls away afterwards is never dragged back; the frame's own
  scroll delta (`smooth_scroll_delta`) cancels a live reveal before it moves
  anything, which is the escape hatch; switching sessions clears both the
  seen set and the flight (nothing else in the client resets `transcript` on
  a switch — the per-session offset only lives in egui's id-salted memory),
  so returning to a session with a pending ask reveals it once more.
- **Measured, twice over, why the landing is instant**
  (`ScrollArea::animated(false)`): a target computed on the mount frame is
  stale by the next one — the viewport shrinks under it (at 1440×900 the
  scroll area measured 693 pt tall before the persisted panel preferences
  materialized and 496 pt after; 544 → 310 at 390×844), and a streaming turn
  grows the end beneath any fixed target. The first cut's animated ride
  landed 193 pt short at 1440 with the jump overlay wedged on; and while an
  `offset_target` is pending, egui suppresses both its own sticky end-follow
  and the stuck recompute, so the mount that armed while the content was
  short never re-stuck at all (measured: offset frozen at 0 while the
  transcript outgrew the viewport). Instant targets land inside the pass that
  sets them, the sticky flag stays maintained every frame, and a reveal
  cannot be outrun.
- **The jump control snaps now, by the same flag.** Its `scroll_to_rect`
  rides the same instant path. The glide was the area default, and keeping it
  pending was the measured defect; a click that means "land me at the
  bottom" loses little by not easing, and the bound-and-settle helper still
  guards regressions. The trade-off is named here rather than smuggled.
- **The paint follows the state by one pass.** egui applies a scroll target
  after building the content `Ui`, so the pass that lands still paints the
  old offset. Prompt-bearing renders observe the landed frame on a second
  settle (`Harness::render_settled`); with the landing the ask's title sits
  inside the scroll viewport at both sizes (390×844: y 272–298 inside
  `[116, 426]` once the view has landed at the transcript's end).
- **Tests.** `a_prompt_arriving_scrolled_up_leaves_the_view_and_reaches_the_prompt`
  asserted the old no-move rule; it now asserts the opposite as
  `a_prompt_arrival_reveals_itself_at_the_bottom_even_when_scrolled_up`: the
  view at the bottom, the ask painted and inside the viewport, the control
  gone, and an already-revealed ask not re-yanking.
  `scrolling_up_stops_the_follow_and_new_output_does_not_move_the_view` still
  pins that ordinary rows never move a scrolled-up view;
  `returning_to_a_session_reveals_its_prompt_once_more` pins the switch
  reset; `a_prompt_arriving_at_the_bottom_stays_stuck` pins that an arrival
  while reading the bottom breaks neither stick nor the reveal. The row
  placement is unchanged.


### 2026-11-26 — A prompt anchors where it was asked, and an idle turn clears it

Same-day follow-up from a screenshot of the running client: an **idle** session
whose transcript ended with the assistant's final message, with three settled
cards ("use tool `list`", "run `ls -la`", "write index.html") stacked *below*
that message. Two independent defects produced it, and the screenshot is the
evidence for both.

- **The settled pile never cleared on a non-jj project.** The reducer cleared
  `SessionState::resolved` only in the `SyncCheckpoint` arm, but the server
  emits `SyncCheckpoint` only when the session is synced and the project is a
  jj repo. This repository emits none, so the cards survived every turn. The
  `SessionUpdated` arm now clears `resolved` (and the anchor map) when the
  incoming status is `Idle`: an idle session cannot be showing "what you just
  answered", and an answer belongs to the turn that asked it. `SyncCheckpoint`
  keeps its clear and `MAX_SETTLED_PERMISSIONS` keeps its cap; both remain as
  belt and braces. `Active` and `WaitingForPermission` deliberately keep the
  cards — the turn is still live there, and `the_permission_answer_settles_the_card`
  depends on reading the settled card before the session idles.
- **The card was painted after every stream item.** `permission_rows_ui` ran
  once after `chat_items_ui`, so *all* prompts — open and settled — floated at
  the transcript's end. The row now belongs to the derived stream:
  `PermissionAsked` stamps the last part of the last message at that moment
  (`PermissionAnchor { message, part, seq }`, keyed by request id in
  `permission_anchors`); `PermissionResolved` moves the anchor onto
  `ResolvedPermission::anchor` and drops the map entry, and `chat_stream::items`
  emits `StreamItem::Permission` immediately after that part's row, in `seq`
  (ask) order. A prompt with no anchor keeps the old placement at the end.
  Applying events in order makes this deterministic under replay, so a cold
  open and a live turn compute the same position.
- **No protocol change.** The ask still carries no position, exactly like the
  compaction marker; the client infers it from the transcript it has already
  folded. `ItemKey::Permission` hashes the request id so the row keeps one egui
  id across the open → settled move without making `ItemKey` own a `String`.
- **The reveal follows the card, not the end.** `reveal_arm` now returns the
  request id it armed (`transcript_reveal_target`), `chat_items_ui` captures
  that card's rect while painting, and the scroll area targets it with
  `Align::BOTTOM` until the card is inside the recorded viewport. When the card
  is the transcript's final item the target is the end (card plus its 12 pt
  tail), so a reader already at the bottom stays stuck instead of flashing the
  jump control; the once-per-id, cancel-on-scroll, reset-on-switch rules are
  unchanged. Ordinary rows never arm it.
- **Tests.** `an_anchored_prompt_paints_right_after_its_part`,
  `settled_prompts_on_one_part_keep_their_ask_order`,
  `a_settled_card_keeps_the_anchor_it_was_asked_at`, and
  `settled_cards_survive_a_live_turn_but_not_an_idle_session` pin the state.
  The frame test that would have caught the screenshot is
  `a_permission_card_paints_between_the_part_it_interrupted_and_later_messages`:
  a tool call P, an ask after it, an assistant message M created after the ask;
  the card must paint below P's row and above M's. The mixed settled/open frame
  test is now `settled_permissions_paint_as_rows_in_ask_order` (the settled asks
  happened first, so they sit above the later open ask).
- **The fixture moved with the behaviour.** `seed_permission_resolved` anchors
  its two cards to the last part of `mid_stream` (message 12's `FileDiff`,
  seq 0 and 1) instead of leaving them unanchored, so the representative state
  exercises the anchored path rather than the legacy end placement.

## 2026-11-26 — Cancelling a running turn, delivered early

The roadmap parked the `esc` interrupt as part of the v1.x protocol batch. The
behaviour is useful now, so it ships early without the wire-format half of that
batch.

- **The route is additive.** `POST /api/v1/sessions/{session_id}/cancel`
  returns `204 No Content` for a signalled turn and `409 Conflict` with
  `{"code":"no_turn", …}` when the session has none. The route, the request
  body (none), and the responses are the only API surface.
- **No status and no version change.** A stopped turn is `Idle`. There is no
  `cancelled` status, so protocol version stays where it was and old clients
  keep working unchanged.
- **Cooperative token, no new dependency.** `smutje_agent::Cancellation` is an
  `AtomicBool` plus `tokio::sync::Notify`. The loop checks it at each step
  boundary (before the model call and before executing tools) and races
  `stream.next()` against `cancelled()`, so a mid-stream stop is prompt without
  `tokio-util`. `AgentLoop::new` defaults to a fresh, never-cancelled token;
  only the server opts in with `with_cancellation`.
- **Partial output stays.** A cancel commits the assistant message as it stood
  (text, reasoning, any tool calls already streamed) before returning
  `AgentError::Cancelled`. The server treats that error as a clean stop: it
  writes `Idle` and appends no `Agent error:` line. A client replays the same
  partial deltas it saw live.
- **Prompts deny on cancel.** A turn parked in `ServerPermissionBroker::ask`
  cannot observe the token until the prompt settles, so the cancel route calls
  `deny_pending(session_id, DenyOnce)` first. It removes every prompt for that
  session, appends and publishes the `PermissionResolved`, and tells the
  awakened `ask` not to log a second resolution. `DenyOnce` is the safe answer:
  the tool never ran, and it is the broker's existing lost-answer fallback.
- **Client.** The composer shows a danger `Stop` beside `Send` only while the
  session is `Active` (or streaming), and Esc stops the running turn when
  nothing else owns the key: no dialog, palette, focused editor, or
  mention/slash popup. The status is never flipped locally; the server's
  `SessionUpdated` is the authority. `cancel_session` now returns
  `CancelOutcome::{Stopped, AlreadyEnded}` rather than `()`: `204` means the
  server signalled a turn ("Stopping…"), `409` means it signalled nothing
  ("That turn had already ended."). Collapsing both to success and always
  toasting "Stopping…" was the false confirmation.
- **Device-executed turns cancel in-process.** When `act_as_executor` is on,
  the server assigns the session to this device; the turn runs in the client's
  executor and the server's `maybe_start` skips it, so it is never in the
  server's `active_turns` and its cancel route answers `409 no_turn`. The
  executor runtime therefore keeps a per-session registry of
  `smutje_agent::Cancellation` tokens (`ExecutorHandle::cancel`), and
  `cancel_turn` asks that handle first: a local token is signalled and no HTTP
  request is made, so Stop actually reaches the turn. The token is removed
  when its task ends (success, error, or cancel), so a later Stop on a finished
  session falls back to the server route instead of claiming a stop. Cancelled
  turns write `Idle` and append no error line, like the server's own path. The
  server route remains authoritative only for server-executed turns; a
  controller on another device still cannot stop a device-executed turn yet
  (backlog: a server-relayed executor cancel).
- **Tests.** Agent: `a_cancelled_turn_stops_before_the_first_model_call` and
  `cancelling_mid_stream_stops_and_keeps_the_partial_message` (a provider that
  yields one event then parks). Server:
  `cancelling_a_running_turn_signals_its_token`,
  `cancelling_without_a_running_turn_is_conflict_with_no_turn_code`, and
  `deny_pending_unblocks_a_parked_permission_prompt`. Client:
  `stop_is_shown_only_while_a_turn_is_running`,
  `escape_cancels_a_running_turn_when_nothing_else_is_open`,
  `escape_is_not_taken_from_an_open_dialog`,
  `escape_is_not_taken_from_the_composer_popup`,
  `escape_does_not_cancel_an_idle_session`,
  `the_stop_control_posts_the_cancel_route`,
  `a_cancel_success_toasts_and_leaves_the_status_to_the_server`,
  `a_cancel_that_found_no_turn_says_it_had_already_ended`,
  `cancel_turn_signals_the_local_executor_without_posting`,
  `a_registered_turn_can_be_cancelled_and_a_finished_one_cannot`, and
  `cancel_session_treats_conflict_as_already_stopped`.
- **This supersedes the 2026-11-17 "`esc interrupt` is gone" decision.** The
  copy rule existed because no route backed the key; the route exists now, so
  the agent-chat key hints advertise `esc interrupt` again. The placeholder's
  `! for shell` removal is unrelated and stays.

## 2026-11-26 — The boot heal records the status of every session it resets

The heal already appended a `SessionUpdated` for sessions whose permission
prompt it closed, because a replay would otherwise stop at the stale
`waiting_for_permission`. The same is true of every session the status reset
touches: a dead turn's `active`/`migrating` row is healed to `idle`, but a
controller replays events, not the row, so it kept the dead turn's status and
queued every new message — Stop then honestly reported "already ended" over a
status that still said running.

So the boot now appends the post-reset row for the union of the status-reset
ids and the prompt-healed ids. Still log-only (no hub publish: no controller
can be subscribed during `assemble`), still idempotent (a healed row is no
longer orphaned on the next boot), and the 2026-11-18 "silent reset" rule is
superseded for exactly this reason: silence is invisible to a replay.

## 2026-11-26 — The cook is a status-driven overlay, not chrome and not an activity inference

The session screen now paints the painted Smutje (`ui::cook`, ported from
`animation-sample/Cooking.dc.html`) while a turn runs. It is a single
`SessionStatus`-driven overlay, never a reading of streamed text: the 2026-11-26
rule that the server-reported status is the only activity signal stands, and an
inferred suffix was already removed for being true before the first token and
false while text streamed.

- **Visible only while a turn exists.** The caller shows it for
  `CookState::Running` (`Active`) and `CookState::Waiting`
  (`WaitingForPermission`), and not for `Resting` (`Idle`, `Migrating`,
  `Archived`). `cook::show` would paint the resting pose if called, so the
  policy lives at the call site: an idle screen must not carry a mascot badge.
  `Migrating` deliberately has no invented motion.
- **It is an overlay over the transcript, not a row.** `cook::rect(inner)` is
  computed from the scroll area's `inner_rect` and painted after the scroll
  area, so the badge floats and does not scroll away. The transcript's trailing
  space is `cook::CLEARANCE` (`SIZE + EDGE_GAP + space::P8`) while it is visible,
  replacing the fixed `space::P12`; on an idle screen the old tail is kept, so
  there is no 100 pt hole. Because the tail is scroll content, it is also part
  of the jump target, and the transcript can still reach `at_bottom`.
- **The cook owns the bottom-right corner; the jump control yields.**
  `cook::jump_rect` shifts the "↓ latest" control left of the badge in the same
  bottom lane, so the two overlays never stack. When the cook is hidden the jump
  control keeps its previous placement.
- **Non-interactive, with a name.** `Sense::hover` keeps the pointer working
  underneath; the AccessKit node is `Role::Image` labelled `Smutje is cooking`,
  `Smutje is waiting for you`, or (the resting pose, never painted by the
  session) `Smutje is idle`. Only `Running` requests a repaint; every still
  state costs nothing per frame.
- **Reduced motion is a switch with no signal yet.** `cook::animating` gates the
  loop and `cook::reduced_motion` currently returns `false`, so the widget
  passes `0`/static nowhere yet. A11Y-05 owns the real platform/OS signal; the
  switch is the one place to thread it through. State changes still ease via
  `animate_bool_with_time` (a 250 ms border tint, not a loop).
- **The palette is illustration, not tokens.** `BRAND_PEACH`,
  `BRAND_PEACH_SHADE`, `BRAND_PANCAKE`, `BRAND_PANCAKE_CRUST`,
  `BRAND_PANCAKE_SHINE`, and `BRAND_BLUSH` are illustration colours in
  `theme.rs`, deliberately outside the `Colors` contrast table and not to be
  folded into the token system. `BRAND_BLUSH` is pre-blended there because a
  half-transparent accent at the paint site would need a forbidden four-channel
  constructor: the sample paints the rust accent (`#B7410E`) at 35 % over the
  peach face (`#F2C8A0`), and sRGB blending gives
  `0.65·(242, 200, 160) + 0.35·(183, 65, 14) = #DD996D`. The face is the same
  peach in both themes, so one fixed colour reads as a cheek in both.
- **Tests.** `ui::cook`'s own unit tests cover the status mapping, the still
  poses, the loop, the pose bounds, the shared bottom lane, the clearance, and
  the accessible names. The frame tests in `ui/screen_tests.rs` are
  `the_cook_paints_only_while_a_turn_exists` (Active → `Smutje is cooking`,
  Waiting → `Smutje is waiting for you`, Idle → no cook node at all),
  `the_cook_floats_in_the_corner_and_covers_neither_the_composer_nor_the_last_row`,
  `the_cook_and_the_jump_control_never_overlap`, and
  `the_cook_clearance_keeps_the_last_row_above_it_and_the_end_reachable`. The
  first runs at 1440×900 Dark; the other three at 1440×900 and 390×844 in both
  themes. Painting the resting pose fails the idle test; keeping `P12` fails
  the clearance test; leaving the jump control in the corner fails the overlap
  test. The cook's clearance shortened the phone transcript window by 80 pt, so
  the two pinned-bottom signatures that had been asserting the plan paragraph
  now assert the newest row (the diff patch) instead.

## 2026-11-26 — The cook is an inline, fixed-palette illustration, not an overlay

Supersedes the "status-driven overlay" entry above for placement and painting.
The user asked for the character to appear inline in the chat and look like
`animation-sample/Cooking.dc.html`, small, instead of sitting in its own
rectangle. The widget node, its `SessionStatus` policy and its repaint rule are
unchanged; everything around them is.

- **No card chrome.** `cook::paint` no longer draws the rounded `bg_panel` rect,
  the border or the accent glow, and the `animate_bool_with_time` tint that
  drove the glow is deleted. What paints is the illustration alone. The
  `smutje-cook` `uiscope` id and the AccessKit `Role::Image` node with its three
  status labels stay, so a screen reader still announces the turn.
- **A fixed illustration, not a themed surface.** The drawing used `colors.text`
  for ink and `colors.bg_raised` for paper, which inverted the white apron and
  coat on the dark theme. It now paints from the sample's own colours —
  `BRAND_INK` `#14213D`, `BRAND_PAPER` `#FFFFFF`, `BRAND_LINEN` `#F4F1EA`,
  `BRAND_PAN_WELL` `#2A3350`, `BRAND_PAN_INNER` `#3B4566` — plus the existing
  `BRAND_PEACH`, `BRAND_PEACH_SHADE`, `BRAND_PANCAKE*`, `BRAND_BLUSH` and
  `BRAND_RUST` for the accent marks. They live in `theme.rs`'s illustration
  palette, deliberately outside the `Colors` contrast table. The surrounding
  chat stays themed; the illustration reads the same in both themes.
- **Inline, not overlay.** The session screen paints the cook inside the
  transcript's scroll area, after the `chat_items_ui` walk and before the tail,
  while a turn exists. It scrolls with the conversation and reads as the last
  thing the agent is doing. `cook::inline` allocates its own row, left-aligned
  with the agent's prose and with one `space::P8` gap above; it is 56 pt on
  desktop and 48 pt on a phone (`cook::SIZE`, `cook::SIZE_PHONE`). It is an
  illustration, not a control, so it does not take the 44 pt touch floor.
- **The overlay machinery is gone.** `cook::CLEARANCE`, `cook::EDGE_GAP`,
  `cook::rect`, `cook::jump_rect`, `cook::JUMP_WIDTH`, `cook::JUMP_HEIGHT` and
  their unit tests are deleted. The transcript tail is always `space::P12`
  again, and "↓ latest" is back at its previous fixed placement (120 × 28,
  inset 132 from the right; one touch target tall on phones). The jump target
  is `ui.min_rect()` after the tail, so it includes the cook and still lands on
  the true bottom.
- **Focus mode is untouched.** `ui_agent_chat.rs` does not paint the cook —
  focus mode is a separate decision — and this change does not add it there.
- **Tests.** `ui::cook` unit tests now also paint a real frame and prove the
  badge is gone (no rect near the full square) and that Dark and Light emit the
  same shapes from the same fixed palette. The frame tests in
  `ui/screen_tests.rs` replace the overlay trio with:
  `the_cook_paints_only_while_a_turn_exists` (unchanged policy),
  `the_cook_sits_inline_below_the_newest_message_and_above_the_composer`
  (sizes and left alignment at 1440×900 and 390×844, both themes),
  `the_cook_scrolls_with_the_transcript` (a 40 px wheel moves the cook by the
  same delta as the newest row — an overlay would not move),
  `the_cook_paints_the_same_illustration_in_both_themes`, and
  `the_jump_control_reaches_the_bottom_with_the_cook_painted` (`at_bottom`
  after the jump, control gone, cook's bottom at the viewport's bottom minus the
  `P12` tail). Must-fail: painting the cook after the scroll area again fails
  the wheel test; restoring the badge rect fails the no-rectangle test.

## 2026-11-26 — MCP status is a per-server report in configuration order

- **`McpConnections` carries structured failures.** `crates/mcp` now records
  `failures: Vec<(server, message)>` beside the formatted `errors` strings, so
  the server can answer per server without parsing `"{name}: {error}"`. The old
  field is untouched for existing callers.
- **Every configured server appears.** `ProjectTooling::mcp_report` maps the
  configured list, in `McpServerConfig::from_loaded_config` order, to
  `Disabled` / `Connected` (with the client's tool count) / `Failed` (with the
  recorded message verbatim). An enabled server with neither a client nor a
  recorded failure is reported as `Failed` with `"did not connect"` rather than
  being dropped: a silently missing server is the exact failure this report
  exists to prevent. `Local` maps to `Stdio`, `Remote` to `Http`.
- **The route reuses the turn's cache and config loader.** `GET
  /api/v1/projects/{id}/mcp` loads the project config through the same
  `AppState::config_loader` a turn uses and then `ToolingCache::get_or_init`,
  so the first call connects servers exactly as a turn would and later calls
  read the shared outcome.
- **Tests isolate the global config with `Settings::config_home`.** The
  developer's real `~/.config/opencode/opencode.json` may name enabled MCP
  servers, which would leak into the project report (and spawn processes)
  during API tests. `Settings` gained an inert `config_home` override (also
  settable via `SMUTJE_CONFIG_HOME`); production leaves it `None`, while
  `for_tests` points it at an empty directory. Turns and the route both build
  their loader through `AppState::config_loader`, so the override applies
  identically to both. A connected row is not covered end to end: the mapping
  and the connection path are each tested, but the join needs the
  `bins/mock-mcp` binary, which the server test target does not build.

## 2026-11-26 — MCP is one reported list on two surfaces; LSP stays `not reported`

The session's right context panel gains an `MCP` tab and focus mode's
`LSP AND MCP` section stops being wholly blind. Both read one
`ClientApp::mcp` (`McpState`) fed by `GET /api/v1/projects/{id}/mcp`
(`Api::mcp_servers`), so the panel and the sheet cannot disagree about which
servers exist or what state they are in. There is still no LSP endpoint, and
the section's LSP half remains exactly one plain `not reported` line with no
tone, even when the MCP rows beside it carry live dots.

- **One request, not one per frame.** `McpState::attempted` is the seam. The
  `MCP` tab's selection, the panel's own draw (for a panel mounted without a
  tab switch) and focus mode's first paint each call `ensure_mcp_loaded`, which
  is a no-op after the first request for the project. A failed request is not
  retried per frame; the panel's `Reload MCP servers` control (a small `↻`
  raised to `touch_min_size`, named by the word) is the explicit retry and
  clears the old list first, the jj panel's reload convention. `select_project`
  resets the whole state.
- **Not loaded is not empty.** `servers: None` paints `not reported`; a loaded
  empty list paints `No MCP servers are configured.` The first is the absence
  D-52 already governs, the second is a fact the server reported. `attempted`
  records only that a request was made, never that it succeeded.
- **Tone is the state.** `connected` → `StatusTone::Good`, `failed` →
  `Bad`, `disabled` → `Idle` (`text.faint`, per §2.1: a server turned off in
  configuration has not failed). The dot always travels with the state word.
  The disabled server is listed, not hidden: its state is the reason it did
  nothing.
- **Panel facts; sheet shape.**
  `ui::mcp::McpServerRow` owns the panel's facts — name, transport word
  (`stdio`/`http` from `McpTransport::label`), state word, tone, the tool count
  **only** when connected (`N tools`/`1 tool`), and the failure **verbatim**
  **only** when failed. A failed row deliberately paints no tool count: the
  contract's `0` means "advertised none", not a zero worth showing. Focus mode
  keeps the design's compact `name (mcp) · state [· N tools]` row and leaves the
  failure sentence to the panel; it does not paraphrase it anywhere.
- **The panel is not on the phone shell.** `MobileTab` (like the existing
  `Todo` tab) has no context-panel entry, and the phone shell mounts no right
  panel. The 390×844 frame test therefore renders `context_panel` directly to
  prove the rows and the refresh control's 44 px floor at that size; the
  integration path for phone MCP data is the focus sheet, which is reachable
  there. Adding an MCP mobile tab would be a second navigation vocabulary and
  is not part of this change.
- **Tests.** `ui::mcp`'s unit tests cover connected (transport + tool count),
  failed (verbatim error, no tool count), disabled (listed, idle, no count),
  and not-loaded vs empty. `ui_context::tests` adds
  `the_mcp_tab_is_on_the_strip`,
  `the_mcp_tab_lists_every_server_at_both_widths_in_both_themes` (both themes,
  1440×900 and 390×844, refresh measured at the phone floor), and
  `the_mcp_panel_speaks_its_absent_and_empty_states`. `ui::chat_sidebar` adds
  `lsp_mcp_rows_report_mcp_and_leave_lsp_unreported` and
  `the_sidebar_paints_mcp_rows_and_still_says_lsp_is_not_reported` (one frame
  asserts the MCP rows and `not reported` together; the three tone circles are
  counted, so a dot on the LSP half fails). The eight-pass CHAT-05 matrix is
  unchanged because its fixtures load no MCP: `servers` stays `None`, which is
  the single `not reported` line it already asserted. Must-fail probes: hiding
  the failed server from `panel_body` fails the panel test on `search`; making
  the LSP row `Row::live(..)` fails the sidebar test with 4 circles against 3.

## 2026-11-26 — The web client is embedded in the server binary at build time

`smutje-server` embeds `bins/client/dist` with `rust-embed` and serves it as the
router's fallback on the same listener and port as the API. Nothing has to ship
`dist/` next to the binary, and the server cannot start with an empty or
unrelated frontend.

- **The build is the freshness gate.** `bins/server/build.rs` fails the build
  when `dist/index.html` is missing, or when any input newer than it exists:
  `bins/client/src/**`, `bins/client/index.html`, `bins/client/Trunk.toml`,
  `bins/client/Cargo.toml`, `crates/protocol/**`, `crates/editor/**`,
  `crates/terminal/**`, and `Cargo.lock` (the client's path dependencies; a new
  path dependency must be added to that list). The failure names the newest
  offending file, both mtimes, and the fix: `cd bins/client && trunk build
  --release`. This is deliberately a build failure, not a runtime warning: an
  embedded bundle is only useful if it is the one the sources describe.
- **`SMUTJE_WEB_DIR` remains the development override.** When it points at a
  directory containing `index.html`, the server serves that directory from disk
  exactly as before, so iterating on the frontend needs no server rebuild.
  Otherwise the embedded fallback is mounted.
- **Serving rules.** `/` maps to `index.html`; an existing embedded path is
  served; an extension-less miss falls back to `index.html` because it is an SPA
  route; a miss with a file extension is a 404, so a broken asset reference
  cannot silently become HTML. `index.html` is `cache-control: no-cache`; other
  assets are `public, max-age=300`. Trunk runs with `filehash = false`, so asset
  names do not identify a build and long immutable caching would serve a stale
  bundle.
- **Cost.** Build machines and CI need `trunk` (and the wasm target) to produce
  the bundle before the server compiles; the server binary grows by the bundle
  (roughly 11 MB today, embedded uncompressed). Compression is not enabled:
  the size is acceptable and avoids decompressing the wasm per request.
- **Tests.** `bins/server/tests/api.rs` covers the embedded shell at `/`, SPA
  fallback for an extension-less route, the wasm served as `application/wasm`
  with its magic bytes, a 404 for a missing `.js`, and `/api/v1/meta` still
  returning JSON so the fallback cannot shadow a route.

## 2026-11-26 — Matrix login is an OIDC provider with its own kind

Sign-in was already two mechanisms — AT Protocol OAuth (handle → DID/PDS
discovery → PAR → PKCE → DPoP, in `crates/auth/src/atproto.rs`) and generic OIDC
providers with discovery. Matrix joins the second rather than the first.

- **Matrix Authentication Service is an OIDC provider, not a new flow.** A
  `[oidc.matrix]` entry with `kind = "matrix"` reuses discovery, PKCE, the
  callback and the token exchange; the login screen already renders one
  "Sign in with …" button per configured provider, so no client or protocol
  change was needed.
- **`kind = "matrix"` changes only the identity mapping.** The handle is the
  MXID (`@user:server`), taken from `sub` (MAS puts it there) and otherwise from
  `preferred_username`; a value that is not an MXID is dropped rather than
  shown, because a bare localpart does not identify a user across homeservers.
  The subject stays `sub`, so linking is stable if a server later renames the
  user.
- **Default scopes are `openid` and `profile`.** MAS does not offer `email`, and
  asking for a claim the provider does not have makes some deployments reject
  the request.
- **Native Matrix client-server login is not implemented, deliberately.**
  `m.login.password` would put homeserver credentials through this app, and
  `m.login.sso` + `loginToken` is a second callback and a discovery dance for a
  result OIDC already gives. A deployment that only offers those cannot use
  Matrix login here; that is a recorded limit, not an oversight.
- **Tests.** `matrix_identity_takes_the_mxid_from_sub`,
  `matrix_identity_prefers_an_mxid_in_preferred_username` (subject stays `sub`)
  and `matrix_identity_never_shows_a_bare_localpart_as_a_handle`, plus the config
  parse asserting `kind = "matrix"` and its scopes.

## 2026-11-26 — User-defined providers shadow server config per user

Users can add a provider (id, name, wire protocol, base URL, optional key) from
Settings, and it participates in turns and the model picker like a preset.

- **One row, two meanings.** `provider_credentials` gained nullable `name` and
  `api` columns (migration 0006). A row with `api` set is a user definition; a
  row with `api` NULL keeps its old meaning, a credential override for a preset.
  Both live under the same `(user_id, provider_id)` key, so a user definition
  for a preset id naturally replaces that user's credential override.
- **Definitions are per user and shadow server config.** `build_registry`
  registers environment keys, credential overrides, OpenCode config entries and
  finally the user's definitions, in that order; `ProviderRegistry::register`
  replaces by id, so the user's explicit choice wins for that user only. A user
  may therefore shadow a preset id (for example a custom OpenAI-compatible
  gateway called `openai`) without changing what other users see.
- **Keys are encrypted by the route, never stored or returned in plaintext.**
  The storage methods take ciphertext produced with `state.cipher`; the HTTP API
  never echoes a key, only `has_api_key`.
- **Deleting is reversible.** `DELETE /api/v1/providers/{id}` removes only the
  user definition (`api IS NOT NULL`), revealing any server-managed preset with
  that id again. It never touches a credential-override row.
- **Validation lives at the route.** A definition needs the exact id regex
  `^[a-z0-9][a-z0-9._-]{0,47}$`, a non-empty name and an absolute http(s) base
  URL; the registry does not invent a default. A definition whose preset id
  already has a credential override is promoted in place instead of failing the
  primary key.

## 2026-11-26 — User-defined providers: per-user rows, visible source, write-only keys

Settings → Providers is now an add/edit/test/delete screen over
`POST /api/v1/providers`, `PATCH|DELETE /api/v1/providers/{id}` and
`POST /api/v1/providers/{id}/test`, not just credential editing on rows the
server already knew.

- **Providers are per-user.** A row the user creates belongs to their account
  and works on every device they sign in on. The server's config and environment
  providers are shared infrastructure and stay read-only here. Each row says
  where it came from — `your provider`, `server config`, `environment` — instead
  of making three different things look identical.
- **The source decides the actions.** Only `source: "user"` rows draw Edit and
  Delete; a server-managed row explains in words why it cannot be changed here.
  No disabled button: a grey control invites "what would unlock it?" and then
  answers wrong.
- **Keys are write-only and three-state.** The API never returns a stored key,
  and no field is ever pre-filled with one. In the edit form a blank key means
  "leave the stored key alone" and `PATCH` omits `api_key` entirely; a typed
  value replaces it; the explicit **Clear key** action sends `api_key: ""`,
  which is the contract's only way to remove a key. Clearing is immediate and
  labelled as such rather than being a hidden fourth state of Save, so one
  gesture has one outcome. A blank field can therefore never wipe a key the user
  did not touch.
- **A failure is never a count.** A failed model listing paints its error
  verbatim in place of a count; a failed connection test is an error, never
  `0 models`. A keyless local provider (Ollama, LM Studio, vLLM) is
  `configured` because its base URL is the configuration; the chip reports the
  server's `configured` field rather than inferring it from a key.
- **Deletes reload, never guess.** Deleting a user provider removes its key too;
  if a preset with the same id exists the row returns as server-managed, so the
  list is reloaded rather than edited in place from what the client remembers.
- **Local validation mirrors the contract; the server stays authoritative.** The
  id rule `^[a-z0-9][a-z0-9._-]{0,47}$` and a non-empty name/base URL are checked
  before a request, and a server 400/409 message is shown verbatim beside the
  form, which keeps its values so the refused one can be fixed.
- **Assume the contract's shapes where it is silent.** Only user rows are
  offered PATCH (the same restriction DELETE states), and the test endpoint is
  called with no request body.
- **Tests.** `the_provider_list_names_all_three_sources`,
  `the_providers_panel_draws_at_phone_and_desktop_in_both_themes`,
  `adding_a_provider_posts_the_exact_body_once_and_reloads`,
  `a_keyless_form_sends_no_api_key_field_and_is_configured`,
  `an_invalid_id_is_refused_locally_and_sends_nothing`,
  `the_provider_id_pattern_matches_the_contract`,
  `a_rejected_provider_shows_the_servers_message_verbatim`,
  `an_untouched_key_is_omitted_from_the_update_body`,
  `clearing_a_key_patches_an_empty_api_key`,
  `deleting_asks_first_then_reloads_the_remaining_row`,
  `a_connection_test_renders_ok_and_failure_differently`,
  `every_provider_control_meets_the_phone_floor`.

## 2026-11-26 — A server-managed provider still carries a per-user key

The first cut of the provider screen made every row but `source: "user"`
read-only. That removed a real capability: on a shared server the operator
defines `openai` in `opencode.json` and each user supplies their own key. The
row's identity is the server's; its secret is the user's.

- **`PATCH /providers/{id}` stays user-row-only.** Renaming, re-pointing or
  deleting a row is a change to the server's definition and is not offered on
  config or environment rows. The per-user surface is the credentials route:
  `PUT /providers/{id}/credentials` for the key and base-URL override,
  `DELETE …/credentials` to remove them.
- **Two removals, never one gesture.** A blank key on `Save key` is omitted from
  the body, which the endpoint reads as "keep the stored key"; only the explicit
  `Clear stored key` action (confirmation, then DELETE) removes one — and it
  removes the base-URL override with it. The copy says both facts next to the
  button that does each.
- **`ProviderSummary` has no `has_api_key`.** The list cannot tell whether a
  per-user key is stored for a server row (its `configured` flag is about the
  registry, not this user's secret), so `Clear stored key` is offered on every
  server row and a 404 from DELETE is reported as "there is no stored key to
  clear", then the list reloads. Hiding the control until a save in this session
  would leave a key set on another device with no way to remove it here.
- **Saving or clearing drops that row's last test result** and reloads the list
  and models: the test described the old key or address.
- **Tests.** `a_server_row_saves_a_key_through_put_and_reloads` (exact PUT body,
  no PATCH), `a_blank_key_is_omitted_from_the_credential_body`,
  `clearing_a_stored_key_asks_first_then_deletes`,
  `clearing_a_key_that_is_not_stored_reports_it_and_reloads`,
  `a_user_row_never_calls_the_credentials_endpoints`, plus the phone-floor pass
  over `Set key` / `Save key` / `Clear stored key` / `Confirm clear` / `Keep key`.

## 2026-11-26 — A timed-out command dies with its process group

`run_command` killed only the direct child, so `sh -c 'server &'` returned
`timed_out` while the server kept running; worse, the orphan inherited stdout, so
the call then blocked until the orphan exited (30 s in the regression test). An
agent had to hunt such processes down through `/proc` — the kill loop that
prompted this.

- **The child leads its own process group** (`process_group(0)` on Unix) and the
  timeout kills `-pgid`, then reaps the direct child. A background child cannot
  outlive the command that started it.
- **A command that exits on its own is untouched.** `nohup server &` followed by
  an exit is a deliberate choice the agent made; only running out of time
  revokes the choice.
- **Limit:** cancellation (the future dropped, e.g. a stopped turn) still relies
  on `kill_on_drop` for the direct child; the group is not killed on that path
  yet. Recorded rather than implied.

## 2026-11-27 — Native sign-in completes through a loopback redirect

Desktop sign-in dead-ended at a browser page that printed a token to copy by hand,
while the web client completed the same login from its own URL. The server already
accepts loopback redirects (`localhost`, `127.0.0.1`, `::1` bypass
`SMUTJE_ALLOWED_REDIRECTS`), so the native client now does what RFC 8252
recommends:

- **`login_listener` binds `127.0.0.1:0`** and hands `http://127.0.0.1:<port>/` to
  the server as `app_redirect`. Both OIDC and AT Protocol use it; the callback's
  `login_code` arrives on the socket and is exchanged automatically, the same
  code path the web client takes.
- **One listener per attempt, 300 s deadline, stopped on drop.** The browser page
  answers with a plain "Signed in — you can close this tab" rather than a token.
  The server's one-time code still expires in 120 s, which starts when the
  callback fires, not when the attempt begins.
- **`platform::app_redirect`/`current_origin` are wasm-only now**, because a
  desktop app has no page to return to.
- **The Makefile's `gate` target runs `fmt` before the bundle.** rustfmt rewrites
  client sources; building the bundle first made it one second older than its
  inputs and tripped the server's stale-bundle gate — a defect the gate itself
  caught.

## 2026-11-30 — The client asks the GPU for its own wgpu limits

The native client on the Raspberry Pi failed before the first frame with
`Wgpu(RequestDeviceError(... LimitsExceeded(... max_texture_dimension_2d,
requested: 8192, allowed: 4096)))`. `egui-wgpu` 0.37's default device descriptor
hardcodes `max_texture_dimension_2d: 8192` — its way of guaranteeing a depth
buffer for a 4K+ surface — and a 4096-capable adapter rejects the request.

- **The fix is to request `adapter.limits()`, not to lower the renderer.** The
  default descriptor's closure is wrapped so the label, features, memory hints
  and everything else survive, and only `required_limits` becomes what the
  selected adapter reports. A desktop GPU still gets 8192+; the Pi gets 4096;
  neither can over-ask. Switching the native build to `glow` would also have
  hidden the error, but it changes every desktop's renderer to fix one class of
  hardware.
- **The renderer is now named explicitly (`Renderer::Wgpu`).** It was implicit:
  `eframe`'s default features enable `wgpu`, the client also enables `glow`, and
  `Renderer::default()` prefers `wgpu` when both are compiled. Naming it, and
  naming the `wgpu` feature on the dependency, keeps the choice reviewable.
- **The clamp is unit-tested with a Pi-shaped adapter** (4096) against egui's
  8192 descriptor. The real device request cannot be tested without a GPU, so
  the remaining check is manual: start the rebuilt aarch64 binary on the Pi.

## 2026-11-30 — RUSTSEC-2026-0620 is ignored: the affected backend never compiles

`mbx deny check` at the close of quick task 261130-p2u flagged
`curve25519-dalek 4.1.3` (via `ed25519-dalek 2.2.0`, used by `crates/auth`'s
DPoP signing). The advisory covers **only the AVX-512 backend**: 4.0.0–4.1.3 are
affected when built on nightly with `avx512ifma`/`avx512vl` (or
`-C target-cpu=native` on an AVX-512 host).

- **This build cannot reach it.** `rust-toolchain.toml` pins stable 1.95.0 and
  the Makefile/Dockerfiles set no `target-cpu` flags, so the serial/fiat/AVX2
  backends compile; the advisory says those are unaffected.
- **No safe upgrade exists yet in this tree.** The patched `curve25519-dalek`
  5.1 requires `ed25519-dalek` 3, a breaking API change to `crates/auth`'s DPoP
  signing path — not a ride-along on a client startup fix.
- **Remove the ignore when `ed25519-dalek` 3 lands.** That upgrade (and its
  rand_core/verifying-key changes) should delete the entry in the same commit
  that removes the last `curve25519-dalek` 4.x dependency.

## 2026-12-01 — Verified on the Pi: the GL-only client renders; Vulkan is dead

The wgpu work was finally checked against the live `uconsole` (Pi CM5, X11
`Xorg :1`, `/dev/dri/renderD128`). Several earlier assumptions were wrong; the
measured facts:

- **The Mesa GL/EGL/Vulkan libraries are all installed** — `libEGL.so.1`,
  `libEGL_mesa`, `libGLESv2`, `libGL`, `libGLX_mesa`, `libgbm`, `libvulkan`. The
  "verify the Mesa GL/EGL runtime libs are present" doubt recorded earlier is
  resolved: they are present.
- **Vulkan cannot initialise on this image.** `/usr/share/vulkan/icd.d/` holds
  only `nvidia_icd.json`, which loads `libnvidia-rmapi-tegra.so…` (absent), so
  `vkCreateInstance` reports "Found no drivers!" and `vulkaninfo` cannot create
  an instance. `PRIMARY` (Vulkan) is unusable, so the original `Device(Lost)` was
  a dead end — nothing to route around, and nothing to restore by re-enabling
  `PRIMARY`.
- **The GL-only client renders.** Both the aarch64 release binary and the
  `mbx run` dev binary start on `DISPLAY=:1`, print the font audit, and stay
  alive; an `ffmpeg` `x11grab` screenshot of `:1` shows the Smutje window painted
  (logo, server field, offline banner). `Device(Lost)` is gone because the `GL`
  path never touches Vulkan.
- **The reported `CreateSurfaceError({})` is not the local `:1` path.** With no
  display at all, eframe returns `WinitEventLoop(... "neither WAYLAND_DISPLAY nor
  WAYLAND_SOCKET nor DISPLAY is set")` — a different error. `FailedToCreate
  SurfaceForAnyBackend({})` with an **empty** map means `instance_per_backend`
  was empty (the init loop never ran): the GLES/EGL HAL `Instance::init` failed
  wholesale. That happens only where winit finds a display but EGL cannot open a
  hardware context (X11-forwarding, VNC/xrdp, a container without DRI). On the
  Pi's own `:1` EGL does init, so the client runs.

**Launch it on the Pi's X display, not a forwarded/remote one:**
`DISPLAY=:1 ./target/aarch64-unknown-linux-gnu/release/smutje-client` (or
`DISPLAY=:1 mbx run -p smutje-client`). The client's default server is
`http://127.0.0.1:8080`; with no server running there it shows "offline", which is
expected and independent of the GPU fix.

## 2026-12-01 — GL must never be the only wgpu backend (the macOS CreateSurfaceError)

`Backends::GL`-only (Fix 3) works on the Pi's local `:1`, where Mesa provides
GLES — but it is fatal wherever GL is unavailable. On macOS `wgpu` has **no
usable GL backend without ANGLE**, so the instance has **zero** backends and
`eframe::run_native` returns

    Error: Wgpu(CreateSurfaceError(CreateSurfaceError { inner: Hal(
      FailedToCreateSurfaceForAnyBackend({})) })

— an **empty** map, because `instance_per_backend` is empty and `create_surface`
never runs a single backend. Reproduced on the dev Mac (`mbx run` exits 1 with
exactly this text); the Pi's `:1` path always rendered. So the `mbx run` that
keeps failing is the **Mac** build, not the Pi.

**The fix:** enumerate `Backends::PRIMARY | Backends::GL` — the platform primary
backends (`PRIMARY` = Metal on Apple, Vulkan on Linux, D3D12 on Windows) plus GL
— and let the adapter selector keep preferring the GL adapter (Fix 2). `PRIMARY`
guarantees GL is never the *only* backend, so no platform ends up with an empty
instance. On the Pi this stays safe: Vulkan is currently unusable there (a stale
NVIDIA ICD with no drivers), and the selector prefers GL anyway, so the old
Vulkan `Device(Lost)` does not return. The test
`the_instance_keeps_a_usable_backend_besides_gl` asserts `GL ∈ backends`,
`PRIMARY ∈ backends`, and `backends ≠ GL`.

This supersedes the "keep `GL`-only is correct" sentence in the entry above.

## 2026-12-02 — jj `--allow-new` is version-gated (server image runs 0.47.1)

Moving a session between executors failed with HTTP 400 "could not move the
session: could not push the working copy: `jj --color=never --no-pager git push
--remote origin --bookmark main --allow-new` … error: unexpected argument
'--allow-new' found". `crates/sync` pinned `TESTED_JJ_VERSION = "0.34.0"` and
`push`/`push_remote` hardcoded `--allow-new`, but the deployed server image
(`deploy/Containerfile`) installs `JJ_VERSION=v0.47.1`. jj auto-tracks a
`--bookmark` push since 0.38.0 and **removed `--allow-new`** (with the
`git.push-new-bookmarks` setting) in 0.42.0, so the server's 0.47.1 rejected the
flag. The Pi has no jj and no server; the failing server is the 0.47.1 container.

**The fix:** `push`/`push_remote` run `jj --version` (without the
tested-version warning) and pass `--allow-new` only when the version is < 0.38 —
the tested 0.34 keeps working, and 0.47.1 (and 0.38–0.41) omit it.
`jj_needs_allow_new` is pure and unit-tested; unknown versions are treated as
modern so a newer jj never fails on a removed flag.

**Verified** with the real `jj 0.47.1` release binary against a temp bare remote:
`git push --remote origin --bookmark main` succeeds (auto-tracks), while adding
`--allow-new` fails with exactly the reported error.

**Carried forward:** the image and the code still disagree on jj version
(0.47.1 vs tested 0.34.0) and `warn_version` logs the mismatch on every repo
open in the container. A full alignment (re-verify every command/template
against 0.47.1 and bump `TESTED_JJ_VERSION`) is separate; the only known break
was this flag. Deploying the fix requires rebuilding the server image.

## 2026-12-02 — jj 0.47 refuses author-less commits: give sync an identity

After the `--allow-new` fix, the next handoff failed at the same push with exit
1: "Won't push commit … since it has no author and/or committer set". The
server's jj (0.47.1, uid 10001, HOME `/home/smutje`) had **no `user.name`/
`user.email`** (no `~/.config/jj`), so every commit it created — including the
working-copy commit re-labelled "Executor handoff" — had an empty author and
committer. jj 0.42+ validates this on push (0.38 had already removed the legacy
placeholder author); the tested 0.34 still used the placeholder and did not
refuse.

**The fix (works on 0.34 and 0.47.1):**
- `run_command_with_auth` sets `JJ_USER`/`JJ_EMAIL` on every jj run (default
  `Smutje Executor <executor@smutje.invalid>`, overridable via `SMUTJE_JJ_USER`/
  `SMUTJE_JJ_EMAIL`; git ignores them), so new working-copy commits get an
  author.
- `describe_and_bookmark` runs `jj metaedit -r @ --update-author` so checkpoints
  on working copies created before the identity existed are re-authored and
  push cleanly. Verified against the real jj 0.47.1 binary (author-less push
  fails; `metaedit --update-author` with `JJ_USER`/`JJ_EMAIL` then pushes) and
  against 0.34 (the same `metaedit` works; unit + integration tests pass).

This is the second incompatibility from running 0.47.1 against code tested on
0.34.0; the version-drift alignment note in the previous entry still stands.

## 2026-12-03 — Chat collapses thinking and tool calls by default (OpenCode-style)

The chat transcript showed reasoning and boxed tool output (shell output, edit
diffs) expanded by default on the session route — thinking auto-opened while
streaming (D-53), and boxed tool rows only collapsed in focus mode (D-49; D-30
kept the session "roomy"). The user asked for OpenCode-like behaviour: those
collapse by default and expand on a click.

- **Thinking:** `automatic` is now always `false`, so a `Part::Reasoning` block
  starts collapsed behind its summary and no longer auto-opens while streaming.
  The reader's own click still wins via `thinking_open` (D-53's user choice is
  kept; only the automatic rule is dropped).
- **Tool calls:** `tool_run_ui` no longer short-circuits to the expanded body for
  `Density::Roomy`; a `Presentation::Shell` or `Card` (except `task`, kept full)
  collapses to its one-line summary at every density and expands in place on a
  click. The summary carries the first output line / diff counts
  (`collapsed_detail`), so a glance still tells the outcome. `Density` now only
  affects spacing.
- **Limitation:** a live streaming turn paints the model's reasoning as plain
  text, because the stream delta carries no reasoning-vs-text kind
  (`reducer.rs`); it collapses to a "Thinking" block once the turn commits.

This overrides D-30/D-49/D-53 for the session route. Tests updated: thinking
starts collapsed regardless of streaming; the edit card and the session route
assert collapsed + click-expand.

## 2026-12-08 — AT Protocol PDS sessions are stored (for DPoP-bound refresh)

Login used the PDS access token only for one `getSession` call to confirm the
identity, then discarded it — and never kept the PDS refresh token, so nothing
could refresh a PDS session. We now persist the session so it can be refreshed
(DPoP-bound, rotating), for a future long-lived ATProto session or PDS
read/write. Nothing consumes it yet; this is storage + the refresh path.

- **auth:** `complete_atproto` returns `AtProtoLogin { identity, session:
  Option<AtProtoSession> }` (access/refresh token, `expires_in`, token endpoint,
  client id, scope, PDS URL, serialized DPoP private key). `session` is `None`
  only when the server returns no `refresh_token`. `AuthClient::refresh_atproto`
  re-runs the token endpoint with `grant_type=refresh_token`, DPoP-signed with the
  stored key, and returns the rotated session (ATProto refresh tokens are
  single-use).
- **storage:** table `atproto_sessions` (migration `0007`), one row per user. The
  secret half (`access_token`, `refresh_token`, DPoP key) is AES-256-GCM
  encrypted with `SecretCipher`; the routing fields (token endpoint, client id,
  PDS URL, scope, expiry) are plain so a refresh can find them.
  `PgStore::{save,load,delete}_atproto_session`.
- **server:** `AuthService::save_atproto_session` encrypts + stores on login
  (login and link share the atproto callback). `load_atproto_session` +
  `refresh_atproto` are the pieces a future PDS consumer wires together;
  `load`/`delete`/`refresh_atproto` are currently unused library API.

The DPoP private key is a bearer-equivalent secret, which is why the whole blob
is encrypted at rest with the same key that protects provider API keys.

## 2026-12-08 — The cook is pinned above the composer, not inline

The busy indicator (the cook, shown while a turn is `Active` or
`WaitingForPermission`) was an inline row at the end of the transcript, so it
moved with every streamed delta, every collapse/expand, and every scroll. It now
lives in a fixed `Panel::bottom` strip shown after the composer's panel, so it
sits directly above the composer, left-aligned with the prose. The transcript's
viewport shrinks by the strip while a turn runs, so the strip covers no content.
The viewport changes height once when a turn starts and once when it ends;
stick-to-bottom absorbs that. `cook::inline` became `cook::fixed`. The tests now
assert that the cook is outside the transcript viewport, above the composer, and
stays in place when the transcript scrolls.

## 2026-12-08 — CI builds the embedded web bundle once and shares it

`bins/client/dist` is gitignored, but `smutje-server`'s build script (since
2026-11-26) fails when the bundle is missing, so every CI job that compiled the
server (clippy, test, all script e2e jobs) panicked with exit code 101. A
`bundle` job now runs `trunk build --release` (trunk v0.22.2, matching
`deploy/Containerfile`) and uploads `bins/client/dist` as an artifact. The
server-compiling jobs declare `needs: bundle` and download the artifact right
after checkout. Because the download comes after the checkout, the bundle is
newer than every source input, and the freshness gate passes. We kept the gate
instead of adding a CI bypass, so CI still proves the server builds with a real
bundle.

## 2026-12-08 — Sync remotes are created with HEAD on the sync bookmark

`init_bare_remote` ran a plain `git init --bare`, so the remote's `HEAD`
followed the host's `init.defaultBranch`. Where that is `master` (stock git,
including CI and Debian hosts), `jj git clone` neither tracked `main@origin` nor
based its working copy on `main`. The first checkpoint push from a clone then
failed with "Non-tracking remote bookmark main@origin exists". This is why
`test`, `sync e2e`, and `cross-machine e2e` had failed in CI since at least
2026-11-16. The Mac never showed it because it has `init.defaultBranch=main`.

- `init_bare_remote(path, git, bookmark)` passes `--initial-branch=<bookmark>`.
- `JjRepo::clone` also repairs remotes created before this fix: when
  `<bookmark>@<remote>` exists but is untracked, it tracks the bookmark and
  starts the working copy on it (`jj new <bookmark>`).
- The regression test `a_clone_of_a_master_headed_remote_can_push` resets the
  remote's `HEAD` to `master`, so the Mac now exercises the CI condition too.

Follow-up (2026-12-09): importing an external repository whose default branch
is `master` had the same root cause. The clone had no local `main`, so seeding
the server remote (`push --bookmark main`) failed with "No such bookmark: main".
`JjRepo::clone` now also creates the sync bookmark at the cloned head (`@-`)
when the clone has history but no such bookmark. The test
`a_clone_of_a_master_only_repository_gets_the_sync_bookmark` covers this.
`scripts/handoff-e2e.sh` now starts the server with `RUST_BACKTRACE=0`. CI sets
`RUST_BACKTRACE=1`, and the script's 40-line failure tail then showed only the
backtrace and not the startup error.

Follow-up 2 (2026-12-09): the import flow repoints `origin` at the server
remote and fetches, which brings `main@origin` in untracked again, so the import
checkpoint's push failed. `JjRepo::track_remote_bookmark` is now public and
returns whether it tracked anything. `clone` still starts the working copy on
the bookmark when it had to track it, and the import calls
`track_remote_bookmark` after its fetch. `scripts/sync-e2e.sh` now creates the
upstream repo with `--initial-branch=master`, so every machine runs the case
that only failed in CI.

## 2026-12-09 — A boot resets only the orphaned sessions it read

`AppState::assemble` reads the orphaned session ids, announces a
`SessionUpdated` for each one, and resets them to idle. The reset was a global
`UPDATE`, though. Another boot against the same database (CI's tests share one
Postgres) could idle a row that this boot read after the other boot's read,
which left a healed session with no announcement. The test
`a_restart_does_not_leave_a_server_session_busy` failed in CI this way.
`PgStore::reset_orphaned_sessions(ids)` now resets only the ids passed in. In
production only one server boots against a database, so behavior there is
unchanged.

## 2026-12-09 — Startup tolerates a Postgres that is still coming up; boot repair is locked

- **Connect retry.** `AppState::init` retries the first database connection for
  up to 30 s, with backoff from 250 ms up to 2 s. The e2e scripts wait for
  `docker exec … pg_isready`, which uses the container's Unix socket. On first
  boot the official image runs a socket-only init server and then restarts, so
  that check can pass while TCP is still refused. The server connected once and
  exited. That was the intermittent "timed out waiting for liveness" in
  `handoff e2e` and `cross-machine e2e`. The retry also helps a compose stack
  whose database restarts. `scripts/cross-machine-e2e.sh` now starts the server
  with `RUST_BACKTRACE=0` too, so its failure tail shows the error and not the
  backtrace.
- **Boot-repair lock.** The restart repair (close orphaned prompts, reset
  mid-turn sessions, announce them) runs under a Postgres advisory lock
  (`PgStore::lock_boot_repair`). Concurrent boots against one database would
  otherwise read the same rows and announce or resolve them twice. That can
  happen with replicas, and in the test suite.
- **Test isolation.** The repair is intentionally database-wide, because there
  is one server per database. A test's live turn therefore looks orphaned to
  another test's boot. When `TEST_DATABASE_URL` is set (CI), the `api` harness
  creates a fresh database per test (`isolated_database`). Testcontainers runs
  were already isolated. `executors.rs` keeps the shared database: its 10 ms
  executor timeout cannot absorb a fresh database's migrations, and it never
  raced.
