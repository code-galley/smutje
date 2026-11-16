---
phase: 01-typography-and-design-tokens
plan: 02
subsystem: ui
tags: [egui, typography, weights, roles, source-scan, discipline]

# Dependency graph
requires:
  - phase: 01-typography-and-design-tokens
    plan: 01
    provides: Weight, Role, TypeScale, Text, type_scale, the four bundled NL faces
provides:
  - "the ui/ widget set migrated from RichText::strong() to Weight + Role (16 -> 0 call sites)"
  - "primitives::section_label as the single §2.2 label shape (11 px, uppercase, 1 px tracking, medium, muted)"
  - "top_bar::wordmark through Role::Wordmark + Weight::Bold"
  - "thinking_block reasoning through TypeScale::italic (real italic face)"
  - "ui::discipline with rs_files_under + no_strong_in_ui, reused by plans 01-05 and 01-06"
affects: [01-05 (colour scan reuses rs_files_under), 01-06 (spacing scan reuses rs_files_under), 03…09 (every screen inherits weighted components)]

# Actuals (#2632) — same scale as the plan's estimate: chars/4 over the realized diff.
actuals:
  tokens: 5961
  tasks: 2
  commits: 2

tech-stack:
  added: []
  patterns:
    - "one theme::type_scale(ui.ctx()) per show/helper; call sites name (Weight, Role), never a size"
    - "emphasis is a real face, never RichText::strong() (which only brightens the ink)"
    - "source scans build the needle from concat! fragments so a scan inside ui/ cannot count itself"
    - "rs_files_under is pub(crate) in the cfg(test) discipline module so later scans extend it, not copy it"

key-files:
  created: []
  modified:
    - bins/client/src/ui/primitives.rs
    - bins/client/src/ui/top_bar.rs
    - bins/client/src/ui/thinking_block.rs
    - bins/client/src/ui/task_card.rs
    - bins/client/src/ui/mode_toggle.rs
    - bins/client/src/ui/composer.rs
    - bins/client/src/ui/message.rs
    - bins/client/src/ui/shell_block.rs
    - bins/client/src/ui/permission_prompt.rs
    - bins/client/src/ui/tool_line.rs
    - bins/client/src/ui/executor_option.rs
    - bins/client/src/ui/mod.rs

key-decisions:
  - "section_label is the only place the label shape is defined: Role::Label + Weight::Medium + text_muted, with text.to_uppercase() at the call site"
  - "diff_counts has no role in the plan; it uses Role::Meta (counts are metadata, not letter-spaced labels): +N Medium, −N Bold (the removal count gets the heavier mark)"
  - "shell_block's ok/failed word and permission_prompt's Allow-once label were the actual second strong() sites; the plan named their non-strong siblings, so both got real weights (Bold/Code and Bold/Label) to clear the directory"
  - "every colour and every space:: value is untouched — D-13/D-14 and the spacing rename belong to plans 01-05/01-06"
  - "no_strong_in_ui builds its needle with concat!(\".str\", \"ong()\") because ui/mod.rs is inside the tree it walks"

metrics:
  duration: 4min
  completed: 2026-11-16
status: complete
plan_head_before: 06f5eed36a8d62e0b8a21253ee1436588e06cb01
plan_head_after: 18d13086a1685dba66d54be12cd8fb99e71f3798
---

# Phase 1 Plan 2: Move the widget set onto the weight ramp and forbid the colour-only weight

**All 16 `RichText::strong()` sites under `bins/client/src/ui` now express emphasis as a real `Weight` at a `Role`, the section label and wordmark are the design's shapes, the thinking block uses the bundled italic face, and a source scan fails if a seventeenth `strong()` returns.**

## Performance

- **Duration:** 4 min
- **Started:** 2026-11-16T21:19:53Z
- **Completed:** 2026-11-16T21:24:18Z
- **Tasks:** 2 (2 commits)
- **Files modified:** 12

## Call-site count before and after

Measured with `grep -c '\.strong()'` per file, before (`06f5eed`) and after (`18d1308`):

| File | Before | After |
|---|---:|---:|
| `ui/primitives.rs` | 4 | 0 |
| `ui/shell_block.rs` | 2 | 0 |
| `ui/composer.rs` | 2 | 0 |
| `ui/permission_prompt.rs` | 2 | 0 |
| `ui/top_bar.rs` | 1 | 0 |
| `ui/task_card.rs` | 1 | 0 |
| `ui/mode_toggle.rs` | 1 | 0 |
| `ui/message.rs` | 1 | 0 |
| `ui/tool_line.rs` | 1 | 0 |
| `ui/executor_option.rs` | 1 | 0 |
| `ui/thinking_block.rs` | 0 | 0 |
| **Total** | **16** | **0** |

`rg "\.strong\(\)" bins/client/src/ui -g '*.rs'` now returns nothing.

## Weight chosen for each element

| File | Element | Weight | Role | Colour (unchanged) |
|---|---|---|---|---|
| `primitives.rs` | `section_label` | `Medium` | `Label` | `text_muted` |
| `primitives.rs` | `chip` | `Medium` | `Label` | caller's `fg` |
| `primitives.rs` | `diff_counts` `+N` | `Medium` | `Meta` | `success` |
| `primitives.rs` | `diff_counts` `−N` | `Bold` | `Meta` | `danger` |
| `top_bar.rs` | wordmark `smutje` | `Bold` | `Wordmark` | `text` |
| `thinking_block.rs` | collapsed summary | `Regular` | `Meta` | `text_faint` |
| `thinking_block.rs` | reasoning body | `italic(Regular)` | `Body` | `text_faint` |
| `task_card.rs` | `Task` | `Bold` | `Meta` | `TASK_MARKER` (01-05 owns the colour) |
| `mode_toggle.rs` | segment label | `Medium` | `Label` | `accent` / `text_muted` |
| `composer.rs` | `>` prompt | `Bold` | `Body` | `accent` |
| `composer.rs` | `Send` label | `Medium` | `Label` | `accent_on` |
| `message.rs` | agent author (mode) | `Medium` | `Meta` | `accent` |
| `shell_block.rs` | `$` prompt | `Bold` | `Code` | `accent` |
| `shell_block.rs` | command | `Medium` | `Code` | `text` |
| `shell_block.rs` | `ok` / `failed` | `Bold` | `Code` | `success` / `danger` |
| `permission_prompt.rs` | title | `Bold` | `Body` | `text` |
| `permission_prompt.rs` | status/meta line | `Medium` | `Meta` | `accent_tint_text` |
| `permission_prompt.rs` | `Allow once` label | `Bold` | `Label` | `accent_on` |
| `tool_line.rs` | verb | `Medium` | `Code` | `info` |
| `executor_option.rs` | row name | `Medium` | `Body` | `ink` |

## Accomplishments

- `primitives::section_label` is the single definition of the label shape: `Role::Label` + `Weight::Medium`, uppercased, `text_muted`, with the trailing `space::XXS` rung kept. The new `section_labels_carry_one_pixel_of_letter_spacing` test asserts `TypeScale::new(13.0).text(Weight::Medium, Role::Label).letter_spacing() == 1.0` and that `Text::rich` carries it, so the shape is asserted rather than eyeballed.
- The wordmark is `Role::Wordmark` + `Weight::Bold`; the only literal size in `ui/` (`.size(16.0)`) and the `.monospace()` shorthand are gone. The 8×16 accent cursor keeps its literal because it is a 2:1 shape, not text.
- `ThinkingBlock` reaches the bundled italic face through `TypeScale::italic(Role::Body)`; `.italics()` (a tessellator shear) is gone, and `text_faint` is kept per D-10.
- Eight more components read the scale once (`let scale = theme::type_scale(ui.ctx());`) and never take a `&TypeScale` parameter — they still take `(&mut Ui, &Colors)` and read no application state.
- `ui/mod.rs` gained `#[cfg(test)] mod discipline`: `pub(crate) fn rs_files_under` (recursive, sorted, `.rs`-only) and `no_strong_in_ui`, which reports the offending `file:line: text`. The needle is `concat!(".str", "ong()")`, and the test asserts `ui/mod.rs` itself contains zero occurrences, so the scan cannot count itself.
- Verified the guard bites: a temporary `ui/zz_temp_probe.rs` containing one `strong()` call made `no_strong_in_ui` fail and name `zz_temp_probe.rs:2`; removing the file returned the test to green.

## Task Commits

Each task was committed atomically:

1. **Task 1: The shared vocabulary carries the design's two signature shapes** — `511e94d` (feat)
2. **Task 2: Migrate the remaining components and forbid the colour-only weight** — `18d1308` (feat)

**Plan metadata:** the docs commit that adds this SUMMARY.

## Verification

- `mbx test -p smutje-client ui::primitives` — 4 passed (incl. the new label test).
- `mbx test -p smutje-client section_labels_carry_one_pixel_of_letter_spacing` — 1 passed.
- `mbx test -p smutje-client no_strong_in_ui` — 1 passed; fails as required when one `strong()` is re-added.
- `mbx test -p smutje-client ui::` — 37 passed.
- `mbx test --workspace` — every suite 0 failed.
- `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings` — clean.
- `mbx build -p smutje-client --target wasm32-unknown-unknown` and `mbx build -p smutje-protocol --target wasm32-unknown-unknown` — both build.

## Decisions Made

- **`diff_counts` role.** The plan named the weights (Medium for `+N`, Bold for `−N`) but no role. `Role::Meta` is used: counts are metadata, and it avoids adding the `Role::Label` letter-spacing to number pairs.
- **`chip` role.** The plan says `Role::Label`; that is followed, which also gives chips the 1 px label tracking. Chip size is unchanged (11 px, as `.small()` resolved to).
- **The two extra strong sites.** The plan listed `shell_block`'s "command" and `permission_prompt`'s "meta line" as the second element of each, but those were not `strong()` calls. The actual second `strong()` sites were the `ok`/`failed` word and the `Allow once` button label; both were migrated so the directory reaches zero (see deviation 1).
- **Scan reuse.** `rs_files_under` is `pub(crate)` inside the `cfg(test)` module so plans 01-05 (colour scan) and 01-06 (legacy-name scan) add tests, not a copy of the walk.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Two named elements were not the actual `strong()` sites**
- **Found during:** Task 2
- **Issue:** The plan described `shell_block`'s second site as the command and `permission_prompt`'s second as the meta line, but neither carried `.strong()`. The real second sites were `shell_block`'s `ok`/`failed` word and `permission_prompt`'s `Allow once` button label. Leaving them would keep two `strong()` calls and fail the plan's own acceptance criterion.
- **Fix:** Migrated both to real weights — `ok`/`failed` → `Weight::Bold` at `Role::Code`, `Allow once` → `Weight::Bold` at `Role::Label` — while also applying the plan's named migrations (command → `Medium`/`Code`, meta line → `Medium`/`Meta`). Colours unchanged.
- **Files modified:** `bins/client/src/ui/shell_block.rs`, `bins/client/src/ui/permission_prompt.rs`
- **Verification:** `rg "\.strong\(\)" bins/client/src/ui` returns nothing; `no_strong_in_ui` passes.
- **Committed in:** `18d1308`

## Issues Encountered

- **Pre-existing wasm warning, out of scope.** `mbx build -p smutje-client --target wasm32-unknown-unknown` emits `method patch_json is never used` at `bins/client/src/api.rs:702`. That file is untouched by this plan; per the scope boundary it is left alone (the build still finishes).

## Known Stubs

None. No placeholder text, no `todo!()`, no unwired data source.

## Threat Surface Scan

No new surface. The only new trust boundary is the source scan the plan already declared (T-01-03): it roots at `env!("CARGO_MANIFEST_DIR")/src/ui`, skips non-`.rs`, and fails with the offending file and line; it never executes what it reads. No package was installed — the walk is hand-written `std::fs`, so T-01-SC holds (`Cargo.toml`/`Cargo.lock` unchanged).

## User Setup Required

None.

## Next Phase Readiness

- Plans 01-05 and 01-06 can add tests to `ui::discipline` and call `rs_files_under` directly, using the same fragment-needle trick.
- The widget set is now ready for Phases 3–9: every shared component expresses emphasis as a weight, and the label/wordmark/italic shapes come from the role table.
- Manual acceptance for the phase still stands: open the gallery on the desktop client and confirm the labels/wordmark differ from body text in both themes (the plan's `<verification>` visual clause).

## Self-Check

- `bins/client/src/ui/primitives.rs`, `top_bar.rs`, `thinking_block.rs`, `task_card.rs`, `mode_toggle.rs`, `composer.rs`, `message.rs`, `shell_block.rs`, `permission_prompt.rs`, `tool_line.rs`, `executor_option.rs`, `mod.rs` — exist and are modified as described.
- Commits `511e94d` and `18d1308` are ancestors of HEAD.
- `no_strong_in_ui` and all `ui::` tests pass; workspace tests, fmt, clippy (deny warnings) and both wasm builds pass.
