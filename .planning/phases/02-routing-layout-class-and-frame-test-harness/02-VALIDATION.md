---
phase: "2"
slug: "routing-layout-class-and-frame-test-harness"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-11-17"
---

# Phase 2 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Seeded from `02-RESEARCH.md` § Validation Architecture. The per-task rows are filled by the plans this phase produces; the per-requirement map below is the contract they must satisfy.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `#[test]` modules inside the bin crate — plain `libtest`, no harness crate |
| **Why in-crate** | `bins/client` declares only `[[bin]]`; there is no lib target, so `tests/*.rs` cannot `use` the client. `#[cfg(test)] mod` is the only reachable form, which is why `ui/test_harness.rs` is a `#[cfg(test)] pub(crate) mod` |
| **Config file** | none — the module tree is the suite |
| **Quick run command** | `mbx test -p smutje-client` (106 tests at Phase 1 close; ~150–170 expected after this phase; warm ~20–40 s) |
| **Full suite command** | `mbx test --workspace` (~4–8 min; includes the server suites that spin a Postgres test container) |
| **Wasm check** | `mbx build -p smutje-client --target wasm32-unknown-unknown` |
| **Never** | plain `cargo` — `target/` is a symlink into mbx's cache and a plain run can be gc'd mid-build |
| **Estimated runtime** | quick ~30 s warm; frame harness adds 1–4 s (40 renders × 3 passes, no tessellation) |

---

## Sampling Rate

- **After every task commit:** `mbx fmt --all && mbx clippy --workspace --all-targets -- -D warnings && mbx test -p smutje-client`
- **After every plan wave:** `mbx test --workspace`
- **Before `/gsd-verify-work`:** full suite + both wasm builds + `mbx deny check`
- **Max feedback latency:** ≤ 2 min per task (warm). A task whose only check needs `--workspace` must say so and justify it.

---

## Per-Task Verification Map

Per-requirement contract (task IDs assigned by the plans):

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| TBD | TBD | W0 | FOUND-10 | — | Harness fails a screen that draws nothing | frame-harness | `mbx test -p smutje-client the_harness_fails_an_empty_screen` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | FOUND-01 | — | No destination floats over a live session | frame-harness + unit + scan | `render(Screen::Settings, …)` has no Window/Dialog node; router round-trip; `Dialog::Settings` scan | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | FOUND-02 | — | One class per width; shell mounts the class's panels | unit + frame-harness | `LayoutClass::from_width(599/600/899/900)`; 390/900/1440 node presence | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | FOUND-08 | — | One parser and painter; no second diff vocabulary | unit + source-scan | seven-case `ui/diff.rs` table; `parse_unified`/`render_diff` exist only there | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | FOUND-09 | T-02-xx | Roles/labels on every `is_input` node; `+` and active tab keyboard-activatable | frame-harness | `assert_controls_are_labelled("gallery")`; `activate_by_keyboard("New project")` with `.expect("accesskit tree")` | ❌ W0 | ⬜ pending |
| TBD | TBD | TBD | FOUND-11 | T-02-xx | No `components::` reference survives | source-scan + frame-harness | `no_components_module_references()`; gallery frame test as behavioural backstop | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `bins/client/src/ui/test_harness.rs` — `Capture`, `render`, `render_with`, `assert_drew`, `assert_controls_are_labelled`, `activate_by_keyboard`; declared `#[cfg(test)] pub(crate) mod test_harness;` in `ui/mod.rs`
- [ ] `bins/client/src/ui/fixtures.rs` — the `Fixture` type and the named states of D-36 (`empty`, `mid_stream`, `permission_pending`, `settings`, …), built from plain data
- [ ] `bins/client/src/router.rs` — `Screen` and `LayoutClass` must exist before any test can name a route or a class
- [ ] The harness's own must-fail test — `render_with` an empty closure and assert `assert_drew` panics. Success criterion 3 made executable
- [ ] One measurement pass: count the shell's distinct texts at each of the four sizes so every screen's `min_texts` sits above the shared-chrome floor

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| The 700–900 px reflow reads well | FOUND-02 (D-31) | A headless pass proves the collapse flag and node presence, not whether the overlay reads over the main column | `mbx run -p smutje-client`, open a session, resize 900 → 860 → 800 → 760 → 700 → 690; confirm nothing unreachable, the drag handle reopens the panel, no content clipped |
| The gallery's visual weight | FOUND-10 | A frame test proves every component draws and is labelled; it cannot judge padding, underline or hierarchy | Open the gallery at 1440×900 in both themes and compare against `docs/ui-design.md` §3 |

*Both are end-of-phase items (`human_verify_mode: end-of-phase`), recorded in the phase summary, not per-task gates.*

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 120s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
