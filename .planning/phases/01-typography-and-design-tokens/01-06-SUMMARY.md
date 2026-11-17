---
phase: 01-typography-and-design-tokens
plan: 06
subsystem: ui
tags: [egui, theme, spacing, design-tokens, source-scan, gallery]

# Dependency graph
requires:
  - phase: 01-typography-and-design-tokens
    plan: 03
    provides: theme::Colors / accent swatches and the gallery palette group the spacing group sits beside
  - phase: 01-typography-and-design-tokens
    plan: 05
    provides: ui::discipline with rs_files_under and the concat!-fragmented needle rule the two new scans reuse
provides:
  - "theme::space::{P2,P4,P6,P8,P10,P12,P14,P16,P20,P24,P32,P40,P48} — the complete §2.3 scale, named by value"
  - "the six semantic names XXS/XS/SM/MD/LG/XL are deleted crate-wide"
  - "radius::LARGE (16), radius::SHEET (20), size::PHONE_BUTTON (48.0) — the §2.3 table is closed"
  - "ui/gallery.rs spacing group: thirteen true-width rows plus large-radius, sheet and phone-button samples"
  - "theme::tests::the_spacing_scale_is_the_design_table, ui::discipline::every_spacing_rung_is_used, ui::discipline::no_legacy_space_names"
affects: [02 (layout classes consume numeric rungs), 03…09 (every screen reads P-numbered space), 01-07/01-08 of this phase]

# Actuals (#2632) — same scale as the plan's estimate: chars/4 over the realized diff.
actuals:
  tokens: 26225
  tasks: 2
  commits: 2

tech-stack:
  added: []
  patterns:
    - "spacing is named by value: a call site reads the same number §2.3 prints, so a wrong rung is visible at review time"
    - "a rename of a public scale is one commit with the old names deleted, so the compiler enumerates every call site and no tree ever carries two naming schemes"
    - "rung scans require a non-digit byte after the number, because P2 is a prefix of P20/P24 and P4 of P40/P48"
    - "a closed design table proves itself in the gallery: every constant is drawn once instead of carrying a dead_code allow"

key-files:
  created:
    - .planning/phases/01-typography-and-design-tokens/deferred-items.md
  modified:
    - bins/client/src/theme.rs
    - bins/client/src/ui/gallery.rs
    - bins/client/src/ui/mod.rs
    - bins/client/src/app.rs
    - bins/client/src/components.rs
    - bins/client/src/ui_main.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/ui_settings.rs
    - bins/client/src/ui_login.rs
    - bins/client/src/ui_context.rs
    - bins/client/src/ui_editor.rs
    - bins/client/src/ui_terminal.rs
    - bins/client/src/ui_executor.rs
    - bins/client/src/ui/{composer,executor_option,jj_log_item,message,mode_toggle,permission_prompt,primitives,progress_steps,shell_block,sidebar,status_bar,tabs,task_card,thinking_block,todo_list,tool_card,tool_line,top_bar}.rs

key-decisions:
  - "the mapping is by value only: XXS->P2, XS->P4, SM->P8, MD->P12, LG->P16, XL->P24; XL is 24, never 20 — P20 was the plausible-but-wrong answer this plan exists to rule out"
  - "Task 1 carried a temporary module-level allow(dead_code) for the seven rungs no call site needed yet, removed in Task 2 once the gallery row drew each one; without it the intermediate commit cannot pass the plan's own clippy -D warnings gate"
  - "the spacing rows live in the gallery beside the palette group, not in a screen: D-19 keeps screens on identifier-only changes until their own phase rebuilds them"
  - "both new scans assemble every needle from concat! fragments and assert ui/mod.rs reports zero whole needles; without that gate no_legacy_space_names fails on its own source and every_spacing_rung_is_used passes vacuously"
  - "the digit-boundary rule is implemented once in names_rung and proved by deleting every P2 use (red on P2 while P20/P24 remain) and every P4 use (red on P4 while P40/P48 remain)"

patterns-established:
  - "closed-token tables (spacing, radii, sizes) are exact-array tests, not ranges: adjacency is checked by value, so a 2 px rung next to a 4 px rung cannot be 'close enough'"
  - "a constant added for a later phase is drawn once in the gallery rather than admitted with #[allow(dead_code)]"

requirements-completed: [FOUND-06]

coverage:
  - id: D1
    description: "theme::space carries all thirteen §2.3 rungs under numeric names, and the six semantic names are gone from the crate"
    requirement: FOUND-06
    verification:
      - kind: unit
        ref: "bins/client/src/ui/mod.rs#no_legacy_space_names"
        status: pass
      - kind: unit
        ref: "bins/client/src/theme.rs#the_spacing_scale_is_the_design_table"
        status: pass
    human_judgment: false
  - id: D2
    description: "Every migrated call site keeps its old value: 286 occurrences across 30 files, per-name counts identical before and after (XXS 24->P2 24, XS 76->P4 76, SM 99->P8 99, MD 62->P12 62, LG 11->P16 11, XL 14->P24 14), and no numeric literal changed"
    requirement: FOUND-06
    verification:
      - kind: automated_ui
        ref: "git diff HEAD -U0 -- bins/client/src (identifier-only diff on the 29 non-theme files) + rg occurrence counts"
        status: pass
      - kind: integration
        ref: "mbx test -p smutje-client (106 passed; gallery lays out at 1280x900 both themes and 390x844 dark)"
        status: pass
    human_judgment: false
  - id: D3
    description: "The §2.3 table is closed in code: radius::LARGE 16, radius::SHEET 20, size::PHONE_BUTTON 48.0 exist and each is drawn once in the gallery"
    requirement: FOUND-06
    verification:
      - kind: unit
        ref: "bins/client/src/theme.rs#the_spacing_scale_is_the_design_table"
        status: pass
      - kind: integration
        ref: "mbx clippy --workspace --all-targets -- -D warnings (no dead_code allow added)"
        status: pass
    human_judgment: false
  - id: D4
    description: "The gallery's spacing row draws thirteen bars of visible ascending width with a label per rung, and every rung has a real call site"
    requirement: FOUND-06
    verification:
      - kind: unit
        ref: "bins/client/src/ui/mod.rs#every_spacing_rung_is_used"
        status: pass
      - kind: automated_ui
        ref: "ui/gallery.rs#the_gallery_lays_out_in_both_themes + #the_gallery_lays_out_at_phone_width"
        status: pass
    human_judgment: true
    rationale: "The layout tests prove the group renders without panicking; whether the widths read as an ascending scale and the three samples are legible is a visual judgement the verifier must make in both themes at 1280 and 390."

duration: 5min
completed: 2026-11-17
status: complete
plan_head_before: d1fa495dd490efce39a61d4126f103abe86b878d
plan_head_after: 56a1fffbaf9b863409b7ee1fac88e372220484be
---

# Phase 1 Plan 6: One numeric spacing scale, and the §2.3 table closed

**`theme::space` is now thirteen value-named rungs (P2…P48) with the six semantic names deleted and all 286 call sites migrated by value, and the gallery draws every rung at true width beside the new `radius::LARGE` (16), `radius::SHEET` (20) and `size::PHONE_BUTTON` (48), guarded by three new tests.**

## Performance

- **Duration:** 5 min
- **Started:** 2026-11-17T09:04:37Z
- **Completed:** 2026-11-17T09:09:34Z
- **Tasks:** 2
- **Files modified:** 31 (30 rename files + `ui/mod.rs`)

## Accomplishments

- `theme::space` rewritten as the full §2.3 scale — `P2, P4, P6, P8, P10, P12, P14, P16, P20, P24, P32, P40, P48`, ascending, one `///` line of §2.3 use per rung — and `XXS/XS/SM/MD/LG/XL` deleted in the same commit.
- 286 `space::` occurrences across 30 files migrated by value in one pass. Per-name counts are identical after the rename (24/76/99/62/11/14 → 24/76/99/62/11/14) and `git diff -U0` on the 29 non-theme files shows identifier substitutions only — no numeric literal moved.
- `radius::LARGE` (16), `radius::SHEET` (20) and `size::PHONE_BUTTON` (48.0) complete §2.3; the gallery draws a large-radius card, a top-rounded bottom sheet and an accent-filled "Allow once" phone button, so the closed table needs no `#[allow(dead_code)]`.
- The gallery gains a `Spacing` group after `Palette`: thirteen rows, each `P-name · value pt` beside a filled `accent_tint` bar of exactly `width = rung` with a 1 px `border` stroke, then the three samples.
- Three tests fence the result: `the_spacing_scale_is_the_design_table` (exact 13-value array, ascending, plus the three constants), `every_spacing_rung_is_used` (digit-boundary scan of `src/ui`), `no_legacy_space_names` (the six retired names under `src/`).

## Task Commits

Each task was committed atomically:

1. **Task 1: One atomic rename, enumerated by the compiler** — `090a5b3` (refactor)
2. **Task 2: Close the §2.3 table and make the scale visible** — `56a1fff` (feat)

**Plan metadata:** the SUMMARY commit that follows this file.

## Files Created/Modified

- `bins/client/src/theme.rs` — the thirteen-rung `space` module, `radius::LARGE`, `radius::SHEET`, `size::PHONE_BUTTON`, `apply()` migrated, `the_spacing_scale_is_the_design_table`
- `bins/client/src/ui/gallery.rs` — `spacing()` group (13 bars), `large_radius_sample`, `sheet_radius_sample`, `phone_button_sample`
- `bins/client/src/ui/mod.rs` — `rung_needles`, `names_rung`, `legacy_space_needles`, `every_spacing_rung_is_used`, `no_legacy_space_names`
- 28 further `bins/client/src` files (`app.rs`, `components.rs`, the six `ui_*.rs` screens, `ui_executor.rs`, and every `ui/` widget) — identifier-only rename, no layout numbers touched
- `.planning/phases/01-typography-and-design-tokens/deferred-items.md` — the pre-existing wasm-only dead-code warning, recorded out of scope

## Decisions Made

- **Value, never shape.** `XL` is 24 and became `P24`; `P20` was the plausible-but-wrong neighbour, which is why the mapping is asserted per name and the rename is one commit.
- **The intermediate commit carries one temporary allow.** Task 1 adds ten rungs with no call sites yet, so `mbx clippy --workspace --all-targets -- -D warnings` — Task 1's own gate — would fail on seven `dead_code` warnings. `space` therefore carried a module-level `#[allow(dead_code, reason = …)]` in `090a5b3`, removed in `56a1fff` once the gallery row drew each rung. The plan's acceptance criterion ("no `#[allow(dead_code)]` added") holds for the finished tree.
- **Screens stay identifier-only.** D-19 is honoured: `ui_main.rs`, `ui_session.rs`, `ui_settings.rs`, `ui_login.rs`, `ui_context.rs`, `ui_editor.rs` and `components.rs` changed no numeric literal; `git diff -U0` confirms it. Their layout belongs to their own phases.
- **Scans cannot match themselves.** Both new scans build every needle with `concat!` and assert `ui/mod.rs` reports zero whole needles, per the 01-05 precedent; `every_spacing_rung_is_used` then proves usage from files other than the scan.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The intermediate rename commit cannot pass `clippy -D warnings` without a temporary allow**
- **Found during:** Task 1 (one atomic rename)
- **Issue:** Task 1 adds thirteen rungs but only six have call sites; the seven unused `pub const`s are `dead_code` warnings, and Task 1's verify block runs `mbx clippy --workspace --all-targets -- -D warnings`. Task 2's gallery rows are what give those rungs users, so the plan's own task split leaves Task 1 unlintable.
- **Fix:** `pub mod space` carried `#[allow(dead_code, reason = "the gallery spacing row draws every rung next task")]` in `090a5b3`; Task 2 removed it, and the final tree has no new allow.
- **Files modified:** `bins/client/src/theme.rs`
- **Verification:** `mbx clippy --workspace --all-targets -- -D warnings` clean at both commits; `grep -n "allow(dead_code" theme.rs` shows only the pre-existing attribute on `AccentSwatch::description`, `Text`, `TypeScale` and `Weight` items.
- **Committed in:** `090a5b3` (added) and `56a1fff` (removed)

**2. [Rule 3 - Blocking] The scan needles appeared whole in their own doc comments and panic messages**
- **Found during:** Task 2 (three tests)
- **Issue:** The first draft of the two scans wrote `space::P2`/`space::SM` inside their own doc comments and failure messages, so the self-match gate failed (`P2` counted 4 times, `SM` once) and no compliant tree could pass.
- **Fix:** Prose now names rungs without the `space::` prefix (`P2` of `P20`, "the old `SM` name"), and the assertion message says "by its point value (P2 … P48)". The needles themselves remain `concat!` fragments.
- **Files modified:** `bins/client/src/ui/mod.rs`
- **Verification:** Both tests green; `grep -n "space::P[0-9]\|space::(XXS|…|XL)" ui/mod.rs` returns nothing.
- **Committed in:** `56a1fff`

---

**Total deviations:** 2 auto-fixed (2 blocking)
**Impact on plan:** Both are consequences of the plan's own gates rather than scope changes; no production behaviour, value or file set moved. The rename is value-preserving and the acceptance criteria all hold on the finished tree.

## Issues Encountered

- **The plan's baseline is three occurrences stale.** It cites 283 `space::` occurrences at `aae0da5`; by this worktree's HEAD `d1fa495` waves 01-03/01-04 had added four and removed one, so the value-preserving count here is **286 occurrences on 267 lines** (`SM` 99, `XS` 76, `MD` 62, `XXS` 24, `XL` 14, `LG` 11) and 286 after the rename. Task 1's commit shows 268 lines and 287 textual matches: the extra line and match are the module docs' `` `space::P12` `` example, not a call site.
- **Digit-boundary proof performed and reverted.** Temporarily rewriting every `space::P2` use as `space::P8` turned `every_spacing_rung_is_used` red naming `P2` while `P20`/`P24` remained in the tree; the same for `P4` → `P8` with `P40`/`P48` remaining; and `P8 = 20` turned `the_spacing_scale_is_the_design_table` red. All three were reverted (tree verified identical to the pre-experiment copy).
- **`cp -a` preserves mtimes.** Restoring the source tree after those experiments left files older than the cached test binary, so one `mbx test` run executed a stale binary and reported the reverted failure. Touching the `.rs` files forced the rebuild and the suite went green (106 tests). Worth knowing for any later in-worktree experiment.
- Pre-existing, out of scope: `bins/client/src/api.rs::patch_json` is dead code in the wasm32 build because both callers are `#[cfg(not(target_arch = "wasm32"))]`. Recorded in `deferred-items.md`.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Phase 2's three layout classes can now read `space::P12` and see the same number `docs/ui-design.md` prints; no screen needs to invent a gap.
- The §2.3 table is closed, so Phases 3–9 have no reason to reopen `theme.rs` for a spacing, radius or phone-button constant.
- `no_legacy_space_names` and `every_spacing_rung_is_used` make both naming schemes impossible to reintroduce and any rung impossible to leave unused.
- Remaining plans in this phase: `01-07`, `01-08`.

---

*Phase: 01-typography-and-design-tokens*
*Completed: 2026-11-17*

## Self-Check: PASSED

- Created/modified files verified on disk: `theme.rs`, `ui/gallery.rs`, `ui/mod.rs`, `deferred-items.md`, this SUMMARY.
- Task commits verified as ancestors of `HEAD`: `090a5b3` (rename), `56a1fff` (table closed + scans).
- `rg -n "space::(XXS|XS|SM|MD|LG|XL)\b" bins/client/src` → no matches.
- `git grep -o "space::" 090a5b3` → 287 textual matches = 286 call-site occurrences + the module doc example; per-rung counts match the six old names 1:1.
- `mbx fmt --all` no-op; `mbx clippy --workspace --all-targets -- -D warnings` clean; `mbx test -p smutje-client` 106 passed; wasm32 build succeeds (only the pre-existing `api.rs` warning).
