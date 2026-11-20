---
phase: 05-agent-chat-focus-mode
plan: 02
subsystem: ui
tags: [egui, focus-mode, sidebar, honest-absence, context-window, panel, frame-tests, falsifiability]

# Dependency graph
requires:
  - phase: 05-agent-chat-focus-mode
    provides: "05-01's focus route (agent_chat_route, focus_header, focus_column, HEADER_HEIGHT, COLUMN_MAX), the Density-parameterised painter, and selected_model_row widened to pub(crate)"
  - phase: 03-session-transcript
    provides: "chat_stream::items and ui_session::chat_items_ui, the one painter this route reuses"
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "LayoutClass::from_width, Harness/Capture (rect_of, texts, shapes, wheel), fixtures::mid_stream"
provides:
  - "ui::chat_sidebar: NOT_REPORTED, HEADINGS, Row/Section, model_window, context_percent, context_label, context_rows, running_rows, modified_rows, ChatSidebar"
  - "the 44 px header's one figure (42% · $0.210 or context not reported) and its absent Share control (D-45)"
  - "the five-section fact sheet as a 300 px right panel at Desktop and stacked in the transcript's scroll area below it (D-51, D-54)"
  - "short_device_id: a known device id stays a fact when the device list has not loaded"
  - "five frame tests and three component tests, each with a demonstrated failure mode"
affects: [05-04 fixtures/screen tests, 05-05 phone pass, 05-06 phase gate]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "A figure and its absence are one pure function: context_label/context_rows take the same Option<u64> window, so the header and the Context section cannot disagree"
    - "Row.tone is the single switch between a live claim (dot + word) and words only; the words-only paint arm calls no dot painter, so a blind row cannot reach StatusDot"
    - "The denominator belongs to the model that spent the tokens: model_window reads usage before it reads the selection, and never falls back across the two (D-45)"
    - "Placement is a panel created before the column it must confine, or a block appended inside the transcript's own scroll area — never a second column below Desktop"

key-files:
  created:
    - bins/client/src/ui/chat_sidebar.rs
  modified:
    - bins/client/src/ui/mod.rs
    - bins/client/src/ui_agent_chat.rs

key-decisions:
  - "model_window is computed once in agent_chat_route and handed to focus_header, so 'one call to model_window' is literal rather than two agreeing calls"
  - "ChatSidebar::new enforces D-52's one-line floor at the section seam, so a caller that passes vec![] cannot paint a bare heading"
  - "ChatSidebar::sections() is #[cfg(test)]: it exists for the order/tone tests and would otherwise be dead code in the binary, which -D warnings refuses"
  - "The header keeps horizontal_centered (05-01's finding), not the plan's literal horizontal: horizontal allocates 24 pt and would move the title 13 pt off the band's centre"
  - "short_device_id(&DeviceId) is a local helper, not ui_main::short_id widened: the two shorten different things for different callers"
  - "The sheet is only mounted at Desktop; below it the same value is moved into focus_column and painted at the end of the scroll area, so both the conversation and the sheet share one scroll (D-54)"

requirements-completed: [CHAT-02]

# Metrics
duration: ~65min
completed: 2026-11-20
---

# Phase 5 Plan 02: The honest figure and the five-section fact sheet Summary

**The focus header now carries one figure that is either a real measurement (`42% · $0.210`, from the window of the model that spent the tokens) or the words `context not reported` — never `0%`, never a guess — and the 300 px fact sheet ships all five D-51 sections, with LSP/MCP and presence reading `not reported` in words and painting no dot, because a dot is a live claim neither section can make.**

## Performance

- **Duration:** ~65 min
- **Started:** 2026-11-21T00:11Z (first commit of Task 1)
- **Completed:** 2026-11-21T00:45Z
- **Tasks:** 3/3
- **Files modified:** 3 (1 created, 2 modified)

## Accomplishments

- `ui/chat_sidebar.rs` is the single source of both the header figure and the sidebar rows. Seven table tests cover every figure and every absence without a frame.
- `model_window` attributes the denominator to the model that spent the tokens: `usage.total_tokens() > 0` selects `last_model`, and only a session with no usage consults the selection. An unresolvable `last_model` returns `None` instead of borrowing another model's window.
- `context_label` prints `42% · $0.210`, `42% · cost not reported`, or `context not reported`; `format_cost` is reused rather than re-implemented, and no `%` is ever printed without a window.
- `context_rows`, `running_rows` and `modified_rows` fall back to exactly one `Row::not_reported()` with `tone: None`; `Offline` maps to `StatusTone::Idle` (§2.1), never `Bad`.
- `ChatSidebar` paints D-51's five headings in the design's order always, with the dot reachable only from the `Some(tone)` arm.
- `ui_agent_chat.rs` wires the figure into the 44 px band (`horizontal_centered`, right-to-left figure) and mounts the sheet as `Panel::right("smutje-focus-side").exact_size(300.0)` before the column at Desktop, or appends it inside the transcript's scroll area below Desktop.
- The centring assertion now measures against the sheet's own left edge; a viewport-centred column is 150 px off and fails.
- Share is absent: no text and no AccessKit name contains `hare`.

## Task Commits

1. **Task 1: the fact sheet — pure builders for the header figure and the three real sections** — `2369dd4` (feat)
2. **Task 2: the component — five sections, dots only where a tone says so** — `b60df06` (feat)
3. **Task 3: wire the header figure and the sidebar, and re-base the centring assertion** — `9bb2654` (feat)

**Plan metadata:** see the final `docs(05-02)` commit (SUMMARY, STATE, ROADMAP, REQUIREMENTS).

## Files Created/Modified

- `bins/client/src/ui/chat_sidebar.rs` **(created)** — `NOT_REPORTED` (`:26`), `HEADINGS` (`:35`), `Row` (`:48`) with `fact`/`live`/`not_reported` (`:58`/`:67`/`:76`), `Section` (`:83`), `model_window` (`:107`), `context_percent` (`:136`), `context_label` (`:157`), `context_rows` (`:174`), `running_rows` (`:208`), `modified_rows` (`:234`), `cost_phrase` (`:253`), `ChatSidebar` + `new`/`section`/`sections`/`show` (`:266`-`:340`), and the test module (`:385`-`:740`).
- `bins/client/src/ui/mod.rs` — `pub mod chat_sidebar;` in alphabetical position (`:17`).
- `bins/client/src/ui_agent_chat.rs` — `SIDEBAR_WIDTH` (`:33`), the route's window computation (`:58`), `focus_header` call (`:64`), device-label fallback (`:70`), the diffs slice (`:94`), `ChatSidebar::new` (`:95`), the placement branch + `Panel::right` (`:107`-`:124`), `focus_header(…, window)` and its figure (`:155`, `:165`), the right-to-left figure (`:197`), `focus_column(…, stacked_sidebar)` (`:211`) and the stacked block (`:263`-`:269`), `short_device_id` (`:277`).

## Decisions Made

- See frontmatter `key-decisions`. Each is argued in the comment that governs it.
- The plan's "one call to `context_label` for the header and one `ChatSidebar::new` for the panel" is satisfied by computing `window` once in the route: the header receives it rather than recomputing it.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The module declaration has to land with Task 1, not Task 2**
- **Found during:** Task 1's verify (`mbx test -p smutje-client ui::chat_sidebar::` would have filtered 0 tests)
- **Issue:** The plan gives `ui/mod.rs` to Task 2, but without `pub mod chat_sidebar;` the Task 1 file is not compiled at all, so its stated verification command is vacuous.
- **Fix:** `pub mod chat_sidebar;` moved into the Task 1 commit. Task 2 then only added the component.
- **Files modified:** `bins/client/src/ui/mod.rs`
- **Verification:** `mbx test -p smutje-client ui::chat_sidebar::` reported `7 passed` in Task 1 and `10 passed` in Task 2.
- **Committed in:** `2369dd4`

**2. [Rule 3 - Blocking] Task 1 and Task 2 cannot pass `clippy -D warnings` before Task 3 wires the module**
- **Found during:** Task 1's clippy gate
- **Issue:** `bins/client` is a binary crate, so `pub(crate)` items nothing in the production half calls are `dead_code`. Between Task 1 and Task 3 the builders and the component legitimately have no caller, and clippy reports 12 then 14 `dead_code` errors — all of them in this module, none of them a correctness lint.
- **Fix:** No suppression was added (`#[allow(dead_code)]` would have been a permanent hole). Task 3's wiring is the fix, and the final gate is clean. The two intermediate commits are therefore not individually clippy-clean; the third is.
- **Files modified:** none beyond the plan's
- **Verification:** `mbx clippy -p smutje-client --all-targets -- -D warnings` exits 0 after Task 3 (and the only errors before it were `never used`/`never constructed` in `chat_sidebar.rs`).
- **Committed in:** `9bb2654` (resolves it)

**3. [Rule 2 - Missing Critical] D-52's one-line floor is enforced at the section seam**
- **Found during:** Task 2 (the component's contract)
- **Issue:** `ChatSidebar::new` as specified copies the caller's row vector straight into `Section`, so a caller passing `vec![]` paints a heading with nothing under it — the exact "empty feature" reading D-52 forbids — while `Section.rows` is documented as never empty.
- **Fix:** a private `ChatSidebar::section` applies the fallback (`vec![Row::not_reported()]`), so the invariant is true at the seam rather than merely promised. The plan's must_haves already name `the_five_sections_ship_in_this_order` as a proof of the one-line rule; this makes that test actually assert it.
- **Files modified:** `bins/client/src/ui/chat_sidebar.rs`
- **Verification:** `the_five_sections_ship_in_this_order` builds the sidebar from three empty vectors and asserts all five sections are exactly `[Row::not_reported()]`.
- **Committed in:** `b60df06`

### Plan prose that did not match the tree

- The plan writes `ui.horizontal` for the header row and `Panel::top(…).show(ui, …)`; the shipped 05-01 header uses `ui.horizontal_centered` because egui 0.37's `horizontal` allocates only `interact_size.y` (24 pt) and sits at the band's top. `horizontal_centered` was kept — `the_focus_header_is_exactly_44_px` still measures it — and only the figure block was added inside it. `.show(ui, …)` was already correct.
- `short_device_id` is called with `&id` rather than `id`: `DeviceId` is `Copy`, and the chain yields an owned value, so the plan's literal call does not type-check against the plan's own signature.
- The plan's `ChatSidebar::sections()` is `#[cfg(test)]`. In a binary crate an accessor only a test reads is `dead_code`, which `-D warnings` refuses; the tests are in the same module, but the accessor is kept as the named surface and gated rather than deleted.

### Sibling lane (observed, not touched)

- `ui_session.rs`, `ui/thinking_block.rs`, `ui/gallery.rs`, `ui/fixtures.rs`, `ui/screen_tests.rs` and `chat_stream.rs` were left alone. The concurrent 05-03 lane committed `5a73852` between this plan's Task 2 and Task 3 commits; its earlier SUMMARY recorded my module's intermediate `dead_code` clippy state, which Task 3 resolves.
- `animation-sample/` is an untracked directory that was already present and is not mine; it was not staged.

## Must-fail checks performed

Each inversion was applied, the named test run, the failure observed, and the code restored (the restored tree is byte-identical: `git diff` showed only the intended Task 3 file).

1. **Header paints nothing when the window is absent** (`ui.label(figure)` → `if window.is_some() { … }`) → `the_focus_header_reports_context_or_says_it_is_not_reported` failed at the absent half: `mid_stream AgentChat without a window: signature "context not reported" is absent from the frame`. Also proves the phrase is header-only: the sheet prints `not reported`, never `context not reported`.
2. **Sheet mounted as a right panel at every width** (`layout == Desktop` → an always-true condition) → `the_sidebar_sits_right_of_the_column_at_desktop_and_below_it_at_phone` failed with `at 390 px … sheet left 96 against composer left 25`, and `the_compact_focus_frame_stacks_and_paints_no_context_strip` failed with `at 800 px … sheet left 502 against composer left 29`.
3. **Route renders the session screen instead of the focus route** (`app.router.go(Screen::AgentChat)` → `Screen::Session` in the Compact case) → the same test failed with `must mount no context strip or drawer, found the FILES control`, listing `EDITOR`, `DIFF`, `JJ`, `TODO` beside it. This is the falsifiable half the seeded `context_overlay_open` exists for.
4. The pure tables are their own inversions: resolving the selection before `last_model` fails `model_window_follows_the_model_that_spent_the_tokens`' second case, `Offline → Bad` fails `running_rows_name_the_device_and_the_state`, and any `0%` fails the `%`-free assertion in `context_label_says_not_reported_without_both_halves`.

## Issues Encountered

- One clippy lint fired in the new test code (`manual_contains`: `iter().any(|t| *t == upper)`), fixed to `texts.contains(&upper)` before the Task 2 commit.
- A `[Rule 3]`-class type error (`short_device_id(id)` with an owned `DeviceId`) was fixed with `&id` inside Task 3.
- `mbx fmt --all` was deliberately not run while `ui_session.rs` carried another lane's uncommitted work; `rustfmt --check` was run on this plan's files instead, and the workspace-wide check was clean by the end (the other lane had formatted it).

## Verification

Every command ran through `mbx`, from `/Users/scheffel.m/workspace/smutje`.

| Command | Result |
|---|---|
| `mbx test -p smutje-client ui::chat_sidebar::` (Task 1) | exit 0 — 7 passed, 0 failed |
| `mbx test -p smutje-client ui::chat_sidebar::` (Task 2) | exit 0 — 10 passed, 0 failed |
| `mbx test -p smutje-client ui::` (Task 2) | exit 0 — 172 passed, 1 ignored |
| `mbx test -p smutje-client ui_agent_chat::` (Task 3) | exit 0 — 16 passed, 0 failed |
| `mbx fmt --all -- --check` | exit 0 |
| `mbx clippy -p smutje-client --all-targets -- -D warnings` | exit 0 |
| `mbx test -p smutje-client` (full) | exit 0 — 362 passed, 0 failed, 1 ignored (baseline 344 + this plan's 14 + 05-03's 4) |
| `mbx build -p smutje-client --target wasm32-unknown-unknown` | exit 0 (a forced content change recompiled the crate in 2.1 s, so the target does cover the new module) |

## New test names and what they assert

**`ui::chat_sidebar::tests` (10)**

- `context_label_says_not_reported_without_both_halves` — four rows (no usage, no window, both halves, no cost) plus "the absence contains no `%`". Catches `0%` and `$—` standing in for a figure.
- `context_percent_rounds_to_the_nearest_whole` — 84 000/200 000 → 42, 199 600/200 000 → 100 (rounds, not truncates), 0 tokens → `None`, 0 window → `None`.
- `context_rows_report_used_max_percent_and_cost` — the exact three strings `84.0k of 200.0k tokens`, `42% of window`, `spent $0.210`, and `cost not reported` when the usage carried none.
- `model_window_follows_the_model_that_spent_the_tokens` — six rows. The load-bearing one is selection B + `last_model` A + usage > 0 → A's window; also an unresolvable `last_model` → `None`, usage with no `last_model` → `None`, unloaded models → `None`.
- `a_section_with_nothing_to_report_keeps_one_plain_line` — the three answerable builders each return **exactly** `[Row::not_reported()]` with `tone: None`. Catches an empty section and a two-line one.
- `running_rows_name_the_device_and_the_state` — online/busy/offline words and tones, `Offline == Idle` (not `Bad`), device-without-state → one plain row, state-without-device → `not reported` then the live word, neither → one plain row.
- `modified_rows_count_the_live_diffs` — empty → one plain row; `crates/sync/src/push.rs +4 −1`; caller order preserved.
- `the_five_sections_ship_in_this_order` — headings equal `HEADINGS` exactly, length five, and an empty-row sidebar still paints one plain line per section. Catches a dropped or reordered section.
- `the_blind_sections_carry_no_status_tone` — sections 2 and 4 are `[Row::not_reported()]` with no tone, both for an all-absent sidebar and for one with real Context/Running-on/Modified data, plus a control assertion that section 1 *does* carry a tone. Catches a dot on a blind section and a vacuous "nothing has a tone".
- `a_tone_less_sidebar_paints_no_dot` — a frame at 320×260: a blind sidebar's `shapes == text_shapes`, one toned row adds exactly one non-text shape over the measured blind baseline, all five uppercased headings are painted, and no captured text contains `●`. Both dot routes (painted circle, glyph) are covered.

**`ui_agent_chat::tests` (4 new, 1 re-based)**

- `the_focus_column_is_clamped_and_centred` (re-based) — still clamps to 880 px from both sides, and now asserts `|composer.centre.x − sidebar.left/2| ≤ 40`; a viewport-centred column (720 vs 570) fails.
- `the_sidebar_sits_right_of_the_column_at_desktop_and_below_it_at_phone` — Desktop: `sidebar.left > composer.right`. Phone 390×844: scrolls until `CONTEXT` is on screen, then asserts the sheet starts at the composer's gutter (±40), so a second column or an off-screen sheet fails.
- `the_compact_focus_frame_stacks_and_paints_no_context_strip` — 800×900 asserts the class, asserts the premise on `Screen::Session` (`FILES` and, with the drawer seeded open, `TODO` both paint), then on `Screen::AgentChat` with `context_overlay_open = true` asserts `FILES`/`EDITOR`/`DIFF`/`JJ`/`TODO` paint no rect and no label, the sheet stacks at the column's gutter, and the header title and composer input still paint.
- `the_focus_header_reports_context_or_says_it_is_not_reported` — seeds a 200 k `ModelInfo`, the session's model row and a `Usage` event of 70 k+14 k/$0.21; asserts `42% · $0.210` is painted **inside the 44 px band**, then on the untouched fixture asserts `context not reported` is in the band and no captured text contains `%`.
- `the_focus_header_offers_no_share_control` — the title is present (so the frame is the focus frame), then no captured text and no AccessKit `label`/`value` contains `hare`.

## Known Stubs

None. Every row is either a resolved fact or `not reported`; nothing is hardcoded to satisfy a frame, and the two sections with no backend state their absence in words by design (D-51/D-52), which is the feature rather than a placeholder.

## Next Phase Readiness

- 05-04 can now extend `fixtures.rs` with populated and sparse sidebar states: `ChatSidebar::new` takes plain `Row`s, so a fixture only needs to hand it rows.
- 05-05/05-06 can assert the phone pass against the stacked sheet without new geometry: the sheet is inside the transcript's scroll area, and `wheel_until_sidebar` is the local pattern for reaching it.
- No protocol change, no new fetch, and no new persisted state: the route reads `SessionState`, `SettingsState.models` and `settings_data.devices` and nothing else.

---
*Phase: 05-agent-chat-focus-mode*
*Completed: 2026-11-20*

## Self-Check: PASSED

Verified after writing: `bins/client/src/ui/chat_sidebar.rs` exists; commits `2369dd4`, `b60df06`, `9bb2654` are in `git log`; `mbx clippy`, `mbx test -p smutje-client`, `mbx build --target wasm32-unknown-unknown` and `mbx fmt --all -- --check` all exited 0.
