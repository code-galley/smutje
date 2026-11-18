---
phase: 04-session-interaction-and-shell
plan: 02
subsystem: ui
tags: [egui, frame-harness, accesskit, drag, keyboard-modifiers, text-input]

# Dependency graph
requires:
  - phase: 03-session-transcript
    provides: the AccessKit frame harness, the named fixtures, and the screen-test matrix
  - phase: 04-session-interaction-and-shell
    provides: plan 01's label table and the settled-card frame test (the other consumer of label_center)
provides:
  - "Harness::press_with — a key with any Modifiers, with press as its NONE case"
  - "Harness::type_text — Event::Text into the already-focused field"
  - "Harness::drag — press, midpoint, target, release, settle"
  - "Capture::rect_of — node bounds with the label-or-value filter and topmost tie-break"
  - "Harness::tab_until_focused — the focus walk, shared from the harness"
  - "the drag probe proving the helper moves the shipped right-panel splitter"
affects: [04-03, 04-05, 04-07, 04-08, 04-09]

# Actuals (#2632) — same estimateTokens scale as the plan's estimate (chars/4 over the diff).
actuals:
  tokens: 5358
  tasks: 3
  commits: 4

tech-stack:
  added: []
  patterns:
    - "Every pointer/keyboard helper states why its pass count is what it is, mirroring click and wheel"
    - "A geometry primitive (rect_of) owns a filter and tie-break; a projection (label_center) delegates to it"
    - "A risky helper is proven against the shipped shell before any later test is written on it"

key-files:
  created: []
  modified:
    - bins/client/src/ui/test_harness.rs
    - docs/decisions.md

key-decisions:
  - "press delegates to press_with so the modifier path has one implementation; no key release event is sent because consume_key is edge-triggered on the press"
  - "rect_of is the primitive; label_center is its centre, so the label-or-value filter and the topmost tie-break exist once"
  - "tab_until_focused is a Harness method rather than a per-module helper, because screen tests in other modules need it"
  - "drag is five passes because a Panel reads the previous frame's resize response; the probe proves the real splitter follows it"
  - "type_text sends one Event::Text pass into the already-focused field instead of synthesising per-character keys"
  - "the drag probe passed, so plan 07 drives a panel resize through drag and does not inject egui::PanelState"

patterns-established:
  - "Helper fidelity: pass count and event order are documented with reasons, so a screen test cannot pass for the wrong reason"
  - "Probe-before-dependence: the riskiest helper is exercised on the shipped widget before the plan that needs it is written"

requirements-completed: [SESSION-09]

coverage:
  - id: D1
    description: "A key can be pressed with any modifier set, and the old helper is its Modifiers::NONE case"
    requirement: SESSION-09
    verification:
      - kind: unit
        ref: "bins/client/src/ui/test_harness.rs#press_with_delivers_the_modifiers"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/test_harness.rs#the_icon_only_button_activates_from_the_keyboard"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/test_harness.rs#the_selected_tab_activates_from_the_keyboard"
        status: pass
    human_judgment: false
  - id: D2
    description: "A control's rectangle is addressable, its centre follows from it, and focus can be walked to it from another module"
    requirement: SESSION-09
    verification:
      - kind: unit
        ref: "bins/client/src/ui/test_harness.rs#rect_of_keeps_the_topmost_match_and_label_center_follows_it"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/test_harness.rs#an_unreachable_control_never_gains_focus"
        status: pass
      - kind: e2e
        ref: "mbx test -p smutje-client ui::screen_tests::"
        status: pass
    human_judgment: false
  - id: D3
    description: "Text can be typed into a focused field, with the focus precondition documented"
    requirement: SESSION-09
    verification:
      - kind: unit
        ref: "bins/client/src/ui/test_harness.rs#type_text_reaches_the_focused_field"
        status: pass
    human_judgment: false
  - id: D4
    description: "A pointer drag moves the shipped shell's right-panel splitter, measured by the FILES chip's bounds"
    requirement: SESSION-09
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/test_harness.rs#dragging_the_context_panel_changes_where_its_controls_are"
        status: pass
    human_judgment: false

duration: 7min
completed: 2026-11-18
plan_head_before: 7f3667a0380332ca81a123d7b3d20d17048980d8
plan_head_after: 108da09e3e24faa59a422390f5d56fdc89e7a6fb
status: complete
---

# Phase 4 Plan 2: Frame harness capabilities Summary

**The frame harness now presses modifier keys, types into a focused field, drags the shipped right-panel splitter 80 px, and reports a control's bounds instead of only its centre**

## Performance

- **Duration:** 7 min (started 2026-11-18T15:08:03Z, completed 2026-11-18T15:15:25Z)
- **Tasks:** 3
- **Files modified:** 2 (one Rust test-harness module + `docs/decisions.md`)
- **Commits:** 4 measured (`git rev-list --count 7f3667a..HEAD` at SUMMARY write)

## Accomplishments

- `press_with(key, modifiers, draw)` is the one key-press implementation; `press` is a one-line delegation with `Modifiers::NONE`, so the three existing callers and every later Shift+Enter/Cmd+Enter test share a path. The three passes and the key-on-pass-0 comment survive, and no release event is sent (`consume_key`/`key_pressed` are edge-triggered on the press).
- `Capture::rect_of(label)` returns the node's bounds using the same label-or-value filter and topmost tie-break as `label_center`, which is now `rect_of(...).map(|rect| rect.center())`. A tie-break test renders a label and a button with the same accessible name, proves the topmost match is the taller button, and proves the centre is that rectangle's centre.
- `Harness::tab_until_focused` replaces the test-module free function; the three keyboard tests call the method, so another module's screen test can walk focus without copying the loop.
- `type_text(&str, draw)` sends one `Event::Text` pass and two settle passes, with the focused-field precondition in the doc comment; a probe focuses a bare `TextEdit` by id, asserts focus landed, types and reads the buffer back.
- `drag(from, to, draw)` performs press → midpoint → target → release → settle, each pass justified in place. Its probe renders `fixtures::mid_stream()` on `Screen::Session` at 1440×900, finds the `FILES` chip, presses the splitter one `space::P12` to its left, drags 80 px left, and asserts the chip moved by at least 40 px **and still exists**.

## Task Commits

Each task was committed atomically:

1. **Task 1: `press_with`, and `press` becomes its `Modifiers::NONE` case** — `ccae0a3` (feat)
2. **Task 2: `rect_of` and a public `tab_until_focused`** — `2cbe623` (feat)
3. **Task 3: `type_text`, `drag`, and the probe that decides whether drag is viable** — `3f526eb` (feat)

**Plan metadata:** `108da09` (docs: decisions entry), plus the SUMMARY commit this file lands in.

## Files Created/Modified

- `bins/client/src/ui/test_harness.rs` — `press_with`; `press` delegating; `Capture::rect_of`; `label_center` as its centre; `Harness::tab_until_focused`; `type_text`; `drag`; and four tests (`press_with_delivers_the_modifiers`, `rect_of_keeps_the_topmost_match_and_label_center_follows_it`, `type_text_reaches_the_focused_field`, `dragging_the_context_panel_changes_where_its_controls_are`).
- `docs/decisions.md` — the SESSION-09 harness entry: one modifier path, `rect_of` as the primitive, the shared focus walk, the five-pass drag and its passing probe, and the single-pass `type_text`.

## Decisions Made

- `press` delegates to `press_with` rather than keeping two bodies: the modifier path cannot drift, and the existing callers compile unchanged.
- `rect_of` owns the filter and tie-break; `label_center` is a projection of it. Duplicating the topmost rule in two helpers is how the two would silently disagree.
- `tab_until_focused` moved to `impl Harness` instead of being copied per module; it is test-only (`#[cfg(test)]` module, `#![allow(dead_code)]`) so the promotion changes visibility, not behaviour.
- `drag` keeps a midpoint pass even though the final position would be enough for a simple widget: a splitter can read a single jump as a teleport, and the probe exists to catch exactly that.
- `type_text` sends one text event, not per-character keys: the composer's behaviour under test is the key decision, not egui's text pipeline.
- The drag probe **passed**, so the documented fallback (inject `egui::PanelState` via `insert_persisted` and move the drag to the manual list) was not taken and `04-VALIDATION.md`'s Manual-Only table is unchanged. Plan 07 may drive a resize through `drag`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Recorded the harness decisions in `docs/decisions.md`**
- **Found during:** Task 3 review (the drag-vs-injection result is the fact plan 07 depends on)
- **Issue:** `AGENTS.md` requires every non-obvious decision and assumption to be recorded in `docs/decisions.md`; the plan's `files_modified` listed only the harness module. The probe's outcome decides plan 07's approach, which is exactly the kind of fact that must survive the SUMMARY scrolling out of context.
- **Fix:** Appended a dated SESSION-09 entry covering the modifier path, the `rect_of` primitive, the shared focus walk, the five-pass drag with its passing probe, and `type_text`'s single pass.
- **Files modified:** `docs/decisions.md`
- **Verification:** documentation only; `mbx fmt`/`clippy`/`test` gates unaffected and re-run afterwards
- **Committed in:** `108da09`

---

**Total deviations:** 1 auto-fixed (1 missing critical)
**Impact on plan:** Record-keeping only. No behaviour outside the plan's scope, no new dependency, no protocol change, and no weakened assertion.

## Issues Encountered

- The new `type_text` probe first identified its `TextEdit` with `egui::Id::new("type-text-probe")`; `mbx clippy --all-targets -- -D warnings` rejected the deprecated constructor (the same deprecation Phase 1 recorded). It now uses `egui::Id::unique("type-text-probe")`, created once and passed to both the widget and the memory check. Caught before the task commit, so the committed tree is clean under `-D warnings`.
- No other surprises. The drag probe passed on the first run: egui computes a `Panel`'s new size from the previous frame's resize response, which the five-pass sequence covers by construction (the release pass plus a settle pass make the final size visible in the returned capture).

## Authentication Gates

None.

## User Setup Required

None — no external service configuration required.

## Known Stubs

None. The module's `#![allow(dead_code)]` is not a stub: the helpers are consumed by plans 03–09, and the allowance is why a helper can land before its caller.

## Threat Flags

None — no new network endpoint, auth path, file-access pattern or schema change. The register's T-04-04 (a helper whose pass count or modifier set lies) is mitigated by `press_with_delivers_the_modifiers` and by the documented pass counts; T-04-05 (vacuous drag evidence) by the probe's two-sided assertion (moved by most of the drag *and* still present); T-04-06 (visibility change) is test-only and accepted.

## Next Phase Readiness

- **04-03 (composer)** can now express Shift+Enter via `press_with`, type an `@` mention via `type_text` after clicking the field, and assert the popup's geometry with `rect_of`.
- **04-05** can walk focus across two mounted session views with `harness.tab_until_focused`.
- **04-07** may drive the panel resize through `drag` — the probe is the evidence that a real `Panel` splitter follows synthetic pointer events headless. Panel drag *feel* remains manual (`04-VALIDATION.md`).
- **04-08** can assert the 44 px phone floor and "nothing overlaps the composer" from `rect_of` bounds.
- Verification evidence: `ui::test_harness::` 13 passed; `ui::screen_tests::` 10 passed + 1 ignored (the count reporter); `mbx test --workspace` 644 passed / 0 failed; `mbx clippy --workspace --all-targets -- -D warnings` clean; both wasm32 builds succeed (the client keeps the pre-existing `dead_code` warning on `Api::patch_json`, untouched by this plan).

## Self-Check: PASSED

- Files: `bins/client/src/ui/test_harness.rs` and `docs/decisions.md` exist on disk.
- Commits: `ccae0a3`, `2cbe623`, `3f526eb`, `108da09` are ancestors of HEAD.
- Task acceptance criteria re-run: `press_with` sends the given modifiers (its test passes) and `press` delegates; `rect_of` returns label-or-value bounds with the topmost tie-break and `label_center` is its centre; `tab_until_focused` has one definition, on `Harness`, and nothing in the test module defines a free copy; the probe moves the real splitter by ≥40 px with the chip still present; no helper hardcodes `Modifiers::NONE` or an unjustified pass count.
- Plan-level `<verification>` re-run: both filtered suites green in the counts above, and the workspace clippy gate is clean.

---
*Phase: 04-session-interaction-and-shell*
*Completed: 2026-11-18*
