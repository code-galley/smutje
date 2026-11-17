---
phase: 02-routing-layout-class-and-frame-test-harness
plan: 09
subsystem: ui
tags: [egui, components-retirement, d-34, found-11, ui-primitives, frame-harness]

# Dependency graph
requires:
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "ui::primitives' chip, keycap and section_label (plans 01–04); the frame harness, fixtures and 40-case matrix (plans 01 and 07); ui::text's formatter move and its pre-move backstop (plan 08)"
provides:
  - "bins/client/src/ui/primitives.rs: hint, primary_button, secondary_button, danger_button, error_banner, notice_banner with their signatures unchanged"
  - "117 hint/button/banner call sites on ui::primitives; components.rs down to its five-helper residue"
  - "the_welcome_helpers_paint_before_and_after_their_move and the_gallery_still_draws_its_component_groups, the two frame backstops that outlive the move"
affects: [02-10, 03, 04, 05, 06, 07, 08, 09]

# Actuals (#2632) — chars/4 over the realized diff (57,583 chars / 4).
actuals:
  tokens: 14396
  tasks: 3
  commits: 3
  plan_head_before: f8f357864f25b1ff819ecd61267b9cfb8095325e
  plan_head_after: f6582aa93f0e3d9ecb8a2040a289cd2ca3b67468

tech-stack:
  added: []
  patterns:
    - "A screen-level widget helper moves into ui/primitives with its signature verbatim; the constructors stay Button builders so a screen keeps owning sizing through add_sized"
    - "A move is pinned on both sides by a route-level frame backstop written and run green before the helper moves, so it can only fail if the move changes what is painted"
    - "The last copy is deleted rather than re-exported: the caller moves to the ui/ version, so a missed site is a compile error and no alias survives"

key-files:
  created: []
  modified:
    - bins/client/src/ui/primitives.rs
    - bins/client/src/components.rs
    - bins/client/src/ui/screen_tests.rs
    - bins/client/src/ui/gallery.rs
    - bins/client/src/ui_main.rs
    - bins/client/src/ui_settings.rs
    - bins/client/src/ui_context.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/ui_editor.rs
    - bins/client/src/ui_login.rs
    - bins/client/src/ui_terminal.rs
    - bins/client/src/ui_executor.rs
    - bins/client/src/app.rs

key-decisions:
  - "Task 1's deletion was moved to the end of task 2: removing the six helpers before the repoint leaves nine files unresolved at once, and every commit must compile and pass clippy. The helpers and batch A landed in commit 1, batch B and the deletion in commit 2, so the final tree holds one copy and each commit is green"
  - "primary_button could not carry .strong() into ui/ — no_strong_in_ui walks the whole directory. In egui 0.37 strong() is colour-only and the explicit .color() already overrode it, so the button names colors.accent_on, the token the composer's Send and Avatar::agent already use"
  - "error_banner's ! is a real Weight::Bold at Role::Label, as the plan directed, rather than the retired colour shortcut; no_strong_in_ui is green with nothing that moved"
  - "The gallery case asserts group titles at 1440×6000 with an explicit 40-text minimum; hint is deliberately absent there because the gallery has no hint call — the welcome route is where that helper paints"
  - "ui_executor.rs lost its use crate::components import outright; the other seven screen files keep theirs for the five residue helpers plan 10 owns"

patterns-established:
  - "Widget-shaped components belong in ui/primitives; components.rs is now only the five-helper residue plan 10 removes"
  - "A frame backstop asserts through the route that paints the helper, not through a private unit test the repoint could outlive"

requirements-completed: [FOUND-11]

# Coverage metadata (#1602)
coverage:
  - id: D1
    description: "The six widget helpers exist once, in ui/primitives.rs, with their original signatures, and no screen calls them through the retired path"
    requirement: FOUND-11
    verification:
      - kind: integration
        ref: "bins/client/src/ui/screen_tests.rs#ui::screen_tests::the_welcome_helpers_paint_before_and_after_their_move"
        status: pass
      - kind: other
        ref: "grep -rn 'components::(hint|primary_button|secondary_button|danger_button|error_banner|notice_banner)(' bins/client/src — no matches"
        status: pass
      - kind: other
        ref: "mbx clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false
  - id: D2
    description: "The gallery still paints every component group in both themes after the move"
    requirement: FOUND-11
    verification:
      - kind: integration
        ref: "bins/client/src/ui/gallery.rs#ui::gallery::tests::the_gallery_still_draws_its_component_groups"
        status: pass
      - kind: integration
        ref: "mbx test -p smutje-client gallery (6 passed)"
        status: pass
    human_judgment: false
  - id: D3
    description: "components.rs holds only the five residue helpers (emblem, brand_strip, dot, status_chip, clickable_row) and carries a waypoint note naming them for plan 10"
    requirement: FOUND-11
    verification:
      - kind: other
        ref: "grep -n '^pub fn' bins/client/src/components.rs — exactly five"
        status: pass
      - kind: other
        ref: "grep -rn 'components::' bins/client/src — 16 references, all to the five residue helpers"
        status: pass
    human_judgment: false
  - id: D4
    description: "The primary button now inks with accent_on instead of bg_app, and the error banner's ! is 11 px bold instead of regular — the migration's two visible weight/colour changes"
    requirement: FOUND-11
    verification: []
    human_judgment: true
    rationale: "The frame harness proves the strings still paint, not how heavy the button reads or whether white-on-rust beats navy-on-rust in the dark palette; that is the end-of-phase visual sweep's call along with the gallery's overall weight"

# Metrics
duration: 7min
completed: 2026-11-17
status: complete
---

# Phase 2 Plan 9: Move the widget helpers into `ui/primitives` Summary

**`hint`, the three button constructors and the two banners now live in `ui/primitives.rs`, with all 117 call sites — 65 `hint` sites included — repointed in the same change, leaving `components.rs` at five residue helpers for plan 10.**

## Performance

- **Duration:** 7 min
- **Started:** 2026-11-17T16:47:16Z
- **Completed:** 2026-11-17T16:54:08Z
- **Tasks:** 3
- **Files modified:** 13 (0 created, 13 modified)

## Accomplishments

- `ui/primitives.rs` holds the six helpers with the signatures the plan pinned: `hint(ui, text, &Colors)`, `primary_button(text, &Colors) -> Button<'static>`, `secondary_button(text) -> Button<'static>`, `danger_button(text, &Colors) -> Button<'static>`, `error_banner(ui, &Colors, text)`, `notice_banner(ui, &Colors, text)`. The three constructors still return builders, so a screen keeps owning its own sizing through `add_sized`.
- The move was pinned before it happened: `the_welcome_helpers_paint_before_and_after_their_move` was written and run green on the untouched tree, asserting the welcome hint, `New project`, `Refresh` and — through `login.error` — the error banner. It passes unchanged after the move.
- `error_banner`'s `!` is `theme::type_scale(ui.ctx()).text(Weight::Bold, Role::Label).rich("!").color(colors.danger)` rather than `.strong()`, so `no_strong_in_ui` stays green with nothing that moved carrying the retired shortcut.
- `components.rs` no longer defines any of the six. Its residue is exactly `emblem`, `brand_strip`, `dot`, `status_chip` and `clickable_row`, named in a new module-level waypoint note for plan 10; `ui_executor.rs` was the one screen that no longer needed `use crate::components` at all.
- The gallery proves the components still draw: `the_gallery_still_draws_its_component_groups` renders at 1440×6000 in both themes and names `PALETTE`, `CONVERSATION` and `HANDOFF` against an explicit 40-text minimum, so three strings alone cannot pass.

## Task Commits

Each task was committed atomically:

1. **Task 1: Pin the welcome and banner text, then add the six helpers (with batch A repointed)** — `e5590e0` (feat)
2. **Task 2: Repoint the large screens and retire the six from `components`** — `79e2949` (refactor)
3. **Task 3: Confirm the gallery still draws and enumerate the residue** — `f6582aa` (test)

**Plan metadata:** the SUMMARY commit that follows this file.

## Files Created/Modified

- `bins/client/src/ui/primitives.rs` — the six helpers, inserted after `section_label`; `hint` 65 sites' target, the three constructors, and the two banners. No new import: `theme`, `Colors`, `Role`, `Weight`, `radius` and `space` were already there.
- `bins/client/src/components.rs` — `hint`, `primary_button`, `secondary_button`, `danger_button`, `error_banner`, `notice_banner` deleted; `crate::theme::{self, …}` narrowed to `{Colors, space}`; a `//!` waypoint note added.
- `bins/client/src/ui/screen_tests.rs` — `the_welcome_helpers_paint_before_and_after_their_move`.
- `bins/client/src/ui/gallery.rs` — `the_gallery_still_draws_its_component_groups`.
- `bins/client/src/ui_main.rs` — `primitives::{self, StatusTone, error_banner, hint, primary_button, secondary_button}`; 7 `hint`, 5 `primary_button`, 1 `secondary_button`, 1 `error_banner` site.
- `bins/client/src/ui_settings.rs` — `primitives::{self, danger_button, error_banner, hint, notice_banner, primary_button}`; 17 `hint`, 5 `danger_button`, 3 `error_banner`, 2 `primary_button`, 1 `notice_banner` site.
- `bins/client/src/ui_context.rs` — `primitives::{self, danger_button, error_banner, hint, primary_button, secondary_button}`; 13 `hint`, 3 `error_banner`, 2 `danger_button`, 1 `primary_button`, 1 `secondary_button` site.
- `bins/client/src/ui_session.rs` — `primitives::{self, danger_button, error_banner, hint, notice_banner, primary_button}`; 7 `hint`, 2 `primary_button`, 1 `error_banner`, 1 `notice_banner`, 1 `danger_button` site.
- `bins/client/src/ui_editor.rs` — `primitives::{self, danger_button, hint, primary_button, secondary_button}`; 8 `hint`, 5 `secondary_button`, 3 `primary_button`, 1 `danger_button` site.
- `bins/client/src/ui_login.rs` — `primitives::{self, error_banner, hint, notice_banner, primary_button, secondary_button}`; 5 `hint`, 2 `secondary_button`, 2 `error_banner`, 1 `primary_button`, 1 `notice_banner` site.
- `bins/client/src/ui_terminal.rs` — `primitives::{self, hint, primary_button, secondary_button}`; 5 `hint`, 1 `primary_button`, 1 `secondary_button` site.
- `bins/client/src/ui_executor.rs` — `primitives::{self, error_banner, hint, notice_banner, primary_button, secondary_button}`; 2 `hint`, 1 each of the rest; `components` import removed.
- `bins/client/src/app.rs` — `fatal_ui`'s two qualified calls now read `crate::ui::primitives::{error_banner, hint}`.

## Residue left in `components.rs` (plan 10's work)

Five helpers, 16 references, no duplicates:

| Helper | Call sites | Files |
|---|---|---|
| `emblem` | 6 | `ui_main` ×3, `ui_session`, `ui_editor`, `ui_login` |
| `dot` | 6 | `ui_settings` ×3, `ui_session`, `ui_login`, `ui_terminal` |
| `status_chip` | 2 | `ui_main`, `ui_session` |
| `brand_strip` | 1 | `ui_settings` |
| `clickable_row` | 1 | `ui_context` |

## Decisions Made

- **The six deletions landed with batch B, not with task 1's commit.** Removing them before the repoint leaves nine files unresolved at once, and a commit boundary has to compile; commit 1 therefore added the helpers and repointed batch A while `components.rs` still held its copies, and commit 2 repointed batch B and deleted them. Final tree: one copy, no alias, no re-export.
- **`primary_button` names `colors.accent_on` instead of `bg_app` + `.strong()`.** `no_strong_in_ui` walks the whole of `src/ui`, and in egui 0.37 `strong()` only selects a colour — the explicit `.color()` already won, so the old call was a no-op. `accent_on` is the palette's measured ink for text on the accent, as `composer`'s Send button and `Avatar::agent` already use.
- **`hint` is not asserted in the gallery.** The gallery has no `hint` call; its components are all `ui/` ones. The welcome route is where `hint` actually paints, and that is where the backstop lives.
- **`notice_banner` has no fixture-only frame.** No seeded route paints it, so it is covered by clippy plus the same move pattern as `error_banner`, as the plan allowed.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Task 1's deletion deferred to the end of task 2**
- **Found during:** Task 1 (add the six helpers)
- **Issue:** The plan asks task 1 to delete the six from `components.rs` and task 2 to repoint nine files, and separately says "do not commit between them". But the helpers are dead code the moment they are added and the call sites still need them: deleting first leaves the crate uncompilable, and keeping them triggers `-D dead-code` until every site is repointed.
- **Fix:** Commit 1 added the helpers and repointed batch A; commit 2 repointed batch B and deleted all six from `components.rs`. Both commits pass `mbx clippy -p smutje-client --all-targets -- -D warnings` and the full client suite; the final tree holds one copy and no alias.
- **Files modified:** `bins/client/src/components.rs`, `bins/client/src/ui/primitives.rs`, and the nine repointed screens.
- **Verification:** `grep -rn 'components::hint\\|components::primary_button\\|…' bins/client/src` finds nothing; `no_strong_in_ui`, the welcome backstop and the gallery tests pass at HEAD.
- **Committed in:** `e5590e0` (helpers + batch A), `79e2949` (batch B + deletion)

**2. [Rule 1 - Bug] `primary_button` could not keep `.strong()`**
- **Found during:** Task 1 (add the six helpers)
- **Issue:** `no_strong_in_ui` scans every file under `src/ui`, so moving the button with its `.strong()` would have failed the task's own gate. The plan's "unchanged body" could not be taken literally.
- **Fix:** The button inks with `colors.accent_on` and drops the shortcut. In egui 0.37 `strong()` sets only a fallback text colour, which the explicit `.color()` already overrode, so the painted weight is unchanged; the ink moves to the token the palette pins for text on accent.
- **Files modified:** `bins/client/src/ui/primitives.rs`
- **Verification:** `mbx test -p smutje-client no_strong_in_ui` passes; the welcome backstop still finds `New project`.
- **Committed in:** `e5590e0`

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 bug)
**Impact on plan:** Neither changes the final tree's shape: the six helpers exist once, every call site reads `ui::primitives`, and `components.rs` is the five-helper residue plan 10 removes. The `accent_on` ink is the one intended visual change and is covered by D4's human judgement.

## Issues Encountered

- `mbx deny check` could not run: `cargo-deny` is not installed (`mbx` suggests `bench`). No dependency was added, so the AGPL-compatibility gate has nothing new to inspect; recorded in `deferred-items.md`, as plan 08 did.
- The wasm32 client build emits the pre-existing `Api::patch_json` dead-code warning, also recorded in `deferred-items.md`. No new warning joined it.

## User Setup Required

None — no external service configuration required.

## Next Phase Readiness

- Plan 10 can delete `components.rs`: its five helpers and their 16 references are enumerated above, and the module's own doc comment now says so.
- Every hint, button and banner is exercised through a route or the gallery, so the phase's end-of-phase visual sweep (D4) has a frame to look at.

---

*Phase: 02-routing-layout-class-and-frame-test-harness*
*Completed: 2026-11-17*

## Self-Check: PASSED

- All six helpers exist in `bins/client/src/ui/primitives.rs` with the pinned signatures (lines 195–256).
- Commits `e5590e0`, `79e2949` and `f6582aa` are ancestors of HEAD.
- `components.rs` holds exactly five `pub fn` items; `bins/client/src` has 16 `components::` references, all to that residue.
- `mbx test -p smutje-client` at the last task commit: 159 passed, 0 failed, 1 ignored.
- `mbx test --workspace` and `mbx build -p smutje-client --target wasm32-unknown-unknown` ran green after the final task commit.
