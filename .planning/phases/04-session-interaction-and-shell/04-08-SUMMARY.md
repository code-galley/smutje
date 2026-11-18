---
phase: 04-session-interaction-and-shell
plan: 08
subsystem: ui
tags: [egui, accesskit, touch-target, phone, theme, hit-target, screen-tests]

requires:
  - phase: 04-07
    provides: "the per-class panel geometry and the bottom tabs the phone tab strip sits beside"
  - phase: 04-02
    provides: "Capture::rect_of, Harness::wheel and the AccessKit frame harness"
  - phase: 03-session-transcript
    provides: "the AccessKit tree walk and the permission_pending / long_transcript fixtures"
provides:
  - "theme::apply's phone step on spacing.interact_size.y (44 at phone width, 24 elsewhere), with a unit test pinning both halves"
  - "phone chrome that can host a 44 px control: top-bar margin gone at Phone, status bar mounted one touch target tall with no vertical inset"
  - "primitives::touch_min_size, the helper every control that bypasses interact_size shares"
  - "primitives::pill allocating a TOUCH_TARGET-tall band at phone width, so AccessKit reports the hit rect"
  - "Avatar as a Label with hover sense instead of a Button — badges are no longer reported as controls"
  - "every_phone_hit_target_meets_the_touch_floor, the_composer_sits_above_the_chrome and nothing_overlaps_the_composer"
affects: [04-09, 09]

# Actuals (#2632) — same estimateTokens scale as the plan's estimate (chars/4 over the diff).
actuals:
  tokens: 9483
  tasks: 3
  commits: 4
  plan_head_before: f0f04465c3bed3d7809922a27ea6e685accf23a3
  plan_head_after: effd121ce1aaf30069924c1b817a6199aaf9b0e2

tech-stack:
  added: []
  patterns:
    - "A touch floor is a style step plus an enumerable list: interact_size.y covers every stock widget, and each bypass is fixed where it is drawn"
    - "A walk over the AccessKit tree is the authority on completeness: it names the offender, counts what it checked, and excludes only roles the design legitimises"
    - "A decorative badge declares Role::Label and hover sense; only a control declares a button role"
    - "A node's AccessKit bounds come from the widget rect registered with the context, so growing the reported rect needs a scope, not a mutated Response"

key-files:
  created: []
  modified:
    - bins/client/src/theme.rs
    - bins/client/src/ui_main.rs
    - bins/client/src/ui/primitives.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/ui_terminal.rs
    - bins/client/src/ui/sidebar.rs
    - bins/client/src/ui/screen_tests.rs
    - docs/decisions.md

key-decisions:
  - "The touch floor is one phone-only step on style.spacing.interact_size.y, read from the same is_phone_width the type step uses; the x component and every role's row height stay put, so it is §2.3's hit-target rule rather than the density step D-30 forbids"
  - "What the style step cannot reach is fixed individually through primitives::touch_min_size (.small_button, hand-painted rects, ui.put overlays), with the walk as the authority on completeness"
  - "Avatar became Role::Label with Sense::hover: a 24–28 px badge announced as a Button is a control a thumb was never meant to hit, and filtering it out of the walk would hide the next one"
  - "The phone status bar is mounted one touch target tall with no vertical frame inset, because 44 − 2×2 px of margin cannot host a 44 px pill"
  - "At phone width the pill is drawn inside a TOUCH_TARGET-tall scope and the node/click sense hang on the scope, because AccessKit bounds come from the registered widget rect"
  - "The walk's non-vacuity floors are measured, not guessed: 20 checked nodes on Chat (22 measured) and 14 on Sessions (16 measured)"
  - "The composer's reference rect is its TextInput, as the plan specifies; measured, the jump-to-latest overlay sits 51 px above it, so a 16 px slip is not visible to the overlap assertion — recorded in the test and in docs/decisions.md rather than papered over"

patterns-established:
  - "A phone-size assertion walks the tree, names the offender by role/name/height, and fails if it checked too few nodes"
  - "A geometry bound is asserted twice: against the geometry's own reported rect and against the arithmetic of the tokens that produced it"

requirements-completed: [SESSION-09]

# Coverage metadata (#1602) — one entry per shipped deliverable.
coverage:
  - id: D1
    description: "At phone width every stock Button/TextEdit/Checkbox meets the 44 px floor from one site, and desktop density is unchanged"
    requirement: SESSION-09
    verification:
      - kind: unit
        ref: "bins/client/src/theme.rs#the_touch_floor_is_a_phone_step"
        status: pass
      - kind: e2e
        ref: "bins/client/src/ui/screen_tests.rs#every_phone_hit_target_meets_the_touch_floor"
        status: pass
    human_judgment: false
  - id: D2
    description: "The phone chrome can contain a 44 px control: the top bar drops its vertical margin, the status bar mounts at 44 px, and the executor pill reports a 44 px node"
    requirement: SESSION-09
    verification:
      - kind: e2e
        ref: "bins/client/src/ui/screen_tests.rs#every_phone_hit_target_meets_the_touch_floor (the status bar's pill is one of the checked nodes)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Every control that bypasses interact_size is fixed where it is drawn: reconnect/reload, the jump-to-latest overlay, the terminal tab strip, the sidebar's + and dashed New session, the palette rows"
    requirement: SESSION-09
    verification:
      - kind: e2e
        ref: "bins/client/src/ui/screen_tests.rs#every_phone_hit_target_meets_the_touch_floor"
        status: pass
      - kind: e2e
        ref: "bins/client/src/ui/screen_tests.rs#the_phone_glyph_controls_are_named_by_words"
        status: pass
    human_judgment: false
  - id: D4
    description: "The glyph controls carry words as accessible names (Reconnect, Reload messages, Close terminal, New terminal, New project)"
    requirement: SESSION-09
    verification:
      - kind: e2e
        ref: "bins/client/src/ui/screen_tests.rs#the_phone_glyph_controls_are_named_by_words"
        status: pass
    human_judgment: false
  - id: D5
    description: "The composer sits above the whole bottom chrome (tab strip and status bar) and nothing smaller sits on top of its input"
    requirement: SESSION-09
    verification:
      - kind: e2e
        ref: "bins/client/src/ui/screen_tests.rs#the_composer_sits_above_the_chrome"
        status: pass
      - kind: e2e
        ref: "bins/client/src/ui/screen_tests.rs#nothing_overlaps_the_composer"
        status: pass
    human_judgment: false
  - id: D6
    description: "The phone session screen is comfortable to use with a thumb: the pill reads as a control, the enlarged overlay does not crowd the transcript, and a 44 px floor does not make desktop look loose"
    verification: []
    human_judgment: true
    rationale: "The frame tests prove geometry, not composition. Whether a 44 px capsule in the status bar looks right, and whether the phone screen feels reachable, is the manual row the phase's VALIDATION.md already lists ('Phone hit targets in practice')."

# Metrics
duration: 13min
completed: 2026-11-18
status: complete
---

# Phase 4 Plan 8: The phone touch floor at 390×844 Summary

**One `interact_size.y` step gives every stock widget a 44 px floor at phone width, five bypassing controls are raised individually, a decorative badge stopped pretending to be a button, and three AccessKit assertions — a counted walk, the composer's place above both bottom bars, and a no-overlap check — prove it in both themes**

## Performance

- **Duration:** 13 min
- **Started:** 2026-11-18T21:19:54Z
- **Completed:** 2026-11-18T21:32:57Z
- **Tasks:** 3
- **Files modified:** 8

## Accomplishments

- `theme::apply` now sets `style.spacing.interact_size = vec2(P24, if phone { TOUCH_TARGET } else { P24 })`, read from the same `is_phone_width` the type step already uses. egui 0.37 derives a stock `Button`'s, `TextEdit`'s and `Checkbox`'s `min_size.y` from that one value, so the floor lands at one site and re-runs when the 600 px boundary is crossed. A unit test pins **both** halves — 44 at 390, 24 at 1440 — so it cannot become an unconditional density change (T-04-26).
- The chrome that has to hold a 44 px control was made able to: the phone top bar drops its 4 px vertical margin (40 → 48 px of content), and the phone status bar mounts at `TOUCH_TARGET` with no vertical inset instead of §2.3's desktop 30 px.
- `primitives::pill` — the status bar's one control — allocates a `TOUCH_TARGET`-tall band at phone width and hangs the accessible node and click sense on **that** band, so AccessKit reports the rect a thumb has to hit rather than the ~20 px capsule drawn inside it.
- Five controls that the style step cannot reach were fixed individually, each with the helper `primitives::touch_min_size`: the session header's two `↻` (now named "Reconnect" and "Reload messages"), the jump-to-latest overlay (44 px tall, moved up by the same 16 px so its 12 px gap above the composer is unchanged), the terminal tab strip's `×`/`+` ("Close terminal" / "New terminal"), the sidebar's `+` and dashed "New session", and the palette's rows.
- The walk found what the plan predicted and one thing it did not: **avatars**. `Avatar` allocated with `Sense::click` and announced `Role::Button`, so 24–28 px "buttons" (a message avatar labelled with initials, and the top bar's presence stack) were on the phone session screen. They are `Role::Label` with hover sense now — a badge keeps its accessible name without claiming to be a control, which is what the plan's rule ("stop declaring it as an input role") asks for.
- Three assertions now hold the criterion down at 390×844, in both themes: `every_phone_hit_target_meets_the_touch_floor` (walks the tree, excludes only `ScrollBar`/`Splitter`, counts what it checked and demands 20 on Chat / 14 on Sessions against 22/16 measured), `the_composer_sits_above_the_chrome` (the composer's bottom against the tab strip's own reported rect **and** against `844 − (TOUCH_TARGET + P24) − TOUCH_TARGET`), and `nothing_overlaps_the_composer` (every interactive node against the composer's `TextInput`, plus the same check with the jump-to-latest overlay mounted by wheeling a long transcript off the bottom).

## Task Commits

Each task was committed atomically:

1. **Task 1: The one-site floor, and chrome tall enough to host it** — `0b15ffb` (feat)
2. **Task 2: The controls that bypass `interact_size`** — `21efd74` (feat)
3. **Task 3: The walk, the composer's place above the status bar, and the overlap check** — `ce32802` (test)
4. **Decisions record (AGENTS.md)** — `effd121` (docs)

**Plan metadata:** the SUMMARY commit (this file).

## Files Created/Modified

- `bins/client/src/theme.rs` — `apply` reads `is_phone_width` once and takes the phone step on `interact_size.y`; the new test pins 44/24.
- `bins/client/src/ui_main.rs` — `chrome_frame(colors, phone)` and `status_frame(colors, phone)`; the phone status bar mounts at `TOUCH_TARGET`; palette rows take the floor.
- `bins/client/src/ui/primitives.rs` — `pill` draws in a touch-tall scope at phone width (`pill_body` is the capsule); `touch_min_size`; `Avatar` is a `Label` with hover sense.
- `bins/client/src/ui_session.rs` — the narrow header's two controls get the floor and word labels; the jump-to-latest overlay is 44 px tall with its offset and gap derived, not literal.
- `bins/client/src/ui_terminal.rs` — the tab strip's `×` and `+` get the floor and word labels.
- `bins/client/src/ui/sidebar.rs` — `+` and the dashed "New session" row take the floor at phone width.
- `bins/client/src/ui/screen_tests.rs` — `PHONE`, `composer_rect`, `phone_targets`, `assert_phone_floor`, `assert_clear_of_composer` and the four tests.
- `docs/decisions.md` — the dated entry for the decisions above (AGENTS.md).

## Decisions Made

See `docs/decisions.md` (2026-11-18, "The phone touch floor is one style step plus an enumerable list"). The two worth repeating:

- **AccessKit bounds come from the registered widget rect.** Mutating a `Response`'s rect would not have changed what the tree reports; the phone pill therefore gets a scope whose `min_rect` is the tall band, and the node hangs on the scope's response.
- **The composer's reference rect is the `TextInput`, and it has 51 px of slack.** Measured with the overlay mounted: overlay bottom 414, composer top 529. A 16 px arithmetic slip in the overlay lands inside the transcript, so the overlap assertion would not see *that* slip (it does see any control that actually reaches the input — verified by placing the overlay on it). Recorded in the test's comment and in `docs/decisions.md` rather than left as an implied claim.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] `Avatar` was a `Button` with a click sense, below the floor**
- **Found during:** Task 2, first run of the walk
- **Issue:** the walk reported three offenders, all avatars: the message header's 24 px badge (accessible name was the *initials*, "Y") and the top bar presence stack's 28 px badges ("Jonas", "Smutje, the agent"). None of them has a click action.
- **Fix:** `Avatar::show` allocates with `Sense::hover` and declares `Role::Label`; the accessible name is unchanged. The plan's rule — fix a non-target by not declaring it an input role, never by filtering it out of the walk — is what this follows.
- **Files modified:** `bins/client/src/ui/primitives.rs`
- **Verification:** the walk passes with the same exclusions it started with (`ScrollBar`, `Splitter` only), and `the_phone_glyph_controls_are_named_by_words` proves the header's two controls are named by words.
- **Committed in:** `21efd74`

**2. [Rule 2 - Missing Critical] The phone status bar's frame inset left only 40 px of content**
- **Found during:** Task 1, while sizing the pill
- **Issue:** the plan mounts the phone status bar at `TOUCH_TARGET`, but `status_frame`'s `margin_xy(P12, P2)` would leave 44 − 4 = 40 px for the content, clipping a 44 px pill (a control taller than its panel is painted over the composer above it).
- **Fix:** `status_frame(colors, phone)` drops the vertical inset at phone width; the desktop bar keeps §2.3's 2 px.
- **Files modified:** `bins/client/src/ui_main.rs`
- **Verification:** the pill's node reports 44 px in the walk; the composer/chrome assertion still passes.
- **Committed in:** `0b15ffb`

**3. [Rule 3 - Blocking] `egui::Context::style()` does not exist in 0.37**
- **Found during:** Task 1, compiling the new theme test
- **Issue:** the read side of `apply` is `Context::style_of(Theme)`; `Context::style()` was removed.
- **Fix:** the test reads `ctx.style_of(egui::Theme::Dark)`, which is the style `apply` writes with `set_theme(Dark)`.
- **Files modified:** `bins/client/src/theme.rs`
- **Verification:** the test passes.
- **Committed in:** `0b15ffb`

**4. [Rule 2 - Missing Critical, AGENTS.md] The decisions were recorded in `docs/decisions.md`**
- **Found during:** end of Task 3
- **Issue:** the plan's `files_modified` does not list `docs/decisions.md`, but AGENTS.md mandates recording every non-obvious decision.
- **Fix:** appended the dated entry; AGENTS.md takes precedence over the plan's file list.
- **Files modified:** `docs/decisions.md`
- **Verification:** entry present and dated; no code change.
- **Committed in:** `effd121`

### Out-of-scope, not fixed

- `mbx build -p smutje-client --target wasm32-unknown-unknown` warns `method patch_json is never used` (`bins/client/src/api.rs:702`). Pre-existing (recorded in plan 07's summary) and unrelated; the wasm build exits 0.
- The terminal tab's `render_terminal` allocates its grid with `Sense::click()` and no `WidgetInfo`, so it is a `Role::Unknown` node. It is several hundred px tall (it passes a floor check) and no fixture mounts a terminal, so the walk never sees it; Phase 9's sweep owns it.

---

**Total deviations:** 4 auto-fixed (2 missing critical, 1 blocking, 1 AGENTS.md-mandated record).
**Impact on plan:** the avatar fix is the only one that changed behaviour rather than geometry, and it is what makes the walk honest — without it the only way to a green test was an exclusion the plan forbids. No new files, no new dependencies, no scope creep.

## Issues Encountered

- **The wheel needs a settled harness.** The first version of the overlay half of the test sent the wheel on a fresh `Harness` and the ScrollArea dropped the delta (it consumes a wheel only when the pointer is over a rect it has already laid out), so the transcript stayed at the bottom and the overlay never mounted. One `settle` before the wheel fixes it — the same precondition `two_mounted_session_views_keep_focus_and_scroll_apart` already relies on.
- **The walk was verified in both directions.** Removing the `interact_size` phone step makes it fail with 11 offenders; restoring it makes it pass. Placing the jump-to-latest overlay on the composer makes `nothing_overlaps_the_composer` fail with the overlay and the composer rects in the message; the shipped placement passes. Both probes were reverted.
- **The overlap assertion's stated limit** (51 px of slack above the input) is documented in the test and the decisions file rather than left implicit; see Decisions Made.

## Authentication Gates

None.

## Threat Flags

None — no new network endpoint, auth path, file access pattern or trust-boundary schema. The three paths this plan touches are exactly T-04-24 (the walk's non-vacuity count), T-04-25 (composer geometry) and T-04-26 (the conditional floor with a 1440 assertion); T-04-27's four glyph controls now carry word labels, asserted in `the_phone_glyph_controls_are_named_by_words`.

## User Setup Required

None - no external service configuration required.

## Known Stubs

None. Every control this plan touched is wired to the action it already had; the only deliberate absence is a fixture that mounts a terminal, which is why the terminal tab strip's two labels are covered by code and the walk rather than by a name assertion (recorded above).

## Next Phase Readiness

- SESSION-09's geometry half is proven at 390×844 in both themes: plan 09 can add its seven-state matrix at the same size and reuse `phone_targets`/`assert_clear_of_composer`.
- The pattern to carry forward: a phone-size assertion walks the AccessKit tree, counts what it checked, names the offender, and never grows its exclusion list.
- Verified: `mbx test -p smutje-client theme::` (32), `mbx test -p smutje-client ui::` (152), `mbx test -p smutje-client ui::screen_tests::` (21), `mbx test --workspace` (54 result lines, all ok), `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings`, and the wasm32 builds for `smutje-protocol` and `smutje-client`.

---

*Phase: 04-session-interaction-and-shell*
*Completed: 2026-11-18*

## Self-Check: PASSED

- Files: all eight modified sources plus this SUMMARY exist on disk.
- Commits: `0b15ffb`, `21efd74`, `ce32802`, `effd121` are all ancestors of HEAD.
- Verification: `mbx test -p smutje-client theme::` (32 passed), `ui::` (152 passed), `ui::screen_tests::` (21 passed), `mbx test --workspace` (all ok), `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings`, and the wasm32 builds for `smutje-protocol` and `smutje-client` (exit 0, one pre-existing `patch_json` warning).
- Non-vacuity: removing the `interact_size` phone step fails the walk with 11 offenders; placing the overlay on the composer fails the overlap assertion. Both probes reverted.
