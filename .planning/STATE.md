---
gsd_state_version: 1.0
milestone: v1.0
milestone_name: milestone
status: phase_complete
stopped_at: Executed 05-06 (gate green at 777 passed / 1 ignored; nine decisions; acceptance table); awaiting the orchestrator's independent verification — CHAT-05 not flipped, phase not marked complete
last_updated: "2026-11-20T23:30:57.479Z"
last_activity: 2026-11-30
progress:
  total_phases: 9
  completed_phases: 5
  total_plans: 48
  completed_plans: 47
  percent: 55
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
**Current focus:** Phase 05 — Agent chat focus mode

## Current Position

Phase: 06 (Settings) — READY TO PLAN (05 complete 2026-11-21)
Plan: 7 of 7 executed; verified 27/27 (human_needed only on the browser/manual items)
Status: Phase 05 COMPLETE. 27/27 must-haves; CHAT-01…05 satisfied. Remaining: the blocked browser pass and four manual checks, recorded in 05-VERIFICATION.md.
Last activity: 2026-11-21

Progress: [██████████] 98%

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
| Phase 05 P01 | 40min | 4 tasks | 5 files |
| Phase 05 P02 | 65min | 3 tasks | 3 files |
| Phase 05 P04 | 70min | 3 tasks | 2 files |
| Phase 05 P05 | ~85min | 3 tasks | 1 files |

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
- [Phase 05]: Plan 05-01: Density threads as a Copy enum argument with Roomy as the default, so the session screen's pixels do not move while focus mode passes Compact through the same painter (D-30, D-47).
- [Phase 05]: Plan 05-01: the collapsed row's open state lives in egui temp memory under Id::unique(("focus-row-open", ItemKey)); Id::new is deprecated in egui 0.37 and a route-salted id would key two routes' rows apart (D-50).
- [Phase 05]: Plan 05-01: the focus header body is horizontal_centered, not horizontal — egui 0.37's horizontal allocates only interact_size.y (24 pt) and sits at the band's top, which measured 13 pt off the 44 px band.
- [Phase 05]: Plan 05-01: the D-47 source scan reads ui_agent_chat.rs's production half (before #[cfg(test)]), because this plan's own frame tests must construct Part variants to reach a frame; a second walk would live in the production half.
- [Phase 05]: Plan 05-02: model_window resolves last_model whenever usage.total_tokens() > 0 and the session selection only before any usage — no cross-fallback, because printing usage(model A) / window(model B) after a mid-session change is the fabrication D-45 bans (unit test case: selection B + last_model A + usage > 0 → A's window).
- [Phase 05]: Plan 05-02: a sidebar Row carries tone: Option<StatusTone>, and the None arm paints a plain label with no dot painter, so LSP/MCP and presence cannot wear a dot; ChatSidebar::new enforces D-52's one plain line at the section seam and Offline maps to StatusTone::Idle, not Bad (§2.1).
- [Phase 05]: Plan 05-04: focus_populated appends an unanswered read call-4 after seed_live_diff, because seed_live_diff answers its own edit call-3 and would leave chat_stream::in_flight empty; the guard asserts both the last message's shape and in_flight's answer
- [Phase 05]: Plan 05-04: the plan's composer test is named the_focus_route_composer_posts_through_the_session_composers_path, not the_focus_composer_…, because ui::discipline::no_retired_focus_bool_left forbids the retired identifier under src/ with an empty allowlist; its assertions are unchanged
- [Phase 05]: Plan 05-04: FOUND-10's floor is measured from FirstRun and AgentChat lost its is_title_only exemption; the exemption list is now pinned by an assertion because is_title_only gives min = 1 and removing the exemption was otherwise invisible
- [Phase 05]: Plan 05-05: the phone walk measures the collapsed row after scroll_page_to_show, because a culled row still answers rect_of with a layout rect above the viewport — and it is bounded from above by TOUCH_TARGET + P8 so a floor cannot pass a band that swallows the transcript
- [Phase 05]: Plan 05-05: the pinned-composer test asserts the honest invariant (sheet and transcript move by the same delta = one ScrollArea; composer and header move by zero) instead of wheeling to a visibility that 05-04 measured as already true
- [Phase 05]: Plan 05-05: frame_ui does not call handle_shortcuts (the Escape owner is eframe::App::ui), so the phone exit test drives app.handle_shortcuts explicitly; the plan's bare Escape press would have been vacuous

### Pending Todos

None yet.

### Blockers/Concerns

- Phase 1: the accent decision (runtime accent vs "fixed this milestone") must be made there, not deferred — half-state is worse than either.
- Phase 1: the web glyph behaviour is contested in the research; the `has_glyphs` test decides, with a subset CJK face pre-authorised as contingency.
- Phase 6: the Settings JSON edit model is a decision, not a research result, and `PROJECT.md`'s Active line must be amended in the same phase it ships.
- Phase 8: highest uncertainty in the milestone; do not plan beyond the spike before it clears.

### Quick Tasks Completed

| # | Description | Date | Commit | Directory |
|---|-------------|------|--------|-----------|
| 261130-p2u | Ask the GPU for its own wgpu limits (Pi `max_texture_dimension_2d` 8192 vs 4096) | 2026-11-30 | d3119b6 | [261130-p2u-fix-the-client-s-wgpu-device-request-fai](./quick/261130-p2u-fix-the-client-s-wgpu-device-request-fai/) |
| 261201-p2u | Route through composited EGL (wlEGL), excluding exclusive Vulkan (Pi `Core(Device(Lost))`) | 2026-12-01 | 45544d0 | [261130-p2u-fix-the-client-s-wgpu-device-request-fai](./quick/261130-p2u-fix-the-client-s-wgpu-device-request-fai/) |
| 261201-p2u-2 | Two client delivery routes to the Pi: Pi-build (native) + off-host buildx `Containerfile.client` | 2026-12-01 | — | [261130-p2u-fix-the-client-s-wgpu-device-request-fai](./quick/261130-p2u-fix-the-client-s-wgpu-device-request-fai/) |

## Deferred Items

Items acknowledged and deferred at milestone close, most recent first:

| Category | Item | Status | Deferred At | Milestone |
|----------|------|--------|-------------|-----------|
| *(none)* | | | | |

## Session Continuity

Last session: 2026-11-20T23:30:53.092Z
Stopped at: Completed 05-05 (focus phone floor walk, header band, pinned composer, breadcrumb exit); 05-06 next
Resume file: None
