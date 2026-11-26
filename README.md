<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Smutje

<p align="center">
  <img src="assets/branding/smutje-artboard.png" width="820"
       alt="Smutje, the ship's cook: a bust of a friendly chef in a white toque carrying a terminal prompt, with a rust neckerchief">
</p>

Smutje (German for a ship's cook) is a self-hostable coding-agent harness written
entirely in Rust. A central server hosts projects, users, and sessions; egui
clients for desktop, web (WASM), Android, and iOS steer them. Any capable client
or the server itself can execute the agent loop, and sessions move between
executors with Jujutsu (`jj`) keeping the code in sync. It stays compatible with
OpenCode assets: config, agents, commands, providers, permissions, MCP, LSP, and
plugins.

The full specification is in [`docs/spec.md`](docs/spec.md) and the UI contract
in [`docs/ui-design.md`](docs/ui-design.md). Decisions and assumptions are
tracked in [`docs/decisions.md`](docs/decisions.md), phase status in
[`docs/progress.md`](docs/progress.md), and a current-state handoff for another
model or contributor in [`docs/state.md`](docs/state.md).

## Status

Phases 1–7 are implemented.

Phase 1 (workspace, protocol, core server):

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

Phase 2 (agent loop, tools, permissions, providers):

- Streaming agent loop with tool calls, reasoning/text deltas, usage events, and
  automatic context compaction; agents from OpenCode config and markdown
  frontmatter, subagents via the `task` tool, and slash commands.
- Built-in tools: read, write, edit, multiedit, patch, list, glob, grep, bash
  (through the sandbox), webfetch, todoread/todowrite, and task.
- OpenCode-style permission rules with controller prompts, first-answer-wins
  resolution, session memory, and timeout auto-deny.
- Native Anthropic and generic OpenAI-compatible providers (OpenAI, Azure,
  Ollama, LM Studio, vLLM, OpenRouter, Groq, DeepSeek, xAI, Mistral, Gemini),
  plus a scripted mock provider for tests. API keys are encrypted at rest.
- Local and Podman/Docker sandbox backends.

Phase 3 (MCP and LSP):

- MCP client over stdio and streamable HTTP, OpenCode `mcp` config, namespaced
  tools merged into the agent's registry, permission prompts for tool calls.
- LSP manager with lazy server start and OpenCode-compatible `lsp` config;
  rust-analyzer/typescript/pyright/gopls/clangd defaults; diagnostics after
  edits plus `lsp_hover`, `lsp_definition`, and `lsp_references` tools.
- A minimal Rust MCP server and scripted acceptance tests for both integrations.

Phase 4 (Jujutsu sync):

- `crates/sync` wraps the tested jj CLI: init/clone, snapshot, diffs, change
  log, checkpoints, fetch/rebase, push, undo/operation restore, conflicts, and
  large-file checks.
- Each project has an authoritative bare Git remote on the server and a jj
  working copy per executor; turns fetch/rebase before and checkpoint/push
  after, producing one change per turn.
- Live `file_diff` events stream edits during a turn; conflicts surface over
  REST and are resolved by editing the file and checkpointing.

Phase 5 (authentication and accounts):

- AT Protocol OAuth (handle/DID/PDS discovery, PAR, PKCE, Ed25519 DPoP,
  `getSession`) and generic OIDC/GitHub OAuth2 login, both PKCE.
- Unified identities per user with explicit linking; a one-identity,
  project-less account can be merged into the target account.
- Device registry with per-login devices, revocable device tokens, rotating
  refresh tokens (hashed at rest), and encrypted single-use login state.
- Project/session/provider/sync endpoints are scoped to the authenticated user;
  the old static dev token remains an explicit development fallback.

Phase 6 (egui desktop and web clients):

- One eframe/egui codebase for native desktop and wasm32 browser clients with a
  reducer-driven live session view: streaming text/reasoning, tool cards,
  diffs, permission prompts, todos, usage, file tree/viewer, jj log, settings,
  command palette, and a responsive narrow layout.
- Web login uses a one-time code exchange; the server serves the built client
  at `/` with SPA fallback and optional CORS for a separate dev origin.
- Git URL project import through jj (when sync is enabled).

Phase 7 (editor and terminal):

- Wasm-safe editor core (rope buffer, undo/redo, selections, diff hunks, fuzzy
  matching, Vim subset, tree-sitter Rust highlighting native / deterministic
  fallback on wasm) and terminal core (vt100 screen, scrollback ring, PTY).
- Server LSP endpoints for completion, hover, definition, references, rename,
  format, and diagnostics; project terminal registry with PTY streaming over a
  dedicated WebSocket.
- Client editor tabs with save/dirty state, completion popups, diagnostics,
  rename/format, fuzzy finder, Vim mode, send-selection-to-agent, agent-edit
  reload and per-hunk accept/reject, plus a multi-terminal panel with colors,
  input, resize, and send-output-to-agent.

Debugger, handoff, and mobile arrive in Phases 8–10. Known gaps
(OIDC ID-token verification, live Bluesky automation, desktop executor
embedding, uploads, text shaping, native Bedrock/Vertex, models.dev metadata,
MCP OAuth, mandatory sandbox default, jj CLI instead of jj-lib) are listed in
[`docs/progress.md`](docs/progress.md).

## Using the agent

Set a model and provider credentials in `.env` (or store keys through the API),
then post a user message; the server runs the loop and streams events:

```sh
SMUTJE_MODEL=ollama/qwen2.5-coder
SMUTJE_OLLAMA_BASE_URL=http://127.0.0.1:11434/v1
```

```sh
curl -X POST http://localhost:8080/api/v1/sessions/<session-id>/messages \
  -H "Authorization: Bearer dev-token" -H "content-type: application/json" \
  -d '{"text":"read README.md and summarise it"}'
```

`bash` runs inside the project sandbox when `SMUTJE_SANDBOX_IMAGE` is set,
otherwise in the working copy with a development warning. Permission prompts
appear as `permission_asked` events on the session stream and are answered with
`POST /api/v1/sessions/{id}/permissions/{request_id}` or a WebSocket
`permission_response` frame.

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
mbx run -p smutje-devcli -- create-project --name demo
mbx run -p smutje-devcli -- create-session --project <project-id>
mbx run -p smutje-devcli -- post --session <session-id> "hello"
mbx run -p smutje-devcli -- watch --session <session-id>
```

Or run the complete live-delivery and replay check:

```sh
mbx run -p smutje-devcli -- e2e --url http://127.0.0.1:8080 --token dev-token
```

For an agent acceptance check without a real LLM, the server can load a
scripted provider. `scripts/agent-e2e.sh` starts a throwaway Postgres and the
server, then runs `devcli agent-e2e`, which seeds a file, answers permission
prompts, and verifies the edit:

```sh
bash scripts/agent-e2e.sh
```

MCP and language servers are configured in the project's `opencode.json`:

```json
{
  "mcp": {
    "filesystem": {
      "type": "local",
      "command": ["npx", "-y", "@modelcontextprotocol/server-filesystem", "."]
    }
  },
  "lsp": {
    "rust-analyzer": { "diagnosticsTimeoutMs": 20000 }
  }
}
```

Their acceptance checks run without external services:

```sh
bash scripts/mcp-e2e.sh   # local stdio MCP server through a permission prompt
bash scripts/lsp-e2e.sh   # real rust-analyzer diagnostics after an edit
```

Jujutsu sync is enabled with `SMUTJE_SYNC=1` and needs `jj` (0.34.x) and `git`
on the executor. Inspect a project's changes, diff, conflicts, and checkpoint:

```sh
mbx run -p smutje-devcli -- sync-status --project <project-id>
mbx run -p smutje-devcli -- sync-diff --project <project-id>   # REST /sync/diff
mbx run -p smutje-devcli -- sync-checkpoint --project <project-id> --message "manual"
```

The two-executor acceptance flow (clone, push, conflict, resolve) is:

```sh
bash scripts/sync-e2e.sh
```

Authentication is configured in a TOML file referenced by
`SMUTJE_AUTH_CONFIG`:

```toml
[atproto]
client_id = "https://smutje.example/oauth/client-metadata.json"
redirect_uri = "https://smutje.example/api/v1/auth/callback/atproto"

[oidc.keycloak]
id = "keycloak"
name = "Keycloak"
issuer = "https://keycloak.example/realms/main"
client_id = "smutje"
client_secret = "..."
redirect_uri = "https://smutje.example/api/v1/auth/callback/oidc/keycloak"
scopes = ["openid", "profile", "email"]
```

Start a login, visit the returned URL, and the callback returns an access and
refresh token plus the device record:

```sh
curl -X POST http://localhost:8080/api/v1/auth/oidc/keycloak/start \
  -H 'content-type: application/json' -d '{"device":{"name":"web"}}'
curl http://localhost:8080/api/v1/auth/providers
```

### Local login

`make auth` builds and starts a mock authorization server (OIDC, Matrix and AT
Protocol endpoints) and the server configured to trust it:

```sh
make auth          # implies make server and make db; Ctrl-C stops the mock
```

Open the printed URL and the login screen lists **Mock OIDC**, **Matrix** and the
AT Protocol handle form (use `alice.test`). A server started **without**
`SMUTJE_AUTH_CONFIG` has no providers — the login screen says so, and the server
logs the same at startup. Every consent is auto-approved, so a
login completes without a real identity provider; the Matrix provider links
handle `@alice:mock.local`, which is what `kind = "matrix"` normalises.

The full OIDC + AT Protocol linking flow, refresh rotation, and device
revocation run against the same mock:

```sh
bash scripts/auth-e2e.sh
```

Run the desktop client against a local server:

```sh
mbx run -p smutje-client
```

The browser client is built with trunk and **embedded into the server binary**,
so the server serves the UI at `/` on the same port as the API and the WebSocket:

```sh
make run        # bundle + Postgres + server on http://127.0.0.1:8080
```

`make smoke` proves the built path end to end (health, shell, SPA fallback, wasm
content type) and stops the server. A server build fails when the embedded bundle
is missing or older than the client sources; `SMUTJE_WEB_DIR` still overrides the
bundle at runtime while iterating with `trunk serve`.

Editor and terminal acceptance (requires rust-analyzer):

```sh
bash scripts/editor-e2e.sh   # diagnostics, completion, format, PTY command
```

`scripts/web-e2e.sh` builds and serves the wasm client and checks the SPA entry
point and fallback. `scripts/e2e.sh` runs the compose deployment end to end.

Executor handoff and cross-machine acceptance (requires jj 0.34):

```sh
bash scripts/handoff-e2e.sh          # registration, moves, ingest, reaper
bash scripts/cross-machine-e2e.sh    # the desktop client as a second executor
```

## Local development

Requirements: Rust 1.95 (installed by `rustup` from `rust-toolchain.toml`), a
container runtime for sandboxing later, and Postgres 16 for the server.

```sh
make run     # Postgres on 127.0.0.1:55432, server and UI on :8080
```

or by hand:

```sh
docker run --rm -d --name smutje-db \
  -e POSTGRES_USER=smutje -e POSTGRES_PASSWORD=smutje -e POSTGRES_DB=smutje \
  -p 5432:5432 postgres:16-alpine

mbx run -p smutje-server
```

`make tools` checks for mbx, trunk and a container runtime; `make help` lists
every task. `PORT=9000 make run` moves the server port, and `make db-down` stops
the make-managed database.

Local runs store project workspaces under the platform data directory
(`~/Library/Application Support/smutje` on macOS, `~/.local/share/smutje` on
Linux) unless `SMUTJE_DATA_DIR` is set; the compose files default to `/data`.
An empty `SMUTJE_DATA_DIR` falls back to the platform path.

Configuration comes from environment variables (`SMUTJE_LISTEN`,
`DATABASE_URL`, `SMUTJE_DEV_TOKEN`, `SMUTJE_DEV_USER`, `SMUTJE_EVENT_BUFFER`,
`SMUTJE_DATA_DIR`, `SMUTJE_MODEL`, `SMUTJE_SANDBOX_IMAGE`,
`SMUTJE_ENCRYPTION_KEY`, `SMUTJE_PERMISSION_TIMEOUT`, `SMUTJE_AUTO_APPROVE`,
provider keys, `RUST_LOG`) and optionally a TOML file pointed to by
`SMUTJE_CONFIG`. See `.env.example` for the full list.

Before submitting a change, run what CI runs:

```sh
make gate    # the same commands, in order, with the web bundle built first
```

which is:

```sh
mbx fmt --all
mbx clippy --workspace --all-targets -- -D warnings
mbx test --workspace -- --test-threads=1
mbx build -p smutje-protocol --target wasm32-unknown-unknown
mbx build -p smutje-client --target wasm32-unknown-unknown
mbx deny check
```

On macOS with Rancher Desktop the testcontainers-based integration tests need
`DOCKER_HOST=unix://$HOME/.rd/docker.sock`; without a Docker socket they skip.

## Layout

```
crates/   protocol, config, providers, agent, tools, mcp, lsp, sync, auth,
          storage, sandbox, editor, terminal, debug, plugins, forge
bins/     server, client, devcli, mock-mcp, mock-auth, mock-llm (test helpers)
deploy/   Containerfile, compose files, Traefik and Quadlet examples
docs/     spec.md, decisions.md, progress.md, state.md, releasing.md
scripts/  e2e.sh, agent-e2e.sh, mcp-e2e.sh, lsp-e2e.sh, sync-e2e.sh,
          auth-e2e.sh, web-e2e.sh, editor-e2e.sh, handoff-e2e.sh,
          cross-machine-e2e.sh
tests/    fixtures (scripted mock provider)
```

## License

AGPL-3.0-or-later. See [`LICENSE`](LICENSE). Every source file carries an SPDX
header, dependencies are checked with `cargo-deny`, and the network-facing
components must link to their source as AGPL section 13 requires.
