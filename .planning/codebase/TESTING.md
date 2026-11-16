---
last_mapped_commit: fda2c939e8ea1ac9736351d75812daf054e70418
last_mapped_at: 2026-11-16
---
# Testing Patterns

**Analysis Date:** 2026-11-16

## Test Framework

**Runner:**
- Built-in `cargo test` / libtest. No `nextest`, `rstest`, `proptest`, or `insta` in any manifest.
- Test counts: 366 `#[test]` + 98 `#[tokio::test]` attributes across 464 tests in 95 test modules (197 `.rs` files total). `docs/state.md` records **465 passed, 0 failed** for `mbx test --workspace` on 2026-11-16.
- Tokio macros come from the workspace dependency (`tokio = { version = "1", features = ["macros", ...] }` in `Cargo.toml`); crates add `[dev-dependencies] tokio` with the features they need (`crates/storage/Cargo.toml`, `crates/mcp/Cargo.toml`).

**Assertion Library:**
- Standard library macros only: `assert!` (473), `assert_eq!` (1188), `assert_ne!` (8), `matches!` (78).
- No external assertion crate; custom assertion helpers are plain functions (`contrast()` in `bins/client/src/ui/primitives.rs`).

**Run Commands:**
```bash
mbx test --workspace                    # everything (local convention, see AGENTS.md)
mbx test -p smutje-storage              # one crate
mbx test -p smutje-server --test api    # one integration target
mbx fmt --all
mbx clippy --workspace --all-targets -- -D warnings
mbx build -p smutje-protocol --target wasm32-unknown-unknown
mbx build -p smutje-client --target wasm32-unknown-unknown

# Postgres tests: use a live instance instead of testcontainers
TEST_DATABASE_URL=postgres://smutje:smutje@localhost:5432/smutje mbx test -p smutje-storage

# Acceptance scripts (each starts its own throwaway Postgres/server)
bash scripts/e2e.sh
bash scripts/agent-e2e.sh
bash scripts/mcp-e2e.sh
CARGO=mbx bash scripts/handoff-e2e.sh
```
- `AGENTS.md` is explicit: every Cargo command goes through `mbx` locally (`target/` is a symlink into mbx's cache; plain `cargo` runs outside its accounting). CI uses plain `cargo` (`.github/workflows/ci.yml`).
- Watch mode: not configured. Use `mbx test -p <crate>` in a loop.

## Test File Organization

**Location:**
- Unit tests are co-located at the bottom of the module under `#[cfg(test)] mod tests` — 95 files use this pattern, e.g. `crates/tools/src/paths.rs:74`, `crates/providers/src/mock.rs`, `bins/client/src/reducer.rs:421`, `bins/client/src/ui/primitives.rs:274`.
- Integration tests live in a per-crate/per-binary `tests/` directory (10 files):
  - `crates/agent/tests/agent_loop.rs` (4)
  - `crates/auth/tests/flows.rs` (4)
  - `crates/config/tests/config.rs` (10)
  - `crates/lsp/tests/rust_analyzer.rs` (2)
  - `crates/storage/tests/postgres.rs` (11)
  - `crates/sync/tests/sync.rs` (6)
  - `bins/mock-auth/tests/flow.rs` (3)
  - `bins/mock-mcp/tests/roundtrip.rs` (2)
  - `bins/server/tests/api.rs` (12)
  - `bins/server/tests/executors.rs` (16)
- Shell-driven acceptance tests live in `scripts/*-e2e.sh` and drive `bins/devcli` subcommands (`e2e`, `agent-e2e`, `terminal-e2e`).
- No `tests/` at the workspace root for Rust; the root `tests/fixtures/` directory holds JSON scripts consumed by the shell tests.

**Naming:**
- Files are named after the subsystem or scenario: `postgres.rs`, `agent_loop.rs`, `flows.rs`, `roundtrip.rs`, `executors.rs`.
- Test functions are sentences describing the guaranteed behaviour: `projects_and_sessions_round_trip`, `stdio_round_trip`, `a_missing_server_is_refused`, `denying_permission_leaves_the_file_untouched`, `edit_diagnostics_are_appended_to_the_tool_result`, `handles_arbitrary_byte_splits`.
- No `test_` prefix and no numeric suffixes.

**Structure:**
```
crates/<crate>/
├── src/
│   └── <module>.rs          # #[cfg(test)] mod tests { ... } at the bottom
└── tests/
    └── <subsystem>.rs       # integration target, real deps
bins/<bin>/
├── src/
└── tests/
    └── <scenario>.rs
scripts/
└── <topic>-e2e.sh           # black-box acceptance via devcli
```

## Test Structure

**Suite Organization:**

Unit tests: `use super::*;` plus private builder helpers, then focused tests.
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use async_trait::async_trait;

    fn model(provider: &str, id: &str) -> ModelInfo { /* ... */ }

    struct FailingProvider;

    #[async_trait]
    impl Provider for FailingProvider { /* ... */ }

    #[test]
    fn model_ref_parses_provider_and_model() {
        let parsed = ModelRef::parse("openai/gpt-4o").expect("valid reference");
        assert_eq!(parsed.provider, "openai");
        assert_eq!(parsed.model, "gpt-4o");
    }
}
```
(`crates/providers/src/lib.rs` test module)

Integration tests: one `Harness`/`Fixture` struct plus an async constructor that returns `Option` so the suite can skip.
```rust
struct Harness {
    store: PgStore,
    _container: Option<ContainerAsync<Postgres>>,
}

async fn harness() -> Option<Harness> {
    let (url, container) = match std::env::var("TEST_DATABASE_URL") {
        Ok(url) => (url, None),
        Err(_) => match Postgres::default().start().await {
            Ok(container) => { /* ... */ (url, Some(container)) }
            Err(error) => {
                eprintln!("skipping Postgres tests: cannot start container: {error}");
                return None;
            }
        },
    };
    // ...
}

#[tokio::test]
async fn projects_and_sessions_round_trip() {
    let Some(harness) = harness().await else { return; };
    // ...
}
```
(`crates/storage/tests/postgres.rs`; the same shape appears in `bins/server/tests/api.rs` and `bins/server/tests/executors.rs`)

**Patterns:**
- Setup is a plain async function, not a fixture macro: `harness()`, `harness_with_web(web_dir)`, `fixture()`, `fixture_with_config(config)`, `loader(cwd, home)`, `spawn(build)`, `setup(text, caret)`.
- Teardown is RAII: `TempDir` (`tempfile::tempdir()`), `ContainerAsync<Postgres>` held in the harness as `_container` so Drop stops the container, `LspManager::shutdown().await` called explicitly (`crates/lsp/tests/rust_analyzer.rs`).
- Assertions carry a diagnostic message when the value matters: `assert!(json.get("type").is_some(), "part must be tagged: {json}")`, `assert_eq!(settings.max_sessions, 1, "value {value:?}")`.
- Data builders use fixed values for determinism: `Uuid::from_u128(1)`, `Utc.with_ymd_and_hms(2026, 11, 10, 12, 0, 0).single().unwrap()` (`bins/client/src/reducer.rs`, `crates/protocol/src/model.rs`).
- Table-driven loops over edge cases instead of separate tests: `for value in ["0", "many", ""] { ... }` (`bins/client/src/executor/headless.rs`), `for part in parts { ... }` (`crates/protocol/src/model.rs`).
- Test-local `helper` functions sit above the tests and are `fn`, not `async fn`, unless they do I/O.

## Mocking

**Framework:** Hand-written fakes and in-process servers. No `mockall`, no `wiremock`, no HTTP record/replay.

**Patterns:**

Scripted LLM provider (used by the agent loop tests):
```rust
let provider = MockProvider::new(
    "mock",
    vec![model("mock", "mock-model")],
    vec![vec![
        StreamEvent::TextDelta("hello".into()),
        StreamEvent::Finish(FinishReason::Stop),
    ]],
);
// ... run turn ...
assert_eq!(provider.requests().len(), 1);
```
(`crates/providers/src/mock.rs`, used from `crates/agent/tests/agent_loop.rs`)

In-memory fakes for storage and permissions:
```rust
struct RecordingBroker { calls: AtomicUsize, answer: PermissionDecision }

#[async_trait]
impl PermissionBroker for RecordingBroker {
    async fn ask(&self, request: PermissionRequest) -> PermissionDecision {
        assert_eq!(request.tool, "write");
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.answer
    }
}

struct MemoryStore { session: Session, messages: AsyncMutex<Vec<Message>>, /* ... */ }
```
(`crates/agent/tests/agent_loop.rs`)

In-process HTTP authorization servers on an ephemeral port:
```rust
async fn spawn<F>(build: F) -> String
where F: FnOnce(String) -> Router + Send + 'static
{
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind mock server");
    let base = format!("http://{}", listener.local_addr().expect("mock address"));
    tokio::spawn(async move { axum::serve(listener, build(base.clone())).await.expect("serve mock auth"); });
    base
}
```
(`crates/auth/tests/flows.rs` — "Every authorization server runs in-process on `127.0.0.1:0`, so these tests never touch the network")

Router-level requests without sockets:
```rust
let response = app.clone().oneshot(request("/v1/chat/completions")).await.unwrap();
```
(`bins/mock-llm/src/lib.rs` uses `tower::ServiceExt`; `bins/server/tests/api.rs` wraps this in a `call(app, method, uri, token, body)` helper)

Mock binaries and fixtures:
- `bins/mock-llm` — OpenAI-compatible streaming endpoint, configured by `MOCK_LLM_*`, counts served calls.
- `bins/mock-mcp` — stdio MCP server with `add`, `echo`, `fail` tools; `bins/mock-mcp/tests/roundtrip.rs` launches it through `env!("CARGO_BIN_EXE_smutje-mock-mcp")`.
- `bins/mock-auth` — OIDC + AT Protocol authorization server for `scripts/auth-e2e.sh` and `bins/mock-auth/tests/flow.rs`.
- `tests/fixtures/mock-agent.json`, `mock-lsp.json`, `mock-mcp.json` — scripted model turns consumed through `SMUTJE_MOCK_SCRIPT` by `scripts/*-e2e.sh`.

**What to Mock:**
- The LLM provider (never a real API — `AGENTS.md`: "Never call real LLM APIs in CI").
- Identity providers and forge APIs (in-process axum servers).
- `AgentStore`, `PermissionBroker`, `TodoStore`, `SubagentRunner`, `Sandbox` when the unit under test is pure logic.
- File system access goes to real `tempfile` directories, not a fake FS.

**What NOT to Mock:**
- The axum router in `bins/server/tests/*` — tests call the real `build_app(state)` with a real `PgStore` against a real Postgres.
- The tool implementations — `crates/tools/src/lib.rs` drives `ReadTool`, `EditTool`, `BashTool`, etc. against real temp directories.
- `jj` and `rust-analyzer` — integration tests run the real binaries and skip when absent.

## Fixtures and Factories

**Test Data:**
- Temporary directories: `tempfile::tempdir()` inside unit tests (`crates/tools/src/lib.rs`, `crates/lsp/src/config.rs`); `TempDir` stored in the fixture struct for integration tests (`crates/config/tests/config.rs`, `crates/sync/tests/sync.rs`).
- Small factories with fixed IDs/timestamps:
  ```rust
  fn ts() -> DateTime<Utc> {
      Utc.with_ymd_and_hms(2026, 11, 10, 12, 0, 0).single().unwrap()
  }
  fn session() -> Session { /* SessionId::from_uuid(Uuid::from_u128(1)) ... */ }
  fn text_message(id: u128, text: &str) -> Message { /* ... */ }
  ```
  (`bins/client/src/reducer.rs`)
- File writers for config fixtures:
  ```rust
  fn write(path: &Path, content: &str) {
      if let Some(parent) = path.parent() { fs::create_dir_all(parent).unwrap(); }
      fs::write(path, content).unwrap();
  }
  ```
  (`crates/config/tests/config.rs`)
- Postgres seeding helpers: `seed_user(&PgStore) -> UserId` (`crates/storage/tests/postgres.rs`).

**Location:**
- Inline in the test module or top of the integration test file. There is no shared `test-utils` crate.
- Cross-language fixtures live in `tests/fixtures/` (JSON only) and are referenced by shell scripts, not Rust code.

## Coverage

**Requirements:** None enforced. No `tarpaulin`, `cargo-llvm-cov`, or coverage job exists in `.github/workflows/ci.yml` or any `Cargo.toml`; nothing fails on a coverage threshold.

**View Coverage:**
```bash
# No project-configured command. Any standard tool must be run outside mbx:
cargo llvm-cov --workspace        # not wired into CI
```
- Health is tracked manually in `docs/state.md` ("Verification snapshot": test count, fmt, clippy, wasm, deny, acceptance scripts).
- Test density is intentionally uneven: pure-logic crates are heavily tested (`crates/editor` 53, `bins/client` 74, `crates/providers` 45, `crates/mcp` 30), while stub crates have none (`crates/debug`, `crates/forge`, `crates/plugins` — documented as phase stubs).
- Per-crate test attribute counts: agent 16, auth 17, config 13, editor 53, lsp 24, mcp 30, protocol 26, providers 45, sandbox 15, storage 22, sync 26, terminal 17, tools 19, client 74, devcli 7, mock-auth 3, mock-llm 3, mock-mcp 2, server 52.

## Test Types

**Unit Tests:**
- Co-located `mod tests`; no I/O except `tempfile` and `#[tokio::test]` for async functions.
- Cover parsers/accumulators (`crates/providers/src/sse.rs`), config resolution (`crates/config`), editor buffer/vim/keymap (`crates/editor`), reducers and UI label/colour logic (`bins/client/src/reducer.rs`, `bins/client/src/ui/primitives.rs`), and protocol serde round-trips (`crates/protocol/src/*`).
- Client UI tests are deliberately render-free: tests call pure `#[must_use]` helpers, not `egui::Ui` (see `bins/client/src/ui/mod.rs`).

**Integration Tests:**
- Real Postgres via `testcontainers` (`testcontainers = "0.27"`, `testcontainers-modules` with `postgres` feature in `crates/storage/Cargo.toml` and `bins/server/Cargo.toml`) or via `TEST_DATABASE_URL`.
- Real router through `tower::ServiceExt::oneshot` with a bearer `TOKEN` constant (`bins/server/tests/api.rs`).
- Real tool stack with `LocalSandbox` and `MockProvider` for full agent turns (`crates/agent/tests/agent_loop.rs`).
- Real `jj` binary for sync (`crates/sync/tests/sync.rs`) and real `rust-analyzer` for diagnostics (`crates/lsp/tests/rust_analyzer.rs`).
- Async tests that need multiple threads declare it: `#[tokio::test(flavor = "multi_thread")]` (`crates/lsp/tests/rust_analyzer.rs`).

**E2E Tests:**
- Bash acceptance scripts in `scripts/`, each starting throwaway Postgres and/or the server, then driving `smutje-devcli` (`bins/devcli/src/e2e.rs`, `agent_e2e.rs`, `terminal_e2e.rs`):
  - `scripts/e2e.sh` — compose stack, health/readiness, project/session/message, WS replay after reconnect.
  - `scripts/agent-e2e.sh` — seeded file, scripted model, permission answers, live `file_diff`.
  - `scripts/mcp-e2e.sh`, `scripts/lsp-e2e.sh` — namespaced MCP tool call, real rust-analyzer diagnostics.
  - `scripts/sync-e2e.sh`, `scripts/cross-machine-e2e.sh`, `scripts/handoff-e2e.sh` — jj sync, desktop executor, handoff.
  - `scripts/auth-e2e.sh`, `scripts/web-e2e.sh`, `scripts/editor-e2e.sh` — OIDC/AT Proto, trunk wasm build, editor+terminal.
- Each script honours `CARGO` so `CARGO=mbx scripts/handoff-e2e.sh` works locally, and `set -Eeuo pipefail` with a `cleanup` trap that collects server logs on failure (`scripts/e2e.sh`).
- CI runs each script as its own job, with services/tools installed per job (`.github/workflows/ci.yml`).

## Skip Policy

Tests that need an external capability print a reason and **return**, never fail:
- Postgres: `TEST_DATABASE_URL` → else `testcontainers` → else `eprintln!("skipping Postgres tests: cannot start container: …"); return None` (`crates/storage/tests/postgres.rs`, `bins/server/tests/api.rs`).
- `jj`: `require_jj()` prints a "skipping sync integration test: `jj` is not available" line (`crates/sync/tests/sync.rs`).
- `rust-analyzer`: `if !rust_analyzer_is_runnable() { eprintln!("skipping: rust-analyzer is not runnable"); return; }` (`crates/lsp/tests/rust_analyzer.rs`).
- Tooling in scripts: `scripts/web-e2e.sh` skips without `trunk`, `scripts/lsp-e2e.sh` without rust-analyzer, `scripts/sync-e2e.sh` without `jj`.
- CI always provides the real dependency so the skip path is not what CI relies on — see `docs/decisions.md` ("Integration tests use testcontainers, with a graceful skip").

## Common Patterns

**Async Testing:**
```rust
#[tokio::test]
async fn stdio_round_trip() {
    let client = McpClient::connect(config()).await.expect("connect");
    let echo = client.call_tool("echo", json!({"text": "hello"})).await.expect("echo");
    assert_eq!(echo.content, "echo: hello");
}
```
(`bins/mock-mcp/tests/roundtrip.rs`)

**Error Testing:**
```rust
assert!(matches!(
    ModelRef::parse("gpt-4o"),
    Err(ProviderError::InvalidModelRef(_))
));
```
(`crates/providers/src/lib.rs`); also `expect_err` with a reason and substring assertions on messages:
```rust
let error = ExecutorSettings::from_lookup(lookup(&[("SMUTJE_TOKEN", "t")])).expect_err("no server");
assert!(error.contains("SMUTJE_SERVER"), "{error}");
```
(`bins/client/src/executor/headless.rs`)

**Serde Round-Trip:**
```rust
for part in parts {
    let json = serde_json::to_value(&part).unwrap();
    assert!(json.get("type").is_some(), "part must be tagged: {json}");
    let back: Part = serde_json::from_value(json).unwrap();
    assert_eq!(back, part);
}
```
(`crates/protocol/src/model.rs`; the same shape in `crates/protocol/src/wire.rs`, `event.rs`, `api.rs`, `terminal.rs`, `ids.rs`)

**Timeout-Bound E2E:**
```rust
const E2E_TIMEOUT: Duration = Duration::from_secs(10);
timeout(E2E_TIMEOUT, await_event(&mut socket, ...)).await.context("waiting for the event")?;
```
(`bins/devcli/src/e2e.rs`, `agent_e2e.rs`)

**Concurrency Assertions:** atomics on the fake to count invocations, e.g. `calls: AtomicUsize` + `fetch_add(Ordering::SeqCst)` (`crates/agent/tests/agent_loop.rs`), `AtomicU64` served-call counter in `bins/mock-llm/src/lib.rs`.

**Adding a Test (project convention):**
1. Pure logic → `#[cfg(test)] mod tests` at the bottom of the same file, `use super::*;`, builders above the tests.
2. Needs the database/router/tool stack → new `tests/<subsystem>.rs` with a `Harness`/`Fixture` returning `Option` and a skip message.
3. Needs an external binary or a full deployment → a `scripts/<topic>-e2e.sh` plus a `devcli` subcommand; add a job in `.github/workflows/ci.yml`.
4. Never call a real LLM API. Use `MockProvider`, `bins/mock-llm`, or `tests/fixtures/mock-*.json`.
5. Before finishing: `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings`, `mbx test --workspace`, wasm32 checks for protocol and client (`AGENTS.md`).

---

*Testing analysis: 2026-11-16*
