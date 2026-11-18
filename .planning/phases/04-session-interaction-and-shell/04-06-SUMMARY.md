---
phase: 04-session-interaction-and-shell
plan: 06
subsystem: ui
tags: [egui, persistence, serde, panel-geometry, layout-class, terminal-heights]

requires:
  - phase: 04-04
    provides: "the state.rs shape (SessionComposer) this plan extends without touching"
  - phase: 01-foundation
    provides: "the lenient-deserializer pattern (deserialize_accent) and the frozen-blob test this plan mirrors"
provides:
  - "state::PanelPrefs and state::PanelLayout, plus Persisted.panels / panels(class) / panels_mut(class)"
  - "theme::size::TERMINAL_SESSION (168) and size::TERMINAL_EDITOR (230), with theme::TerminalRole and theme::terminal_height"
  - "router::LayoutClass deriving Hash, so the class can salt an egui id"
  - "frozen-blob, partial-object, per-class round-trip and per-class-distinctness tests"
affects: [04-07, 04-09]

actuals:
  tokens: 4249
  tasks: 3
  commits: 3
  plan_head_before: c2ccbca1bfa8b90774fe8600a2e956eabf68a478
  plan_head_after: 806900ba189e00ecec8c8db964572603579b633b

tech-stack:
  added: []
  patterns:
    - "A persisted preference that must never cost the token: `#[serde(default)]` on the container and on the sub-structs, proven by one blob with no key and one with a partial object"
    - "Geometry keyed by device class and read through one delegation, so a call site never reaches through two fields"
    - "A future-facing model surface carries `#[allow(dead_code, reason = ...)]` until the mounting plan reads it (repo precedent: theme::Role, ui_session::offset)"

key-files:
  created: []
  modified:
    - bins/client/src/state.rs
    - bins/client/src/theme.rs
    - bins/client/src/router.rs

key-decisions:
  - "PanelPrefs has a hand-written Default (right 340, terminal 168, right_open true, terminal_open false), which is what the container-level #[serde(default)] uses to fill omitted sub-fields with the shipped geometry rather than a zeroed struct"
  - "PanelLayout derives Default instead of hand-writing it: every class starts at PanelPrefs::default(), which is exactly the impl the plan describes"
  - "The four panel accessors and TerminalRole/terminal_height carry allow(dead_code, reason) until plan 07 mounts the panels — a binary crate has no external consumer, so `pub` alone does not keep them live and the -D warnings gate would fail"
  - "The editor's terminal is not mounted today (the editor is a context-panel tab, not a route; Phase 8 owns the editor screen); TerminalRole::Editor exists so 230 is decided at the token, and terminal_height reads both constants so neither is dead code"
  - "Id::unique rather than the deprecated Id::new, and the salt test's third assertion pins stability so a counter cannot stand in for a real salt"

patterns-established:
  - "Per-class persistence: one small struct per layout class behind get/get_mut with no `_` arm, so a fourth class is a compile error"
  - "A height is chosen by a role (TerminalRole) rather than by one constant, which is what keeps the session's 168 and the editor's 230 from collapsing back into a single number"

requirements-completed: [SESSION-08]

coverage:
  - id: D1
    description: "Panel geometry (right width, terminal height, both open flags) is persisted per device class, and an older blob — or one with a partial panels object — still loads with its token and theme intact"
    requirement: SESSION-08
    verification:
      - kind: unit
        ref: "bins/client/src/state.rs#legacy_settings_without_an_accent_load"
        status: pass
      - kind: unit
        ref: "bins/client/src/state.rs#a_blob_with_a_short_panels_object_loads"
        status: pass
      - kind: unit
        ref: "bins/client/src/state.rs#panel_prefs_round_trip_per_class"
        status: pass
      - kind: unit
        ref: "bins/client/src/state.rs#the_three_classes_are_distinct_prefs"
        status: pass
    human_judgment: false
  - id: D2
    description: "The terminal's default height is 168 on the session and 230 on the editor, keyed on a role rather than one constant"
    requirement: SESSION-08
    verification:
      - kind: unit
        ref: "bins/client/src/theme.rs#the_terminal_defaults_are_the_designs"
        status: pass
    human_judgment: false
  - id: D3
    description: "A panel id salted by device class is different for Desktop, Compact and Phone, and identical for the same class, so a drag at one width cannot overwrite another's remembered size"
    requirement: SESSION-08
    verification:
      - kind: unit
        ref: "bins/client/src/router.rs#a_class_salted_id_is_different_per_class"
        status: pass
    human_judgment: false

duration: 3 min
completed: 2026-11-18
status: complete
---

# Phase 4 Plan 6: Per-class panel geometry and the design's terminal heights Summary

**Persisted per-device-class panel geometry that older blobs still parse, 168/230 terminal heights keyed on `TerminalRole`, and a `Hash` `LayoutClass` proven to salt egui ids per class.**

## Performance

- **Duration:** 3 min
- **Started:** 2026-11-18T20:57:34Z
- **Completed:** 2026-11-18T21:01:13Z
- **Tasks:** 3
- **Files modified:** 3

## Accomplishments

- `Persisted.panels` holds four values (`right`, `terminal`, `right_open`, `terminal_open`) for Desktop, Compact and Phone; `panels(class)`/`panels_mut(class)` delegate so a call site names one class and never two fields.
- A blob written before `panels` existed, and a blob carrying only `"panels": { "desktop": { "right": 400.0 } }`, both load with their token and theme intact — the `serde` defaults fill the gaps instead of failing the whole blob (T-04-18).
- `size::TERMINAL_SESSION` (168) and `size::TERMINAL_EDITOR` (230) replace the shipped 280, and `terminal_height(TerminalRole)` is the one place a caller picks between them.
- `LayoutClass` derives `Hash`, and `a_class_salted_id_is_different_per_class` compares real `egui::Id`s: all three classes differ and the same class plus salt is stable, so a counter cannot stand in for the salt (T-04-19).

## Task Commits

Each task was committed atomically:

1. **Task 1: `PanelPrefs` per class, in `Persisted`, with the frozen-blob test** - `ad30d2c` (feat)
2. **Task 2: The design's terminal heights, keyed on a role** - `1660e0a` (feat)
3. **Task 3: `LayoutClass` can salt an id — and proves it does** - `806900b` (feat)

**Plan metadata:** this SUMMARY commit (docs: complete plan)

## Files Created/Modified

- `bins/client/src/state.rs` - `PanelPrefs`, `PanelLayout`, `Persisted.panels` + accessors, and four tests (frozen blob, partial object, round trip, per-class distinctness).
- `bins/client/src/theme.rs` - `size::TERMINAL_SESSION`/`size::TERMINAL_EDITOR`, `TerminalRole`, `terminal_height`, and the 168/230 test.
- `bins/client/src/router.rs` - `Hash` on `LayoutClass`, the doc note on why, and the class-salted-id test.

## Verification

| Command | Result |
|---------|--------|
| `mbx test -p smutje-client state::` | 6 passed, 0 failed |
| `mbx test -p smutje-client theme::` | 31 passed, 0 failed |
| `mbx test -p smutje-client router::` | 5 passed, 0 failed |
| `mbx test -p smutje-client` (whole crate, regression sweep) | 291 passed, 0 failed, 1 ignored |
| `mbx test --workspace` (AGENTS.md's per-task gate) | every crate green, 0 failed |
| `mbx clippy -p smutje-client --all-targets -- -D warnings` | clean |
| `mbx build -p smutje-client --target wasm32-unknown-unknown` | success; one pre-existing `patch_json` warning, already in `deferred-items.md` |
| `grep -rn TERMINAL_HEIGHT bins crates` | only the doc comment explaining why there is no such constant |

## Decisions Made

- **`PanelPrefs::default` is the shipped geometry, not zeros.** Container-level `#[serde(default)]` fills each missing key from that default, so a short `panels` object degrades to 340/168/open/closed instead of a zero-sized panel.
- **`PanelLayout` derives `Default`.** Every field starts at `PanelPrefs::default()`, which is exactly the per-class default the plan describes; a hand-written impl would be field-for-field identical.
- **The editor's terminal stays unmounted.** `TerminalRole::Editor` exists so §2.3's 230 is decided at the token rather than re-invented on the editor screen; `terminal_height` reads both constants, so neither is dead code. Plan 09 records this in `docs/decisions.md`.
- **The whole future-facing surface is allowed dead code until plan 07 mounts it.** See deviation 1.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `-D warnings` failed on the model's not-yet-mounted surface**
- **Found during:** Task 1 and Task 2 (clippy verify)
- **Issue:** `mbx clippy -p smutje-client --all-targets -- -D warnings` compiles the client's binary target, which is a binary crate: `pub` does not keep an item live, and nothing reads `PanelLayout::get`/`get_mut`, `Persisted::panels`/`panels_mut`, `TerminalRole` or `terminal_height` until plan 07 mounts the panels. Without an allowance the plan's own clippy gate fails.
- **Fix:** Each of those items carries `#[allow(dead_code, reason = "plan 07 ...")]`, matching the repo's existing pattern (`theme::Role`, `ui_session::offset`). `size::TERMINAL_EDITOR` needed the allowance only during task 1 and the attribute was removed in task 2 once `terminal_height` read it, which keeps the lint honest for the constants.
- **Files modified:** `bins/client/src/state.rs`, `bins/client/src/theme.rs`
- **Verification:** `mbx clippy -p smutje-client --all-targets -- -D warnings` is clean.
- **Committed in:** `ad30d2c` (task 1), `1660e0a` (task 2)

**2. [Rule 1 - Bug] A stray edit collapsed a blank line in `router.rs`**
- **Found during:** Task 3 (inserting the salt test)
- **Issue:** An initial edit removed the newline between the existing test's signature and its body; the file did not compile.
- **Fix:** Restored the line and inserted the new test above the existing one; `mbx fmt --all` re-verified the layout.
- **Files modified:** `bins/client/src/router.rs`
- **Verification:** `mbx test -p smutje-client router::` — 5 passed, and clippy clean.
- **Committed in:** `806900b` (task 3)

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 bug)
**Impact on plan:** No scope creep. The dead-code allowances are temporary scaffolding plan 07 removes when it reads the geometry; nothing outside the plan's three files was touched.

## Issues Encountered

- The wasm32 client build prints one pre-existing `patch_json is never used` warning under `cfg(not(target_arch = "wasm32"))`; it predates this plan and is already recorded in `.planning/phases/04-session-interaction-and-shell/deferred-items.md` (04-04). Not touched.

## User Setup Required

None - no external service configuration required.

## Known Stubs

None. `TerminalRole::Editor` is a decided token, not a stub: its number is pinned by `the_terminal_defaults_are_the_designs`, and plan 07/Phase 8 are the mounting work, by design.

## Next Phase Readiness

- Plan 07 can mount the panels: it has `panels(class)` for `default_size`, `panels_mut(class)` for the write-back, and a `Hash` class plus `Hash` `TerminalRole` to salt the ids with.
- Nothing here mounts a panel or changes a frame; the persisted field is inert until plan 07's first-frame eviction makes it the source of truth (research Pitfall 9).

---
*Phase: 04-session-interaction-and-shell*
*Completed: 2026-11-18*

## Self-Check: PASSED
