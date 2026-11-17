---
phase: 02-routing-layout-class-and-frame-test-harness
plan: 08
subsystem: ui
tags: [egui, components-retirement, d-34, found-11, ui-text, ui-primitives]

# Dependency graph
requires:
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "ui::primitives' chip, keycap and section_label (plans 01–04); the frame harness, fixtures and 40-case matrix (plans 01 and 07); ui::diff's parser split (plans 05–06)"
provides:
  - "bins/client/src/ui/text.rs: format_tokens, format_cost, format_bytes, shorten, first_line, role_label, platform_name, session_status_style with their tests"
  - "the first half of components.rs's retirement: its pure helpers moved out, its three duplicates deleted and 59 call sites repointed"
  - "the_text_helpers_paint_before_and_after_their_move, a frame backstop over SETTINGS, PERMISSION, bash and 'Enter to send'"
affects: [02-09, 02-10, 03, 04, 05, 06, 07, 08, 09]

# Actuals (#2632) — chars/4 over the realized diff (43,103 chars / 4).
actuals:
  tokens: 10775
  tasks: 3
  commits: 3
  plan_head_before: 809b7c082ba4eb0d37f01120bc65f84d00a92d39
  plan_head_after: f7b271d357fd11e4e91f236b743ebd56b3140dfb

tech-stack:
  added: []
  patterns:
    - "A pure helper leaves components.rs by moving verbatim, doc comment and #[must_use] included, so the diff is a rename rather than a rewrite"
    - "A duplicate is deleted rather than re-exported: the caller moves to the ui/ version in the same change, so a missed site is a compile error"
    - "The backstop is written before the move and run green on both sides of it, so it can only fail if a move changes what is painted"
    - "The backstop asserts through the routes that paint the strings, not through a private unit test the repoint could outlive"

key-files:
  created:
    - bins/client/src/ui/text.rs
  modified:
    - bins/client/src/components.rs
    - bins/client/src/ui/mod.rs
    - bins/client/src/ui/screen_tests.rs
    - bins/client/src/ui_main.rs
    - bins/client/src/ui_settings.rs
    - bins/client/src/ui_context.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/ui_editor.rs
    - bins/client/src/ui_login.rs
    - bins/client/src/ui_terminal.rs

key-decisions:
  - "Task 1 needed a one-commit re-export bridge in components.rs: moving the eight formatters makes all 14 call sites fail at once, and a task boundary has to compile. Task 2 repointed every site and deleted the bridge, so the final tree has no re-export and no second vocabulary"
  - "section, chip and keycap were deleted rather than re-exported, exactly as D-34 asks: the 59 call sites moved in the same change and no alias (`use crate::ui::primitives as components`) was allowed to keep the old path alive"
  - "ui_editor.rs and ui/gallery.rs appear in Task 2 and Task 3's file lists but carry no formatter, section, chip or keycap call site — they compile untouched, so no edit was invented for them"
  - "The backstop's doc comment names status_chip without its module path, so plan 10's components:: scan does not trip on a comment"

patterns-established:
  - "Pure logic lives in ui/text.rs, painted logic stays in ui/primitives: components.rs now holds no formatter and no duplicated helper"
  - "A repoint is verified by the compiler plus a frame backstop, never by grepping the old name alone"

requirements-completed: [FOUND-11]

# Coverage metadata (#1602)
coverage:
  - id: D1
    description: "The eight pure formatters exist once, in ui/text.rs, with shorten's character-counting test and a new token-format test"
    requirement: FOUND-11
    verification:
      - kind: unit
        ref: "bins/client/src/ui/text.rs#ui::text::tests::shortening_counts_characters"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/text.rs#ui::text::tests::formats_tokens_compactly"
        status: pass
    human_judgment: false
  - id: D2
    description: "section, chip and keycap are deleted from components.rs and all 59 call sites use ui::primitives; no file reaches them through the retired path"
    requirement: FOUND-11
    verification:
      - kind: integration
        ref: "bins/client/src/ui/screen_tests.rs#ui::screen_tests::the_text_helpers_paint_before_and_after_their_move"
        status: pass
      - kind: integration
        ref: "mbx test -p smutje-client ui:: (72 passed, incl. ui::discipline::no_strong_in_ui and the gallery frame tests)"
        status: pass
      - kind: other
        ref: "mbx clippy -p smutje-client --all-targets -- -D warnings"
        status: pass
    human_judgment: false
  - id: D3
    description: "The 13 chip sites adopt Role::Label at Weight::Medium on radius::CHIP instead of .small().strong() on radius 3 — the intended Phase 1 direction, but a visible weight and radius change the harness pins only by text"
    requirement: FOUND-11
    verification: []
    human_judgment: true
    rationale: "The frame harness asserts that the chip word survives, not how heavy it looks; D-34's direction is a design judgement the end-of-phase sweep should confirm at 700–900 px and phone width"

# Metrics
duration: 5min
completed: 2026-11-17
status: complete
---

# Phase 2 Plan 8: Retire the first half of `components.rs` Summary

**The eight pure formatters moved verbatim into `ui/text.rs` with their tests, and the three helpers that already had a `ui/primitives` equivalent were deleted and their 59 call sites repointed — leaving `components.rs` at 133 references for plan 09.**

## Performance

- **Duration:** 5 min
- **Started:** 2026-11-17T16:37:31Z
- **Completed:** 2026-11-17T16:43:14Z
- **Tasks:** 3
- **Files modified:** 11 (1 created, 10 modified)

## Accomplishments

- `bins/client/src/ui/text.rs` holds `format_tokens`, `format_cost`, `format_bytes`, `shorten`, `first_line`, `role_label`, `platform_name` and `session_status_style`, each with its original doc comment and `#[must_use]`; `shorten` still counts characters, not bytes.
- The behaviour is pinned before it moved: `the_text_helpers_paint_before_and_after_their_move` was written and run green on the untouched tree, and asserts `SETTINGS`, `PERMISSION`, `bash` and `Enter to send` through the Settings and Session routes that paint them.
- `components.rs` no longer defines `section`, `chip` or `keycap`: all 45 `section` sites call `primitives::section_label`, all 13 `chip` sites `primitives::chip`, and the one `keycap` site `primitives::keycap`. `no_strong_in_ui` stays green because `section` was replaced rather than moved.
- `status_chip` keeps painting `WORKING`/`PERMISSION` through `crate::ui::primitives::chip` until plan 10 deletes the module, so nothing visual changed there.
- No alias survives the migration: no `use crate::ui::text as components;`, no re-export left behind.

## Task Commits

Each task was committed atomically:

1. **Task 1: Pin the painted text, then move the pure formatters** — `e5bb26f` (refactor)
2. **Task 2: Repoint every formatter call site** — `7462c37` (refactor)
3. **Task 3: Delete the three duplicates and repoint their call sites** — `f7b271d` (refactor)

**Plan metadata:** the SUMMARY commit that follows this file.

## Files Created/Modified

- `bins/client/src/ui/text.rs` *(created)* — the eight pure formatters and their two tests.
- `bins/client/src/components.rs` — the eight formatters, `section`, `chip` and `keycap` deleted; `session_status_style` now imported from `ui::text`; `status_chip` calls `crate::ui::primitives::chip`.
- `bins/client/src/ui/mod.rs` — `pub mod text;` in alphabetical place.
- `bins/client/src/ui/screen_tests.rs` — the `the_text_helpers_paint_before_and_after_their_move` backstop.
- `bins/client/src/ui_main.rs` — `text`/`primitives` imports; `shorten` ×2, `format_tokens`, `format_cost`, `session_status_style`, 7 `section` sites.
- `bins/client/src/ui_settings.rs` — `text`/`primitives` imports; `platform_name`, `format_tokens` ×2, `shorten`, 19 `section` sites, 3 `chip` sites.
- `bins/client/src/ui_context.rs` — `text`/`primitives` imports; `format_bytes`, `first_line`, 8 `section` sites, 7 `chip` sites.
- `bins/client/src/ui_session.rs` — `text`/`primitives` imports; `role_label`, `session_status_style`, 3 `section` sites, 3 `chip` sites, the one `keycap` site.
- `bins/client/src/ui_editor.rs` — `primitives` import; 3 `section` sites.
- `bins/client/src/ui_login.rs` — `primitives` import; 4 `section` sites.
- `bins/client/src/ui_terminal.rs` — `primitives` import; 1 `section` site.

## Remaining `components::` references (the count plan 09 is checked against)

133 total, all moves — no formatters, no duplicates left:

| File | References |
|---|---|
| `ui_settings.rs` | 32 |
| `ui_context.rs` | 21 |
| `ui_main.rs` | 18 |
| `ui_editor.rs` | 18 |
| `ui_session.rs` | 15 |
| `ui_login.rs` | 13 |
| `ui_terminal.rs` | 8 |
| `ui_executor.rs` | 6 |
| `app.rs` | 2 |

By helper: `hint` 65, `primary_button` 16, `error_banner` 12, `secondary_button` 11, `danger_button` 9, `emblem` 6, `dot` 6, `notice_banner` 4, `status_chip` 2, `clickable_row` 1, `brand_strip` 1.

## Decisions Made

- **A one-commit re-export bridge was needed at the Task 1 boundary.** Moving the eight formatters invalidates all 14 call sites at once, and `mbx test` compiles the whole crate — so Task 1 could not pass its own verify without either repointing (Task 2's work) or a bridge. The bridge was a single `pub use crate::ui::text::{…}` in `components.rs`, marked for deletion; Task 2 repointed every site and deleted it. The final tree has neither a re-export nor an alias, which is what D-34 and T-02-15 actually require.
- **`ui_editor.rs` and `ui/gallery.rs` were left untouched.** Both are named in Task 2's and Task 3's file lists, but neither carries a formatter, `section`, `chip` or `keycap` call site — they already use `primitives::section_label` directly. Editing them would have been invented work.
- **The backstop's comment avoids the retired path.** It now says `status_chip` rather than `components::status_chip`, so plan 10's source scan cannot trip on a doc comment.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Temporary re-export bridge in `components.rs` for one commit**
- **Found during:** Task 1 (move the pure formatters)
- **Issue:** Deleting the eight functions leaves `components::format_tokens` etc. unresolved in six files, so the crate — and therefore `mbx test`, Task 1's own verify — could not compile before Task 2 ran.
- **Fix:** Task 1 carried a `pub use crate::ui::text::{…}` block in `components.rs`, documented as a one-commit bridge. Task 2 repointed all 14 sites and removed it in the same edit that added the `text` imports.
- **Files modified:** `bins/client/src/components.rs` (added in `e5bb26f`, removed in `7462c37`)
- **Verification:** `mbx clippy -p smutje-client --all-targets -- -D warnings` and the `ui::` suite pass at each of the three commits; the final tree has no re-export and no alias.
- **Committed in:** `e5bb26f` (added), `7462c37` (removed)

**2. [Rule 2 - Doc accuracy] Backstop comment updated with the repoint**
- **Found during:** Task 3 (delete the duplicates)
- **Issue:** The Task 1 backstop's doc comment named `components::section`, `components::chip` and `components::keycap`; after the repoint those are `primitives::*`, and a stale path in a comment would also trip plan 10's `components::` scan.
- **Fix:** The comment names `primitives::section_label`, `primitives::chip`, `primitives::keycap` and the legacy `status_chip`.
- **Files modified:** `bins/client/src/ui/screen_tests.rs`
- **Verification:** `grep -rn 'components::' bins/client/src` reports 133 code references and no comment hit.
- **Committed in:** `f7b271d`

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 documentation accuracy)
**Impact on plan:** Both are consequences of splitting one non-compiling migration across three commits; neither changes the final tree's shape, and no scope was added.

## Issues Encountered

- `mbx deny check` could not run: `cargo-deny` is not installed in this environment (`mbx` reports "a command with a similar name exists: `bench`"). No dependency was added by this plan, so the AGPL-compatibility gate has nothing new to inspect; the gap is pre-existing and noted rather than worked around.
- The wasm32 client build emits the pre-existing `Api::patch_json` dead-code warning recorded in Phase 1's deferred items. No new warning joined it.

## User Setup Required

None — no external service configuration required.

## Next Phase Readiness

- **Ready for plan 09** (the widget moves): `components.rs` now holds only `hint`, `emblem`, `brand_strip`, `dot`, `status_chip`, `primary_button`, `secondary_button`, `danger_button`, `clickable_row`, `error_banner` and `notice_banner` — 133 references, listed per file above. No formatter and no duplicate remains, so the risky half is the only thing left.
- **For plan 10**: the module is deleted last, along with `mod components;` in `main.rs`; the `components::` scan then has no allowlist to carry.
- All plan verifications pass: `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings`, `mbx test -p smutje-client` (157 passed, 1 ignored), `mbx test --workspace`, and the wasm32 builds of client and protocol.

---
*Phase: 02-routing-layout-class-and-frame-test-harness*
*Completed: 2026-11-17*

## Self-Check: PASSED

- `bins/client/src/ui/text.rs` — FOUND
- `bins/client/src/components.rs` — FOUND
- `bins/client/src/ui/mod.rs` — FOUND
- `bins/client/src/ui/screen_tests.rs` — FOUND
- Commit `e5bb26f` — FOUND (ancestor of HEAD)
- Commit `7462c37` — FOUND (ancestor of HEAD)
- Commit `f7b271d` — FOUND (ancestor of HEAD)
- Task verifies re-run: `the_text_helpers_paint_before_and_after_their_move`, `shortening_counts_characters`, `formats_tokens_compactly`, `ui::` (72 passed), `no_strong_in_ui` — all pass
- Plan verifies re-run: `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings`, `mbx test -p smutje-client`, `mbx test --workspace`, wasm32 client and protocol — all pass
- Measured commits: `git rev-list --count 809b7c0..HEAD` = 3

