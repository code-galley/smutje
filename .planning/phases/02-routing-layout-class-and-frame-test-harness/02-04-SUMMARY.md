---
phase: 02-routing-layout-class-and-frame-test-harness
plan: 04
subsystem: ui
tags: [egui, diff, unified-patch, d-32, frame-test, gallery, wasm]

# Dependency graph
requires:
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "the frame harness and fixtures (plan 01); the gallery as the shared paint surface"
provides:
  - "ui/diff.rs: DiffKind (five kinds), DiffRow, parse, parse_with_remainder, compact, counts, show, show_parsed, show_patch"
  - "stateful hunk tracking: the --- / +++ body-line ambiguity, per-file counters, unnumbered markers and a binary early return"
  - "five painters repointed at ui::diff; components.rs holds no diff vocabulary"
  - "only_the_diff_module_parses_patches, a permanent source scan against a second parser"
  - "a gallery Diff group and diff_paints_from_one_module frame test at 6000 px"
affects: [02-05, 02-10, 03, 04, 05, 06, 07, 09]

# Actuals (#2632) — chars/4 over the realized diff (47,117 chars / 4).
actuals:
  tokens: 11779
  tasks: 3
  commits: 3
  plan_head_before: 1e05c00f81018514c4a79fa974690e26db0d7491
  plan_head_after: 7954836f2106f7f0a73abd534bcc8cf083a3612c

tech-stack:
  added: []
  patterns:
    - "One row model, four consumers: parse once into DiffRow, paint through show/show_parsed, count through counts"
    - "Hunk state is the remaining old/new counts, not a search for the next @@; a header parse failure drops the state rather than borrowing cursors"
    - "The truncation remainder comes from the parser, never from rows.len(), so compacting for display cannot invent a 'more lines' note"
    - "Unnumbered context rows carry markers (no-newline, compact placeholder); the kind is the prefix, so they paint a space"
    - "A source scan keeps an invariant honest after the one-off grep would have rotted"

key-files:
  created:
    - bins/client/src/ui/diff.rs
  modified:
    - bins/client/src/components.rs
    - bins/client/src/ui/mod.rs
    - bins/client/src/ui/tool_card.rs
    - bins/client/src/ui_context.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/ui_settings.rs
    - bins/client/src/ui/gallery.rs
    - docs/decisions.md

key-decisions:
  - "The binary marker test asserts one File row after the git header, because the action bullets make every header a File row; the plan's 'exactly one File row' shorthand would otherwise contradict the header rule"
  - "show stays on the D-32 surface with a targeted #[allow(dead_code)]: this plan's five call sites take show_patch, and the editor's row path (plan 05) is its consumer"
  - "The module cites docs/ui-design.md §3 and §4.8, not the plan's §5 — §5 is Brand assets and would be a false reference"

patterns-established:
  - "A parser test names its case in every assertion, so a table failure says which edge case broke"
  - "A gallery frame test raises its viewport rather than shrinking its assertion when a ScrollArea clips the group under test"

requirements-completed: [FOUND-08]

# Coverage metadata (#1602).
coverage:
  - id: D1
    description: "ui/diff.rs is the only place a unified patch is parsed, over a closed five-kind row model"
    requirement: FOUND-08
    verification:
      - kind: unit
        ref: "bins/client/src/ui/diff.rs#the_remainder_is_what_the_parser_dropped"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/diff.rs#a_hunk_body_line_that_looks_like_a_header_is_a_deletion"
        status: pass
    human_judgment: false
  - id: D2
    description: "Hunk state tracks the remaining counts: per-file counters, the no-newline marker and binary patches are handled"
    requirement: FOUND-08
    verification:
      - kind: unit
        ref: "bins/client/src/ui/diff.rs#hunk_counters_reset_at_each_file"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/diff.rs#a_no_newline_marker_is_unnumbered"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/diff.rs#a_binary_patch_emits_one_file_row"
        status: pass
    human_judgment: false
  - id: D3
    description: "The tool card, both context sites, the session diff tab and the settings preview paint through ui::diff; components.rs holds no diff vocabulary"
    requirement: FOUND-08
    verification:
      - kind: unit
        ref: "bins/client/src/ui/mod.rs#only_the_diff_module_parses_patches"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/tool_card.rs#counts_ignore_headers_and_context"
        status: pass
    human_judgment: false
  - id: D4
    description: "The gallery draws the sample patch, a multi-file patch in full and compact form, and the counts row"
    requirement: FOUND-08
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/gallery.rs#diff_paints_from_one_module"
        status: pass
    human_judgment: false
  - id: D5
    description: "docs/decisions.md records the one-diff-vocabulary choice and its five consequences"
    verification:
      - kind: other
        ref: "docs/decisions.md## 2026-11-17 — One diff vocabulary"
        status: pass
    human_judgment: true
    rationale: "Whether the recorded reasoning is the right reasoning is a judgement, not an assertion a test can make."

# Metrics
duration: 25 min
completed: 2026-11-17
status: complete
---

# Phase 2 Plan 4: One diff vocabulary Summary

**One five-kind diff row model in `ui/diff.rs` with stateful hunk tracking, five painters repointed at it, and a gallery frame test that paints every kind**

## Performance

- **Duration:** ~25 min
- **Started:** 2026-11-17T15:46:00Z (approximate)
- **Completed:** 2026-11-17T16:11:04Z
- **Tasks:** 3
- **Files modified:** 9 (1 created, 8 changed)

## Accomplishments

- `bins/client/src/ui/diff.rs` lands `DiffKind` (exactly five kinds, no `Note`), `DiffRow`, `parse`, `parse_with_remainder`, `compact`, `counts`, `show`, `show_parsed` and `show_patch`, with 11 table-driven tests.
- The parser fixes the four defects the research documented: a `-- foo` body line inside a hunk is a deletion, not a `--- ` header; counters restart at each file's own header and a malformed header drops them; `\ No newline at end of file` and the compact placeholder are unnumbered context rows; binary and extended git headers are file rows.
- `parse_with_remainder` reports the input lines the parser stopped before, so `show_patch` paints the truncation note from the parser rather than from the displayed rows — compaction cannot inflate it.
- The tool card, both `ui_context` diff sites, the session diff tab and the settings preview all call `ui::diff::show_patch`; `count_changes` reads `diff::counts` over the same rows.
- `components.rs` no longer holds `MAX_DIFF_LINES`, `DiffLine`, `DiffKind`, the parser, the compactor or the painter; `only_the_diff_module_parses_patches` fails on any reintroduction.
- The gallery paints `SAMPLE_PATCH` and a five-kind `MULTI_FILE_PATCH` in full and compact form, and `diff_paints_from_one_module` proves the markers and counts reach a real egui frame.

## Task Commits

Each task was committed atomically:

1. **Task 1: ui/diff.rs — the parser, the row model, the painter** — `4fdda8d` (feat)
2. **Task 2: Repoint the five call sites and remove the old vocabulary** — `5b9f7b0` (refactor)
3. **Task 3: The gallery paints a diff through the module** — `7954836` (feat)

**Plan metadata:** committed separately with this summary.

## Files Created/Modified

- `bins/client/src/ui/diff.rs` — the one parser, row model, compactor, counter and painter; 11 tests.
- `bins/client/src/ui/mod.rs` — `pub mod diff;` and `only_the_diff_module_parses_patches`.
- `bins/client/src/ui/tool_card.rs` — `ToolCardBody::Diff` paints through the module; `count_changes` reads its rows.
- `bins/client/src/ui_context.rs` — the live-diff panel and `sync_file_ui` paint through the module.
- `bins/client/src/ui_session.rs` — the `Part::FileDiff` block paints through the module.
- `bins/client/src/ui_settings.rs` — the preview diff paints through the module.
- `bins/client/src/ui/gallery.rs` — a Diff group, `MULTI_FILE_PATCH`, and the frame test.
- `bins/client/src/components.rs` — 299 lines of diff vocabulary deleted; the module doc now says diffs live in `ui/diff.rs`.
- `docs/decisions.md` — "2026-11-17 — One diff vocabulary".

## Decisions Made

- The binary-marker test asserts exactly one `File` row **after the git header**, not one `File` row in total. The action bullets make `diff --git` a `File` row, so the test's real subject is that the marker is one row and nothing after it is a hunk.
- `show` keeps D-32's signature but carries a targeted `#[allow(dead_code)]`: this plan's call sites use `show_patch`, and the row path is the editor's (plan 05). Removing the allowance is a one-line change when a caller lands.
- The module doc cites `docs/ui-design.md` §3 (ToolCard's diff body) and §4.8 (phone diff review) rather than the plan's §5, which is Brand assets.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Task 1's module had no caller, so `-D warnings` failed on dead code**
- **Found during:** Task 1 (after the first clippy run)
- **Issue:** `ui/diff.rs` is repointed in Task 2, so the whole exported surface was dead in the bin target; `clippy --all-targets -- -D warnings` failed with 18 dead-code errors.
- **Fix:** Added a temporary module-level `#![allow(dead_code)]` for the Task 1 commit (the same pattern `ui/test_harness.rs` uses while its consumers land), removed it in Task 2, and replaced it with a targeted allowance on `show` only.
- **Files modified:** `bins/client/src/ui/diff.rs`
- **Verification:** `mbx clippy -p smutje-client --all-targets -- -D warnings` passes after both commits.
- **Committed in:** `4fdda8d` (Task 1) / `5b9f7b0` (Task 2)

**2. [Rule 1 - Bug] The plan's frame-test helper was the wrong shape**
- **Found during:** Task 3 (first compile of the frame test)
- **Issue:** The plan writes `test_harness::render_with(…)`, but the shipped API is the associated function `Harness::render_with`.
- **Fix:** Called `crate::ui::test_harness::Harness::render_with(…)`.
- **Files modified:** `bins/client/src/ui/gallery.rs`
- **Verification:** `mbx test -p smutje-client diff_paints_from_one_module` passes.
- **Committed in:** `7954836` (Task 3)

**3. [Rule 1 - Doc] The plan's module-doc citation pointed at the wrong section**
- **Found during:** Task 1 (reading `docs/ui-design.md`)
- **Issue:** The plan says to name `docs/ui-design.md` §5, but §5 is Brand assets; the diff contract lives in §3 (ToolCard) and §4.8 (diff review).
- **Fix:** Cited §3 and §4.8 in the `//!` block.
- **Files modified:** `bins/client/src/ui/diff.rs`
- **Verification:** doc comment reads correctly against the design file.
- **Committed in:** `4fdda8d` (Task 1)

---

**Total deviations:** 3 auto-fixed (1 blocking, 2 bugs)
**Impact on plan:** All three were mechanical corrections; no scope changed. The parser, the five call sites and the gallery section are exactly what the plan specified.

## Issues Encountered

- `mbx deny check` could not run: `cargo-deny` is not installed in this worktree (`error: no such command: deny`). The plan adds no dependency — the parser is hand-written — so there is no new licence surface for the check to evaluate. The other four plan-level verifies pass.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- `ui/diff.rs` is ready for plan 05: the row model, `parse`, `counts` and the hunk boundaries are in place; plan 05 adds `hunk_ranges` and feeds the editor's preview from the same rows.
- The gallery's Diff group gives plan 10 a real surface to lay out at the design sizes, and plan 09 a labelled-diff surface to audit.
- No blockers. The only deferred item is the environment's missing `cargo-deny`, which no code in this plan depends on.

---
*Phase: 02-routing-layout-class-and-frame-test-harness*
*Completed: 2026-11-17*

## Self-Check: PASSED

- `bins/client/src/ui/diff.rs` exists.
- Commits `4fdda8d`, `5b9f7b0` and `7954836` are ancestors of HEAD.
- `mbx test -p smutje-client` passes (142 tests); `mbx test --workspace` passes (533 passed, 0 failed); the wasm32 client build passes.

