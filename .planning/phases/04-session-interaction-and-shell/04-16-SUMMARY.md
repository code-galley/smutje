---
phase: 04-session-interaction-and-shell
plan: 16
subsystem: client-tests-and-gates
tags: [phone-floor, touch-target, panel-geometry, permission-authority, queue, gap-closure, frame-tests]
gap_closure: true

# Dependency graph
requires:
  - phase: 04-session-interaction-and-shell
    provides: "04-08 — the 44 px phone step and the walk that visited two tabs"
  - phase: 04-session-interaction-and-shell
    provides: "04-07 — panel geometry persistence, the pointer.any_down gate and the 760 px stored width"
  - phase: 04-session-interaction-and-shell
    provides: "04-01 / 04-04 — the permission card and the client queue whose ordering this closes"
  - phase: 04-session-interaction-and-shell
    provides: "04-15 — the composer and session view as they now stand"
provides:
  - "a seven-tab, populated, per-theme phone walk with per-tab non-vacuity and by-label disclosure guards"
  - "the touch floor on every hand-drawn row and Button::small site the walk can reach"
  - "a panel write-back gate on the splitter's own response plus a strictly-in-range observed size, with the clamp test"
  - "the permission event as the sole authority for a settled card, pinned by a POST-then-event ordering test"
  - "queue arm-and-hold: the first enqueue arms the turn deadline, with a two-half CR-03 test"
affects: ["SESSION-04", "SESSION-08", "SESSION-09", "04-VERIFICATION re-run", "Phase 5 (consumes the same session screen and composer)"]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "A coverage walk must mount a populated screen, per tab, with per-tab non-vacuity and a by-label guard — a node count cannot tell a diff card from a reload button"
    - "Measure before fixing: a suspected sub-floor class (CollapsingHeader) was already at 44 px via the phone theme's interact_size, so no helper was invented for it"
    - "A gate reads this widget's own response, never a global pointer state, and refuses an observed value outside the range it could have chosen"
    - "The event is the authority for a settled card; a 2xx is an acceptance, not a resolution"
    - "Queueing is arm-and-hold: whoever first fills the queue arms the turn deadline, and the guard is a liveness bound, not a block"

key-files:
  modified:
    - bins/client/src/ui/screen_tests.rs
    - bins/client/src/ui/fixtures.rs
    - bins/client/src/ui_context.rs
    - bins/client/src/ui_editor.rs
    - bins/client/src/ui_main.rs
    - bins/client/src/app.rs
    - bins/client/src/ui_session.rs
    - docs/decisions.md
    - .planning/phases/04-session-interaction-and-shell/04-VALIDATION.md
    - .planning/phases/04-session-interaction-and-shell/deferred-items.md

key-decisions:
  - "The walk clicks the real tab strip rather than setting `mobile_tab`: the strip is a horizontal ScrollArea that ignores a vertical wheel delta, which is why Terminal looked unreachable; asserting the app switched also proves the mount."
  - "The walk seeds a diff with hunks, a jj change and a reasoning block, and guards presence by label. T1 had measured an empty Diff tab and called it covered — the same false-coverage shape that hid the gap twice."
  - "No `primitives::disclosure` helper: measured first, every CollapsingHeader is 44 px at phone width because `spacing.interact_size` is the touch target and egui grows the header to it. The fix was coverage, not geometry."
  - "`write_back_panel_size` takes the splitter's Response and a `size_range`; `Panel::show` returns the body response, so the handle is read from the context by egui's own `panel_id.with(\"__resize\")` salt, proven by the existing drag-persistence test."
  - "The POST-success arm deletes nothing. A lost event leaves the prompt open with the user's answer shown — visible rather than silently settled; recorded as the deliberate trade."
  - "Queue arming moved into the first-enqueue block of the `Queue` branch; `send_plan`'s decisions and the queue gate are unchanged (narrowing to `streaming` remains T-04-31)."

# Metrics
duration: ~50min
completed: 2026-11-20
---

# 04-16 — The four verification gaps

## What shipped

| Gap | Truth now pinned | Where |
|---|---|---|
| 1 | Every interactive control on all seven mounted tabs is ≥44 px at 390×844, measured on a **populated** screen, both themes | `screen_tests.rs` (walk), `ui_context.rs`, `ui_editor.rs`, `fixtures.rs` |
| 2 | A clamped frame is never written back; only this panel's own drag inside `size_range` persists a size | `ui_main.rs:290` + `ui_main::tests` |
| 3 | A permission is settled by its event; the POST-success arm never deletes the prompt | `ui_session.rs:129-157` + `screen_tests.rs` |
| 4 | The queue cannot flush into the turn a just-resolved post started, and still flushes when that turn completes | `app.rs:714` + `app::tests` |

Per-tab walked node counts (both themes): Sessions 16, Chat 23, Files 17,
Editor 21, Terminal 13, Diff 17, jj 17. Measured sub-floor controls before the
fix: file/dir rows 21.0 → 44.0; the reload/open/close buttons 23.0 → 44.0.

## Verification

| Command | Exit | Result |
|---|---|---|
| `mbx fmt --all` | 0 | no changes |
| `mbx clippy --workspace --all-targets -- -D warnings` | 0 | clean |
| `mbx test --workspace -- --test-threads=1` | 0 | **730 passed, 0 failed, 1 ignored, 54 targets** |
| `mbx build -p smutje-protocol --target wasm32-unknown-unknown` | 0 | 0 warnings |
| `mbx build -p smutje-client --target wasm32-unknown-unknown` | 0 | 0 warnings |
| `mbx deny check` | 0 | advisories ok, bans ok, licenses ok, sources ok |

New tests: `every_phone_hit_target_meets_the_touch_floor` (rewritten, 7 tabs ×
2 themes), `the_phone_population_carries_a_diff_a_change_and_thinking`,
`ui_main::tests::a_click_on_a_clamped_panel_does_not_overwrite_the_stored_width`,
`the_post_success_arm_leaves_the_prompt_for_the_event`,
`app::tests::a_queue_filled_by_the_queue_branch_does_not_flush_into_the_started_turn`.

**This plan does not certify the phase.** The score must be re-derived by
`gsd-verifier`; `04-VERIFICATION.md` still carries the old 57/61 until it is
re-run.

## Deviations and corrections

1. **T1's Diff tab was empty.** The lane seeded no diff and measured 13 nodes,
   then flagged the disclosure headers on an estimate. A follow-up lane measured
   them populated: 44 px, no production change needed. The coverage claim, not
   the geometry, was the defect.
2. **The tab mechanism.** T1 initially failed on "could not reach the Terminal
   tab by scrolling", then found the strip ignores a vertical wheel delta. It
   kept clicking (rather than setting `mobile_tab`) and proved all seven mounts.
3. **T3's test folds the event through `SessionState::apply_payload_json`**, the
   same call `live.poll` makes, because `Live`'s socket fields are private and
   `live.rs` was out of scope. The ordering it pins (poll the POST first, then the
   event) is the production one.
4. **T2 needed a helper to find egui's resize handle id**, since `Panel::show`
   returns the body response. The existing drag-persistence test proves the id
   derivation matches egui's.

## Not fixed, recorded

- The queued-send **failure** arm clears the deadline on any `ApiError`; an
  ambiguous failure (delivered, response lost) can retry into the turn that POST
  started. `deferred-items.md` under 04-16.
- Later enqueues inherit the queue's guard rather than refreshing it — by design,
  and benign while the guard is a liveness bound.
- Diff line rows are one selectable label and reasoning prose lives inside its
  measured header; neither is a target. The test doc says so.

## Open item for the orchestrator

Re-run verification, then flip `SESSION-04`, `SESSION-08` and `SESSION-09` in
`.planning/REQUIREMENTS.md` and mark Phase 4 complete in `ROADMAP.md` only if the
re-derived score is 61/61. UAT test 9 (browser) remains **blocked** on an
uninstalled `trunk`/`wasm-bindgen`; it must stay `blocked`, not pass.
