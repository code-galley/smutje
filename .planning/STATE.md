---
gsd_state_version: 1.0
milestone: v1.0
milestone_name: milestone
status: phase_complete
stopped_at: "Phase 04 verified 70/70 (human_needed only on the blocked browser pass); Phase 05 ready to plan"
last_updated: "2026-11-20T22:15:00.000Z"
last_activity: 2026-11-20
progress:
  total_phases: 9
  completed_phases: 4
  total_plans: 42
  completed_plans: 42
  percent: 44
---

<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
---
gsd_state_version: '1.0'
status: Executing Phase 04
progress:[███░░░░░░░] 33%
  total_phases: 9
  completed_phases: 0
  total_plans: 0
  completed_plans: 0
  percent: 0
---

# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-11-16)

**Core value:** Pick up the same session on any device and keep working — same conversation, same working copy, nothing lost in the handoff.
**Current focus:** Phase 04 — Session interaction and shell

## Current Position

Phase: 05 (Agent chat focus mode) — READY TO PLAN (04 complete 2026-11-20)
Plan: 16 of 16 executed; re-verified 70/70 with no regressions
Status: Phase 04 COMPLETE. `04-VERIFICATION.md` 70/70, status `human_needed` only because UAT test 9 (browser) is blocked on an uninstalled trunk/wasm-bindgen; the gate is 6/6 green (730 passed, 54 targets). SESSION-04/08/09 flipped to Complete.
Last activity: 2026-11-20

Progress: [████████▉░] 98%

## Performance Metrics

**Velocity:**

- Total plans completed: 26
- Average duration: —
- Total execution time: 0.0 hours

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| 01 | 8 | - | - |
| 02 | 10 | - | - |
| 03 | 8 | - | - |

**Recent Trend:**

- Last 5 plans: —
- Trend: —

*Updated after each plan completion*
**Per-Plan Metrics:**

| Plan | Duration | Tasks | Files |
|------|----------|-------|-------|
| Phase 01 P01 | 10min | 3 tasks | 9 files |
| Phase 01 P02 | 4min | 2 tasks | 12 files |
| Phase 04 P10 | 2min | 2 tasks | 2 files |
| Phase 04 P11 | 3min | 2 tasks | 4 files |
| Phase 04 P12 | 2min | 3 tasks | 2 files |
| Phase 04 P13 | 12min | 2 tasks | 3 files |
| Phase 04 P14 | 7min | 2 tasks | 3 files |
| Phase 04 P15 | 35min | 2 tasks | 18 files |
| Phase 04 P16 | 50min | 4 tasks | 10 files |

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table. Recent decisions affecting current work:

- Roadmap: nine phases, not the research's seven — foundation split into tokens (P1) and routing/harness (P2), Session split into transcript (P3) and interaction (P4).
- Roadmap: zero protocol changes this milestone; the affordances that would need them are copy-edited out rather than faked.
- Roadmap: Phase 8 (editor/terminal) is gated on a presence-caret spike — its scope is not fixed before that spike clears.
- Roadmap: GSD phase numbers are milestone-scoped and unrelated to spec phases 1–9 in `docs/progress.md`.
- [Phase 01]: Plan 01-01: weight is a family — one FontFamily::Name per weight, each repeating the full proportional fallback tail; Regular alone leads Proportional and Monospace (egui 0.37's FontId has no weight field).
- [Phase 01]: Plan 01-01: Text derives Clone not Copy because epaint 0.37's FontId is not Copy; scale slots use Id::unique because Id::new is deprecated.
- [Phase 01]: Plan 01-01: JetBrains Mono's four NL faces share vertical metrics, so a bold run is not taller than a regular one — the bold-fit test compares atlas footprints instead.
- [Phase 01]: Plan 01-01: install_fonts is a wrapper in theme.rs over fonts::font_definitions(); a re-export used only from tests is an unused import in a bin crate.
- [Phase 01]: Plan 01-02: every emphasis in bins/client/src/ui is a real Weight at a Role; zero RichText::strong() remains, enforced by no_strong_in_ui.
- [Phase 01]: Plan 01-02: diff_counts uses Role::Meta; shell_block ok/failed and permission_prompt Allow-once were the actual second strong() sites and got Bold/Code and Bold/Label.
- [Phase 01]: Plan 01-02: rs_files_under lives in the cfg(test) ui::discipline module and is reused by plans 01-05 and 01-06.
- [Phase 04]: Plan 04-10: select_session writes Screen::Session as its first statement, before the already-selected guard, so the Open button, palette row, new-session path and startup restore all navigate from one writer (UAT test 12).
- [Phase 04]: Plan 04-10: the palette's Project arm routes to Screen::Projects at its call site, not inside select_project, because that method is also the reconcile path.
- [Phase 04]: Plan 04-10: a startup restore that selects the last session now lands on the session screen instead of the project screen — accepted; the decision entry for 04-14 records it.
- [Phase 04]: Plan 04-11: create_session writes status explicitly and migration 0005 defaults sessions.status to idle — the fix belongs in storage, not the client, because send_plan's queue on Active is load-bearing (UAT test 13).
- [Phase 04]: Plan 04-11: the 0005 backfill and 04-13's reset_orphaned_sessions share one predicate (active/waiting_for_permission/migrating AND executor_device_id IS NULL), never touching updated_at, because a boot repair is not user-visible activity and a device owns its session's status.
- [Phase 04]: Plan 04-12: maybe_start publishes Active through ServerAgentStore::set_session_status after active_sessions accepts and before the spawn, so an accepted turn is never observably idle; a failed write is logged, not fatal.
- [Phase 04]: Plan 04-12: the api harness keeps state and store (not the database URL) and gains a settings hook; harness() and harness_with_web stay thin wrappers, and 04-13 adds database_url when its restart test builds a second AppState.
- [Phase 04]: Plan 04-13: AppState::assemble runs PgStore::reset_orphaned_sessions before active_sessions and the broker exist, so every boot (init or from_store) heals active/waiting_for_permission/migrating server sessions to idle while device-assigned rows keep their status (UAT test 13).
- [Phase 04]: Plan 04-13: the reset is inherent on PgStore and does not bump updated_at — a boot repair is not user-visible activity and would reorder stale conversations; no SessionUpdated is published for it because no client is connected at boot.
- [Phase 04]: Plan 04-14: SessionStatus::Active's doc comment now reads 'a turn is in flight', as a comment-only change — derive set, #[default] and serde untouched, so no wire change and no protocol version bump (UAT test 13).
- [Phase 04]: Plan 04-14: send_plan's doc names project_session_message_flow and an_accepted_turn_is_marked_active_before_it_runs and forbids narrowing the queue gate to streaming (T-04-31); its code is unchanged.
- [Phase 04]: Plan 04-14: three docs/decisions.md entries record the idle-on-create invariant, the accepted-turn write and selecting-routes, each naming its code and its tests — test 13's gap was phase 4's (04-04), test 12's was pre-existing since spec phase 6.
- [Phase 04]: Plan 04-14: the gate is 5 of 6 — mbx deny check fails RUSTSEC-2026-0543 (chrono unmaintained; Cargo.lock untouched since fda2c93, deny.toml since 6af4d84, tool only now installed); a chrono migration or a documented deny.toml ignore is escalated, not taken here.
- [Phase 04]: Plan 04-14: mbx test --workspace is red in parallel only on the pre-existing executor-timeout flake (`bins/server/tests/executors.rs` plus the 1 ms lib unit test) and green serially — 715 passed, 0 failed, 54 targets; no assertion relaxed, no timeout widened.

### Pending Todos

None yet.

### Blockers/Concerns

- Phase 1: the accent decision (runtime accent vs "fixed this milestone") must be made there, not deferred — half-state is worse than either.
- Phase 1: the web glyph behaviour is contested in the research; the `has_glyphs` test decides, with a subset CJK face pre-authorised as contingency.
- Phase 6: the Settings JSON edit model is a decision, not a research result, and `PROJECT.md`'s Active line must be amended in the same phase it ships.
- Phase 8: highest uncertainty in the milestone; do not plan beyond the spike before it clears.

## Deferred Items

Items acknowledged and deferred at milestone close, most recent first:

| Category | Item | Status | Deferred At | Milestone |
|----------|------|--------|-------------|-----------|
| *(none)* | | | | |

## Session Continuity

Last session: 2026-11-20T21:40:00.000Z
Stopped at: Phase 04 verified 70/70 and marked complete (2026-11-20); SESSION-04/08/09 flipped. Next: Phase 05 (Agent chat focus mode) — no CONTEXT.md yet, so discuss before planning. Still unplanned: `1bf1e95` adds `bins/client/src/ui/cook.rs` (never declared in `ui/mod.rs`, references `theme::BRAND_*` constants that do not exist, so it does not compile) plus an untracked `animation-sample/Cooking.dc.html`.
Resume file: .planning/phases/04-session-interaction-and-shell/.continue-here.md
