---
phase: 05-agent-chat-focus-mode
plan: 04
subsystem: ui
tags: [egui, frame-tests, fixtures, focus-mode, sidebar, cross-route, composer, falsifiability]

# Dependency graph
requires:
  - phase: 05-agent-chat-focus-mode
    provides: "05-01's focus route (agent_chat_route, focus_column, the shared composer mount, chat_stream::in_flight) and 05-02's ChatSidebar/context_label/model_window"
  - phase: 04-session-interaction-and-shell
    provides: "the FOUND-10 matrix, Harness/Capture, SESSION_STATES, the phone walk and fixtures.rs's seed helpers"
provides:
  - "fixtures::focus_populated / focus_sparse and their seeds, joined to every_fixture_is_authed"
  - "three fixture guards: all three sidebar sections answer, the sparse state answers none, and the populated fixture ends on an unanswered call (structurally and through in_flight)"
  - "the eight-pass CHAT-05 matrix with per-state signatures and a %-absent negative, plus scroll_to_the_sidebar"
  - "the FOUND-10 floor re-based to FirstRun, AgentChat losing its title-only exemption, and the regenerated count table"
  - "three cross-route tests: same rows, one folded reply on both routes, and a focus-route send that posts through submit_composer"
affects: [05-05 phone pass, 05-06 phase gate]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "A fixture guard carries both halves of a claim the frame cannot distinguish: the structural shape of the last message and the resolver's answer"
    - "A sparse frame's negative (`no % anywhere`) is asserted independently of the matrix's `absent` column so a later edit cannot remove both alarms"
    - "Two routes are compared on one app through one Harness with router.go flipped between settle passes — never two Fixture::app() calls"
    - "A test that must observe post_message's promise guard installs crate::task::init() and says why the spawned POST cannot change what it reads"

key-files:
  created: []
  modified:
    - bins/client/src/ui/fixtures.rs
    - bins/client/src/ui/screen_tests.rs

key-decisions:
  - "focus_populated appends its unanswered read call-4 after seed_live_diff, because seed_live_diff answers its own edit call-3 and would leave chat_stream::in_flight empty"
  - "The test the plan calls the_focus_composer_posts_… is named the_focus_route_composer_posts_… because ui::discipline::no_retired_focus_bool_left forbids the retired identifier anywhere under src/ (empty allowlist); its assertions are the plan's, unchanged"
  - "floor() is measured from FirstRun and AgentChat lost its is_title_only exemption; the exemption list is now pinned by an assertion, because is_title_only sets min = 1 and its removal was otherwise invisible"
  - "The phone passes call scroll_to_the_sidebar but reach CONTEXT on the first check (stick_to_bottom shows the sheet, the last block of content); the wheel loop stays as the fallback and as the failure path for a sheet the page cannot reach"

requirements-completed: [CHAT-05]

# Metrics
duration: ~70min
completed: 2026-11-21
---

# Phase 5 Plan 04: The populated and sparse sidebar, and one renderer over one state Summary

**CHAT-05 is now eight measured passes — a populated and a sparse fact sheet at 1440×900 and 390×844 in both themes — with the sparse frame forbidden a `%` anywhere, backed by two fixtures whose seeds are guarded for exactly the facts each case claims, while FOUND-10's floor moved to the still-title-only `FirstRun` route so `AgentChat` is held to the plus-two rule like every other destination; the same state also now provably paints the same rows on both routes, and a message typed into the focus composer posts through `submit_composer` before appearing on both screens.**

## Performance

- **Duration:** ~70 min
- **Tasks:** 3/3 (4 per-task commits: one follow-up corrects a doc comment the observation below made false)
- **Files modified:** 2 (0 created)
- **New tests:** 9 (3 fixture guards, 3 focus-matrix tests, 3 cross-route tests)
- **Suite:** 362 passed / 1 ignored → **371 passed / 1 ignored**

## Accomplishments

- `fixtures::focus_populated` folds a real `EventPayload::Usage` (70 k + 14 k, $0.21) so the 42 % figure under test is the reducer's, names `desktop-jonas` as the executor device the session points at, and reuses the one live diff `seed_live_diff` seeds so the sidebar's Modified-files row and the Diff tab cannot disagree. It then appends a trailing `read call-4` whose only part is the call, because `seed_live_diff` answers its own `edit call-3` — without it `chat_stream::in_flight` is `None` and `Reading crates/sync/src/push.rs…` cannot paint. The seed's doc comment says both things.
- `fixtures::focus_sparse` is `mid_stream` and nothing else, deliberately keeping the `Part::FileDiff` row: history is not the sidebar's source (D-51 names the live diffs), so the frame says `not reported` beside a visible diff row. It inherits `read call-1` unanswered and therefore carries the live status line too, which is why that line is in both states and is not what distinguishes them.
- Three guards make the fixtures' claims checkable without a frame: the sparse state has no models, devices, usage, executor or live diffs; the populated one resolves `Some(200_000)` through `chat_sidebar::model_window` with 84 000 tokens and a cost, a device id that names `desktop-jonas`, and one live diff; and the populated transcript ends on exactly `read call-4` (one part, path `crates/sync/src/push.rs`) **and** `in_flight` returns it.
- The CHAT-05 matrix is one test, `FOCUS_STATES` × two sizes × two themes, each pass named in full. The populated signatures are the three real facts (`42% · $0.210`, `desktop-jonas`, `crates/sync/src/push.rs +4 −1`) plus the five headings and the status line; the sparse ones are the headings, `context not reported` and `not reported`, with `%` declared absent. `the_sparse_focus_frame_prints_no_percentage` asserts the same ban a second time, independently of that column.
- FOUND-10's floor is measured from `fixtures::empty()` on `Screen::FirstRun` (34 texts at Desktop, 15 at Phone), `is_title_only` names `FirstRun` alone, and the `AgentChat` case now points at `focus_sparse` with `CONTEXT` / `context not reported`. The recorded count table was regenerated from `report_screen_text_counts`, and the doc comment records that `Projects` now sits exactly on `floor + 2` at every Desktop size (36 against 34) — the reason to watch, not a reason to lower the rule.
- `the_matrix_covers_every_screen` also pins the exemption list (`FirstRun` yes, `AgentChat` no), so the re-base cannot be reverted silently.
- Three cross-route tests close CHAT-04 and CHAT-01's last behavioural claims: `mid_stream` paints the user prose, the agent paragraph and the tool target on both routes; one `MessageCreated` folded into one app paints a new reply on both routes across two settle passes of one harness; and typing `ship it` and pressing Enter on the focus route sets `pending_send_text`, fills `send_pending`, clears the buffer, leaves the route and the queue alone — then the same text, folded once, paints in both frames.

## Task Commits

1. **Task 1: the two focus fixtures — one with every fact, one with none** — `1847532` (feat)
2. **Task 2: the eight-case matrix, and the FOUND-10 floor re-based with it** — `39a1921` (test)
3. **Task 3: one renderer, one state, one composer — the cross-route tests** — `f68f706` (test)
4. **Task 2 follow-up: the matrix's doc comment kept honest about when the sheet is reached** — `78e4f0e` (test)

**Plan metadata:** `0acd223` (docs: SUMMARY, STATE, ROADMAP, REQUIREMENTS), plus one follow-up docs commit that records the follow-up above and the workspace gate.

## Files Modified

- `bins/client/src/ui/fixtures.rs` — `focus_populated` (`:213`), `focus_sparse` (`:226`), `seed_focus_populated` (`:651`), `seed_focus_sparse` (`:740`), the two fixtures joined to `every_fixture_is_authed`, and the three guards (`:943`, `:986`, `:1064`).
- `bins/client/src/ui/screen_tests.rs` — the module doc and `floor()`/`is_title_only` re-base (`:153`, `:165`) with the regenerated count table, the `AgentChat` case (`:71`), the exemption assertions in `the_matrix_covers_every_screen` (`:250`), `FocusState`/`FOCUS_STATES` (`:555`, `:571`), the matrix (`:619`), the percentage-free sparse assertion (`:677`), the table guard (`:706`), `fold_message` (`:754`), the three cross-route tests (`:783`, `:810`, `:869`), and `scroll_to_the_sidebar` (`:1986`).

## Decisions Made

- See frontmatter `key-decisions`; each is argued at the code it governs.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The plan's composer test name trips a project-wide discipline scan**
- **Found during:** the first full-file run after Task 3 (`mbx test -p smutje-client`: 370 passed, **1 failed**)
- **Issue:** `ui::discipline::no_retired_focus_bool_left` walks every `.rs` under `src/` for the retired single-composer bool's identifier (built by concatenation, T-04-15) and its allowlist is empty by construction. The plan's mandated name joins those two halves with an underscore, so it is a literal needle match at `screen_tests.rs:861`: `focus is a one-shot FocusRequest with a target now; a single composer bool cannot say which mounted view it means`.
- **Fix:** the test is `the_focus_route_composer_posts_through_the_session_composers_path`. Every assertion is the plan's, unchanged; only the identifier moved, and the doc comment says why. Its filter is `ui::screen_tests::the_focus_route_composer` (the plan's `ui::screen_tests::the_focus_composer` now matches nothing — a zero-test match, not a green one, so do not read that filter as evidence).
- **Files modified:** `bins/client/src/ui/screen_tests.rs`
- **Verification:** `mbx test -p smutje-client ui::discipline::no_retired_focus_bool_left` → 1 passed; full suite → 371 passed.
- **Committed in:** `f68f706`

**2. [Rule 2 - Falsifiability] The re-base needed its own assertion**
- **Found during:** planning the must-fail checks for Task 2
- **Issue:** the plan's must-fail list claims "Leave `AgentChat` in `is_title_only` and its `focus_sparse` case fails `floor + 2`". That is not what the code does: `is_title_only` selects `min = 1`, so re-adding `AgentChat` to it makes the case *easier* to pass, not fail. The removal of the exemption — one of this plan's must-haves — would therefore have been invisible to the whole suite.
- **Fix:** `the_matrix_covers_every_screen` now asserts the exemption list directly (`FirstRun` is title-only, `AgentChat` is not). No production code touched.
- **Files modified:** `bins/client/src/ui/screen_tests.rs`
- **Verification:** with `Screen::AgentChat` temporarily back in `is_title_only`, `the_matrix_covers_every_screen` fails with `AgentChat must clear floor + 2 like every real destination — the focus frame is no longer a title`. Reverted.
- **Committed in:** `39a1921`

### Plan prose that did not match the tree

- **"The phone cases reach the sidebar by scrolling the page."** They call `scroll_to_the_sidebar`, but the sheet is the last block of one `ScrollArea` that is `stick_to_bottom(true)`, so `CONTEXT` is already in the settled frame and the helper returns on its first check — **0 wheel steps** in all four phone passes (measured with a temporary diagnostic). The wheel loop (up to 4 × `vec2(0.0, -320.0)`) stays as the fallback and as the failure path: a sheet hidden behind a toggle, mounted outside the scroll area, or placed where the page cannot reach it produces the helper's panic. No offset is ever written by the test. The matrix's doc comment originally said "before/after the wheel"; `78e4f0e` corrects it to what is observed, because a comment that describes a gesture the test never sends is the kind of claim this phase exists to remove.
- **"The tightest margin before this change was Projects at 390: 18 against a floor of 15."** After the re-base the floor is 34 at every Desktop size, where `Projects` paints 36 — exactly `floor + 2`, with no slack — and 15 at Phone, where `Projects` paints 18. Nothing sits *below* the rule, so nothing was lowered or fixed; the shrinking margin is recorded in `floor`'s doc comment, which is what the plan asked for.
- **`floor()`'s "34 at 1440" record** was stale for `AgentChat` (05-01 dropped the shell panels from that route and took the frame to 15 texts at 1440). The regenerated table now records `focus_sparse` at 50/48 and `FirstRun` at 34, so the floor and the table agree again.
- The plan's `assert_drew(case, 20, signatures)` minimum is met with room: the eight passes measured 58/50 (1440 Dark), 58/50 (1440 Light), 35/30 (390 Dark), 35/30 (390 Light) distinct texts. No minimum was adjusted.

## Must-fail checks performed

Each inversion was applied, the named test run, the failure observed, and the file restored (`screen_tests.rs` was restored from a byte copy; `git diff --stat` matched the pre-inversion state).

1. **Suppress the trailing call** (`seed_focus_populated`'s push wrapped in `if false`) → `the_populated_focus_fixture_ends_with_an_unanswered_call` FAILED at `fixtures.rs:1091`:
   `the trailing part must be an unanswered ToolCall, got ToolResult { …, call_id: "call-3", tool: "edit", output: "Edited crates/sync/src/push.rs", … }` — naming the exact `seed_live_diff` answer the plan predicted.
2. **Drop the matrix's `absent` entry** (`focus_sparse`'s `absent: &["%"]` → `&[]`) → `the_focus_matrix_covers_both_sidebar_states` FAILED at `screen_tests.rs:730`:
   `exactly one state — the sparse one — must declare an absent string: ["focus_populated", "focus_sparse"]`.
3. **Re-add `Screen::AgentChat` to `is_title_only`** → `the_matrix_covers_every_screen` FAILED at `screen_tests.rs:284`:
   `AgentChat must clear floor + 2 like every real destination — the focus frame is no longer a title`.
4. **Drop `let _ = crate::task::init();`** → `the_focus_route_composer_posts_through_the_session_composers_path` FAILED at `screen_tests.rs:887`:
   `typing and pressing Enter on the focus route must go through submit_composer/post_message` (the runtime-less `spawn` returns `None`, so the promise guard skipped `pending_send_text` — the trap the instruction removes).
5. **Post but never fold the reply** → the same test FAILED at `test_harness.rs:474` (`mid_stream AgentChat after the sent message was folded: signature "ship it" is absent from the frame`), with the frame listing `"sending"` — the post happened and only the missing fold left the transcript without it.

## Issues Encountered

- The only red the full suite produced was deviation 1's discipline scan; after the rename the suite is 371/0. No production file was edited: `ui_session.rs`, `ui_agent_chat.rs`, `ui/chat_sidebar.rs`, `ui/thinking_block.rs`, `chat_stream.rs` and `ui_main.rs` are untouched by this plan (`git show --stat` for the three commits lists only the two files above).
- `crate::task::init()` installs the process-wide tokio runtime for the test binary. It is the only caller under `bins/client/src`, so its absence really does make `task::spawn` return `None`; a future test that installs it would not break this one's assertions, only make must-fail 4 less direct.

## Verification

Every command ran through `mbx`, from `/Users/scheffel.m/workspace/smutje`.

| Command | Result |
|---|---|
| `mbx test -p smutje-client ui::fixtures::` (Task 1) | exit 0 — 15 passed, 0 failed |
| `mbx clippy -p smutje-client --all-targets -- -D warnings` (Task 1) | exit 0 |
| `mbx test -p smutje-client ui::screen_tests::the_focus` (Task 2) | exit 0 — 2 passed |
| `mbx test -p smutje-client ui::screen_tests::the_sparse_focus_frame_prints_no_percentage` | exit 0 — 1 passed |
| `mbx test -p smutje-client ui::screen_tests::every_screen_draws_at_every_size_in_both_themes` | exit 0 — 1 passed |
| `mbx test -p smutje-client ui::screen_tests::the_matrix_covers_every_screen` | exit 0 — 1 passed |
| `mbx test -p smutje-client report_screen_text_counts -- --ignored --nocapture` | exit 0 — 40 lines, table pasted into `floor` |
| `mbx test -p smutje-client ui::screen_tests::the_focus_route_and_the_session_route` | exit 0 — 1 passed |
| `mbx test -p smutje-client ui::screen_tests::a_reply_folded_once` | exit 0 — 1 passed |
| `mbx test -p smutje-client ui::screen_tests::the_focus_route_composer` | exit 0 — 1 passed |
| `mbx test -p smutje-client ui::screen_tests::` | exit 0 — 34 passed, 1 ignored (31 before Task 3) |
| `mbx test -p smutje-client ui::discipline::no_retired_focus_bool_left` | exit 0 — 1 passed (was red before the rename) |
| `mbx fmt --all` then `mbx fmt --all -- --check` | exit 0 |
| `mbx clippy -p smutje-client --all-targets -- -D warnings` (final) | exit 0 |
| `mbx clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `mbx test -p smutje-client` (full) | exit 0 — **371 passed, 0 failed, 1 ignored** (baseline 362 + this plan's 9) |
| `mbx build -p smutje-client --target wasm32-unknown-unknown` | exit 0 |
| `mbx test --workspace` (AGENTS.md's full gate) | exit 0 — 54 targets reported `test result: ok`, no failures |

## New test names and what they assert

**`ui::fixtures::tests` (3)**

- `the_sparse_focus_fixture_has_nothing_to_report` — `models`/`devices` are `None`, `usage.total_tokens() == 0`, `executor` is `None`, `live_diffs` empty, session model `None`. Catches a "sparse" fixture that keeps one source, which would let a `not reported` signature be satisfied by a fallback instead of by an absence.
- `the_populated_focus_fixture_can_answer_all_three_sections` — `model_window(...)` is `Some(200_000)`, usage is 84 000 with cost `Some(0.21)`, the executor's device id names `desktop-jonas`, and there is exactly one live diff. Catches a section that fell back to `not reported` while another section satisfied the frame signature (and `not reported` is one of the populated case's own signatures, so the frame alone cannot see it).
- `the_populated_focus_fixture_ends_with_an_unanswered_call` — the last message has exactly one part, `ToolCall { call_id: "call-4", tool: "read", input.path == "crates/sync/src/push.rs" }`, **and** `chat_stream::in_flight` returns that tool and path. Catches the `seed_live_diff` answered-`call-3` regression structurally (which `in_flight` alone cannot, because `call-1` is a read of the same path) and catches a future resolver change behaviourally.

**`ui::screen_tests` (6)**

- `the_focus_sidebar_draws_populated_and_sparse_at_both_widths_and_both_themes` — eight passes; the populated case requires the five headings, `42% · $0.210`, `desktop-jonas`, `online`, `crates/sync/src/push.rs +4 −1`, `not reported` and `Reading crates/sync/src/push.rs…`; the sparse case requires the headings, `context not reported`, `not reported` and forbids `%`. The phone passes assert the pinned title before scrolling and reach the sheet through `scroll_to_the_sidebar`.
- `the_sparse_focus_frame_prints_no_percentage` — the same `%` ban as a standalone test, so it survives an edit to the matrix's `absent` column. Catches an absence printed as `0%`.
- `the_focus_matrix_covers_both_sidebar_states` — two states, unique names, both required names present, every state with a signature, exactly one with an `absent` entry.
- `the_focus_route_and_the_session_route_paint_the_same_rows` — `mid_stream` paints the user prose, the agent paragraph and the tool target on both routes; the behavioural half of CHAT-04 (a second renderer would have to reproduce all three exactly).
- `a_reply_folded_once_paints_on_both_routes` — one app, one `MessageCreated` fold, two `settle` passes with `router.go` flipped between them. Catches a route that renders from a copy of the transcript rather than from `SessionState`.
- `the_focus_route_composer_posts_through_the_session_composers_path` — with `task::init()` installed, click/type/Enter on the focus route sets `pending_send_text == Some("ship it")`, fills `send_pending`, empties `composer`, leaves the route and the queue alone; then the same text folded once paints on both routes. Catches a focus-only send path, and catches a post with no visible result.

## Known Stubs

None. The sparse state's `not reported` rows are the feature (D-51/D-52), not placeholders: they name what no endpoint reports, and the sparse fixture's doc comment says the on-screen diff row is deliberately not the sidebar's source.

## Next Phase Readiness

- 05-05 can walk the focus route's phone geometry against the same `focus_populated` fixture; the matrix has already established that the sheet is reachable at 390×844 and that its headings paint there.
- 05-06's phase gate can run `mbx test -p smutje-client` from a green 371/0/1 and quote `the_focus_sidebar_draws_…` as CHAT-05's evidence.
- CHAT-05 is the only new requirement this plan closes; CHAT-01/02/04 were already marked complete by 05-01/05-02 and are re-exercised here in `screen_tests`.

---

*Phase: 05-agent-chat-focus-mode*
*Completed: 2026-11-21*

## Self-Check: PASSED

- `bins/client/src/ui/fixtures.rs` and `bins/client/src/ui/screen_tests.rs` are the only source files in the four per-task commits (`git show --stat`).
- Commits `1847532`, `39a1921`, `f68f706`, `78e4f0e` and the metadata commit `0acd223` are in `git log`.
- `mbx test -p smutje-client` 371/0/1, `mbx test --workspace` exit 0, `mbx clippy --workspace --all-targets -- -D warnings`, `mbx fmt --all -- --check` and `mbx build -p smutje-client --target wasm32-unknown-unknown` all exit 0.
