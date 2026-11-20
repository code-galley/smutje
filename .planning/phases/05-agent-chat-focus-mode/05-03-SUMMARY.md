---
phase: 05-agent-chat-focus-mode
plan: 03
subsystem: ui
tags: [egui, thinking-block, collapsing-header, egui-memory, frame-tests, falsifiability]

# Dependency graph
requires:
  - phase: 05-agent-chat-focus-mode
    provides: "05-01's Density-parameterised chat_items_ui/paint_item, the one painter both routes call (D-47), and the focus route built on it"
  - phase: 03-session-transcript
    provides: "chat_stream::{items, ItemKey} (D-38, D-39): the part-keyed row list the painter walks"
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "Harness::settle/click, Capture::texts/label_center, and fixtures::mid_stream"
provides:
  - "ui::thinking_block::ThinkingBlock::open(bool) — an input, not a default — and show() returning the header Response"
  - "ui::thinking_block::thinking_open(user, automatic): the pure ownership rule"
  - "ui_session::paint_item's Thinking arm: per-frame automatic = is_last_item && streaming, egui temp memory keyed by Id::unique((\"thinking-open\", ItemKey)), and the click that records the choice"
  - "three frame tests that render one app across frames and prove the re-derivation, the reader's ownership and the empty relaunch"
affects: [05-04, 05-05, 05-06 phase gate]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Openness is an input re-derived every frame, never a widget default: egui's default_open latches the first frame the header exists (D-53)"
    - "Per-part UI state in egui temp memory keyed by an absolute Id::unique(ItemKey), identical to D-50's collapsed rows and never in Persisted"
    - "A frame test that must cross an animated CollapsingHeader settles until the body leaves the frame (bounded), because a single settle reads the clip mid-collapse"

key-files:
  created: []
  modified:
    - bins/client/src/ui/thinking_block.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/ui/gallery.rs

key-decisions:
  - "Id::unique((\"thinking-open\", ItemKey)) rather than the plan's Id::new: Id::new is #[deprecated] in egui 0.37 and is literally Id::unique (05-01 hit the same wall for D-50)"
  - "The memory id is absolute, not ui.make_persistent_id: the route's push_id(screen) would key the session screen and focus mode apart, and D-53 says the choice survives a session switch"
  - "The click writes !open, the inverse of what was painted, so a first click on an auto-opened block closes it instead of being swallowed"
  - "The close assertion settles up to 30 passes: CollapsingHeader animates its height (0.2 s ≈ 12 passes at the harness's 1/60 s), so one settle would read a correct close as still open"

requirements-completed: [CHAT-03]

# Metrics
duration: ~55min
completed: 2026-11-20
---

# Phase 5 Plan 03: Thinking auto-collapse — the block follows the frame Summary

**A reasoning block now closes itself when the answer starts, because openness became an input the screen re-derives every frame from `(the reader's remembered click, is_last_item && streaming)` — keyed by the part id in egui temp memory, so both routes agree, the reader can overrule the rule forever within the process, and a relaunch starts collapsed.**

## Performance

- **Duration:** ~55 min
- **Started:** 2026-11-20T22:17Z (first read pass)
- **Completed:** 2026-11-20T23:12Z
- **Tasks:** 3/3
- **Files modified:** 3 (0 created)

## Accomplishments

- `ThinkingBlock` no longer decides anything: `default_open(bool)` became `open(bool)` (documented as "this frame"), `show` passes `.open(Some(self.open))` and returns `header_response`. `thinking_summary` and its test are untouched.
- The pure rule `thinking_open(user, automatic)` sits beside the component with a four-row table: both directions of a user's choice beat the rule, and `None` falls through to it.
- `paint_item`'s `Thinking` arm destructures the `key` and derives `automatic = is_last_item && self.session.is_streaming()` on every frame, reads the reader's choice from `ui.data(get_temp)` under `Id::unique(("thinking-open", key))`, paints `thinking_open(...)`, and writes `!open` back on `header.clicked()`. Nothing is written to `self.persisted`; no `SessionState` or `ClientApp` flag was added.
- The gallery's sample migrated to `.open(true)` with no other change, so its rendering is unchanged.
- Three frame tests on one `Harness` each (never two apps), sharing `thinking_then_answer` / `start_the_answer` / `commit_the_second_answer`, and asserting on the unique **body** text — never on `"Thinking"`, which paints in both states.

## Task Commits

1. **Task 1: `open` becomes an input — the component stops deciding** — `dd1efb5` (feat)
2. **Task 2: the painter owns the decision — per-frame rule, per-part memory, one click** — `e40f4f7` (feat)
3. **Task 3: the frame tests that fail if the rule latches** — `ae61a9d` (test)

## Files Created/Modified

- `bins/client/src/ui/thinking_block.rs` — `open` field/method (`:22`, `:50`), `show -> Response` (`:60`), `thinking_open` (`:93`), its table test (`:128`), and the module-header paragraph naming the component as a presentation of the screen's decision.
- `bins/client/src/ui_session.rs` — the `Thinking` arm (`:877-912`): `automatic` (`:895`), the absolute id (`:900`), the memory read (`:901`), `thinking_open` (`:902`), the header response (`:903`), the write-back (`:906`). Test module: constants and helpers (`:2009-2140`), the three tests (`:2144`, `:2183`, `:2240`).
- `bins/client/src/ui/gallery.rs` — the sample's `.open(true)` (`:430`).

## Decisions Made

- See frontmatter `key-decisions`. Each is argued in the comment that governs it, and the two egui facts (`Id::new` deprecation, the collapse animation) are recorded below as deviations rather than as new policy.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Task 1 could not compile without touching the one `default_open` caller**
- **Found during:** Task 1's verify (`mbx test -p smutje-client ui::thinking_block::` → `error[E0599]: no method named 'default_open' found`)
- **Issue:** The plan gives Task 1 `thinking_block.rs` + `gallery.rs` and Task 2 `ui_session.rs`, but `ui_session.rs:894` is the crate's only `default_open` caller, so removing the method broke the build before Task 2 could land. Task 1's own verification command is therefore unreachable in that file split.
- **Fix:** Task 1 carried the one-line migration `ThinkingBlock::new(text).open(is_last_item && self.session.is_streaming())` (behaviourally the old rule, without the latch, and with no memory yet); Task 2 replaced it with the full arm. Both commits build.
- **Files modified:** `bins/client/src/ui_session.rs`
- **Committed in:** `dd1efb5` (bridge) / `e40f4f7` (replaced)

**2. [Rule 3 - Deprecated API] `egui::Id::new` cannot compile under `-D warnings`**
- **Found during:** Task 2 clippy (`error: use of deprecated associated function egui::Id::new`)
- **Issue:** The plan's snippet specifies `egui::Id::new(("thinking-open", key))`; `Id::new` is `#[deprecated]` in egui 0.37 (`id.rs:101`) and forwards to `Id::unique`.
- **Fix:** `egui::Id::unique(("thinking-open", key))` — identical id and semantics, and the same substitution 05-01 made for D-50 (`focus-row-open`). The comment names the deprecation so it is not "fixed" back.
- **Files modified:** `bins/client/src/ui_session.rs`
- **Committed in:** `e40f4f7`

**3. [Rule 1 - Bug in the plan's test recipe] One `settle` after the close reads the animation, not the decision**
- **Found during:** Task 3, before writing the assertions (`CollapsingHeader` animates `openness`)
- **Issue:** The plan's step "settle the same harness again; assert the reasoning text is gone" assumes the body disappears within `Harness::settle`'s three passes. `CollapsingHeader::show_body_unindented` paints the body for any `openness > 0.0`, and `ctx.animate_bool_responsive` uses `style.animation_time` = 0.2 s (`style.rs:1550`) — ~12 passes at the harness's `predicted_dt` of 1/60 s — so a correct close still paints the body on the third pass. Asserting absence after one `settle` would fail a correct implementation.
- **Fix:** `settle_until_thinking_is_gone(harness, app, because)` settles until the body text leaves the frame, capped at 30 settles (~2 simulated seconds) and panics with `because` if it never does. The cap is the falsifiability seam: with the rule latched the body never leaves and the test fails *there*, naming the rule. The plan's intent ("assert the reasoning text is gone") is unchanged; only the number of frames needed to observe it is honest.
- **Files modified:** `bins/client/src/ui_session.rs`
- **Committed in:** `ae61a9d`

### Plan prose that did not match the tree

- The plan's Task 3 verify `mbx test -p smutje-client ui_session::thinking` matches **0** tests: no test path contains `ui_session::thinking` (the module is `ui_session::tests::…`). The new tests were run as `mbx test -p smutje-client thinking` plus each full name; the named filters in the plan's `<verification>` (`ui_session::`) do match.
- The plan dates `a_streaming_thinking_block_opens_and_a_finished_one_does_not` at `ui_session.rs:1642-1690`; in this tree it is at `:1937-2002`. It was left untouched as instructed, and it still passes — which is the point: it renders two separate apps, so it never saw the latch.

### Sibling lane (not mine, reported not fixed)

- `mbx clippy -p smutje-client --all-targets -- -D warnings` now fails with 16 errors, **every one in `bins/client/src/ui/chat_sidebar.rs`** (unused imports, `SIDEBAR_WIDTH`/`HEADINGS`/`Section`/`ChatSidebar` never used) — the concurrently running 05-02 lane's module, which is committed but not yet wired into a route. Zero errors point at this plan's three files; clippy was clean for them when it last ran over a tree their module could compile (`Finished dev profile` after Task 2).

## Must-fail checks performed

Each inversion was applied, the named test run, the failure observed, and the file restored (verified by `grep` before committing).

1. **Restore `default_open`** (`.open(Some(self.open))` → `.default_open(self.open)` in `thinking_block.rs`) → `the_automatic_rule_is_re_evaluated_every_frame` failed at `ui_session.rs:2132`:
   `the answer started, so the automatic rule must close the block: the reasoning body is still painted after 30 settles`. This is the latch the plan exists to remove.
2. **Ignore the user's choice** (`thinking_open` → `let _ = user; automatic`) → `a_thinking_block_the_user_opened_stays_open_when_the_answer_starts` failed at `ui_session.rs:2198`:
   `a click on the closed header must open the body: [ …, "Here is the plan.", …, "Thinking", … ]` (the body text is absent, the answer is present).
3. **Drop the write-back** (`if header.clicked()` → `if false && header.clicked()`) → the same test failed at the same line with the same message: the click opens nothing.
4. **Force the rule open** (`let automatic = true`) → `a_relaunched_app_starts_with_every_thinking_block_collapsed` failed at `ui_session.rs:2243`:
   `a relaunched app must start with every thinking block collapsed: [ …, "The retry needs backoff, so wrap send() rather than the caller.", "Thinking", … ]`.
5. **Invert the rule** (`let automatic = !(is_last_item && self.session.is_streaming())`) → `the_automatic_rule_is_re_evaluated_every_frame` failed at its **first** assertion (`:2148`):
   `the newest row of a streaming turn must paint its reasoning: [ …, "Thinking", … ]`.

## Verification

Every command ran through `mbx`, from `/Users/scheffel.m/workspace/smutje`.

| Command | Result |
|---|---|
| `mbx test -p smutje-client ui::thinking_block::` (Task 1) | 2 passed, 0 failed |
| `mbx test -p smutje-client ui::gallery::` (Task 1) | 7 passed, 0 failed |
| `mbx test -p smutje-client ui_session::` (Task 2) | 18 passed, 0 failed |
| `mbx clippy -p smutje-client --all-targets -- -D warnings` (Task 2) | clean (before the 05-02 lane's module landed) |
| `mbx test -p smutje-client thinking` (Task 3) | 6 passed, 0 failed |
| `mbx test -p smutje-client the_automatic_rule_is_re_evaluated_every_frame` (Task 3) | 1 passed, 0 failed |
| `mbx fmt --all` then `mbx fmt --all -- --check` | clean (only `ui_session.rs` needed formatting) |
| `mbx test -p smutje-client ui_session::` (after fmt) | 21 passed, 0 failed |
| `mbx test -p smutje-client` (full) | 358 passed, 0 failed, 1 ignored (baseline 344 + this plan's 4 + 05-02's 10) |
| `mbx build -p smutje-client --target wasm32-unknown-unknown` | success (16 warnings, all `ui/chat_sidebar.rs`) |
| `mbx clippy -p smutje-client --all-targets -- -D warnings` (final) | **fails: 16 errors, all `ui/chat_sidebar.rs`** (05-02 lane); none in this plan's files |

## New test names and what they assert

- `ui::thinking_block::tests::thinking_open_prefers_the_users_choice_over_the_rule` — all four rows: `Some(true)/false → true`, `Some(false)/true → false`, `None/true → true`, `None/false → false`.
- `ui_session::tests::the_automatic_rule_is_re_evaluated_every_frame` — `Screen::Session`, one app: settle paints the reasoning (last row, streaming); after `MessageUpdated` with `[Reasoning, Text]`, the same harness paints the answer and no longer paints the reasoning.
- `ui_session::tests::a_thinking_block_the_user_opened_stays_open_when_the_answer_starts` — `Screen::AgentChat` (the focus route, so a route-salted id would lose the click): the block is closed by the rule first; a click on `label_center("Thinking")` paints the body; an idle settle keeps it; a second `MessageUpdated` with a new answer part keeps it; `dirty_persist` stays false.
- `ui_session::tests::a_relaunched_app_starts_with_every_thinking_block_collapsed` — a fresh `ClientApp` **and** a fresh `egui::Context` paint the answer and no reasoning body, so nothing about the choice survived the process.

## Known Stubs

None. The two egui facts above are constraints, not placeholders; no state is faked and no value is hardcoded to satisfy a frame.

## Self-Check: PASSED
