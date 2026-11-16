---
phase: "1"
slug: "typography-and-design-tokens"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-11-16"
---

# Phase 1 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | built-in `#[test]` (libtest) — `bins/client` declares only `[[bin]]`, so every client test is a `#[cfg(test)]` module inside the crate (74 tests today) |
| **Config file** | none — no `tests/` directory for the client; tests live beside the code |
| **Quick run command** | `mbx test -p smutje-client` |
| **Full suite command** | `mbx fmt --all && mbx clippy --workspace --all-targets -- -D warnings && mbx test --workspace` |
| **Wasm check** | `mbx build -p smutje-client --target wasm32-unknown-unknown` (CI runs the same, `.github/workflows/ci.yml:92-93`) |
| **Estimated runtime** | ~40–90 s quick (incremental, mbx cache); several minutes full suite + wasm build |

---

## Sampling Rate

- **After every task commit:** Run `mbx test -p smutje-client`
- **After every plan wave:** Run `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings`, `mbx test --workspace`
- **Before `/gsd-verify-work`:** Full suite green, plus `mbx build -p smutje-client --target wasm32-unknown-unknown` and `mbx deny check`
- **Max feedback latency:** 60 seconds

---

## Per-Task Verification Map

Populated by the planner. The requirement → proof mapping fixed by research:

| Req ID | Behavior | Test Type | Automated Command | File Exists |
|--------|----------|-----------|-------------------|-------------|
| FOUND-03 | three weights resolve to three distinct `FontFamily::Name` values; no `RichText::strong()` left in `ui/` | unit + source scan | `mbx test -p smutje-client weights_are_distinct_families`, `... no_strong_in_ui` | ❌ Wave 0 |
| FOUND-03 | a bold run in a fixed-height row does not clip | unit (galley height) | `mbx test -p smutje-client a_bold_run_fits_a_fixed_height_row` | ❌ Wave 0 |
| FOUND-04 | four NL faces installed; Regular alone leads both built-in families; OFL text present | unit | `mbx test -p smutje-client font_definitions` | ❌ Wave 0 |
| FOUND-05 | no `Color32::from_rgb` outside `theme.rs` / `ui_terminal.rs` + allowlist | source scan | `mbx test -p smutje-client colour_literals_live_only_in_theme` | ❌ Wave 0 |
| FOUND-06 | all thirteen rungs exist, the six semantic names are gone, every rung has a call site | unit + source scan | `mbx test -p smutje-client space_` | ❌ Wave 0 |
| FOUND-07 | every text token ≥ 4.5:1 on its declared grounds, 3 swatches × 2 themes | unit | `mbx test -p smutje-client every_text_token_clears` | ⚠️ weaker form exists: `theme::tests::text_tokens_meet_contrast_floor` (`theme.rs:541-574`) — extend it |
| FOUND-12 | the shared fixture constant is covered by the bundled faces on native | unit (galley layout) | `mbx test -p smutje-client fixture_` | ❌ Wave 0 |
| FOUND-12 | wasm compiles with panic hook + probe | build | `mbx build -p smutje-client --target wasm32-unknown-unknown` | ✅ CI already runs it |
| criterion 5 | gallery lays out at 1440×900 and 390×844 in both themes | frame test | `mbx test -p smutje-client ui::gallery` | ⚠️ exists at 1280×900 + 390×844 dark (`gallery.rs:438-449`); add 1440 and light-at-390 |
| D-09/D-22 | wasm font cost measured | measurement | `mbx build -p smutje-client --target wasm32-unknown-unknown --release` then `stat -c%s target/wasm32-unknown-unknown/release/smutje-client.wasm` | ✅ baseline measured: 15,375,696 B |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- `bins/client/src/theme.rs` `#[cfg(test)]` — replace `text_tokens_meet_contrast_floor` with the declared-grounds table tests: `every_text_token_clears_4_5_on_its_declared_grounds`, `every_text_token_and_ground_appears_in_the_contrast_table` (FOUND-07/D-15), the three-swatch loop (D-01) and `every_syntax_colour_clears_4_5_on_the_code_grounds` (D-17).
- [ ] `bins/client/src/theme.rs` — `weights_are_distinct_families` (three `FontFamily::Name` values differ; Regular alone leads `Proportional`/`Monospace`) and `named_families_repeat_the_fallback_tail`.
- [ ] a new source-scan test (D-12) — recursive walk from `env!("CARGO_MANIFEST_DIR")/src`; allowlist `theme.rs` + `ui_terminal.rs`; assert the `Color32::from_rgb` count and that `space::{XXS,XS,SM,MD,LG,XL}` no longer occur.
- [ ] `bins/client/src/ui/gallery.rs` — add the 1440×900 case and light-at-390 to `lay_out` (`gallery.rs:412-432`); it must keep clearing `textures_delta` or epaint panics.
- [ ] one shared fixture constant with three consumers: native test, wasm probe, gallery header (letters, arrows, ticks, `↻ ⟳`, CJK, emoji).
- [ ] no framework install and no new dev-dependency.

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Browser glyph coverage probe line | FOUND-12 (success criterion 4) | `has_glyphs` returns `—` under `eframe`'s web glyph rasterizer for CJK/emoji; only a real browser shows what the user sees | Serve the wasm build, open at 1440 and 390 width, quote the probe line from the console and the gallery header into the phase evidence |
| Wasm panic leaves a diagnosable canvas | FOUND-12 (D-23) | Requires a deliberately panicking wasm build | Trigger a panic in the web build, confirm the `<pre>` shows the message + location over the canvas, then revert |
| Both-theme, both-width gallery pass | success criterion 5 | Visual regression beyond what the layout test asserts | Screenshot the gallery in dark and light at 1440×900 and 390×844 |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 60s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
