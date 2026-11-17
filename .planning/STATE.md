---
gsd_state_version: "1.0"
current_phase: 02
current_phase_name: Routing, layout class and frame-test harness
status: awaiting-human-verification
stopped_at: Phase 2 executed (10/10) and verified human_needed — 3 manual checks owed in 02-UAT.md
last_updated: "2026-11-17T15:30:13.457Z"
last_activity: 2026-11-17
last_activity_desc: Phase 02 execution started
state_head: d3b7e4ca03dcc093a81c4e2186c25d6950b1f318
progress:
  total_phases: 9
  completed_phases: 1
  total_plans: 18
  completed_plans: 8
  percent: 11
---

<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
---
gsd_state_version: '1.0'
status: Executing Phase 02
progress:[█░░░░░░░░░] 11%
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
**Current focus:** Phase 02 — Routing, layout class and frame-test harness

## Current Position

Phase: 02 (Routing, layout class and frame-test harness) — EXECUTING
Plan: 1 of 10
Status: Executing Phase 02
Last activity: 2026-11-17 — Phase 02 execution started

Progress: [░░░░░░░░░░] 0%

## Performance Metrics

**Velocity:**
- Total plans completed: 8
- Average duration: —
- Total execution time: 0.0 hours

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| 01 | 8 | - | - |

**Recent Trend:**
- Last 5 plans: —
- Trend: —

*Updated after each plan completion*
**Per-Plan Metrics:**

| Plan | Duration | Tasks | Files |
|------|----------|-------|-------|
| Phase 01 P01 | 10min | 3 tasks | 9 files |
| Phase 01 P02 | 4min | 2 tasks | 12 files |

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

Last session: 2026-11-17T17:30:00Z
Stopped at: Phase 2 executed (10/10), verified human_needed; 3 manual checks owed
Resume file: .planning/phases/02-routing-layout-class-and-frame-test-harness/02-UAT.md