# Smutje

## What This Is

A self-hostable, all-Rust coding-agent harness. An axum server holds projects, users, sessions and history; egui/eframe clients on desktop and web steer the same session, and a capable device — or the server itself — executes the agent loop. Projects are Jujutsu repositories synced through the server, and the asset formats stay compatible with OpenCode: config, agents, commands, providers, permissions, MCP and LSP.

## Core Value

Pick up the same session on any device and keep working — same conversation, same working copy, nothing lost in the handoff.

## Requirements

### Validated

<!-- Shipped and confirmed by the phase acceptance runs in docs/progress.md. -->

- ✓ Protocol, storage and axum server with a durable event log and WebSocket replay — existing (Phase 1)
- ✓ Agent loop: streaming, tools, permission engine, compaction, subagents — existing (Phase 2)
- ✓ Providers: OpenAI-compatible, Anthropic, scripted mock; encrypted credentials — existing (Phase 2)
- ✓ MCP client and LSP manager feeding diagnostics back into tool results — existing (Phase 3)
- ✓ Jujutsu sync: per-turn checkpoint, conflicts, undo, Git import — existing (Phase 4)
- ✓ Auth: OIDC, GitHub, AT Protocol, device tokens, identity linking — existing (Phase 5)
- ✓ Desktop and web clients from one egui codebase, with static hosting and branding — existing (Phase 6)
- ✓ Editor and terminal: rope buffer, LSP features, PTY streaming from the sandbox — existing (Phase 7)
- ✓ Executor handoff: registration, heartbeat, migration, reaper fallback, cross-machine run — existing (Phase 9)
- ✓ Design system step 1: theme tokens, two themes, component library, gallery — existing (`docs/ui-design.md` §8 step 1)
- ✓ JetBrains Mono NL bundled in three weights plus italic with a documented fallback chain, and a complete colour and spacing token set measured against the 4.5:1 floor in both themes — Phase 1
- ✓ One router behind a five-route `Screen`, a width-derived Desktop/Compact/Phone panel set at 900/600, one diff parser and painter shared by every consumer, and a headless frame harness that fails a screen drawing nothing — Phase 2
- ✓ The session transcript reads a live turn from one derived stream model (`chat_stream::items`): tool calls pair with their results, orphan results and compaction markers sit in their real places, agent prose is rendered markdown, the header reports `turn N · jj <change>` only from a real checkpoint, and the view follows only at the bottom — Phase 3

### Active

<!-- This milestone: finish `docs/ui-design.md` §8 steps 2, 3, 4 and 7. -->

- [ ] Session view (§4.1) rebuilt on the shared components and wired to the protocol event stream
- [ ] Agent chat focus mode (§4.2) with the context / running-on / LSP sidebar
- [ ] Chat stream components in use: `ToolLine`, `ToolCard`, `ShellBlock`, `TaskCard`, `ThinkingBlock`, `TodoList`, `PermissionPrompt`, `Composer`
- [ ] Settings (§4.5) rebuilt as forms over the endpoints that exist: providers, devices, appearance, editor and terminal toggles
- [ ] First run (§4.6) five-step wizard: sign in, provider, sandbox, project, make it yours
- [ ] Editor and terminal (§4.3): presence carets, hunk toolbar, hover cards, terminal tabs, "send output to Smutje"
- [ ] Accessibility pass (§7): AccessKit roles and labels on every custom widget, announcements for streamed output
- [ ] Headless egui frame tests per rebuilt screen: representative states, phone width, both themes

### Out of Scope

- Phone screens (§4.7–§4.9) — they need the Phase 10 mobile target first
- Executor switcher fidelity pass (§4.4) — Phase 9 shipped it functionally; the scrim/dialog polish is deferred
- Spec Phase 8 (debugger), Phase 10 (mobile) — separate milestones
- Forge integration, backups, cost limits, notifications, plugin host, sharing/CRDT, release packaging — later milestones
- New backend capability. A screen may only use events and endpoints that already exist; protocol changes are additive and only if a screen cannot be built without one
- Settings' Form/JSON toggle, scope provenance and schema-validated JSONC editing — there is no config endpoint or schema; it becomes its own milestone

## Context

- Brownfield. `docs/spec.md` is the product contract; `docs/progress.md` records phases 1–9 and their acceptance runs; `docs/state.md` is the current-state handoff; `.planning/codebase/` holds the evidence-backed map.
- The component library (§3) already exists in `bins/client/src/ui/` and is used only by the gallery. The gap this milestone closes is layout and wiring, not primitives.
- `docs/decisions.md` records deliberate deviations from §3/§9.1 (breadcrumb instead of a project picker, panel toggles in the bar, "+" beside PROJECTS, the executor pill that did not open a switcher). They stay; the last one is stale now that Phase 9 shipped the switcher.
- Visual acceptance is not automated today. Behaviour is covered by reducer and unit tests, the gallery smoke test, and the web hosting e2e; the visual judgement calls are checked by eye on the running desktop client.

## Constraints

- **Language**: Rust only — no new languages, and `crates/protocol` must keep compiling to wasm32.
- **Tooling**: every Cargo command runs through `mbx`; `target/` is a symlink into its cache.
- **Licensing**: AGPL-3.0-or-later, SPDX header on every source file, `cargo-deny` clean.
- **Sandbox**: project commands never run outside the sandbox abstraction.
- **Evidence**: each rebuilt screen ships a headless egui frame test; manual review covers what a frame test cannot judge. No CI screenshot diffing.
- **No regressions**: the existing client tests and the gallery layout test must stay green in both themes and at phone width.

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| GSD roadmap governs current work; `docs/spec.md` stays the product contract and `docs/progress.md` the historical record | Two plan authorities caused drift; the user chose one driver per milestone | — Pending |
| Milestone scope is §8 steps 2, 3, 4, 7 | Phone screens depend on Phase 10; §4.4 already ships functionally | — Pending |
| Acceptance is headless egui frame tests plus a manual pass | Frame tests catch layout and state regressions cheaply; visual taste still needs eyes | — Pending |
| Keep the documented deviations from the mockups | They were deliberate and still hold; one is now stale and gets corrected in `docs/decisions.md` | — Pending |
| Reuse the §3 component library rather than adding widgets | The library is complete and unused; new widgets would fork the design system | — Pending |
| Settings is forms over existing endpoints; Form/JSON and scope provenance are deferred | §4.5's toggle needs a config API, a schema and validation that do not exist; that is a backend milestone, not a screen | — Pending |

## Evolution

This document evolves at phase transitions and milestone boundaries.

**After each phase transition** (via `/gsd-transition`):
1. Requirements invalidated? → Move to Out of Scope with reason
2. Requirements validated? → Move to Validated with phase reference
3. New requirements emerged? → Add to Active
4. Decisions to log? → Add to Key Decisions
5. "What This Is" still accurate? → Update if drifted

**After each milestone** (via `/gsd-complete-milestone`):
1. Full review of all sections
2. Core Value check — still the right priority?
3. Audit Out of Scope — reasons still valid?
4. Update Context with current state

---
*Last updated: 2026-11-16 after initialization*
