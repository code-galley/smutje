---
phase: 01-typography-and-design-tokens
plan: 03
subsystem: ui
tags: [egui, theme, colour, accent, contrast, persistence, tdd]

# Dependency graph
requires:
  - phase: 01-typography-and-design-tokens
    plan: 01
    provides: TypeScale, Role, Weight, theme::apply, the type-scale context slot
provides:
  - "AccentSwatch (Rust | Ember | Clay) with ALL, label and description"
  - "Colors::with_accent(swatch, is_dark) — four fields, measured hexes, Rust field-identical to dark()/light()"
  - "theme::accent(ctx) and theme::is_phone_width(ctx) published on the egui context"
  - "theme::apply(ctx, choice, font_size, accent) clamping 11..=16 and adding the +1 phone step"
  - "Persisted::accent with a lenient deserializer (unknown or absent degrades to Rust)"
  - "apply_theme key = (choice, size×10, accent, is_phone_width) so both re-apply in-frame"
  - "corrected dark/light Syntax::line_number, proven dimmer than a comment"
  - "gallery accent row: accent chip with accent_on sample, tint block with tint ink, applied swatch marked"
affects: [01-04 (contrast matrix walks the swatch × theme × ground space), 01-06 (theme key shape), 06 (settings appearance form calls with_accent), 09 (both-theme sweep)]

# Actuals (#2632) — same scale as the plan's estimate: chars/4 over the realized diff.
actuals:
  tokens: 7793
  tasks: 3
  commits: 4

tech-stack:
  added: []
  patterns:
    - "the applied swatch rides the egui context (Id::unique temp) so the 25 colors(ctx) call sites never learn about it"
    - "with_accent returns a whole Colors and assigns exactly four fields; the test compares every other field for equality"
    - "a persisted enum field deserializes through a helper that unwraps to the default, so a foreign blob cannot cost the token"
    - "the applied-theme key carries every input apply consumes, including the phone-width predicate"

key-files:
  created: []
  modified:
    - bins/client/src/theme.rs
    - bins/client/src/state.rs
    - bins/client/src/app.rs
    - bins/client/src/ui/gallery.rs

key-decisions:
  - "accent_on is stored per (swatch, theme), not recomputed per frame: the plan asks the rule to be asserted by a test, and a runtime max() would hide a wrong constant"
  - "is_phone_width is a named function rather than an inline viewport_rect() so the applied-theme key and apply() cannot disagree about the threshold"
  - "the gallery marks the applied swatch with border_strong instead of adding an interactive control — Phase 6 owns the settings control"
  - "the gallery pair helper paints its own chip (same shapes as swatch()) rather than calling swatch(), because the strong border and the two-sample stack do not fit swatch()s signature without widening it"
  - "Syntax::line_number ships #8591AC/#5A6275 (5.71/4.95/5.31 and 5.09/5.00/5.31) rather than reusing the comment colour, which would flatten the gutter hierarchy"

patterns-established:
  - "every accent ground pair has a measured ratio in this SUMMARY, so docs/ui-design.md §2.1 and docs/decisions.md can quote it verbatim"
  - "phone-width behaviour is tested by running real egui frames at 599 and 601 px, not by faking the viewport"

requirements-completed: [FOUND-07]

metrics:
  duration: 38min
  completed: 2026-11-17
status: complete
plan_head_before: e907d5532e0d5fb1857d44f65ee92b9ad3106fc3
plan_head_after: 61f3ec935b1476c808e9cf457dfe04f58df4facc
---

# Phase 1 Plan 3: Measured accent swatches, a re-applying theme key, and an honest gutter

**The accent is now three named, measured, user-selectable swatches; the preference that selects it survives a restart and an unknown blob; the theme re-applies in-frame on a swatch change or a 600 px crossing; and the code gutter was lifted to the contrast floor without becoming a comment.**

## Performance

- **Duration:** 38 min (executor 01-03 hit the provider session limit after 2 commits; the orchestrator finished task 2's commit and task 3 inline)
- **Started:** 2026-11-16T23:21Z
- **Completed:** 2026-11-17
- **Tasks:** 3 (4 commits, one of them the RED test)
- **Files modified:** 4

## The measured palette

Every accent clears 4.5:1 on all four text grounds in both themes. Ratios below are WCAG 2.x relative-luminance contrast.

| swatch | theme | accent | tint | tint text | on | app | panel | raised | terminal | tint text/tint | on/accent |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Rust | dark | `#E06A34` | `#22170F` | `#E3C3B3` | `#0B1222` | 5.59 | 5.19 | 4.68 | 5.40 | 10.63 | 5.59 |
| Rust | light | `#B7410E` | `#FBEDE4` | `#8A3A17` | `#FFFFFF` | 4.93 | 5.56 | 4.55 | 4.64 | 6.80 | 5.56 |
| Ember | dark | `#F08A4B` | `#2A1A10` | `#F3C9B0` | `#0B1222` | 7.51 | 6.97 | 6.29 | 7.25 | 11.00 | 7.51 |
| Ember | light | `#A84418` | `#FBEEE2` | `#7A3010` | `#FFFFFF` | 5.31 | 5.99 | 4.90 | 4.99 | 8.16 | 5.99 |
| Clay | dark | `#D96A38` | `#2A160C` | `#F0C4AD` | `#0B1222` | 5.40 | 5.01 | 4.52 | 5.21 | 10.84 | 5.40 |
| Clay | light | `#9C4418` | `#FAEDE0` | `#762F0D` | `#FFFFFF` | 5.72 | 6.45 | 5.28 | 5.38 | 8.36 | 6.45 |

The two design hexes that fail are replaced, not shipped: dark `#C9562A` and light `#F08A4B` appear nowhere. Rust stays the default and is field-identical to `dark()`/`light()`.

Gutter, corrected:

| theme | line_number | bg_terminal | bg_raised | current_line |
|---|---|---|---|---|
| dark | `#8591AC` | 5.71 | 4.95 | 5.31 |
| light | `#5A6275` | 5.09 | 5.00 | 5.31 |

Both are below `comment` in luminance (0.27 vs 0.30 dark, 0.13 vs 0.15 light), so the gutter keeps its place under the comment in the hierarchy.

## Verification

- `mbx test -p smutje-client` — 99 passed, 0 failed.
- `mbx fmt --all` — clean.
- `mbx clippy --workspace --all-targets -- -D warnings` — clean.
- `mbx build -p smutje-client --target wasm32-unknown-unknown` — builds; the only warning is the pre-existing wasm-only dead-code note for `Api::patch_json`.
- `rg "6f, 0x7a, 0x93|8a, 0x92, 0xa3" bins/client/src/theme.rs` — nothing.
- `rg "clamp\(10\.0, 22\.0\)" bins/client/src` — nothing.

## Deviations

1. **Executor died at the provider's session limit.** The headless `kimi-k3` executor committed the RED test and task 1, then the provider refused further turns. Task 2's edits were on disk and green; the orchestrator committed them and executed task 3 inline, then ran the full gate. Nothing was re-dispatched and no worktree was thrown away.
2. **The gallery pair helper paints its own chip.** The plan said to reuse `swatch()` for the solid chips; `swatch()` draws a fixed 56×28 chip, a normal border and a name, with no way to pass the strong border or stack the tint block. Its signature is unchanged and the new helper mirrors its chip geometry exactly.
3. **Task 1 landed as two commits** (RED test, then implementation) because the plan marks the task `tdd="true"`.

## Self-Check: PASSED

- `theme.rs`: `AccentSwatch`, `with_accent`, `accent`, `is_phone_width`, corrected syntax gutters, 6 new tests.
- `state.rs`: `Persisted::accent` + `deserialize_accent` + 2 tests.
- `app.rs`: four-part `applied_theme` key, 11..=16 clamp.
- `gallery.rs`: accent row with the applied swatch marked.
