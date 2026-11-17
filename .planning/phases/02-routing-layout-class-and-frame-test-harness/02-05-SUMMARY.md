---
phase: 02-routing-layout-class-and-frame-test-harness
plan: 05
subsystem: ui
tags: [egui, diff, d-33, unified-patch, hunk-ranges, frame-test, editor]

# Dependency graph
requires:
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "ui::diff::parse/counts/show and the five-kind DiffRow model (plan 04); the frame harness (plan 01)"
provides:
  - "smutje_editor::unified_patch — the one diffy patch text the hunk applier and the painter share"
  - "ui::diff::hunk_ranges — the boundary between the flat row model and the editor's per-hunk view"
  - "editor_util::patch_for — the editor's path to unified_patch"
  - "live_diff_hunks_ui paints parsed rows with two gutters and per-hunk +N/−M, no hunk.new.lines()"
  - "hunk_rows_match_the_editor_hunks and the_hunk_card_prints_both_gutters pin the count and the gutters"
affects: [02-10, 03, 05, 06, 07, 09]

# Actuals (#2632) — chars/4 over the realized diff (14,672 chars / 4).
actuals:
  tokens: 3668
  tasks: 2
  commits: 2
  plan_head_before: b02c47545b89d058cd16a664d0374eb92714e505
  plan_head_after: bd9409dd8184c2b8dc878e850d9f82cc40d47df6

tech-stack:
  added: []
  patterns:
    - "One diffy patch, two presentations: diff_hunks applies, parse paints, and a test asserts their hunk counts are equal"
    - "hunk_ranges partitions rows after the file headers: one range per Hunk row, disjoint and exhaustive"
    - "A missing per-hunk range degrades to a header-only card, never a panic; the equality test is where a mismatch fails"
    - "The preview's gutter format is the same `{old:>4} {new:>4} {sign} ` prefix ui::diff::show builds, so the two painters cannot disagree"
    - "The frame test rebuilds the expected line with the painter's own format string, not a sign-only substring"

key-files:
  created: []
  modified:
    - crates/editor/src/diff.rs
    - crates/editor/src/lib.rs
    - bins/client/src/ui/diff.rs
    - bins/client/src/editor_util.rs
    - bins/client/src/ui_editor.rs

key-decisions:
  - "unified_patch keeps the plan's `create_patch(old, new).to_string()`; diffy defaults its filenames to `original`/`modified`, so the text carries two file-header lines even with zero hunks — parse treats them as File rows and hunk_ranges excludes them, so the editor preview is unaffected"
  - "The preview lives in a private hunk_preview(rows) helper, so the gutter format is written once and the test builds its expectation with the identical format string rather than a looser check"
  - "hunk_ranges needed a temporary #[allow(dead_code)] in Task 1 because the bin had no caller until Task 2; the allowance was removed in Task 2, keeping per-task clippy -D warnings green at both commits"

patterns-established:
  - "A display-only change proves it did not reach the writer by leaving the apply path untouched and running the crate suite green"

requirements-completed: [FOUND-08]

# Coverage metadata (#1602).
coverage:
  - id: D1
    description: "smutje_editor::unified_patch returns the same diffy patch text diff_hunks walks, so a painter and an applier cannot disagree about the hunk count"
    requirement: FOUND-08
    verification:
      - kind: unit
        ref: "crates/editor/src/diff.rs#unified_patch_matches_diffy_hunks"
        status: pass
    human_judgment: false
  - id: D2
    description: "ui::diff::hunk_ranges returns one disjoint range per Hunk row, with header rows outside every range"
    requirement: FOUND-08
    verification:
      - kind: unit
        ref: "bins/client/src/ui/diff.rs#hunk_ranges_cover_every_row_once"
        status: pass
    human_judgment: false
  - id: D3
    description: "The editor's hunk card paints each row with two gutters (old_no left, new_no right) and its kind's sign, plus its own +N/−M from the same rows"
    requirement: FOUND-08
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui_editor.rs#the_hunk_card_prints_both_gutters (Harness::render_with 1440x900 dark)"
        status: pass
    human_judgment: false
  - id: D4
    description: "The number of hunks the editor can accept equals the number of parsed Hunk rows, for one- and two-hunk edits"
    requirement: FOUND-08
    verification:
      - kind: unit
        ref: "bins/client/src/ui_editor.rs#hunk_rows_match_the_editor_hunks"
        status: pass
    human_judgment: false
  - id: D5
    description: "Accept/reject still returns (index, accepted) pairs in hunk order and the apply path is unchanged"
    verification:
      - kind: unit
        ref: "bins/client/src/editor_util.rs#hunk_accept_and_reject"
        status: pass
    human_judgment: false

duration: 6 min
completed: 2026-11-17
status: complete
---

# Phase 2 Plan 5: Editor Hunk View Summary

**The editor's hunk view now parses the one `diffy` patch, paints two-gutter rows and per-hunk `+N −M` from `ui::diff`, while applying still uses the same patch's character ranges.**

## Performance

- **Duration:** 6 min
- **Started:** 2026-11-17T16:15:03Z
- **Completed:** 2026-11-17T16:21:12Z
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- `smutje_editor::unified_patch` exposes the exact patch `diff_hunks` walks, so the applier and any painter come from one `diffy` call.
- `ui::diff::hunk_ranges` partitions the flat row model into per-hunk slices that start on `Hunk` rows.
- `live_diff_hunks_ui` parses once, slices by hunk, prints `old_no`/`new_no` gutters matching `ui::diff::show`, and shows each card's own `+N −M`; `hunk.new.lines()` is gone.
- Two tests pin the invariants: the toolbar's hunk count equals the painted `Hunk` rows, and a real 1440×900 frame shows a `Del` row's old number on the left with a blank right gutter and an `Add` row's reverse.

## Task Commits

Each task was committed atomically:

1. **Task 1: unified_patch in crates/editor, hunk_ranges in ui/diff** — `b9ca178` (feat)
2. **Task 2: The hunk view prints parsed rows, with counts from the same rows** — `bd9409d` (feat)

**Plan metadata:** (this SUMMARY commit)

## Files Created/Modified
- `crates/editor/src/diff.rs` — `unified_patch` plus `unified_patch_matches_diffy_hunks`
- `crates/editor/src/lib.rs` — re-exports `unified_patch` beside `diff_hunks`
- `bins/client/src/ui/diff.rs` — `hunk_ranges` plus `hunk_ranges_cover_every_row_once`
- `bins/client/src/editor_util.rs` — `patch_for` beside `hunks_for`
- `bins/client/src/ui_editor.rs` — row-driven `live_diff_hunks_ui`, `hunk_preview`, and the test module

## Decisions Made
- Kept `unified_patch` as `create_patch(old, new).to_string()`. `diffy` defaults its filenames to `original`/`modified`, so the text carries two file-header lines even with no hunks; `parse` maps them to `File` rows and `hunk_ranges` leaves them outside every range, so the preview is unaffected.
- Extracted `hunk_preview(rows)` so the two-gutter format is written once; the frame test rebuilds its expected line with the same `format!`.
- Added a temporary `#[allow(dead_code)]` to `hunk_ranges` in Task 1 (no bin caller until Task 2) and removed it in Task 2 so both per-task clippy runs stay green.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] The plan's "identical inputs give an empty patch" is false for `diffy`**
- **Found during:** Task 1 (`unified_patch_matches_diffy_hunks`)
- **Issue:** The plan's test asserted `unified_patch(a, a) == ""`. `diffy::create_patch` defaults `original_filename`/`modified_filename` to `Some("original")`/`Some("modified")`, so `Patch::Display` emits `--- original\n+++ modified\n` even with zero hunks.
- **Fix:** Asserted the invariant that matters instead — zero `@@` headers and `diff_hunks(..).is_empty()` — and documented why the text is not empty.
- **Files modified:** crates/editor/src/diff.rs
- **Verification:** `mbx test -p smutje-editor unified_patch_matches_diffy_hunks` passes.
- **Committed in:** `b9ca178`

**2. [Rule 3 - Blocking] `hunk_ranges` was dead code in the bin target between the two commits**
- **Found during:** Task 1 per-task clippy gate
- **Issue:** `mbx clippy --workspace --all-targets -- -D warnings` failed with `function hunk_ranges is never used`, because its only consumer (`live_diff_hunks_ui`) lands in Task 2.
- **Fix:** Added a targeted `#[allow(dead_code)]` with the consumer named, matching `ui::diff::show`'s existing allowance; removed it in Task 2 once the caller existed.
- **Files modified:** bins/client/src/ui/diff.rs
- **Verification:** clippy clean after Task 1 and after Task 2.
- **Committed in:** `b9ca178` (added), `bd9409d` (removed)

---

**Total deviations:** 2 auto-fixed (1 bug, 1 blocking)
**Impact on plan:** Both were necessary to keep the tests honest and clippy green. No scope creep; the apply path and the six-row shape are unchanged.

## Issues Encountered
None beyond the deviations above.

## User Setup Required
None - no external service configuration required.

## Verification

Ran the plan-level gate after both tasks:
- `mbx fmt --all` — clean, no changes.
- `mbx clippy --workspace --all-targets -- -D warnings` — exit 0.
- `mbx test -p smutje-editor` — pass.
- `mbx test -p smutje-client` — 145 passed, 0 failed.
- `mbx test --workspace` — 537 passed, 0 failed.
- `mbx build -p smutje-client --target wasm32-unknown-unknown` — finished (one pre-existing `patch_json` dead-code warning in `api.rs`, untouched by this plan).

## Next Phase Readiness
- One patch text feeds both the applier and the painter; the hunk-count equality is a test on both sides.
- The editor keeps its side-by-side presentation and its `diffy` apply path; only the six-row preview's data source and gutter shape changed.
- Ready for the remaining phase plans; the session diff tab, tool card and gallery already consume `ui::diff`, and the editor now does too.

---
*Phase: 02-routing-layout-class-and-frame-test-harness*
*Completed: 2026-11-17*

## Self-Check: PASSED

- Commits `b9ca178` and `bd9409d` are ancestors of HEAD.
- All five modified files exist on disk; `hunk.new.lines()` no longer appears in `bins/client/src`.
- Both plan tasks' acceptance criteria re-verified by the task tests and the full crate suite.
