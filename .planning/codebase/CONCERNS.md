---
last_mapped_commit: fda2c939e8ea1ac9736351d75812daf054e70418
last_mapped_at: 2026-11-16
---
# Codebase Concerns

**Analysis Date:** 2026-11-16

Scope: full repository (~57k lines of Rust across 16 crates and 6 binaries).
Phases 1–7 and 9 are implemented; Phase 8 (debugger) and Phase 10 (mobile) are
not. 462 `#[test]`/`#[tokio::test]` functions exist, no `#[ignore]` tests.
Known limitations are also recorded in `docs/state.md` §8 and `docs/decisions.md`;
this document adds verified code-level findings.

---

## Tech Debt

**Stub crates with no implementation:**
- Issue: `crates/debug`, `crates/plugins`, and `crates/forge` are 4-line doc-comment
  crates only.
- Files: `crates/debug/src/lib.rs`, `crates/plugins/src/lib.rs`, `crates/forge/src/lib.rs`
- Impact: Phase 8 (DAP debugger), the OpenCode plugin host, and Git-forge
  integration are entirely missing; the workspace claims them in `Cargo.toml`
  members and `docs/state.md`.
- Fix approach: implement in phase order — protocol DTOs/events → DAP transport
  with a mock adapter test → sandbox adapter launch → server endpoints → client
  panel (plan in `docs/state.md` §9B).

**SQLite support absent despite the spec:**
- Issue: `sqlx` is configured with `postgres` only; there is no SQLite driver,
  pool abstraction, or second migration set anywhere.
- Files: `Cargo.toml` (`[workspace.dependencies] sqlx` features),
  `crates/storage/src/lib.rs` (all `PgPool`/`PgRow` types),
  `crates/storage/migrations/*.sql` (Postgres syntax: `uuid`, `timestamptz`,
  `jsonb`, `bigserial`)
- Impact: `crates/storage` hard-depends on Postgres at the type level; the
  spec's "keep SQLite working where the spec says so" is unmet and was deferred
  from Phase 1.
- Fix approach: introduce repository traits over a pool enum (already partly
  abstracted by traits in `crates/storage/src/lib.rs`), then a second migration
  set; `AGENTS.md` still lists Postgres as default.

**Runtime-checked SQL everywhere:**
- Issue: every query is `sqlx::query(...)` with `.bind()`; no `query!`/`query_as!`
  macros and no offline query cache, so schema drift is only caught at runtime.
- Files: `crates/storage/src/lib.rs`, `crates/storage/src/auth.rs`
- Impact: a column rename or type change compiles cleanly and fails at request
  time; `bins/server/tests/*` catch some of this only when Postgres is available.
- Fix approach: enable `sqlx::query!` with `SQLX_OFFLINE=1` and a committed
  `.sqlx` cache, or add a schema-vs-`SELECT` assertion test.

**`jj` CLI wrapper instead of pinned `jj-lib`:**
- Issue: `AGENTS.md` requires "all jj-lib usage in `crates/sync`, with an exact
  pinned version", but `crates/sync` shells out to the `jj` binary and does not
  depend on `jj-lib` at all.
- Files: `crates/sync/src/repo.rs:565` (`run_command_with_auth`),
  `crates/sync/Cargo.toml` (no `jj-lib` dependency),
  `docs/decisions.md` (2026-11-09 "jj CLI behind `crates/sync`")
- Impact: the server needs `jj` 0.34 on `PATH`; a different version only logs a
  warning (`TESTED_JJ_VERSION` in `crates/sync/src/lib.rs:37`,
  `warn_version` in `crates/sync/src/repo.rs`). Template/revset drift becomes a
  runtime failure.
- Fix approach: pin and verify the version hard-fail at startup, or complete the
  planned move to `jj-lib`.

**Per-project sandbox image is stored but ignored:**
- Issue: `projects.sandbox_image` is accepted, persisted, and returned, yet the
  sandbox is chosen only from the global `SMUTJE_SANDBOX_IMAGE`.
- Files: `bins/server/src/sandbox_setup.rs:16`,
  `bins/server/src/routes/projects.rs:46`, `crates/storage/src/lib.rs:331`
- Impact: a user-requested image silently does nothing; two projects cannot use
  different toolchain images.
- Fix approach: pass the project (not just its id) into `for_project` and prefer
  `project.sandbox_image`, falling back to settings.

**Per-agent permission blocks parsed but unused:**
- Issue: agent markdown frontmatter permission blocks are loaded but the loop
  only uses `config.config.permission`.
- Files: `crates/config/src/loader.rs`, `bins/server/src/turn.rs:119`,
  `crates/agent/src/permissions.rs`
- Impact: agent-scoped restrictions do not apply; documented as a gap in
  `docs/decisions.md`.
- Fix approach: merge agent rules over project rules when constructing
  `PermissionEngine`.

**In-memory, non-durable operational state:**
- Issue: todos, remembered permission decisions, active-session set, executor
  registry, and tooling caches live in process memory.
- Files: `crates/tools/src/lib.rs:98` (`MemoryTodoStore`),
  `crates/agent/src/permissions.rs` (`remembered` map),
  `bins/server/src/state.rs:58,123` (todos), `bins/server/src/turn.rs:41`
  (`active_sessions`), `bins/server/src/executors.rs:29` (`LiveExecutor`)
- Impact: todos and "allow for session" decisions vanish on restart; a second
  server replica would not see them (the event hub is also process-local,
  `bins/server/src/state.rs:189`).
- Fix approach: persist todos and session permissions in storage; move executor
  liveness to a table with heartbeat timestamps if replicas are ever wanted.

**Tooling cache has no eviction or invalidation:**
- Issue: `ToolingCache::get_or_init` only inserts; nothing removes a project,
  reloads `opencode.json`, or stops MCP/LSP child processes.
- Files: `bins/server/src/tooling.rs:48-70`
- Impact: editing config requires a server restart; deleted projects leak
  processes and memory for the process lifetime.
- Fix approach: add `remove(project_id)` plus a config-mtime or content hash
  check, and drop `ProjectTooling` (killing children) on removal.

**Duplicated provider and config plumbing:**
- Issue: OpenAI-compatible (`crates/providers/src/openai.rs`, 1081 lines) and
  Anthropic (`crates/providers/src/anthropic.rs`, 890 lines) implement
  near-identical SSE accumulation, usage accounting, and model listing; the
  server and executor duplicate model-config loading and provider wiring.
- Files: `crates/providers/src/openai.rs`, `crates/providers/src/anthropic.rs`,
  `bins/server/src/providers_setup.rs`, `bins/client/src/executor/turn.rs:54-60,93-150`
- Impact: fixes must be made twice; executor and server provider sets already
  differ (executor handles only anthropic/openai/ollama plus generic base URLs).
- Fix approach: extract a shared streaming/usage helper in
  `crates/providers/src/lib.rs` and one `providers_from_secrets` used by both.

**Oversized modules:**
- Issue: several files are well beyond a reviewable size and mix concerns.
- Files: `bins/client/src/ui_editor.rs` (2087),
  `crates/lsp/src/manager.rs` (1614), `bins/client/src/ui_main.rs` (1430),
  `crates/providers/src/openai.rs` (1081), `bins/client/src/ui_settings.rs` (1012)
- Impact: hard to test and review; `ui_editor.rs` alone combines layout, input,
  vim handling, and persistence.
- Fix approach: split by concern (vim input, completion popup, save/format
  lifecycle) as the UI rework in `docs/ui-design.md` §8 proceeds.

**`webfetch` accepts `format: markdown` but does not produce markdown:**
- Issue: only `html` triggers conversion; `markdown` falls through to raw text.
- Files: `crates/tools/src/webfetch.rs:100-110`
- Impact: the advertised schema value silently behaves like `text`.
- Fix approach: either implement text→markdown conversion or drop the enum value.

---

## Known Bugs

**Git smart-HTTP rejects pushes larger than 2 MB:**
- Symptoms: `git push` / `jj git push` against
  `/api/v1/projects/{id}/git/git-receive-pack` fails with HTTP 413 for any
  non-trivial pack.
- Files: `bins/server/src/routes/git.rs:145-150` (`body: Bytes`),
  `bins/server/src/app.rs:111-114` (no `DefaultBodyLimit` override)
- Trigger: push a repository whose compressed pack exceeds 2 MB. axum's default
  `DefaultBodyLimit` is 2 MB and applies to `Bytes`
  (`axum-core-0.5.6/src/ext_traits/request.rs:319`).
- Workaround: none in-tree. The e2e checks push only a `hello.txt`, so CI does
  not catch this.
- Fix: add `.layer(DefaultBodyLimit::max(...))` to the Git routes (and decide a
  cap) or stream the body to `git` stdin instead of buffering it.

**Project history silently truncated to the newest 2000 messages:**
- Symptoms: an executor's model context omits the first messages of a long
  session; the original user instruction can disappear.
- Files: `bins/client/src/executor/store.rs:46-52`
  (`messages(session_id, u32::MAX)`), `crates/storage/src/lib.rs:42`
  (`MAX_LIST_LIMIT = 2_000`), `crates/storage/src/lib.rs:545-562`
  (newest-first `LIMIT`, re-sorted ascending), `bins/server/src/agent_support.rs:36-41`
- Trigger: more than 2000 stored messages in a session; the comment in
  `executor/store.rs` claims the cap is "well above a session's message count".
- Fix: page backwards until the budget is met, or compact server-side before
  loading, and make the truncation explicit in the prompt.

**Server restart can duplicate an in-flight turn:**
- Symptoms: a session assigned to a live device is also executed by the server
  after a restart, because the executor registry is empty until the next
  heartbeat re-registers the device.
- Files: `bins/server/src/turn.rs:26-36` (`is_online` gate),
  `bins/server/src/executors.rs:29` (registry is in-memory),
  `bins/server/src/executors.rs:214-231` (reaper only knows registered devices)
- Trigger: restart the server while a remote executor holds an unfinished turn,
  or send a message before the first heartbeat.
- Fix: treat "assigned device row exists and has a recent `last_seen_at`" as
  online, or reconcile session assignments at startup from `devices.last_seen_at`.

**Stale session status after a crash:**
- Symptoms: sessions stay `Active`, `WaitingForPermission`, or `Migrating`
  forever after a server crash or kill mid-turn; the UI shows a running agent
  that is not running.
- Files: `crates/storage/src/lib.rs:841-855` (status values),
  `bins/server/src/turn.rs:41` (only in-memory guard),
  `bins/server/src/handoff.rs:115-146` (only the reaper clears `Migrating`)
- Trigger: `SIGKILL` during a turn or a handoff.
- Fix: on startup, reset non-terminal statuses for sessions not assigned to a
  live executor, and emit a `SessionUpdated` event for each.

**Executor turns retry without backoff:**
- Symptoms: a failing executor turn leaves the user message unanswered, so the
  next heartbeat re-runs the whole turn immediately.
- Files: `bins/client/src/executor/runtime.rs:145` (fixed-interval heartbeat),
  `bins/server/src/routes/executors.rs:356-375` (unanswered = work)
- Impact: a deterministic failure (bad model, missing key) burns model calls in
  a tight loop.
- Fix: track attempts per message with exponential backoff, as noted in
  `docs/progress.md` "Deviations and gaps".

**Editor mirror defeats undo and collapses disjoint edits:**
- Symptoms: undo restores text through egui's own undo stack, not the rope
  buffer; multiple edits in one frame collapse; completion accepts the whole
  candidate without replacing the typed prefix.
- Files: `bins/client/src/ui_editor.rs` (String mirror), `crates/editor/src/buffer.rs`
  (rope + `EditGroup`), `docs/state.md` §8
- Fix: drive the widget from the rope buffer and send explicit `TextEdit`
  ops (the diff already exists in `EditResult`).

**Vim visual mode is a stub:**
- Symptoms: pressing `v` reports "visual mode is not implemented" and does nothing.
- Files: `crates/editor/src/vim.rs:110-113,243-246`
- Fix: implement selection anchors and operators, or hide the mode toggle.

---

## Security Considerations

**Default development token is a working credential for a fixed user:**
- Risk: `SMUTJE_DEV_TOKEN` defaults to `dev-token`; the middleware accepts it
  as a fully authenticated context for the fixed dev user, granting access to
  that user's projects, sessions, executor list, provider credentials, and
  `git` endpoints. `main.rs` only warns.
- Files: `bins/server/src/config.rs:33,109`, `bins/server/src/auth.rs:62-95`,
  `bins/server/src/main.rs:14-22`
- Current mitigation: a startup warning; `deploy/README.md` tells operators to
  unset it.
- Recommendations: refuse to start with the default token unless
  `SMUTJE_DEV_MODE=1` is set explicitly; remove the dev-token branch from the
  production auth path (the module comment in `auth.rs:1-10` still says it is
  "removed in Phase 5", which is no longer true).

**Provider API keys are delivered decrypted to any registered executor:**
- Risk: `GET /api/v1/executors/secrets` returns plaintext provider keys for the
  account; any device that registers with `can_execute` receives them, over
  whatever transport the deployment uses (plain HTTP is the default in
  `deploy/*`).
- Files: `bins/server/src/routes/executors.rs:151-186`,
  `bins/client/src/executor/turn.rs:93-150`
- Current mitigation: requires a device-bound token and prior registration;
  `ProviderSecret`'s `Debug` redacts the key (`crates/protocol/src/executor.rs:187`).
- Recommendations: document the trust boundary explicitly (an executor is
  trusted with account secrets), require TLS for the secrets route, and consider
  short-lived provider tokens or server-side proxying.

**Cross-tenant authorization hole in session handoff:**
- Risk: `POST /api/v1/sessions/{id}/executor` ignores the caller identity
  entirely (`Extension(_context)`); any authenticated user who knows or guesses a
  session UUID can move another user's session, triggering pauses, checkpoints,
  and events in the victim's project. The executor listing also returns every
  registered executor across users, labelling foreign devices "unknown device",
  which hands the attacker valid device ids.
- Files: `bins/server/src/routes/executors.rs:190-207`,
  `bins/server/src/routes/executors.rs:90-135`,
  `bins/server/src/executors.rs:157-184`,
  `bins/server/src/handoff.rs:26-46` (no ownership check)
- Current mitigation: UUIDv4 session ids are hard to guess; no test covers a
  second user (`bins/server/tests/executors.rs` uses one dev user).
- Recommendations: call
  `load_owned_session(&state, session_id, context.user.id)` before
  `handoff::move_session`, filter `infos` by the caller's device ids, and add a
  cross-user test.

**Project-controlled config executes host processes outside the sandbox:**
- Risk: the workspace (possibly cloned from an untrusted Git URL) supplies
  `opencode.json`/`.opencode`. MCP entries spawn arbitrary commands, and LSP
  entries spawn arbitrary executables, both as the server process user with the
  host environment. This contradicts `AGENTS.md` ("Never run project commands
  outside the sandbox", "All container runtime calls live in `crates/sandbox`").
- Files: `crates/mcp/src/transport.rs:82-110`,
  `crates/lsp/src/manager.rs:733-780`,
  `bins/server/src/tooling.rs:54-70`,
  `crates/config/src/loader.rs:191-230` (discovery from the workspace)
- Current mitigation: only authenticated users can create projects.
- Recommendations: run MCP/LSP either inside the sandbox or only from
  server-owned config; at minimum require an admin allowlist for commands.

**Config `{env:...}` / `{file:...}` substitution leaks host data:**
- Risk: a project `opencode.json` can interpolate process environment variables
  and read arbitrary files (base path joined with `..` allowed) into provider
  `base_url`/`headers` or prompts, exfiltrating them to an attacker endpoint.
- Files: `crates/config/src/loader.rs:254-284`
  (`substitute_string`: `base.join(relative)`, no canonicalization;
  `env.get(name)` over `std::env::vars()` at line 74),
  `bins/server/src/providers_setup.rs:232-259` (config supplies `base_url` and
  `headers`)
- Recommendations: restrict `{file:...}` to workspace-relative paths, deny
  `{env:...}` for known secret names, and never allow config-supplied headers to
  a non-allowlisted host.

**Git import URL is passed to `git`/`jj` unvalidated:**
- Risk: `git_url` accepts any string; `git`/`jj` support `ext::` (command
  execution) and `file://` (host file read) transports, and the clone runs on
  the server host outside the sandbox.
- Files: `bins/server/src/sync_service.rs:87-120`,
  `crates/protocol/src/api.rs:20`, `crates/sync/src/repo.rs:128-136`
- Current mitigation: none beyond non-empty and "sync enabled".
- Recommendations: allow only `https://` (and optionally `ssh://`) with an
  allowlist, and set `GIT_ALLOW_PROTOCOL`/`protocol.ext.allow=never` in the
  clone environment (`run_command_with_auth` already builds that env).

**Sandbox silently degrades to host execution:**
- Risk: when the container runtime is missing or `start` fails, the server
  falls back to `LocalSandbox` and runs agent commands directly on the host. The
  shipped `deploy/*compose.yml` never mounts a Podman/Docker socket, so the
  server container always takes this path even with `SMUTJE_SANDBOX_IMAGE` set.
- Files: `bins/server/src/sandbox_setup.rs:16-33`,
  `deploy/docker-compose.yml`, `deploy/podman-compose.yml`
- Current mitigation: a `tracing::warn!` per project.
- Recommendations: make the fallback opt-in (`SMUTJE_ALLOW_UNSANDBOXED=1`),
  fail project turns otherwise, and document the socket mount in `deploy/README.md`.

**Remote executors are always unsandboxed:**
- Risk: the desktop executor builds `LocalSandbox` unconditionally and runs the
  `bash` tool on the user's machine, contradicting the spec's "sandboxing
  mandatory on every executor". Executor turns also skip MCP tools, LSP
  diagnostics, and durable todos (feature and safety divergence from server turns).
- Files: `bins/client/src/executor/turn.rs:74-86`,
  `bins/client/src/executor/control.rs:44-58` (probe only reports availability)
- Recommendations: reuse `ContainerSandbox` in the executor when a runtime is
  present, and show the chosen isolation in the executor switcher.

**Session tokens travel in WebSocket query strings:**
- Risk: `?token=` is accepted for browser WebSocket handshakes and terminal
  sockets; tokens end up in proxy access logs, browser history, and `Referer`.
- Files: `bins/server/src/auth.rs:52-59,70-73`,
  `bins/client/src/live.rs`, `bins/server/src/routes/terminal.rs`
- Current mitigation: comments explain the browser limitation.
- Recommendations: use a short-lived one-time ticket issued over an
  authenticated HTTP call, as already done for `login_code`
  (`bins/server/src/auth_service.rs:269-317`).

**Open redirect via prefix matching on `app_redirect`:**
- Risk: the allowlist is a raw `starts_with` prefix test, so
  `https://smutje.example.com.evil.tld` passes when
  `https://smutje.example.com` is allowed, and any loopback host is accepted
  regardless of port. A victim completing login with an attacker-chosen
  `app_redirect` has their single-use `login_code` delivered to the attacker.
- Files: `bins/server/src/routes/auth.rs:415-447`,
  `bins/server/src/routes/auth.rs:385-400` (redirect with `login_code`)
- Recommendations: compare parsed scheme/host/port exactly, and append the code
  to a path rather than an arbitrary query.

**File API bypasses symlink containment:**
- Risk: `safe_join` only rejects `..` components; it never canonicalizes, so a
  symlink committed in an imported repository lets `GET/PUT /files` and the
  editor endpoints read or write outside the workspace. The agent tools do guard
  this (`crates/tools/src/paths.rs:11-70` already canonicalizes ancestors).
- Files: `bins/server/src/routes/files.rs:150-169`,
  `bins/server/src/routes/editor.rs:54,104,121,150,219,263`
- Recommendations: replace `safe_join` with the canonicalizing resolver from
  `crates/tools/src/paths.rs` (move it into a shared crate).

**OIDC ID-token signatures are not verified:**
- Risk: identity relies on TLS plus the `userinfo` endpoint; a compromised or
  misconfigured issuer/proxy could assert any subject.
- Files: `crates/auth/src/oidc.rs`, `docs/decisions.md` (2026-11-09 Phase 5)
- Recommendations: fetch JWKS, verify `iss`/`aud`/`exp`/`nonce` and the
  signature on the ID token.

**`LoginState` derives `Debug` with secrets in the clear:**
- Risk: `client_secret` and the serialized DPoP private key are printed if the
  struct is ever formatted with `{:?}` (e.g. a future `tracing::debug!`).
- Files: `crates/auth/src/oidc.rs:25-57`
- Recommendations: hand-write `Debug` redacting both fields, matching
  `ProviderSecret` (`crates/protocol/src/executor.rs:187`).

**Client tokens are persisted in plaintext:**
- Risk: desktop stores access and refresh tokens in eframe's persistence blob;
  the web build stores the same in `localStorage`, readable by any XSS.
- Files: `bins/client/src/state.rs:27-33`, `bins/client/src/app.rs:136-151,661`
- Recommendations: use the OS keyring on desktop, keep the web token in memory
  with refresh-on-load, and shorten `SMUTJE_REFRESH_TOKEN_TTL` (default 30 days,
  `bins/server/src/config.rs:165`).

**Timed-out commands do not kill their process group:**
- Risk: `run_command` kills only the direct child; background processes started
  by `bash` (dev servers, watchers) survive the timeout and keep ports and CPU.
- Files: `crates/sandbox/src/process.rs:38-48` (`child.kill()`),
  `crates/sandbox/src/local.rs:100-120` (`sh -c`)
- Recommendations: start the child in its own process group and kill the group
  (`killpg`/`setsid`), or run inside the container with `--init`.

**Container sandbox has no resource or capability limits:**
- Risk: `run_args` sets no `--memory`, `--pids-limit`, `--cap-drop`, `--user`,
  or read-only rootfs; the container runs as root and can exhaust host
  resources. Network is disabled by default, which is good.
- Files: `crates/sandbox/src/container.rs:211-236`
- Recommendations: add sane defaults (`--cap-drop=ALL`, `--security-opt
  no-new-privileges`, memory/pids limits), configurable via `extra_args`.

**No rate limiting on unauthenticated auth endpoints:**
- Risk: `/api/v1/auth/exchange`, provider start endpoints, and `/readyz` are
  unauthenticated with no throttling; login codes are 32 random bytes
  (`crates/auth/src/util.rs:18-22`) so guessing is impractical, but login-code
  redemption can be used as an oracle and provider callbacks can be spammed.
- Files: `bins/server/src/app.rs` (route table), `bins/server/src/routes/auth.rs`
- Recommendations: add a per-IP token bucket on `/api/v1/auth/*`.

---

## Performance Bottlenecks

**No timeout or retry on model HTTP calls:**
- Problem: provider clients build `reqwest::Client` with defaults (no connect,
  read, or total timeout) and never retry 429/5xx; a stalled SSE stream hangs a
  turn indefinitely.
- Files: `crates/providers/src/openai.rs:82`,
  `crates/providers/src/anthropic.rs:59`
- Improvement path: set `connect_timeout` and an idle-stream timeout, classify
  retryable statuses, and retry with jittered backoff; add a max wall-clock per
  turn in `crates/agent/src/run.rs`.

**Every turn rebuilds provider registry, config, and sandbox:**
- Problem: each turn lists and decrypts credentials from Postgres
  (`providers_setup::build_registry`), re-walks and parses the whole config
  tree, and calls `podman/docker inspect` (and possibly `run`) to obtain a
  sandbox.
- Files: `bins/server/src/turn.rs:79-120`,
  `bins/server/src/sandbox_setup.rs:11-40`,
  `crates/storage/src/lib.rs` (credential listing)
- Improvement path: cache the registry per user with invalidation on credential
  write, compile config once per project hash, and cache the sandbox handle per
  project like `ToolingCache` does for tooling.

**Slash-command expansion does blocking I/O on the request path:**
- Problem: `expand_slash_command` runs a full synchronous config discovery and
  parse (filesystem walk to `/`, YAML frontmatter) inside the async handler,
  on every posted message that starts a turn.
- Files: `bins/server/src/routes/messages.rs:66-71`,
  `bins/server/src/commands.rs:15-26`,
  `crates/config/src/loader.rs:164-190`
- Improvement path: reuse the config already loaded for the turn, or wrap in
  `spawn_blocking` and cache by mtime.

**Unbounded file reads:**
- Problem: the `read` tool reads the entire file into memory before slicing
  lines, and the HTTP file route uses `read_to_string` with no size cap; a
  multi-GB file can OOM the server or executor.
- Files: `crates/tools/src/read.rs:63-70`,
  `bins/server/src/routes/files.rs:78-84`,
  `crates/tools/src/grep.rs:100-116` (`std::fs::read` per candidate file)
- Improvement path: stat first, enforce `SMUTJE_MAX_FILE_BYTES`, and read lines
  incrementally.

**Git RPC buffers whole packs in memory:**
- Problem: the pack body is collected into `Bytes` and then written to `git`
  stdin; response output is also collected before responding.
- Files: `bins/server/src/routes/git.rs:161-205`
- Improvement path: stream request body into stdin and stdout into the response
  body (axum `Body::from_stream`) once the 2 MB limit is lifted.

**Global event fan-out with per-session filtering:**
- Problem: every session event is broadcast to every WebSocket subscriber,
  which then filters by session id; with N controllers and M sessions, each
  socket handles O(M) traffic. A lagged subscriber triggers a full replay loop.
- Files: `bins/server/src/state.rs:186-221`,
  `bins/server/src/routes/ws.rs:60-155`
- Improvement path: key the hub by session id (a `HashMap<SessionId, broadcast>`
  or a `tokio::sync::broadcast` per session) so subscribers receive only their
  stream.

**LSP servers are never evicted:**
- Problem: one language server process (plus two tokio reader tasks) per
  project stays alive for the process lifetime; there is no idle timeout.
- Files: `crates/lsp/src/manager.rs:733-790`,
  `bins/server/src/tooling.rs:48-70`
- Improvement path: idle-shutdown after N minutes and restart on demand; tie
  lifetime to `ToolingCache` eviction.

---

## Fragile Areas

**One shared workspace per project across all sessions:**
- Files: `bins/server/src/state.rs:168-183` (`workspace_for`),
  `bins/server/src/turn.rs:20-47` (per-session concurrency guard only),
  `bins/server/src/turn.rs:160-175` (checkpoint on every turn)
- Why fragile: two sessions in the same project run concurrently in the same
  directory; their edits interleave, and their checkpoints race on the same jj
  working copy (no per-project mutex anywhere in `bins/server/src` or
  `crates/sync`). jj's own lock turns this into intermittent
  "checkpoint failed" warnings rather than data loss, but the agent sees a tree
  another agent is editing.
- Safe modification: add a per-project async mutex around workspace-mutating
  operations, or give each session its own worktree.
- Test coverage: none; `active_sessions` is per session, so concurrent-session
  behaviour is untested.

**Handoff state machine with best-effort steps:**
- Files: `bins/server/src/handoff.rs:26-140`,
  `bins/server/src/routes/executors.rs:190`,
  `bins/server/src/executors.rs:214-231`
- Why fragile: pause/push/assign steps are emitted as progress events; a push
  failure is only warned about, and the only recovery path is the reaper's
  fallback. Combined with the missing ownership check and in-memory registry,
  the invariants are hard to reason about.
- Safe modification: write an integration test per failure point (push fails,
  target vanishes mid-handoff, server restarts mid-handoff) before changing it.
- Test coverage: `bins/server/tests/executors.rs` (801 lines) covers happy paths
  and executor claims; restart and cross-user cases are absent.

**Permission prompt lifecycle depends on a live controller:**
- Files: `bins/server/src/agent_support.rs:210-270`,
  `bins/server/src/config.rs:138` (600 s default timeout)
- Why fragile: `ask` waits on a oneshot held in a `Mutex<HashMap>`; if the
  controller disconnects, the turn stalls for up to 10 minutes and then
  auto-denies. The prompt is also a process-local map, so a restart drops it.
- Safe modification: persist pending requests and answer on reconnect; shorten
  the default timeout.
- Test coverage: broker tests exist in `agent_support.rs`; disconnect behaviour
  is untested.

**Custom LSP framing/reader:**
- Files: `crates/lsp/src/manager.rs:733-830`
- Why fragile: bespoke `Content-Length` framing, per-frame `tokio::spawn` for
  handling, reader tasks dropped on child exit; a malformed frame only logs and
  breaks the loop, leaving pending requests unresolved.
- Safe modification: add a fuzz/fixture test for truncated frames and a
  timeout for pending requests.

**Protocol compatibility surface:**
- Files: `crates/protocol/src/lib.rs` (`PROTOCOL_VERSION`,
  `MIN_SUPPORTED_PROTOCOL_VERSION`), `bins/client/src/live.rs` (handshake)
- Why fragile: clients must tolerate unknown event payloads (they do, per the
  test in `bins/client/src/live.rs:390`), but server-side rejection of old
  clients is only tested indirectly. Additive-only changes are a documented
  rule with no automated check.
- Safe modification: add a CI check that fails when a `ServerMessage` variant is
  removed, and keep an old-client fixture test.

**Two different path-containment implementations:**
- Files: `crates/tools/src/paths.rs:11-70` (canonicalizing) vs
  `bins/server/src/routes/files.rs:150-169` (component-only)
- Why fragile: the safer one is private to the tools crate; any new HTTP route
  will likely copy the weaker one.

---

## Scaling Limits

**Single server process by design:**
- Current capacity: one axum process; the event hub, executor registry, active
  session set, tooling cache, and pending permissions are all in memory.
- Limit: a second replica would duplicate turns, miss events, and reject
  executors registered on the other replica.
- Scaling path: move liveness/permissions/todos to Postgres and use
  `LISTEN/NOTIFY` or a queue for fan-out. Documented in
  `bins/server/src/state.rs:186-190`.

**Event log grows without bound:**
- Current capacity: `event_log` (`crates/storage/migrations/0001_init.sql`) has
  no retention, partitioning, or delete path; there is no project/session
  deletion API at all.
- Limit: disk and query cost grow forever; `docs/progress.md` lists no retention
  work.
- Scaling path: add retention/archival jobs, partition by session or month, and
  implement delete for projects/sessions/users.

**Postgres-only storage:**
- Current capacity: one `PgPool` sized by `PgPoolOptions` defaults.
- Limit: no SQLite fallback, no read replicas, no statement timeout; heavy
  list queries (`list_sessions_awaiting_turn`) run on every heartbeat per
  executor.
- Scaling path: add pool sizing/timeouts from settings and index
  `messages(session_id, created_at, id)` already covers history; consider a
  partial index for sessions awaiting turns.

**One container per project, never removed:**
- Current capacity: `smutje-<project_id>` containers with `sleep infinity`.
- Limit: containers accumulate; images are never re-created when the image or
  config changes; `ContainerSandbox::stop` is never called from server code.
- Scaling path: reference-count sandboxes per project and stop them on idle or
  project deletion.

---

## Dependencies at Risk

**`unsafe-libyaml` via `serde_yaml_ng` (RUSTSEC-2024-0449, ignored):**
- Risk: the ignore rationale in `deny.toml` says frontmatter is "only local
  trusted" input, but project config and agent/command markdown can come from a
  cloned repository (`crates/config/src/loader.rs:109-120`).
- Files: `deny.toml`, `crates/config/src/markdown.rs`
- Impact: parsing untrusted YAML in-process; the crate is archived.
- Migration plan: switch to `serde_yaml_ng`'s replacement or `serde_norway`,
  and add a size/depth limit on frontmatter.

**`testcontainers` → unmaintained `astral-tokio-tar` (RUSTSEC-2026-0440):**
- Risk: dev-only; only extracts images the harness starts.
- Files: `deny.toml`, `crates/storage/tests/postgres.rs`
- Impact: none in production; tests silently skip without Docker or
  `TEST_DATABASE_URL`.

**egui/eframe 0.37 dependency chain advisories (RUSTSEC-2026-0192/0370/0371/0372):**
- Risk: `ttf-parser`, `zvariant`, `zbus_names`, `zvariant_derive` are flagged
  but have no compatible upgrade inside egui 0.37.
- Files: `deny.toml`, `bins/client/Cargo.toml`
- Impact: client builds must stay on this egui line until upstream moves; the
  exceptions are documented but will need revisiting on the next egui bump.

**External `jj` binary (0.34 tested):**
- Risk: templates and revsets in `crates/sync/src/repo.rs` are version-sensitive;
  an untested version only warns, so a `jj` upgrade can break sync and handoff
  in production.
- Files: `crates/sync/src/lib.rs:36-37`, `crates/sync/src/repo.rs:521`
- Migration plan: hard-fail at startup on a major/minor mismatch, and pin the
  version in `deploy/` images (CI already installs 0.34).

---

## Missing Critical Features

**No project, session, or account deletion:**
- Problem: there is no delete route or repository method for projects,
  sessions, or users; only provider credentials and devices can be deleted.
- Files: `bins/server/src/routes/projects.rs`, `bins/server/src/routes/sessions.rs`,
  `crates/storage/src/lib.rs` (repository traits)
- Blocks: data retention/GDPR obligations, cleaning up workspaces and bare
  remotes, freeing executor containers, and any "reset my account" flow.

**No retention or archival of the event log:**
- Problem: `event_log` and `messages` are append-only forever.
- Files: `crates/storage/migrations/0001_init.sql`
- Blocks: long-running deployments; backup/restore strategy.

**No cost or token budgets:**
- Problem: `LoopSettings` caps steps at 40 (`crates/agent/src/run.rs:48`) but
  there is no per-user, per-session, or per-day spend limit; usage is only
  recorded as events.
- Files: `crates/agent/src/run.rs`, `crates/providers/src/lib.rs` (usage types)
- Blocks: safe multi-user hosting and unattended executors.

**Phase 8 debugger, Phase 10 mobile, plugin host, Git forges:**
- Problem: stubs and platform code exist but no implementation or packaging.
- Files: `crates/debug/src/lib.rs`, `crates/plugins/src/lib.rs`,
  `crates/forge/src/lib.rs`, `bins/client/src/platform.rs` (android/ios cfgs),
  `docs/releasing.md` (packaging plan only)
- Blocks: spec completeness; `docs/spec.md` promises all four.

**Other documented gaps:**
- Native Bedrock/Vertex adapters and `models.dev` metadata
  (`docs/decisions.md`), remote MCP OAuth (`crates/mcp/src/config.rs:44-47`),
  OIDC JWKS verification, loopback redirect listener for native login,
  backups, notifications, sharing/multiplayer.

---

## Test Coverage Gaps

**Container sandbox is never executed:**
- What's not tested: `ContainerSandbox::start`, exec, and interactive PTY
  against a real Podman/Docker; only argument construction is asserted.
- Files: `crates/sandbox/src/container.rs:252-330`,
  `scripts/e2e.sh` (runs with `SMUTJE_SANDBOX_IMAGE` unset, hence `LocalSandbox`)
- Risk: the production sandbox path is the least exercised code in the repo;
  container PTY and mount behaviour are unverified (`docs/progress.md`).
- Priority: High.

**Git push larger than the body limit:**
- What's not tested: `receive_pack` with a pack over 2 MB.
- Files: `bins/server/src/routes/git.rs:145-205`,
  `scripts/cross-machine-e2e.sh` (pushes one small file)
- Risk: the 413 bug above ships unnoticed; any real repository push fails.
- Priority: High.

**Cross-user authorization:**
- What's not tested: any second user. The harness in
  `bins/server/tests/executors.rs` builds one dev user, so ownership checks on
  `set_session_executor`, executor listing, and provider credentials are only
  tested for the "same user" case.
- Files: `bins/server/tests/executors.rs`, `bins/server/tests/api.rs`
- Risk: IDOR-style regressions are invisible.
- Priority: High.

**Executor feature parity:**
- What's not tested: an executor turn with MCP tools, LSP diagnostics, or
  persisted todos (it has none of them).
- Files: `bins/client/src/executor/turn.rs:63-90`
- Risk: users moving a session to a desktop get a degraded agent with no
  warning beyond the executor chip.
- Priority: Medium.

**Editor and Vim behaviour:**
- What's not tested: UI-level undo coalescing, multi-edit frames, completion
  prefix replacement, visual mode.
- Files: `bins/client/src/ui_editor.rs`, `crates/editor/src/vim.rs`
- Risk: the known editor bugs have no regression net; only buffer-level unit
  tests exist in `crates/editor/src/buffer.rs`.
- Priority: Medium.

**Visual/browser acceptance is manual:**
- What's not tested: the component gallery and real layouts in a browser and on
  desktop; `bins/client` tests are reducer/unit level plus a web hosting e2e.
- Files: `bins/client/src/ui/gallery.rs`, `scripts/web-e2e.sh`,
  `docs/state.md` §8
- Risk: layout and accessibility regressions ship silently; AccessKit labelling
  is explicitly pending.
- Priority: Medium.

**Postgres tests skip without a database:**
- What's not tested: the entire storage integration suite when neither
  `TEST_DATABASE_URL` nor Docker is available; tests print a skip and pass.
- Files: `crates/storage/tests/postgres.rs:30-62`
- Risk: contributors and sandboxes get a green run with storage untested.
  CI provides a Postgres service, so CI is covered.
- Priority: Low.

**OIDC/AT Proto flows only against mocks:**
- What's not tested: real issuer responses, ID-token validation (absent), PAR
  and DPoP edges.
- Files: `bins/mock-auth/src/lib.rs`, `scripts/auth-e2e.sh`
- Risk: the unverified-ID-token gap cannot be caught by the current suite.
- Priority: Medium.

**Handoff across genuinely separate hosts:**
- What's not tested: the "other machine" is a second process with its own data
  directory on the same host; no distinct network host is used.
- Files: `scripts/cross-machine-e2e.sh`, `docs/progress.md`
- Risk: packaging, firewall, and clock-skew issues remain unproven.
- Priority: Medium.

---

*Concerns audit: 2026-11-16*
