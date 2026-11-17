---
phase: 02-routing-layout-class-and-frame-test-harness
verified: 2026-11-17T17:23:18Z
status: human_needed
score: 15/16 must-haves verified
covered_files:
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-01-PLAN.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-01-SUMMARY.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-02-PLAN.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-02-SUMMARY.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-03-PLAN.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-03-SUMMARY.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-04-PLAN.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-04-SUMMARY.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-05-PLAN.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-05-SUMMARY.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-06-PLAN.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-06-SUMMARY.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-07-PLAN.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-07-SUMMARY.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-08-PLAN.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-08-SUMMARY.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-09-PLAN.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-09-SUMMARY.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-10-PLAN.md
  - .planning/phases/02-routing-layout-class-and-frame-test-harness/02-10-SUMMARY.md
  - bins/client/src/app.rs
  - bins/client/src/editor_util.rs
  - bins/client/src/main.rs
  - bins/client/src/router.rs
  - bins/client/src/state.rs
  - bins/client/src/theme.rs
  - bins/client/src/ui/composer.rs
  - bins/client/src/ui/diff.rs
  - bins/client/src/ui/executor_option.rs
  - bins/client/src/ui/fixtures.rs
  - bins/client/src/ui/gallery.rs
  - bins/client/src/ui/mod.rs
  - bins/client/src/ui/primitives.rs
  - bins/client/src/ui/screen_tests.rs
  - bins/client/src/ui/sidebar.rs
  - bins/client/src/ui/tabs.rs
  - bins/client/src/ui/test_harness.rs
  - bins/client/src/ui/text.rs
  - bins/client/src/ui/tool_card.rs
  - bins/client/src/ui/top_bar.rs
  - bins/client/src/ui_context.rs
  - bins/client/src/ui_editor.rs
  - bins/client/src/ui_executor.rs
  - bins/client/src/ui_login.rs
  - bins/client/src/ui_main.rs
  - bins/client/src/ui_session.rs
  - bins/client/src/ui_settings.rs
  - bins/client/src/ui_terminal.rs
  - crates/editor/src/diff.rs
  - crates/editor/src/lib.rs
  - docs/decisions.md
covered_digest: "v4:sha256:fe21dda1e5261d18da75dcd10679743a54df7988394e522849c7d5280dd928a5"
behavior_unverified: 0
overrides_applied: 0
deferred:
  - truth: "Agent chat renders its real focus-mode content"
    addressed_in: "Phase 5"
    evidence: "Phase 5 success criteria: 'Focus mode shows the same conversation at compact density…' — Phase 2 lands the route and a title-only body (ui_main::agent_chat_route), by decision D-26."
  - truth: "First run renders its five-step wizard"
    addressed_in: "Phase 7"
    evidence: "Phase 7 success criteria cover the five-step wizard that proves server, provider, project and sandbox — Phase 2 lands the route and a title-only body (ui_main::first_run_route), by decision D-26."
human_verification:
  - test: "Open a session and resize 900 → 860 → 800 → 760 → 700 → 690 px"
    expected: "Nothing is unreachable; the context tab strip reopens the panel as an overlay; the breadcrumb still walks back; no panel content is clipped"
    why_human: "A headless pass proves the class, the mounted set and that the overlay paints, not whether the floating panel reads over the main column or clips content."
  - test: "Open the gallery at 1440×900 in both themes and compare padding, underline, hierarchy, the migrated chip weight/radius and the primary button's ink against docs/ui-design.md §3"
    expected: "The gallery still reads as the §3 component set; the two weight/colour changes recorded in 02-08/02-09 are acceptable"
    why_human: "The frame tests prove every component draws and is labelled; they cannot judge visual weight, padding or hierarchy."
  - test: "Install cargo-deny and run `mbx deny check`"
    expected: "The AGPL-compatible dependency policy passes; Cargo.lock is unchanged for this phase"
    why_human: "cargo-deny is not installed in this environment, so the one phase-gate command that could not run needs a developer machine."
---

# Phase 2: Routing, layout class and frame-test harness Verification Report

**Phase Goal:** Every destination is a screen behind one router, width collapses to exactly three layout classes, diffs have one row model, and a headless frame test can fail a screen that draws the wrong thing.
**Verified:** 2026-11-17T17:23:18Z
**Status:** human_needed
**Re-verification:** No — initial verification

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
| --- | ----- | ------ | -------- |
| 1 | Settings, Agent chat and First run replace the whole screen; no destination floats as a `Window`/`Dialog` over a live session; returning restores the previous screen with its stream and draft intact (ROADMAP SC1, D-24/D-26) | ✓ VERIFIED | `ui_main::central` dispatches on `Screen` (`ui_main.rs:621-633`); `every_route_replaces_the_frame` renders all five routes and asserts no non-root `Role::Window`/`Role::Dialog` node; `the_session_route_keeps_the_stream_alive` round-trips Settings and compares messages/draft; `the_settings_screen_draws_inside_the_frame`; `Dialog::Settings` is gone from `state.rs:146-160` |
| 2 | Width resolves to exactly one of Desktop / Compact / Phone at 600/900, and the shell mounts panels from that class alone (ROADMAP SC2, D-28/D-29) | ✓ VERIFIED | `router::LayoutClass::from_width` (`router.rs:61-91`) with 599/600/899/900 table test; `ui_main::main_ui` derives from `ctx.viewport_rect()` (`:34`); `layout_class_drives_the_shell_at_each_breakpoint` asserts the mounted set at 1440, 899, 390; `a_phone_frame_is_not_a_desktop_frame` at 599/600; `theme::is_phone_width` delegates (`theme.rs:443-445`); content-local column thresholds are documented carve-outs (`docs/decisions.md` 2026-11-17) |
| 3 | A frame test that renders an empty screen fails (ROADMAP SC3, D-35) | ✓ VERIFIED | `the_harness_fails_an_empty_screen`, `the_harness_fails_a_missing_signature`, `the_harness_fails_below_its_text_minimum` are `#[should_panic]` and pass in the run; `assert_drew` refuses an empty signature list (`test_harness.rs:262-281`) |
| 4 | Every interactive component in the gallery exposes a role and a label; the icon-only `+` and the selected tab are keyboard-discoverable and operable (ROADMAP SC4, D-37) | ✓ VERIFIED | `every_gallery_control_is_labelled` (both themes) + `the_gallery_draws_every_component_in_both_themes`; `the_icon_only_button_activates_from_the_keyboard` (accessible name "New project", Enter fires `NewProject`); `the_selected_tab_activates_from_the_keyboard` (`Role::Tab`, Enter reports index 1); `an_anonymous_control_fails_the_label_assertion` and `an_unreachable_control_never_gains_focus` prove the gates can fail. Carried caveat WR-03/WR-05 below |
| 5 | The tool card, session diff tab, editor hunk view and gallery paint diffs from one module, and no second component vocabulary survives (ROADMAP SC5, D-32/D-34) | ✓ VERIFIED | `ui/diff.rs` is the only parser/painter; consumers at `ui/tool_card.rs:110,132`, `ui_context.rs:582,663` (context diff panel + session diff tab), `ui_editor.rs:2007-2008`, `ui/gallery.rs:530-538`, plus `ui_session.rs:698` and the settings preview `ui_settings.rs:874`; `only_the_diff_module_parses_patches` scan; `components.rs` deleted, no `mod components;`, `no_components_module_references` scan with a >20-file floor |
| 6 | A headless frame test renders the real shell through the function the app calls, and fails on zero shapes, too little text or a missing signature (plan 01) | ✓ VERIFIED | `app.rs:653-664` `frame_ui` is called by `eframe::App::ui` (`:745`) and by `Harness::render` (`test_harness.rs:164-173`); `settle` captures pre-tessellation `FullOutput.shapes`; the three negative tests pass |
| 7 | All five destinations are `Screen` arms; the breadcrumb is the only back path with a pure, inert-last-crumb rule; Esc dismisses the open modal and consumes the key without navigating (plan 02, D-25/D-27) | ✓ VERIFIED | `central` match has five arms; `Router::crumb_target` table test over four paths; `a_crumb_stays_clickable_at_compact_width` drives a real pointer click at 800 px; `escape_dismisses_the_open_dialog_and_does_not_navigate`, `escape_closes_the_palette_before_the_dialog`, `a_session_id_is_untouched_by_escape`. Edge-state caveat WR-01 below |
| 8 | At Compact the context panel is a tab strip that opens as an overlay, so nothing is unreachable between 720 and 900 px (plan 03, D-29/D-31) | ✓ VERIFIED | `main_ui:122-159` mounts `context_tabs` + a `Foreground` `Area` overlay; `the_compact_strip_opens_the_panel_as_an_overlay` asserts the body is absent closed and present opened at 899×900; `ui_context::context_tabs` is public and shared |
| 9 | At Phone the sidebar is not mounted and the bottom panel becomes the mobile tab bar's sheet; the class introduces no second geometry input (plan 03, D-30) | ✓ VERIFIED | Phone branch (`ui_main.rs:42-80`) mounts the mobile tab bar and the status sheet, no sidebar/context panel; `layout_class_drives_the_shell_at_each_breakpoint` asserts `PROJECTS`/`FILES` absent and `Sessions` present at 390×844; `theme::apply` keeps the Phase 1 phone step (+1 below 600, D-07), which is a Phase 1 value, not a class density input; no new type/gutter input was added |
| 10 | One parser/painter; a hunk body line that begins `-- ` or `++ ` is Del/Add; counters restart per file; the no-newline marker and compact placeholder are unnumbered context rows (plan 04, D-32) | ✓ VERIFIED | `ui/diff.rs:72-194` tracks remaining old/new counts; tests `a_hunk_body_line_that_looks_like_a_header_is_a_deletion`, `hunk_counters_reset_at_each_file`, `a_no_newline_marker_is_unnumbered`, `a_binary_patch_emits_one_file_row`, `the_remainder_is_what_the_parser_dropped`, `hunk_ranges_cover_every_row_once` |
| 11 | The editor hunk view paints the same rows with two gutters; the accepted-hunk count equals the parsed `Hunk` rows; accept/reject is unchanged (plan 05, D-33) | ✓ VERIFIED | `ui_editor::live_diff_hunks_ui` parses `editor_util::patch_for` once and slices by `hunk_ranges`; `the_hunk_card_prints_both_gutters`; `hunk_rows_match_the_editor_hunks`; `editor_util::hunk_accept_and_reject`; `crates/editor::unified_patch` test. Cap caveat WR-04 below |
| 12 | The 40-case matrix covers five screens × four sizes × two themes, each with a route-only signature, a measured floor and a diagnostic naming fixture/screen/size/class/theme (plan 07, FOUND-10) | ✓ VERIFIED | `screen_tests.rs` `CASES` + `Harness::sizes()`; `every_screen_draws_at_every_size_in_both_themes` (passes, 40 cases); `the_matrix_covers_every_screen`; `the_running_session_states_all_draw`; failure message format at `:157-160`; title-only routes are documented exemptions with their own signatures |
| 13 | Every pure formatter a screen uses lives in `ui/text.rs`; `chip`/`keycap`/`section_label` exist once; `shorten` counts characters (plan 08, D-34) | ✓ VERIFIED | `ui/text.rs` defines the eight formatters; `shortening_counts_characters` and `formats_tokens_compactly`; duplicate `section`/`chip`/`keycap` definitions are gone from `primitives`/retired module (grep confirms a single definition each); 59 call sites moved |
| 14 | `hint`, the four button constructors and the two banners live in `ui/primitives.rs` with signatures unchanged and a single copy; every screen still draws (plan 09, D-34) | ✓ VERIFIED | `primitives.rs:183-299` defines `section_label`, `hint`, `primary_button`, `secondary_button`, `danger_button`, `error_banner`, `notice_banner`, `chip`, `keycap`; 67 `hint(` call sites all through `ui::primitives`; `the_welcome_helpers_paint_before_and_after_their_move` and `the_gallery_still_draws_its_component_groups` pass |
| 15 | `components.rs` no longer exists; a source scan fails on a new reference and cannot count itself; the gallery draws every §3 component in both themes (plan 10, D-34/FOUND-11) | ✓ VERIFIED | `bins/client/src/components.rs` absent; `main.rs` has no `mod components;`; `no_components_module_references` roots at `src/`, assembles the needle with `concat!`, and refuses fewer than 20 files; `the_gallery_draws_every_component_in_both_themes` asserts 11 group titles + ≥40 texts + the label gate in both themes; `the_gallery_lays_out_at_the_design_sizes` |
| 16 | The phase's full gate passes: clippy `-D warnings`, the workspace suite, both wasm builds and `mbx deny check` (plan 10) | ⚠️ UNCERTAIN | Independently run: `mbx fmt --all -- --check` clean, `mbx clippy --workspace --all-targets -- -D warnings` clean, `mbx test -p smutje-client` 164 passed / 1 ignored, `mbx test --workspace` exit 0 with 496 passed / 0 failed across 54 suites, both wasm32 builds pass (client emits the pre-existing `Api::patch_json` dead-code warning). `mbx deny check` **cannot run**: `cargo-deny` is not installed (recorded in `deferred-items.md`; no dependency changed). This is an environment gap, not code — routed to human verification (item 3) |

**Score:** 15/16 truths verified (0 present, behavior-unverified; 1 uncertain — the licence gate)

### Deferred Items

Items deliberately assigned to later milestone phases by ROADMAP/CONTEXT — informational, not gaps.

| # | Item | Addressed In | Evidence |
| --- | ---- | ------------ | -------- |
| 1 | Agent chat's real focus-mode content | Phase 5 | Roadmap Phase 5 SC1: "Focus mode shows the same conversation at compact density…". Phase 2 lands the route + title-only body (D-26). |
| 2 | First run's five-step wizard | Phase 7 | Roadmap Phase 7: "The five-step wizard that proves server, provider, project and sandbox". Phase 2 lands the route + title-only body (D-26). |

### Required Artifacts

| Artifact | Expected | Status | Details |
| -------- | -------- | ------ | ------- |
| `bins/client/src/router.rs` | `Screen` (five routes), `LayoutClass::from_width`, `Router`, crumb rule | ✓ VERIFIED | 290 lines, substantive, used by `ui_main`/`app`/`theme`/tests |
| `bins/client/src/ui/test_harness.rs` | `Capture`, `Harness`, `render`, `render_with`, `assert_drew`, label/keyboard helpers | ✓ VERIFIED | 626 lines; real egui passes; 9 tests including 4 must-fail cases |
| `bins/client/src/ui/fixtures.rs` | `Fixture` + `empty`, `mid_stream`, `permission_pending`, `settings`, `projects` | ✓ VERIFIED | Plain protocol data, never the terminal; authed by construction |
| `bins/client/src/ui/diff.rs` | `DiffKind`, `DiffRow`, `parse`, `compact`, `counts`, `hunk_ranges`, `show*` | ✓ VERIFIED | 713 lines; 12 tests; only module allowed to parse/paint |
| `bins/client/src/ui/screen_tests.rs` | 40-case matrix, shell floor, matrix self-check | ✓ VERIFIED | 377 lines; 7 tests, 1 ignored measurement pass |
| `bins/client/src/ui/text.rs` | Eight pure formatters + tests | ✓ VERIFIED | 124 lines, moved verbatim with `#[must_use]` |
| `bins/client/src/ui/primitives.rs` | `hint`, four buttons, two banners, `chip`/`keycap`/`section_label`, last five helpers | ✓ VERIFIED | 523 lines; single copy of each |
| `bins/client/src/ui/mod.rs` | `no_components_module_references`, single-breakpoint scan, diff-parser scan | ✓ VERIFIED | All three scans run and pass |
| `crates/editor/src/diff.rs` | `unified_patch(old, new)` | ✓ VERIFIED | Re-exported through `editor_util::patch_for` |
| `bins/client/src/components.rs` | Deleted | ✓ VERIFIED | File absent; no module declaration; scan fences it |
| `bins/client/src/ui/gallery.rs` | Every §3 group; diff group; two-test closing gate | ✓ VERIFIED | Signatures paint; label gate runs on the tall capture |

### Key Link Verification

`verify.key-links` resolves link targets as literal file paths and therefore reports "target not referenced" for every Rust module link (Rust reaches a module by `crate::…`/`use`, not by path). Each link was verified by inspection at the named seam:

| From | To | Via | Status | Details |
| ---- | -- | --- | ------ | ------- |
| `app.rs` | `ui_main.rs` | `frame_ui()` shared by `eframe::App::ui` and the harness | ✓ WIRED | `app.rs:653-664` called at `:745`; `test_harness.rs:172` |
| `ui_main.rs` | `router.rs` | `central()` dispatches on `Router::screen()` under `push_id(screen)` | ✓ WIRED | `ui_main.rs:621-633` |
| `test_harness.rs` | `theme.rs` | `set_fonts(font_definitions())` then `apply()` before the asserted passes | ✓ WIRED | `test_harness.rs:63-70` |
| `ui_main.rs` | `router.rs` | `LayoutClass::from_width(ctx.viewport_rect().width())` | ✓ WIRED | `ui_main.rs:34` |
| `theme.rs` | `router.rs` | `is_phone_width` delegates so 600 has one owner | ✓ WIRED | `theme.rs:443-445` |
| `app.rs` | `state.rs` | `handle_shortcuts` consumes Escape only when `owns_escape()` and clears `Dialog` | ✓ WIRED | `app.rs:462-502` |
| `ui/tool_card.rs` | `ui/diff.rs` | `ToolCardBody::Diff` and `count_changes` read the same rows | ✓ WIRED | `tool_card.rs:110,132-133` |
| `ui_context.rs` | `ui/diff.rs` | Session diff tab + working-copy diff panel | ✓ WIRED | `ui_context.rs:582,663` |
| `ui_editor.rs` | `ui/diff.rs` | `live_diff_hunks_ui` parses once and slices by hunk range | ✓ WIRED | `ui_editor.rs:2007-2008` |
| `editor_util.rs` | `crates/editor/src/diff.rs` | `unified_patch` re-exported as `patch_for` | ✓ WIRED | `editor_util.rs:6,127-128` |
| `ui_main.rs` | `ui/text.rs` | Status-bar facts use `shorten`/`format_tokens`/`format_cost` | ✓ WIRED | `ui_main.rs:417,424-425,456` |
| `ui_session.rs` | `ui/primitives.rs` | Section labels, chips, keycaps, buttons | ✓ WIRED | `ui_session.rs:16,175-176,284-290,372,429` |
| `main.rs` | `ui/` | No `mod components;` remains | ✓ WIRED | `main.rs:4-29` |

### Data-Flow Trace (Level 4)

| Artifact | Data Variable | Source | Produces Real Data | Status |
| -------- | ------------- | ------ | ------------------ | ------ |
| Tool card diff body | `patch` | `Part::ToolResult`/tool-call patch from session state | `ui::diff::show_patch` → parsed rows | ✓ FLOWING |
| Session diff tab (`ui_context`) | `file.patch` | Sync diff task (`load_sync_diff`) | `show_patch` → parsed rows | ✓ FLOWING |
| Editor hunk card | `current`/`disk` buffers | Editor store + tab disk text through `patch_for` | `parse` → `hunk_ranges` → `counts` | ✓ FLOWING |
| Gallery diff group | `SAMPLE_PATCH`/`MULTI_FILE_PATCH` | Compile-time fixture patch text | `show_patch` → parsed rows | ✓ FLOWING (fixture by design) |
| Screen matrix | `Fixture` sessions/messages | Plain protocol data seeded in `fixtures.rs` | `frame_ui` renders them | ✓ FLOWING (fixture by design) |
| Breadcrumb | `router.screen()` + `selected_*_meta()` | App state | `crumb_labels` → `crumb_target` | ✓ FLOWING |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| Client suite (incl. harness, matrix, router, diff, gallery) | `mbx test -p smutje-client` | 164 passed; 0 failed; 1 ignored | ✓ PASS |
| Workspace suite | `mbx test --workspace` | exit 0; 496 passed; 0 failed across 54 suites | ✓ PASS |
| Lint gate | `mbx clippy --workspace --all-targets -- -D warnings` | clean | ✓ PASS |
| Format gate | `mbx fmt --all -- --check` | clean | ✓ PASS |
| Client wasm build | `mbx build -p smutje-client --target wasm32-unknown-unknown` | finished; 1 pre-existing dead-code warning | ✓ PASS |
| Protocol wasm build | `mbx build -p smutje-protocol --target wasm32-unknown-unknown` | finished | ✓ PASS |
| Licence gate | `mbx deny check` | `cargo-deny` not installed | ? SKIP (environment) |
| Harness must-fail case | `the_harness_fails_an_empty_screen` (`#[should_panic]`) | passed inside the suite run | ✓ PASS |
| Icon-only keyboard case | `the_icon_only_button_activates_from_the_keyboard` | passed | ✓ PASS |
| Editor hunk equality | `hunk_rows_match_the_editor_hunks` | passed | ✓ PASS |

### Probe Execution

N/A — this phase declares no probe-based verification and the repository has no `scripts/*/tests/probe-*.sh`. The phase gate is the test suite and the two source scans, both run above.

### Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
| ----------- | ----------- | ----------- | ------ | -------- |
| FOUND-01 | 02-01, 02-02 | Client navigates through a `Screen` state value and one router; Settings, Agent chat and First run are screens, not windows or dialogs | ✓ SATISFIED | `Screen`/`Router`; five route bodies; palette navigation; no `Dialog::Settings`; route frame tests |
| FOUND-02 | 02-01, 02-03 | A layout class (Desktop / Compact / Phone) derived from width at two breakpoints drives panel layout | ✓ SATISFIED | `from_width` + shell mounting tests at 599/600 and 899/900/1440/390; one owner for 600 |
| FOUND-08 | 02-04, 02-05 | Unified-diff parsing and painting live in one module consumed by the tool card, the session diff tab, the editor hunk view and the gallery | ✓ SATISFIED | `ui/diff.rs` + five consumers + editor `hunk_ranges` + parser scan + gallery diff test |
| FOUND-09 | 02-06, 02-10 | Interactive components expose AccessKit roles and labels; icon-only buttons carry a label | ✓ SATISFIED (phase scope) | Gallery-wide label gate in both themes; "New project" + `Role::Tab` keyboard tests; negative tests. One custom hit target outside the gallery (`primitives::clickable_row`, jj log) is still unlabelled and is explicitly A11Y-03/Phase 9 in the roadmap (WR-03) |
| FOUND-10 | 02-01, 02-02, 02-03, 02-07 | A headless harness renders a screen from fixtures at 1440×900, 1280×720, 900×900 and 390×844 in both themes | ✓ SATISFIED | `Harness::render` + `sizes()` + 40-case matrix, all passing; shell-floor guard |
| FOUND-11 | 02-08, 02-09, 02-10 | The legacy `components.rs` helpers used by screens are retired in favour of `ui/`, with call sites migrated rather than duplicated | ✓ SATISFIED | `components.rs` deleted; `ui/text.rs` + `ui/primitives.rs` hold one copy; 176+ call sites migrated; `no_components_module_references` scan |

No orphaned requirement IDs: `REQUIREMENTS.md` maps exactly these six to Phase 2, and every one appears in at least one plan's `requirements:`.

### Decision Coverage

All trackable CONTEXT.md decisions are honored by shipped artifacts: 14 honoured / 14 total (D-24 through D-37). `check.decision-coverage-verify` reported `not_honored: []`.

### Test Quality Audit

| Test File | Linked Req | Active | Skipped | Circular | Assertion Level | Verdict |
| --------- | ---------- | ------ | ------- | -------- | --------------- | ------- |
| `ui/test_harness.rs` | FOUND-10, FOUND-09 | 9 | 0 | No | Behavioral (render + negative must-fail) | ✓ Sound |
| `ui/screen_tests.rs` | FOUND-10 | 6 | 1 (`report_screen_text_counts`, opt-in report, not the sole proof) | No | Behavioral (40 rendered cases) | ✓ Sound |
| `ui/diff.rs` | FOUND-08 | 12 | 0 | No | Value (row-by-row table) | ✓ Sound |
| `router.rs` | FOUND-01, FOUND-02 | 4 | 0 | No | Value (boundary table) | ✓ Sound |
| `ui_main.rs` | FOUND-01, FOUND-02 | 10 | 0 | No | Behavioral (frame + round trip + pointer click) | ✓ Sound |
| `ui_editor.rs` | FOUND-08 | 2 | 0 | No | Behavioral (frame gutter) + value (hunk equality) | ✓ Sound |
| `ui/gallery.rs` | FOUND-08, FOUND-09, FOUND-11 | 7 | 0 | No | Behavioral (both themes, tall capture) | ✓ Sound |
| `app.rs` | FOUND-01 | 5 | 0 | No | Behavioral (input + state) | ✓ Sound |
| `ui/fixtures.rs` | FOUND-10 | 2 | 0 | No | Value (authed/session invariants) | ✓ Sound |
| `ui/text.rs` | FOUND-11 | 2 | 0 | No | Value (char count) | ✓ Sound |
| `crates/editor/src/diff.rs` | FOUND-08 | 8 | 0 | No | Value (patch equality) | ✓ Sound |

**Disabled tests on requirements:** 1 ignored, and it is an opt-in measurement report explicitly *not* the assertion — no requirement depends on it.
**Circular patterns detected:** 0 — expected values are hand-written fixture patches and arithmetic tables, never captured from the system under test.
**Insufficient assertions:** 0 — requirement-linked tests assert values or rendered behavior, not mere existence.
**Debt markers:** 0 in phase-modified files (the only "TODOS" hit is the session screen's `TODOS` section label, not a marker).

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
| ---- | ---- | ------- | -------- | ------ |
| `router.rs` | 134-147 | `crumb_target` infers `has_session` from `selected_session` while the labels come from `selected_session_meta` — they disagree while a persisted session is selected but the list is empty (WR-01) | ⚠️ Warning | Edge-state mis-target: the root/project crumb can open `Screen::Session`. Does **not** falsify the must-have: the breadcrumb remains the only back path, the last crumb is inert, and the four shell paths are table-tested. Carried from the review (open) |
| `ui/composer.rs` | 115-117 | `widget_info` on a `TextEdit` downgrades `MultilineTextInput` to `TextInput` and replaces its value/hint metadata (WR-02) | ⚠️ Warning | Screen-reader semantics, not presence: the node still has a role and "Message". Does not falsify FOUND-09's role+label requirement. Carried |
| `ui/primitives.rs` | 425-455 | `clickable_row` allocates `Sense::click()` with no `widget_info` — an unlabelled `Role::Unknown` node (WR-03) | ⚠️ Warning | Outside the gallery (jj log); explicitly A11Y-03/Phase 9 in the roadmap. Does not falsify the phase-scoped FOUND-09 must-have; makes 02-06's D1 wording broader than the verified surface. Carried |
| `ui/tool_card.rs` / `ui_editor.rs` | 130-134 / 2007-2021 | `MAX_DIFF_LINES` (3000) caps `parse`, so counts under-report very large patches and later editor hunk cards render header-only (WR-04) | ⚠️ Warning | Edge case >3000 diff rows; the normal path and the hunk-equality test are correct. Does not falsify the one-row-model must-have. Carried |
| `ui/test_harness.rs` | 306-336 | `assert_controls_are_labelled` has no in-assertion vacuity guard; one caller (`gallery.rs:923`) omits the count check (WR-05) | ⚠️ Warning | The phase-closing tall capture does contain interactive nodes, and `every_gallery_control_is_labelled` has the guard, so no observed false pass. Carried |
| `ui/mod.rs` | 424-448 | `the_shell_has_one_width_breakpoint` scans two needles but names a broader invariant; content breakpoints remain by recorded decision (WR-06) | ⚠️ Warning | Test-name overclaim, not a behavior gap: the class is the only mount input and content-local thresholds are documented. Carried |
| `ui_settings.rs` | 192-251 | The settings category nav is inside the route's `ScrollArea` (WR-07) | ⚠️ Warning | Settings layout quality; Phase 6 rebuilds this content inside the route. Not a Phase 2 must-have. Carried |
| `main.rs` | 14-18 | Stale `#[allow(dead_code)]` on `mod router` hides `Router::new` and `is_compact_or_narrower` (WR-08) | ℹ️ Info | No behavioral impact; masks dead code from clippy. Carried |
| `ui/primitives.rs` | 138-141 | Avatar is announced as a `Button` but no caller acts on it (IN-01) | ℹ️ Info | Phantom affordance for screen readers; role+label requirement still met. Carried |
| `ui/screen_tests.rs` | 16-18 / `test_harness.rs:208-215` | The FOUND-10 matrix has no Compact size (IN-02) | ℹ️ Info | Compact is covered by targeted cases at 899/800, not by the matrix. Carried |
| `ui/screen_tests.rs` | 263 | `shell_floor - 1` can overflow with a diagnostic-less panic (IN-03) | ℹ️ Info | Latent; the current floor is 33. Carried |
| `ui/text.rs` | 52-60 | `shorten` treats `max == 0` as unlimited (IN-04) | ℹ️ Info | Latent, pre-existing (moved verbatim). Carried |
| `ui_editor.rs` | 1997-2000 | `live_diff_hunks_ui` keeps an unused `path` parameter (IN-05) | ℹ️ Info | Signature invites a wrong assumption; no behavior change. Carried |

**Review criticals independently re-checked:** CR-01 is fixed — `ClientApp::owns_escape()` gates the consume (`app.rs:462-464,491-492`) and `escape_belongs_to_the_focused_widget_when_nothing_is_open` pins it. CR-02 is fixed — the Phone branch draws `central()` for every non-`Session` route (`ui_main.rs:61-68`) and `a_phone_destination_draws_over_any_selected_tab` renders Settings over the Files tab at 390×844. No review warning was found to falsify a phase must-have; all remain carried findings for triage, not verification gaps.

### Human Verification Required

#### 1. The 700–900 px reflow walk

**Test:** Open a session and resize 900 → 860 → 800 → 760 → 700 → 690 px.
**Expected:** Nothing is unreachable; the context tab strip reopens the panel as an overlay; the breadcrumb still walks back; no panel content is clipped.
**Why human:** A headless pass proves the collapse flag and node presence, not whether the overlay reads over the main column or clips content. Code supports it: the strip is always mounted at Compact and the overlay opens from the strip or the RIGHT toggle.

#### 2. Gallery visual weight in both themes

**Test:** Open the gallery at 1440×900 in both themes and compare padding, underline, hierarchy, the migrated chip weight/radius and the primary button's ink against `docs/ui-design.md` §3.
**Expected:** The gallery still reads as the §3 component set; the two recorded visible changes (chip at `Role::Label`/`radius::CHIP`, primary button in `accent_on`, bold `!` in the error banner) are acceptable.
**Why human:** Frame tests prove every component draws and is labelled; they cannot judge visual weight, padding or hierarchy.

#### 3. Licence gate (`mbx deny check`)

**Test:** On a machine with `cargo-deny` installed, run `mbx deny check`.
**Expected:** The AGPL-compatible dependency policy passes; `Cargo.lock` is unchanged.
**Why human:** `cargo-deny` is not installed in this environment, so the one phase-gate command that could not run needs a developer machine. The phase adds no dependency (it moves functions and deletes a module), so the AGPL surface is unchanged.

### Gaps Summary

No gap blocks the phase goal. Every destination is a `Screen` behind one `Router`; width resolves to exactly one of three classes at 600/900 and that class decides which panels mount; `ui/diff.rs` is the single parser/painter for the tool card, session diff tab, editor hunk view and gallery; and the frame harness demonstrably fails an empty frame, a missing route signature and a below-floor text count. `components.rs` is deleted with a self-excluding source scan fencing it, and the client/workspace suites, clippy and both wasm builds pass.

Two items are legitimately manual (`02-VALIDATION.md`): the 700–900 px reflow walk and the gallery's visual weight. One phase-gate command (`mbx deny check`) could not run because `cargo-deny` is absent. Thirteen review findings (WR-01…WR-08, IN-01…IN-05) remain open as carried warnings/infos; none falsifies a must-have, but they should be triaged before the accessibility sweep — WR-01 (crumb edge state), WR-03 (jj-row label) and WR-04 (large-patch counts) are the ones with real user-visible edge behavior.

---

_Verified: 2026-11-17T17:23:18Z_
_Verifier: the agent (gsd-verifier)_
