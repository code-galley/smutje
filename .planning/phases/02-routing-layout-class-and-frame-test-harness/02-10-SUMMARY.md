---
phase: 02-routing-layout-class-and-frame-test-harness
plan: "10"
subsystem: ui
tags: [egui, primitives, source-scan, gallery, frame-test, retirement]

# Dependency graph
requires:
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "plan 08's ui/primitives::chip, plan 09's widget-helper migration, and the cfg(test) ui::discipline::rs_files_under walk"
provides:
  - "ui/primitives::{dot, status_chip, emblem, brand_strip, clickable_row}: the last five helpers"
  - "components.rs deleted; no `mod components;` remains"
  - "no_components_module_references: a src/-rooted, allowlist-free scan that fails on the retired module path"
  - "the two-test phase-closing gallery gate (tall content sweep + design-size layout)"
affects: [phase-03, phase-04, phase-06, phase-08, phase-09]

actuals:
  tokens: 6625
  tasks: 3
  commits: 3

tech-stack:
  added: []
  patterns:
    - "Retirement by scan: delete the module, then fail a source walk rooted at src/ on its path, with the needle assembled by concat! and the walk refusing fewer than 20 files"
    - "Two-test gallery gate: one tall capture for content and labels, one at the design sizes for layout and no-panic"

key-files:
  created: []
  modified:
    - bins/client/src/ui/primitives.rs
    - bins/client/src/ui/mod.rs
    - bins/client/src/main.rs
    - bins/client/src/ui/gallery.rs
    - bins/client/src/ui_context.rs
    - bins/client/src/ui_editor.rs
    - bins/client/src/ui_login.rs
    - bins/client/src/ui_main.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/ui_settings.rs
    - bins/client/src/ui_terminal.rs
    - docs/decisions.md
    - .planning/phases/02-routing-layout-class-and-frame-test-harness/deferred-items.md
  deleted:
    - bins/client/src/components.rs

key-decisions:
  - "dot keeps a raw Color32 rather than a StatusTone: its call sites pass presence colours, colors.warning and colors.text_faint, and a tone would collapse that information"
  - "emblem's include_image! path carries four .. now, because ui/primitives.rs sits one directory deeper than components.rs did"
  - "The scan is rooted at src/, not src/ui/: eight of the ten migrated call sites lived outside ui/"
  - "The scan's allowlist is empty by construction; a walk over fewer than 20 files fails rather than passing vacuously"
  - "clickable_row's accessible role and label are Phase 9's (A11Y-03) because the gallery does not draw it"
  - "The phase-closing gallery gate is two tests because one capture size cannot serve both a below-fold content sweep and the real design sizes"

patterns-established:
  - "A retired module is deleted and fenced by a self-excluding source scan, never frozen with an empty body"
  - "A tall capture proves content and AccessKit labels; a design-size capture proves layout without below-fold signatures"

requirements-completed: [FOUND-11, FOUND-09]

coverage:
  - id: D1
    description: "The last five helpers (dot, status_chip, emblem, brand_strip, clickable_row) live in ui/primitives with their call sites migrated in the same change"
    requirement: FOUND-11
    verification:
      - kind: unit
        ref: "mbx test -p smutje-client (162 passed, 1 ignored)"
        status: pass
      - kind: integration
        ref: "mbx clippy -p smutje-client --all-targets -- -D warnings"
        status: pass
    human_judgment: false
  - id: D2
    description: "components.rs is deleted and any new reference to its path fails a source scan rooted at src/ with no allowlist"
    requirement: FOUND-11
    verification:
      - kind: unit
        ref: "bins/client/src/ui/mod.rs#no_components_module_references"
        status: pass
      - kind: other
        ref: "injected src/scan_probe.rs containing the retired path failed the scan and named scan_probe.rs:2 (probe removed)"
        status: pass
    human_judgment: false
  - id: D3
    description: "The gallery still draws every §3 group in both themes after the module is gone, and every visible interactive node in that capture is labelled"
    requirement: FOUND-09
    verification:
      - kind: unit
        ref: "bins/client/src/ui/gallery.rs#the_gallery_draws_every_component_in_both_themes"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/gallery.rs#the_gallery_lays_out_at_the_design_sizes"
        status: pass
    human_judgment: false
  - id: D4
    description: "The phase gate is green: clippy -D warnings, the workspace suite, both wasm32 builds and mbx deny check"
    verification:
      - kind: integration
        ref: "mbx clippy --workspace --all-targets -- -D warnings"
        status: pass
      - kind: integration
        ref: "mbx test --workspace (all suites ok)"
        status: pass
      - kind: integration
        ref: "mbx build -p smutje-client --target wasm32-unknown-unknown (1 warning: the pre-existing Api::patch_json dead code)"
        status: pass
      - kind: integration
        ref: "mbx build -p smutje-protocol --target wasm32-unknown-unknown"
        status: pass
      - kind: other
        ref: "mbx deny check — could not run: cargo-deny is not installed in this environment"
        status: unknown
    human_judgment: true
    rationale: "The licence gate (mbx deny check) could not run because cargo-deny is not installed; plans 08 and 09 recorded the same gap. Every other gate command passed and this plan adds no dependency, but 'deny passed' is not something an executor can claim here."
  - id: D5
    description: "The end-of-phase manual items from 02-VALIDATION.md: a 900→860→800→760→700→690 px resize walk with a session open, and the gallery reviewed in both themes against docs/ui-design.md §3"
    verification: []
    human_judgment: true
    rationale: "Neither item is assertable by a frame test: 'nothing is clipped between breakpoints' and 'the gallery reads correctly against §3' are visual judgments, which 02-VALIDATION.md assigns to the end-of-phase pass."

duration: 4min
completed: 2026-11-17
status: complete
commits: 3
plan_head_before: e5fc1cdd1955af065b35eab281d6666a45b68ae2
plan_head_after: 0ebba0bd4a293dfd79161fdfb98798163b33b3e6
---

# Phase 2 Plan 10: One component vocabulary Summary

**`components.rs` is gone: its last five helpers live in `ui/primitives.rs` behind a src/-rooted, allowlist-free scan, and a two-test gallery gate proves the widget set still paints in both themes.**

## Performance

- **Duration:** 4 min (first edit to final task commit)
- **Started:** 2026-11-17T16:59:21Z
- **Completed:** 2026-11-17T17:03:22Z
- **Tasks:** 3
- **Files modified:** 14 (13 under `bins/` and `docs/`, plus `deferred-items.md`)

## Accomplishments

- `dot`, `status_chip`, `emblem`, `brand_strip` and `clickable_row` moved into `ui/primitives.rs` with every call site repointed in the same change; `emblem`'s `include_image!` path gained the fourth `..` its new depth needs.
- `bins/client/src/components.rs` and its `mod components;` declaration are deleted; the residue nothing needed (`ui_executor.rs`, `app.rs`) was confirmed clean rather than edited.
- `no_components_module_references` walks `src/`, refuses a result over fewer than 20 files, asserts its own source carries no assembled needle, and has no allowlist. An injected reference was caught and named at file:line before the probe was removed.
- The gallery gate is two tests: a 6000 px capture sweeps all ten group titles in both themes (201 distinct texts measured) and checks the same tree's controls are labelled; a second lays the gallery out at 1440×900 and 390×844 in both themes, asserting only the above-fold heading.

## Task Commits

Each task was committed atomically:

1. **Task 1: The last five helpers move to primitives** - `7cea4ae` (feat)
2. **Task 2: Delete the module and add the scan** - `021145a` (feat)
3. **Task 3: The phase gate and the recorded decisions** - `0ebba0b` (feat)

`021145a` carries the intentional deletion of `bins/client/src/components.rs` (98 lines); no other tracked file was removed.

## Files Created/Modified

- `bins/client/src/ui/primitives.rs` - gained `dot`, `status_chip`, `emblem`, `brand_strip`, `clickable_row`, plus the `smutje_protocol::SessionStatus` and `ui::text::session_status_style` imports they need
- `bins/client/src/components.rs` - **deleted** (last task-1 commit emptied it to its module doc; task 2 removed the file)
- `bins/client/src/main.rs` - `mod components;` removed
- `bins/client/src/ui/mod.rs` - `retired_module_needle()` and `no_components_module_references` added to the `cfg(test) mod discipline`
- `bins/client/src/ui/gallery.rs` - `the_gallery_draws_every_component_in_both_themes` and `the_gallery_lays_out_at_the_design_sizes`
- `bins/client/src/ui_context.rs` - `clickable_row` repointed; `components` dropped from the import block
- `bins/client/src/ui_editor.rs` - `emblem` repointed
- `bins/client/src/ui_login.rs` - `emblem` and two `dot` calls repointed
- `bins/client/src/ui_main.rs` - three `emblem` calls and `status_chip` repointed
- `bins/client/src/ui_session.rs` - `status_chip`, `dot`, `emblem` repointed
- `bins/client/src/ui_settings.rs` - three `dot` calls and `brand_strip` repointed
- `bins/client/src/ui_terminal.rs` - `dot` repointed
- `docs/decisions.md` - `## 2026-11-17 — One component vocabulary`
- `.planning/.../deferred-items.md` - the `mbx deny check` environment gap, as plans 08 and 09 recorded it

## Decisions Made

- `dot` keeps a raw `Color32`. Its six call sites pass `theme::presence` colours, `colors.warning` and `colors.text_faint`; a `StatusTone` mapping would collapse them.
- `emblem`'s asset path is `"../../../../assets/branding/smutje-emblem.png"` — four segments because it sits one directory deeper than `components.rs` did. A wrong depth is a compile error, so the build is the proof.
- The scan roots at `src/` because eight of the ten migrated call sites lived outside `ui/`. Empty allowlist by construction.
- `clickable_row`'s role and label are Phase 9's (A11Y-03): it is the one helper the gallery does not draw, so the label assertion cannot cover it and a guessed label parameter would be worse than a recorded deferral.
- The gallery gate is two tests because one size cannot serve both jobs: a clipped `Label` paints nothing, so the design-size capture cannot assert below-fold strings and the tall capture cannot judge proportions.

## Deviations from Plan

None - plan executed exactly as written.

Two items in the plan's file list needed no edit and were verified rather than changed: `ui_executor.rs` carried no reference to the retired module, and `app.rs` was confirmed clean (its `fatal_ui` calls were repointed in plan 09). Neither is a deviation, but leaving them unedited is why the file count is 14 rather than 15.

## Issues Encountered

- **`mbx deny check` cannot run.** `cargo-deny` is not installed (`mbx` answers "a command with a similar name exists: `bench`"), the same environment limitation plans 01–04, 08 and 09 recorded. This plan adds no dependency — it moves functions between two existing modules and deletes one — so the AGPL surface is unchanged. Logged in `deferred-items.md`; the other five gate commands pass.
- **The wasm build's single warning is the known one.** `mbx build -p smutje-client --target wasm32-unknown-unknown` reports exactly one `dead_code` warning, `Api::patch_json` at `api.rs:702`, which predates this plan and is out of scope. No second warning joined it.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- The phase's code is complete: `components.rs` is gone, the scan fences it, and the gallery gate is green.
- Outstanding for `/gsd-verify-work`: the two human-judgment deliverables above — the 900→690 px resize walk and the both-theme gallery review against `docs/ui-design.md` §3 — plus the environment gap on `mbx deny check`.
- Phase 3+ screens can import from `ui::primitives` and `ui::text` with no second vocabulary available to reach back into.

## Self-Check: PASSED

- Key files exist: `ui/primitives.rs`, `ui/mod.rs`, `ui/gallery.rs`, `main.rs`, `docs/decisions.md`, this SUMMARY.
- `bins/client/src/components.rs` is absent from the working tree (deleted in `021145a`).
- Commits `7cea4ae`, `021145a` and `0ebba0b` are all ancestors of HEAD.
- `grep -rn "components::" bins/client/src` returns no matches.
- The three new tests are present: two in `ui/gallery.rs`, one in `ui/mod.rs`.
