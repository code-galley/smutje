# AGENTS.md

## Project
A self-hosted, all-Rust coding-agent harness: an axum server (Docker/Podman, Postgres, Traefik) plus egui/eframe clients for desktop, web (WASM), Android, and iOS. Compatible with OpenCode config, agents, commands, themes, permissions, MCP, LSP, and plugins. Full spec: docs/spec.md.

## How to work
- The product contract is `docs/spec.md`. **Current work is planned and tracked in `.planning/ROADMAP.md`** (GSD); its phase numbers are milestone-scoped and unrelated to the spec phase numbers. `docs/progress.md` is the record of spec phases 1–9, which are shipped.
- Never start a phase before the previous phase's acceptance check passes.
- UI work follows docs/ui-design.md; its §8 is the build order and it wins over the spec on visual detail.
- Within a phase, follow its task list in order; GSD keeps state in `.planning/STATE.md`, and `docs/progress.md` stays the historical record for spec phases.
- Keep changes small and focused; one task per change, with tests.
- Run every Cargo command through `mbx` (`mbx build`, `mbx test`, `mbx clippy`, `mbx fmt`, `mbx run`, `mbx deny`). `target/` is a symlink into mbx's cache and the Cargo shim is not installed, so plain `cargo` runs outside mbx's accounting and its gc can evict the live target directory mid-build. Use `mbx clean`, never `cargo clean`.
- Before finishing any task run: mbx fmt --all, mbx clippy --workspace --all-targets -- -D warnings, mbx test --workspace, and the wasm32 check for protocol and client.
- Record every non-obvious decision or assumption in docs/decisions.md (date, decision, reason).
- If the spec is ambiguous, follow OpenCode's documented behavior and note the assumption; if still unclear, stop and ask.

## Rules
- Rust only. No new languages except the JS plugin shim inside crates/plugins.
- crates/protocol must always compile to wasm32: no tokio, no filesystem, no native-only deps.
- All jj-lib usage lives in crates/sync, with an exact pinned version.
- All container runtime calls live in crates/sandbox; support rootless Podman first, Docker as fallback.
- Never run project commands outside the sandbox.
- Postgres is the default database; keep SQLite working where the spec says so.
- Dependencies must be AGPL-3.0-compatible; `mbx deny check` must pass.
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
