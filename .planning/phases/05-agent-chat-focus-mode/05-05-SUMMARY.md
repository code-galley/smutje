---
phase: 05-agent-chat-focus-mode
plan: 05
subsystem: ui
tags: [egui, frame-tests, phone, touch-targets, header-band, scroll-area, breadcrumb, falsifiability]

# Dependency graph
requires:
  - phase: 05-agent-chat-focus-mode
    provides: "05-01's focus route (44 px header, P8/P12 shell margins, the shared composer mount, the stacked sheet inside the transcript's ScrollArea), 05-02's ChatSidebar and context_label, 05-03's per-frame thinking openness, 05-04's focus_populated/orphan_result fixtures"
  - phase: 04-session-interaction-and-shell
    provides: "Harness/Capture, PHONE/phone_frame/phone_targets/assert_phone_floor/composer_rect, the seven-tab phone walk the per-tab non-vacuity style comes from"
provides:
  - "every_focus_hit_target_meets_the_touch_floor — two fixtures x two themes at 390x844, with a node floor and by-name guards for the composer's TextInput and each fixture's collapsed row"
  - "scroll_page_to_show — the one gesture helper the phone focus tests use, with the measured direction and the rect-into-frame predicate"
  - "the_phone_focus_header_compresses_and_never_overlaps — the P8-derived band, the single-line title inside it, a band sweep over interactive nodes, and the lower-bound first-row check at scroll offset zero"
  - "the_phone_composer_stays_pinned_while_the_sidebar_scrolls — one-ScrollArea proof by equal deltas, the composer/header pinned across four wheel passes, and the return-to-resting-offset check"
  - "the_phone_exit_is_the_breadcrumb_only — the 44 px crumb, the absent tab bar, a real Escape through handle_shortcuts, no Back/Close vocabulary, and the click landing on Screen::Session"
affects: [05-06 phase gate]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "A culled ScrollArea row still answers Capture::rect_of with its layout rect, so 'measured' means inside phone_frame(), not present in the tree"
    - "A scroll claim is proved by rect deltas that the wheel moves (equal deltas = one scroll area; zero deltas = pinned), never by asserting visibility after a wheel"
    - "A key claim is asserted through the handler that owns the key: frame_ui does not call handle_shortcuts, so the test calls it"

key-files:
  created: []
  modified:
    - bins/client/src/ui/screen_tests.rs

key-decisions:
  - "The collapsed row is measured after scroll_page_to_show scrolls it into the frame: a row 342 px above the viewport answers rect_of with a 44 px layout rect that no thumb can reach"
  - "The row is bounded above by TOUCH_TARGET + P8 as well as by the floor, because a 200 px band would clear a floor and swallow the transcript"
  - "The pinned-composer test uses strategy (b) of the two the brief allowed up front: it proves the wheel moves the page, but it asserts pinned-ness by zero deltas on the composer and header and adjacency by equal deltas on the sheet and transcript — not by a visibility the settled frame already had"
  - "The header test owns the phone band's contents; ui_agent_chat::tests::the_focus_header_is_exactly_44_px keeps the 44 px claim with the design's literal, so the phone test never restates it"
  - "the_phone_exit_is_the_breadcrumb_only drives app.handle_shortcuts before frame_ui; the plan's bare Escape press would have asserted that an unread key changes nothing"

requirements-completed: [CHAT-05, CHAT-01]

# Metrics
duration: ~85min
completed: 2026-11-21
---

# Phase 5 Plan 05: The phone pass — floor, header, pinned composer, one exit Summary

**The focus route's phone half is now four measured claims: every interactive node at 390×844 clears 44 px on both boxed presentations in both themes while the walk proves it measured the composer and the collapsed row by name; the 44 px header holds one line and its figure inside a band derived from `TOP_BAR + P8` with nothing straddling it and the first transcript row starting below it at scroll offset zero; the sheet and the transcript move by the same delta while the composer and header move by none across four wheel passes; and the breadcrumb is the only exit, 44 px tall, with Escape driven through the handler that actually owns the key.**

## Performance

- **Duration:** ~85 min
- **Tasks:** 3/3 (3 per-task commits; the last carries `mbx fmt`'s reflow of all three tasks' additions)
- **Files modified:** 1 (0 created)
- **New tests:** 4 (plus 2 helpers and 5 constants)
- **Suite:** 371 passed / 1 ignored → **375 passed / 1 ignored**

## Accomplishments

- `every_focus_hit_target_meets_the_touch_floor` walks `focus_populated` (an `edit` card with a live diff behind it) and `orphan_result` (a resolved `bash`) in both themes. All four passes measure **13** interactive nodes and every one is ≥44 px; the floor is `FOCUS_TARGET_FLOOR` = 11 (two below the measured count, the slack `phone_tab_floor` keeps) and the guards for `role TextInput, "Message"` and the fixture's `Expand edit …` / `Expand bash …` row run before any height.
- The collapsed row is scrolled into the frame first. `scroll_page_to_show` sends the reader's wheel — positive `y`, content motion toward earlier content, measured: one `+600` pass moves every row down by exactly 600 pt and a second brings the first row from `-48` to `156` — and stops on `phone_frame().contains_rect`, because a culled row's `rect_of` answer is a layout rect, not a target. The row is then bounded both ways: `≥ 44 − 0.5` and `≤ 44 + P8`.
- `the_phone_focus_header_compresses_and_never_overlaps` derives its band as `size::TOP_BAR + space::P8` through `crate::ui_agent_chat::HEADER_HEIGHT` (the phone `CentralPanel`'s margin, where Desktop and Compact use `P12`), measures the title's centre at 77.5 against 78 with the band `[[0,56]–[390,100]]`, keeps the title one line (20 pt) inside the band, sweeps every interactive node for band overlap, checks the first transcript row at 156 against `band.bottom()` 100, and requires `42% · $0.210` inside the band. The lower bound is the only bound: at `stick_to_bottom` a clipped row reports its layout rect above the viewport.
- `the_phone_composer_stays_pinned_while_the_sidebar_scrolls` asserts the honest invariant: `CONTEXT` and the first transcript row move by the **same** 600 pt delta (one `ScrollArea`, transcript above sheet), while the composer's `TextInput` and the header title move by **0.0** on all four edges across four passes; a second `+600` puts the first row inside the frame; two `-600` passes return the page to the offset `stick_to_bottom` gave it, so the first delta was a scroll and not a one-way jump.
- `the_phone_exit_is_the_breadcrumb_only` finds the session crumb at `[[268,0]–[483.6,44]]` inside the 48 px top bar, asserts its 44 pt height, proves the phone tab bar is absent on the route, presses Escape **through `app.handle_shortcuts`**, asserts no `Button` is named `Back`/`Close`, and clicks the crumb to land on `Screen::Session`.

## Task Commits

1. **Task 1: the focus floor walk — two fixtures, two themes, no vacuous pass** — `8d4d400` (test)
2. **Task 2: the header band and the pinned composer at 390** — `9e0ea74` (test)
3. **Task 3: the phone exit — a 44 px breadcrumb and an inert Escape** — `b73541d` (test; `mbx fmt --all`'s reflow of all three tasks amended in)

**Plan metadata:** the SUMMARY/STATE/ROADMAP commit.

## Files Modified

- `bins/client/src/ui/screen_tests.rs` — the phone-pass section (`:2736`): constants `FOCUS_FIRST_ROW` (`:2741`), `FOCUS_TITLE` (`:2744`), `FOCUS_FIGURE` (`:2747`), `FOCUS_TARGETS_MEASURED` (`:2756`), `FOCUS_TARGET_FLOOR` (`:2762`), `PAGE_STEP` (`:2770`), `page_pointer` (`:2773`); `scroll_page_to_show` (`:2791`); `every_focus_hit_target_meets_the_touch_floor` (`:2843`); `assert_did_not_move` (`:2911`); `the_phone_focus_header_compresses_and_never_overlaps` (`:2972`); `the_phone_composer_stays_pinned_while_the_sidebar_scrolls` (`:3088`); `the_phone_exit_is_the_breadcrumb_only` (`:3237`).

No production file is touched: `git show --stat` for the three commits lists that file alone.

## Decisions Made

- See frontmatter `key-decisions`. Each is argued at the code it governs; the two that change how a claim is written are the **wheel strategy** and the **Escape owner**, both below.

## Deviations from Plan

### The wheel strategy (strategy (b), with the assertions moved to the invariant)

- **The plan's pinned-composer steps** wheel three times with `vec2(0.0, -320.0)` and then assert `rect_of("CONTEXT").is_some()`. At 390 that gesture is a no-op (the page is already at `stick_to_bottom`) and the assertion is true with no gesture at all: 05-04 measured `CONTEXT` in the settled frame. Both halves would have passed while proving nothing.
- **Taken:** the brief's option (b), applied to the invariant rather than to a visibility. The test proves the wheel moves the page (`row_delta >= 100`, and the sheet's delta equals it within 1 pt), asserts the composer and header move by zero on all four edges, then wheels back and asserts the page returns to its resting offset. Direction, magnitude and both endpoints are measured; nothing claims a gesture that did not happen.
- **Consequence for `CONTEXT` "arriving":** it never arrives at 390 — it is already the fold's first block, with its rect at `78..100` and the viewport top at 100 (a touching clip makes the galley paint while nothing of it is visible). The honest statement is adjacency and shared motion, which is what D-54 actually claims.

### Plan prose that did not match the tree

- **The Escape half was vacuous as written.** `ClientApp::frame_ui` does not call `handle_shortcuts`; the owner is `eframe::App::ui` (`app.rs:1218`), which the harness never enters. A bare `harness.press(egui::Key::Escape, …)` therefore asserts that an unread key changes nothing — it passes on any code. `the_phone_exit_is_the_breadcrumb_only` now runs `app.handle_shortcuts(ui.ctx())` before `frame_ui`, the same prologue `app.rs:1317` uses, and the must-fail below proves the difference.
- **The header test does not restate the 44 px claim.** `ui_agent_chat::tests::the_focus_header_is_exactly_44_px` already bounds `HEADER_HEIGHT` from both sides with the design's own literal at Desktop. The phone test uses `HEADER_HEIGHT` only to place the band and assert its contents are inside it — so a change to `HEADER_HEIGHT` follows here and fails there, which is the right division.
- **The plan's `assert!(targets.len() >= FOCUS_TARGET_FLOOR)` and `assert_phone_floor(…, FOCUS_TARGET_FLOOR, measured)` are kept as two statements.** The explicit one prints every node name (so a vacuous walk reads as a list of what it did find); `assert_phone_floor` remains the single height walker for both routes.

### Sibling lane (reported, not fixed)

- **`ui_agent_chat::tests::focus_mode_opens_from_the_session_header_and_escape_does_not_close_it` has the same vacuity** at `ui_agent_chat.rs:1253`: it presses Escape through `frame_ui` only, so its "Escape must not close focus mode" half cannot fail. `ui_agent_chat.rs` is out of this plan's scope, so it is reported here rather than edited; the fix is the three-line `handle_shortcuts` prologue this plan's test now uses.

## Must-fail checks performed

Each inversion was applied, the named test run, the failure observed, and the file restored from a byte copy taken before the probe (`git diff --stat` matched the pre-inversion state each time).

1. **Drop the collapsed row's touch floor** (`ui_session.rs:1057`, `touch_min_size(ui).y.max(space::P24)` → `space::P24`) → `every_focus_hit_target_meets_the_touch_floor` FAILED at `screen_tests.rs:2892`:
   `focus_populated AgentChat 390×844 Dark: the collapsed row is 24.0 px tall, expected the 44 px floor and not a band taller than 52 px: [[8.0 278.0] - [382.0 302.0]]` — the row's real height, by the row the walk named.
2. **Let the header body outgrow its band** (`ui_agent_chat.rs`, `.exact_size(HEADER_HEIGHT)` → `.exact_size(HEADER_HEIGHT + 16.0)`) → `the_phone_focus_header_compresses_and_never_overlaps` FAILED at `screen_tests.rs:2996`:
   `the title must sit at the centre of the 44 px band starting at 56 (expected centre 78, band [[0.0 56.0] - [390.0 100.0]]), measured 85.5 — a header body taller than its band moves it` (the plan predicted 8 pt; observed 7.5).
3. **Draw the composer as page content** (`ui_agent_chat.rs`, the `Panel::bottom(("focus-composer", …))` block removed and `permissions_ui`/`composer_ui` called at the end of the `ScrollArea` closure) → `the_phone_composer_stays_pinned_while_the_sidebar_scrolls` FAILED at `screen_tests.rs:2931`:
   `"Message" moved on the first wheel: top 610.0 -> 1210.0 ([[17.0 610.0] - [373.0 654.0]] -> [[17.0 1210.0] - [373.0 1254.0]])`.
4. **Mount the phone tab bar on the focus route** (`ui_main.rs:70`, `if !full_screen` → `if true || !full_screen`) → `the_phone_exit_is_the_breadcrumb_only` FAILED at `screen_tests.rs:3281`:
   `the phone focus route must mount no Sessions tab — a tab bar beside the crumb would be a second exit` with `Sessions`, `Chat`, `Files`, `Editor`, `Terminal` in the text list.
5. **Make Escape navigate** (`app.rs`, `if ctx.input(|i| i.key_pressed(Key::Escape)) { self.router.go(Screen::Session) }` next to the real handler) → the same test FAILED at `screen_tests.rs:3301`:
   `Escape must not leave focus mode … left: Session, right: AgentChat`. This probe is what proves deviation 2's `handle_shortcuts` prologue is load-bearing: without it the same probe leaves the test green.

## Issues Encountered

- The first run of the exit test passed **with the Escape probe installed**, which is how the vacuity in deviation "The Escape half was vacuous as written" was found. `mbx` also needed a `touch` on `app.rs` before it recompiled, which briefly hid it.
- Nothing else: the four tests were green on their first honest run, and no production file was edited by this plan.

## Verification

Every command ran through `mbx`, from `/Users/scheffel.m/workspace/smutje`.

| Command | Result |
|---|---|
| `mbx test -p smutje-client ui::screen_tests::every_focus_hit_target_meets_the_touch_floor` (Task 1) | exit 0 — 1 passed |
| `mbx test -p smutje-client ui::screen_tests::` (Task 1) | exit 0 — 35 passed, 1 ignored |
| `mbx test -p smutje-client ui::screen_tests::the_phone_focus_header_compresses_and_never_overlaps` (Task 2) | exit 0 — 1 passed |
| `mbx test -p smutje-client ui::screen_tests::the_phone_composer_stays_pinned_while_the_sidebar_scrolls` (Task 2) | exit 0 — 1 passed |
| `mbx test -p smutje-client ui::screen_tests::` (Task 2) | exit 0 — 37 passed, 1 ignored |
| `mbx clippy -p smutje-client --all-targets -- -D warnings` (Task 2) | exit 0 |
| `mbx test -p smutje-client ui::screen_tests::the_phone_exit_is_the_breadcrumb_only` (Task 3) | exit 0 — 1 passed |
| `mbx test -p smutje-client ui::screen_tests::` (Task 3) | exit 0 — 38 passed, 1 ignored |
| `mbx fmt --all` then `mbx fmt --all -- --check` | exit 0 |
| `mbx clippy -p smutje-client --all-targets -- -D warnings` (final) | exit 0 |
| `mbx test -p smutje-client` (full) | exit 0 — **375 passed, 0 failed, 1 ignored** (baseline 371 + this plan's 4) |
| `mbx build -p smutje-client --target wasm32-unknown-unknown` | exit 0 |

## New test names and what they assert

- `every_focus_hit_target_meets_the_touch_floor` — 4 passes (`focus_populated`/`orphan_result` × Dark/Light), each: ≥11 of 13 measured nodes, a `role TextInput, "Message"` target, the fixture's collapsed row present and 44.0 pt tall within `[43.5, 52]`, and every target ≥43.5 pt. Catches the 04-VERIFICATION gap in focus form: a floor that passes on shell chrome while a boxed presentation's row is 24 px.
- `the_phone_focus_header_compresses_and_never_overlaps` — both themes: title centre within 4 pt of the P8-derived band's centre, title inside the band at ≤28 pt tall, no interactive node straddling `[56,100]`, first transcript row at ≥99 at scroll offset zero, and `42% · $0.210` inside the band. Catches a body that outgrew its band, a wrapped title, a control in the band, a header that lost its figure, and content drawn up into the band.
- `the_phone_composer_stays_pinned_while_the_sidebar_scrolls` — both themes: sheet and transcript move by the same ≥100 pt delta; composer and title move by 0.0 on all four edges on the first wheel, at the top of the page, and wheeling back down; two `+600` passes put the first row inside the frame; two `-600` passes restore the resting offset. Catches a composer inside the scroll area, a scrolling header, and a sheet mounted outside the page.
- `the_phone_exit_is_the_breadcrumb_only` — one theme: the session crumb is in the top bar and ≥43.5 pt tall, no `Sessions`/`Chat`/`Files` tab paints, a real Escape through `handle_shortcuts` leaves the route on `AgentChat`, no `Button` is named `Back` or `Close`, and clicking the crumb lands on `Screen::Session`. Catches an Escape that goes home and a back affordance beside the breadcrumb.

## Known Stubs

None. No fixture was added, no value is faked, and every constant is a measurement recorded beside its assertion.

## Next Phase Readiness

- 05-06's phase gate can quote all four names as CHAT-05's phone evidence and run `mbx test -p smutje-client` from a green 375/0/1.
- Two reports for the gate: `ui_agent_chat.rs:1253`'s Escape half is vacuous (this plan's test shows the fix), and `CONTEXT` at 390 sits at the fold's first block with a rect that touches the viewport top — so any future "the sheet arrived" phrasing should be stated as adjacency, not visibility.
- CHAT-05 and CHAT-01 are re-exercised here; both were already complete, and 05-06 is the last plan of the phase.

---

*Phase: 05-agent-chat-focus-mode*
*Completed: 2026-11-21*

## Self-Check: PASSED

- `bins/client/src/ui/screen_tests.rs` is the only source file in the three per-task commits (`git show --stat` for `8d4d400`, `9e0ea74`, `b73541d`).
- The four tests exist at `screen_tests.rs:2843`, `:2972`, `:3088`, `:3237`; the two helpers at `:2791` and `:2911`.
- `mbx test -p smutje-client` 375/0/1, `mbx clippy -p smutje-client --all-targets -- -D warnings`, `mbx fmt --all -- --check` and `mbx build -p smutje-client --target wasm32-unknown-unknown` all exit 0.
