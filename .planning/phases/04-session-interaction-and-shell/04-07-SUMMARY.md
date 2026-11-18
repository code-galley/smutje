---
phase: 04-session-interaction-and-shell
plan: 07
subsystem: ui
tags: [egui, panels, persistence, egui-panelstate, idsalt, layout-class, diagnostics]

requires:
  - phase: 04-06
    provides: "state::PanelPrefs/PanelLayout, Persisted.panels(class)/panels_mut(class), theme::TerminalRole + terminal_height, LayoutClass deriving Hash"
  - phase: 04-02
    provides: "Harness::drag, proven against the shipped right-panel splitter; Capture::rect_of"
  - phase: 03-session-transcript
    provides: "the AccessKit frame harness and the mid_stream fixture"
provides:
  - "right_panel_salt / terminal_panel_salt — panel ids salted by device class (the terminal by role too)"
  - "Persisted-driven default_size for both resizable panels, with a first-frame PanelState eviction so Persisted wins"
  - "a drag-gated (pointer.any_down + >0.5 pt) write-back that marks the blob dirty"
  - "right_open / terminal.open seeded from Persisted on the first frame and written through on every toggle"
  - "state::BottomTab and ClientApp::bottom_tab, with a Terminal/Problems chip strip"
  - "ClientApp::problems_rows + ProblemRow — open-tab diagnostics aggregated and ordered"
affects: [04-08, 04-09]

# Actuals (#2632) — same estimateTokens scale as the plan's estimate (chars/4 over the diff).
actuals:
  tokens: 11972
  tasks: 3
  commits: 4
  plan_head_before: cc6c67d4f502a3777dc04ff771c62d16cc589951
  plan_head_after: 37b2f7762a346b6aeb02e9d536b255a2ef5530c8

tech-stack:
  added: []
  patterns:
    - "egui memory is a per-run cache, Persisted is the truth: evict the cached PanelState once, then write back only from a real drag"
    - "An id salt tuple (name, class[, role]) is shared by the mount site and the eviction, so the two can never disagree"
    - "A resizable Panel's body fills the panel (set_min_height(available_height)), because Frame::show returns the content rect, not max_rect"
    - "A read-only aggregate view names its scope in its empty state rather than implying completeness"

key-files:
  created: []
  modified:
    - bins/client/src/ui_main.rs
    - bins/client/src/ui_context.rs
    - bins/client/src/state.rs
    - bins/client/src/app.rs
    - bins/client/src/ui_editor.rs
    - bins/client/src/ui/screen_tests.rs
    - docs/decisions.md

key-decisions:
  - "PanelState is evicted on the first frame for every class and both roles, not only the class in force: a later class change then also starts from Persisted, and one removal per entry is cheap"
  - "The write-back is gated on pointer.any_down() and a >0.5 pt difference, so a clamped or mid-animation frame is never persisted (T-04-21); dirty_persist is set with it or the value never reaches disk"
  - "theme::terminal_height supplies only the initial PanelLayout default; the mount site reads Persisted, otherwise the persisted field would be unreadable and dead"
  - "A resizable Panel body must fill the panel: Frame::show returns the content's rect, so a short body collapsed the terminal to size_range.min (120 px) regardless of default_size"
  - "left_open was not added to PanelPrefs — the left panel is not one of SESSION-08's three verbs — and bottom_tab is volatile view state like right_tab (select_project resets neither)"
  - "No Debug bottom tab: there is no debugger until spec Phase 8 and an empty pane would be a lying control; the absence is recorded in BottomTab's doc comment"
  - "severity_style was widened to pub(crate) rather than copied or moved, so the gutter and the Problems list share exactly one severity-to-colour table"
  - "The Problems rows are read-only; click-to-focus stays in the editor's own problems strip, where the target is on screen"

patterns-established:
  - "A per-class panel id is a helper tuple used by both the Panel::new call and any PanelState eviction"
  - "A pure aggregator (problems_rows) plus a thin painter, so ordering is unit-testable and the frame test only proves wiring"

requirements-completed: [SESSION-08]

# Coverage metadata (#1602) — one entry per shipped deliverable.
coverage:
  - id: D1
    description: "Both resizable panels carry the device class in their id (the terminal also its role) and open at the Persisted size for the class in force"
    requirement: SESSION-08
    verification:
      - kind: unit
        ref: "bins/client/src/ui_main.rs#the_panel_salts_differ_per_class_and_role"
        status: pass
      - kind: e2e
        ref: "bins/client/src/ui/screen_tests.rs#the_terminal_panel_opens_at_the_persisted_size"
        status: pass
    human_judgment: false
  - id: D2
    description: "A stale PanelState cannot override Persisted on the first frame, and the eviction happens once"
    requirement: SESSION-08
    verification:
      - kind: unit
        ref: "bins/client/src/ui_main.rs#a_second_frame_does_not_reseed"
        status: pass
    human_judgment: false
  - id: D3
    description: "A real drag is what changes the saved terminal height, the blob is marked dirty, and a relaunch opens at the dragged size"
    requirement: SESSION-08
    verification:
      - kind: e2e
        ref: "bins/client/src/ui/screen_tests.rs#a_dragged_size_is_persisted_and_reopened"
        status: pass
    human_judgment: false
  - id: D4
    description: "Whether the context panel and the terminal are open is a per-class preference: taken from Persisted on the first frame, written through on every toggle"
    requirement: SESSION-08
    verification:
      - kind: unit
        ref: "bins/client/src/ui_main.rs#collapsing_the_terminal_is_remembered_per_class"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui_main.rs#the_initial_state_reads_the_blob"
        status: pass
      - kind: e2e
        ref: "bins/client/src/ui/screen_tests.rs#a_collapsed_panel_is_not_mounted"
        status: pass
    human_judgment: false
  - id: D5
    description: "The bottom panel offers exactly Terminal and Problems; Problems lists every open tab's diagnostics with file and line, or says there are none for open files"
    requirement: SESSION-08
    verification:
      - kind: unit
        ref: "bins/client/src/ui_main.rs#problems_rows_aggregate_open_tabs"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui_main.rs#an_empty_tab_set_has_no_rows"
        status: pass
      - kind: e2e
        ref: "bins/client/src/ui/screen_tests.rs#the_bottom_panel_offers_terminal_and_problems"
        status: pass
      - kind: e2e
        ref: "bins/client/src/ui/screen_tests.rs#the_problems_list_is_wired_to_the_open_tabs"
        status: pass
    human_judgment: false
  - id: D6
    description: "The bottom chip strip reads as tabs and the Problems rows are legible in both themes"
    verification: []
    human_judgment: true
    rationale: "Legibility and tab affordance are visual judgements; no test asserts how the chips look, only which strings they paint."

# Metrics
duration: 8min
completed: 2026-11-18
status: complete
---

# Phase 4 Plan 7: Session panel geometry and the bottom tabs Summary

**Panel sizes and collapse states that come back per device class from `Persisted`, a drag-gated write-back, and a bottom panel whose Terminal and Problems tabs are both honest**

## Performance

- **Duration:** 8 min
- **Started:** 2026-11-18T21:07:58Z
- **Completed:** 2026-11-18T21:16:53Z
- **Tasks:** 3
- **Files modified:** 7

## Accomplishments

- The right context panel and the terminal panel are keyed by device class (the terminal also by role), so a drag at one width can no longer decide what another class opens at.
- Their `default_size` is the `Persisted` value for the class in force, and a one-shot first-frame eviction of the stale `PanelState` is what lets `Persisted` win over eframe's on-disk egui memory.
- A size is written back only while the pointer is down and the difference exceeds 0.5 pt, so a clamped window or a collapsing panel can never silently shrink the saved layout; the blob is marked dirty with every write.
- Collapsing the context panel or the terminal survives a restart, per class: seeded from `Persisted` on the first frame and written through from the `TERM`/`RIGHT` buttons and the panel's `×`.
- The bottom panel offers Terminal and Problems only. Problems aggregates every open tab's diagnostics as `path:line · message`, ordered by severity then path then line, and says "No diagnostics reported for open files." when empty — no Debug tab, and the enum's doc comment records why.

## Task Commits

Each task was committed atomically:

1. **Task 1: Class- and role-salted panels, `Persisted` defaults, first-frame eviction, drag-gated write-back** — `d41f267` (feat)
2. **Task 2: Collapsing survives a restart, per class** — `97ec26c` (feat)
3. **Task 3: The bottom panel's two honest tabs** — `e01d2fd` (feat)
4. **Decisions record (AGENTS.md)** — `37b2f77` (docs)

**Plan metadata:** the SUMMARY commit (this file).

## Files Created/Modified

- `bins/client/src/ui_main.rs` — `right_panel_salt`/`terminal_panel_salt`; `Persisted`-driven defaults; `evict_panel_states`; `seed_open_flags`; `persist_open_flags`; `write_back_panel_size`; `bottom_panel`, `problems_panel`, `problems_rows`, `ProblemRow`.
- `bins/client/src/ui_context.rs` — the context panel's `×` writes `right_open = false` through to the class in force and marks the blob dirty (the compact overlay stays volatile).
- `bins/client/src/state.rs` — `BottomTab` (`Terminal`, `Problems`) with `label()`, and the doc comment recording the absent Debug tab.
- `bins/client/src/app.rs` — `panels_seeded` and `bottom_tab` fields.
- `bins/client/src/ui_editor.rs` — `severity_style` widened to `pub(crate)` so there is one severity-to-colour table.
- `bins/client/src/ui/screen_tests.rs` — the persisted-size pair test, the drag/relaunch test, the collapsed-panel absence test, the bottom-tab tests and the wired-diagnostics test.
- `docs/decisions.md` — the plan's decisions, per AGENTS.md.

## Decisions Made

See `docs/decisions.md` (2026-11-18, "Panel geometry: `Persisted` is the truth, egui memory is a cache"). The two that changed the implementation mid-task:

- **A resizable `Panel`'s body must fill the panel.** `Frame::show` returns the content's rect, not the panel's `max_rect`, so a short terminal body collapsed to `size_range.min` (measured 120 px) no matter what `default_size` said. `ui.set_min_height(ui.available_height())` in the panel body fixes it; without it the size test could not see a 40 px difference and `Persisted` would have looked dead.
- **`BottomTab` is volatile.** `select_project` does not reset `right_tab`, so it does not reset `bottom_tab` either — the persistent preference is whether the panel is open, per class, not which tab was chosen.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] A resizable panel collapsed to its minimum regardless of `default_size`**
- **Found during:** Task 1 (`the_terminal_panel_opens_at_the_persisted_size` failed with a 0 px difference)
- **Issue:** `Panel::show` returns the frame's rect, which egui shrinks to the content's size. The terminal body ("No terminals yet.") is short, so both 200 px and 240 px defaults rendered as the 120 px minimum. This was pre-existing (the old hardcoded 280 never applied either) and invisible until a test measured it.
- **Fix:** the terminal panel body calls `ui.set_min_height(ui.available_height())`, so the panel occupies the height it was given.
- **Files modified:** `bins/client/src/ui_main.rs`
- **Verification:** the persisted-size test now measures a 40 px composer delta for 200 vs 240 and 0 px for the Compact pair.
- **Committed in:** `d41f267`

**2. [Rule 3 - Blocking] `IdTypeMap::remove` returns `()`, not `Option<T>`**
- **Found during:** Task 3's `mbx clippy --workspace --all-targets -- -D warnings`
- **Issue:** `let _ = ctx.data_mut(|data| data.remove::<PanelState>(id));` tripped `clippy::let_unit_value`; egui 0.37's `remove` returns unit.
- **Fix:** dropped the `let _` bindings.
- **Files modified:** `bins/client/src/ui_main.rs`
- **Verification:** clippy passes with `-D warnings`.
- **Committed in:** `e01d2fd`

**3. [Rule 2 - Missing Critical] AGENTS.md requires the decisions in `docs/decisions.md`**
- **Found during:** end of Task 3
- **Issue:** the plan's `files_modified` does not list `docs/decisions.md`, but AGENTS.md mandates recording every non-obvious decision or assumption.
- **Fix:** appended a dated decisions entry (the AGENTS.md rule takes precedence over the plan's file list).
- **Files modified:** `docs/decisions.md`
- **Verification:** entry present and dated; no code change.
- **Committed in:** `37b2f77`

### Out-of-scope, not fixed

- `mbx build -p smutje-client --target wasm32-unknown-unknown` warns `method patch_json is never used` (`bins/client/src/api.rs:702`). Pre-existing and unrelated to this plan; the wasm build exits 0.

---

**Total deviations:** 3 auto-fixed (1 bug, 1 blocking, 1 missing critical per AGENTS.md).
**Impact on plan:** The panel-fill fix was required for the plan's central claim to be true at all; the other two are mechanical. No scope creep — no new files, no new dependencies.

## Issues Encountered

- The drag test initially relaunched with `terminal.open` set by hand because the open flag is seeded from `Persisted` only in Task 2; once Task 2 landed the hand-set flag was removed and the relaunch reads the blob. No manual step remains.

## Authentication Gates

None.

## Threat Flags

None — no new network endpoint, auth path, file access pattern or trust-boundary schema. The panel geometry path is the one already in the plan's STRIDE register (T-04-21/T-04-22), and the Problems data is read-only from `EditorTabState.diagnostics` (T-04-23).

## User Setup Required

None - no external service configuration required.

## Known Stubs

None. The Problems list is populated from real `EditorTabState.diagnostics`; the empty state is an honest absence. The one deliberate absence is the Debug tab, which does not exist as a control and is documented in `BottomTab`.

## Next Phase Readiness

- SESSION-08's three verbs (resizable, collapsible, persisted per class) are mounted and proven: plan 08/09 can rely on `persisted.panels(class)` as the single geometry source.
- Phase 8's editor terminal can mount with `terminal_panel_salt(class, TerminalRole::Editor)` and already has a distinct id and a 230 px default; it needs only its own persisted field.
- Verified: `mbx test --workspace` (all pass), `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings`, and the wasm32 builds for `smutje-protocol` and `smutje-client`.

---

*Phase: 04-session-interaction-and-shell*
*Completed: 2026-11-18*

## Self-Check: PASSED

- Files: all 6 modified sources plus `docs/decisions.md` and this SUMMARY exist on disk.
- Commits: `d41f267`, `97ec26c`, `e01d2fd`, `37b2f77` are all ancestors of HEAD.
- Verification: `mbx test -p smutje-client ui_main::`, `ui::screen_tests::`, `mbx test --workspace`, `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings` and the wasm32 builds for protocol and client all pass.
