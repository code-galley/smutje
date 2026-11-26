---
phase: 05-agent-chat-focus-mode
verified: 2026-11-21T00:54:00+01:00
status: human_needed
score: 27/27 must-haves verified
re_verification:
  previous_status: gaps_found
  previous_score: 26/27
  gaps_closed:
    - "The sidebar's Context section reports *context usage* and never prints a number that is really something else (gap 1: cumulative `SessionState.usage` divided by one model's window). Closed by 05-07 — `SessionState.last_usage` is assigned per `Usage` event, every occupancy surface reads it, `context_percent` is pure over `(tokens, window)`, and the money surfaces keep the cumulative `usage`. Re-derived from the tree and reproduced: A 84k/200k then B 5k/100k prints `5% · $0.710`; pointing the caller back at the session sum prints `89% · $0.710`; the previous round's adversarial case (A 84k then B 120k, 400k window) now prints `30% · $0.710`, not `51%`."
  gaps_remaining: []
  regressions: []

post_merge_note: >
  Merged with upstream's 2026-11-26 feature batch after this report was written
  (turn cancellation, permission prompts as anchored transcript rows, executor
  status announcements). The merge changed two things this report relies on:
  D-41's pinned prompt is superseded, so prompts now paint as transcript rows and
  `permissions_ui` no longer exists (the focus route paints them through the same
  item walk); and the composer shows a Stop control while a turn runs, which is
  why the idle activity-line test now expects a two-shape delta. The phase's
  scores are unchanged — every must-have still holds on the merged tree — but the
  gate numbers in the body are the pre-merge ones; the merged tree was re-gated
  separately (see the merge commit).

human_verification:
  - test: "Both-theme legibility and composition of the focus frame at 1440×900 and 390×844 (populated and sparse)"
    expected: "The eye reads the band as a header, the column as one conversation, and the sheet as a fact sheet; contrast and rhythm hold in Dark and Light"
    why_human: "The eight-pass matrix proves the strings paint and that geometry holds; contrast, rhythm and composition are judgement. No human pass is recorded for this phase."
  - test: "A thumb on a real device: the collapsed tool row, the composer and the breadcrumb at 390×844"
    expected: "Every control is reachable and comfortable one-handed, not merely ≥44 px"
    why_human: "`every_focus_hit_target_meets_the_touch_floor` proves height from the AccessKit tree and the collapsed row's measured rect (44 ≤ h ≤ 52); comfort is not a rect."
  - test: "The browser (wasm) pass — serve the bundle, open focus mode, stream a turn, expand a collapsed row, scroll the sheet at phone width"
    expected: "Same behaviour as desktop, no missing glyphs, no console errors"
    why_human: "BLOCKED, must not be recorded as a pass. `command -v trunk` → not found; `command -v wasm-bindgen` → not found; `bins/client/dist/{smutje-client.js,smutje-client_bg.wasm}` are dated 10 Nov 13:16, before phases 1–5. The two wasm32 *builds* are in the orchestrator's gate; a build is not a render. The roadmap's desktop **and browser** acceptance is therefore half-met."
  - test: "Two clients on one session: send in focus mode on one device, observe the row appear on the other without reloading"
    expected: "The row appears on both routes from the wire, not from a shared in-process state"
    why_human: "`a_reply_folded_once_paints_on_both_routes` proves the shared renderer over one `SessionState`; it does not touch a broker or a second client. Needs a real broker."
  - test: "IME composition in the focus composer"
    expected: "An open composition owns Enter and paints inline, on the focus route as on the session route"
    why_human: "The harness cannot emit `ImeEvent`s (the same Phase 4 row). `ui::composer::tests::an_ime_composition_owns_enter` exercises `classify`, not a frame."
---

# Phase 5: Agent chat focus mode — Verification Report

**Phase Goal:** A user can drop the surrounding chrome and work in a narrow, centred conversation whose sidebar tells them only what the system actually knows.
**Verified:** 2026-11-21T00:54+01:00 — first pass 00:43 on the committed tree (`e322da3`); gap re-verified at 00:54 on the 05-07 working tree
**Status:** human_needed — **27 of 27** must-have truths verified. The one gap (the context figure reading the session's cumulative tokens) is closed by 05-07 and was re-derived, reproduced and mutation-tested in this pass. The only remaining items are the five manual ones, including the **blocked** browser/wasm pass.
**Re-verification:** Yes — targeted, gap-only, after 05-07. The first pass was initial verification (nothing copied from a SUMMARY; the D-47 scan, the Escape press, the blind-section dot and the FOUND-10 floor were all probed by mutation). This pass re-derives only the closed gap and its six new tests, and re-runs the client suite to check for regressions; the first pass's other verdicts stand and are not re-litigated.

## What was run

The first pass's runs, against the committed tree (`e322da3`, phase 5 = `1640f12..e322da3`), all through `mbx`. The re-verification's own runs are in the section after this one:

| # | Command | Exit | What it printed |
|---|---|---|---|
| 1 | `mbx test -p smutje-client -- --test-threads=1` | **0** | **375 passed, 0 failed, 1 ignored** in 38.86 s — the whole client suite, matching 05-VALIDATION §3's client total (376 run, 1 ignored) |
| 2 | `mbx test -p smutje-client ui_agent_chat::` | 0 | **16 passed, 0 failed** (includes the D-47 scan and the Escape test) |
| 3 | `mbx test -p smutje-client ui::chat_sidebar::` | 0 | **10 passed, 0 failed** |
| 4 | `mbx test -p smutje-client ui::screen_tests::` | 0 | **38 passed, 0 failed, 1 ignored** in 5.60 s |
| 5 | `mbx test -p smutje-client ui_session::tests::a_` | 0 | 12 passed (includes `a_thinking_block_the_user_opened…` and `a_relaunched_app…`; the third D-53 test is in row 6) |
| 6 | `mbx test -p smutje-client thinking` | 0 | 6 passed (`ui::thinking_block`, `fixtures`, and the three `ui_session` D-53 tests) |
| 7 | `mbx test -p smutje-client ui::discipline::` | 0 | 9 passed (incl. `no_retired_focus_bool_left` over every `.rs` under `src/`) |
| 8 | `mbx test -p smutje-client ui_main::tests` | 0 | 20 passed (route replacement, palette entry) |
| 9 | `mbx test -p smutje-client ui::composer::` | 0 | 18 passed (unchanged from Phase 4's 18) |
| 10 | `mbx test -p smutje-client reducer::tests::usage_accumulates` | 0 | 1 passed — and this is the test that proves the accumulation behind gap 1 |
| 11 | `mbx test -p smutje-client ui::screen_tests::report_screen_text_counts -- --ignored --nocapture` | 0 | the FOUND-10 counts, below; they match the table recorded above `floor()` line for line |
| 12 | `mbx test -p smutje-client every_screen_draws_at_every_size_in_both_themes` | 0 | 1 passed in 4.89 s |

**Six mutation probes** (each edit made in the tree, run, then reverted with `git checkout --`; `git status --short` afterwards shows only the pre-existing untracked `animation-sample/`):

| Probe | Change | Expected | Observed |
|---|---|---|---|
| P1 | A `matches!(item, crate::chat_stream::StreamItem::Prose { .. })` helper added to `ui_agent_chat.rs`'s production half | the D-47 scan fails | **FAILED**: `…/ui_agent_chat.rs must not paint a row itself: found "StreamItem::" — the item walk belongs to ui_session::chat_items_ui (D-47)` |
| P2 | The same walk written with `use …StreamItem as SI; matches!(item, SI::Prose {..})` | (documents the scan's limit) | **PASSED** — the scan matches the literal token, not the act |
| P3 | `handle_shortcuts` routes `Session` on an Escape press while on `AgentChat` | the Escape test fails | **FAILED**: `1440×900: Escape must not close focus mode — it never navigates (D-27, D-44) left: Session right: AgentChat` |
| P4 | The natural form: `owns_escape()` widened to include `AgentChat` *and* a `router.go(Screen::Session)` inside `if escape {` | the Escape test fails | **FAILED**, same message — so the fixture really is authed and the key really reaches `handle_shortcuts` |
| P5 | LSP/MCP given `Row::live("rust-analyzer", Good)` in `ChatSidebar::new` | both blind-section guards fail | **FAILED ×2**: `…must be words only` and `a sidebar with no toned row must paint text and nothing else: 9 shapes against 8 texts` |
| P6 | A throwaway probe printing the header figure for (a) ten calls of one model, (b) A-then-B with `last_model = B` — **run against the pre-05-07 tree; both readings are now forbidden** | (evidence for gap 1) | `PROBE-A … total=200000 window=Some(200000) label=100% · $0.500`; `PROBE-B … total=204000 window=Some(400000) label=51% · $0.710` — since 05-07 the same states read the last call (`20%` and `30%`); see the re-verification section |

**Not run, and why.** `mbx fmt --all` (a write), `mbx clippy --workspace --all-targets -- -D warnings`, `mbx test --workspace -- --test-threads=1` (54 targets / 777 tests), both `--target wasm32-unknown-unknown` builds, and `mbx deny check` are the orchestrator's independent gate and are **in flight as I write this** — I am not claiming its result. The phase's diff touches no crate: `git diff --name-only 96e2369..HEAD` lists only `bins/client/src/**`, `docs/decisions.md` and `.planning/**`, so the protocol, agent, storage, server and sandbox suites were not run because nothing in them changed. `mbx test -p smutje-protocol` was likewise skipped for that reason.

### Re-verification, 05-07 — the closed gap, item by item

The fix lives in this working tree as an **uncommitted change set** (`git diff e322da3` touches `reducer.rs`, `ui/chat_sidebar.rs`, `ui_agent_chat.rs`, `ui/fixtures.rs`, `docs/decisions.md` and `ROADMAP.md`; `05-07-PLAN.md` is untracked). There is **no commit after `e322da3` and no `05-07-SUMMARY.md`** in this checkout, so everything below is re-derived from the tree and from runs — the record items are named under "Bookkeeping" so the missing SUMMARY is not mistaken for a verified one.

| # | What I checked | Verdict | What I read / ran, and what it printed |
|---|---|---|---|
| 1 | `SessionState.last_usage` exists and the `Usage` arm **assigns** it while `usage` adds; both field docs say which accumulator is for what | ✓ PASS | `reducer.rs:104-116`: `usage` — "Accumulated usage for this session: every `Usage` event **added**. This is the money accumulator. The focus sidebar's context figure does **not** read it … `spent $…` and the status bar's token meter are what it is for." `last_usage` — "Tokens of the **most recent** `Usage` event, assigned not accumulated. The context figure's numerator … the percentage and the `X of Y tokens` row read this while the money rows read `usage`." The arm (`:250-257`) does `self.usage = self.usage.saturating_add(usage); self.last_usage = usage; self.last_model = Some(model);` in that order, with a comment naming the defect. `reducer::tests::a_model_switch_does_not_measure_the_new_window_against_old_tokens` → `ok` (A 84 000 then B 5 000 leaves `last_usage = B`, `usage = 89 000 / $0.71`). |
| 2 | Every occupancy surface reads `last_usage`; money surfaces read cumulative `usage`; `context_percent` is pure over `(tokens, window)` | ✓ PASS | Occupancy: header figure `context_label(self.session.last_usage.total_tokens(), self.session.usage.cost_usd, window)` (`ui_agent_chat.rs:176-181`); the sheet `context_rows(self.session.last_usage.total_tokens(), self.session.usage.cost_usd, window)` (`:98-102`) — which is the `X of Y tokens` row **and** the `% of window` row, both from `tokens` (`chat_sidebar.rs:188-205`); `model_window`'s presence check is `last_usage.total_tokens() > 0` (`:113`) and the route passes `&self.session.last_usage` (`ui_agent_chat.rs:59-64`). Money: the header's `$` half and the sheet's `spent $…` row both take `usage.cost_usd` (`:178`, `:100`), and the status bar keeps the cumulative meter (`ui_main.rs:696-697`). Purity: `context_percent(tokens: u64, window: u64)` (`chat_sidebar.rs:141`) takes no `TokenUsage` — a caller must name the number, and `grep` shows the only production callers are `context_label`/`context_rows`. |
| 3 | Reproduce: fold A 84k then B 5k (A 200k, B 100k) → `5%` and cumulative cost; point the caller back at the sum → ~`89%` | ✓ PASS | A throwaway probe through the production functions on `fixtures::focus_after_model_switch()` printed: `window=Some(100000) last_call=5% · $0.710 session_sum=89% · $0.710`; rows `[5.0k of 100.0k tokens, 5% of window, spent $0.710]` against `[89.0k of 100.0k tokens, 89% of window, spent $0.710]` — the cost identical and cumulative in both. Then the caller mutation (P8): both `context_label` and `context_rows` in `ui_agent_chat.rs` pointed at `self.session.usage.total_tokens()`, `mbx test -p smutje-client ui_agent_chat::tests::a_model_switch_frame_reports_the_last_call` → **FAILED**, and the failure's dumped frame contained `"89% · $0.710"`, `"89% of window"`, `"89.0k of 100.0k tokens"` and the status bar's own `"89.0k tokens · $0.710 today"`, with the required `"5% · $0.710"` absent. Caller restored from a byte copy; the probe was removed; `git diff`'s sha1 is **identical** before and after all probes (`14ecb1b…`), and `git status` shows only the 05-07 change set, the untracked 05-07 PLAN, this report and the pre-existing untracked `animation-sample/`. |
| 4 | The previous round's adversarial case still holds: A 84k then B 120k, `last_model = B`, 400k window → B's call, not A+B, and ≤ 100 | ✓ PASS | Same probe: `PROBE-4 … last_model=Some("openai/gpt-5") window=Some(400000) last_call=30% · $0.710 session_sum=51% · $0.710 pct_last=Some(30) pct_sum=Some(51)` — the last round's `51 %` is now only the wrong reading, and `30 %` is B's 120 000 over B's 400 000. The new frame test `a_model_switch_frame_reports_the_last_call` asserts the sheet and header agree on the last call and that no text contains `89%`/`89.0k of`; the header test additionally forbids `$0.500` (the last call's cost) anywhere — `ok`. |
| 5 | `docs/decisions.md` records the fix, and the earlier entry no longer implies the denominator was the whole fix | ✓ PASS (one sentence overstates) | New entry `2026-11-21 — The context figure is the last call's occupancy; the money is the session's spend` (`decisions.md:2449-2472`) states the two accumulators, the occupancy/money split, `context_percent`'s purity as the reason a caller must name its accumulator, and the fixture and the observed must-fail. The earlier entry `"Usage has arrived" is total_tokens() > 0 …` now carries a bullet at `:2316-2321`: "**The numerator was still wrong here, and verification found it.** This entry fixed the denominator (`last_model`'s window) while the numerator stayed the session-cumulative `usage` … 05-07 separates the accumulators; see the entry below." That bullet closes the implication. **Nit:** its last clause, "A percentage above 100 is now evidence of a wrong accumulator, not an overrun", disagrees with `context_percent`'s own doc (`chat_sidebar.rs:137-139`, "a call that overran its window reads as `104 %`, which is a fact"). One call *can* exceed its window; the accurate sentence is "above 100 is now at worst one call's overrun, never a session sum". |
| 6 | Regression: the client suite is green with exactly six new tests, and no other surface moved | ✓ PASS | `mbx test -p smutje-client -- --test-threads=1` → **381 passed, 0 failed, 1 ignored** in 40.87 s (was 375/1 → +6, matching the six new `#[test]`s). The FOUND-10 matrix, the eight-pass focus matrix, the phone walk, the D-47 scan and the Escape test all still pass. The status bar still prints the cumulative `89.0k tokens · $0.710 today` by design, and `focus_populated`'s single-event figure is unchanged. The workspace total (777 → 783) is **arithmetic** from the six new tests, not an observed run: I did not run the workspace suite, and the orchestrator's gate is in flight — I claim no result from it. |

**Two record nits found while checking item 5** (neither affects a truth):
- `fixtures::tests::the_populated_focus_fixture_can_answer_all_three_sections` still passes `&app.session.usage` into `model_window` (`fixtures.rs:1050-1054`). With one `Usage` event the value is identical, so it passes — but it no longer exercises the route's real input; it should read `&app.session.last_usage` so a future multi-event fixture cannot make the guard test the wrong accumulator.
- The new decisions entry points at `05-07-SUMMARY.md` for "the observed must-fail", and that file does not exist in this checkout. The observation is recorded in this report's item 3 instead.

## Goal Achievement

### ROADMAP success criteria

| # | Criterion (`.planning/ROADMAP.md` §Phase 5) | Req | Status | Evidence — the test, what it asserts, and what it printed |
|---|---|---|---|---|
| 1 | Focus mode shows the same conversation at compact density, centred at 880 px under a 44 px header, with the same tool rows, markdown and permission prompts as the session screen | CHAT-01 | ✓ VERIFIED (markdown is shared-painter, not a markdown-feature assertion) | `the_focus_route_and_the_session_route_paint_the_same_rows` (`screen_tests.rs:786`) renders `mid_stream` on both routes and requires the user's line, the agent's paragraph and the `read` target on each — `ok`. `the_focus_column_is_clamped_and_centred` (`ui_agent_chat.rs:416`) bounds the composer at `≤ 881` and `≥ 748` and puts its centre within 40 px of half the sheet's left edge (so a 1400 px composer, a lost sheet, a still-mounted left panel or a doubled pad all fail) — `ok`. `the_focus_header_is_exactly_44_px` (`:1305`) re-states the design's literal `44.0` rather than deriving it from `HEADER_HEIGHT`, then measures the title's centre against `TOP_BAR + P12 + 22`; the title uses `horizontal_centered` (`:192`), which is what makes its centre the band's — `ok`. `a_click_on_a_collapsed_row_expands_the_full_component` (`:904`) proves the collapsed line carries the live counts (`+4 −1`), is a clickable control named `Expand edit crates/sync/src/push.rs`, and expands into `retry_forever();` in place — `ok`. `a_permission_prompt_paints_above_the_composer_in_focus_mode` (`:1015`) asserts `allow.bottom() <= input.top()` on this route — `ok`. Markdown is the same `markdown::show_text` call inside the shared `paint_item` Prose arm (`ui_session.rs:829/836`); the criterion's "same markdown" is proved structurally rather than by a markdown-feature string on the focus frame. |
| 2 | The sidebar reports context usage, what the turn is running on, and the modified files; any section the backend cannot answer says "not reported" rather than showing a plausible number | CHAT-02 | ✓ **VERIFIED (05-07 closed the one failed truth)** | *Verified:* five sections always paint in order (`the_five_sections_ship_in_this_order`) — `ok`; blind sections are words with no tone (`the_blind_sections_carry_no_status_tone`, `a_tone_less_sidebar_paints_no_dot`) — `ok`, and P5 shows both go red if a dot is introduced; both-halves-or-absence (`context_label_says_not_reported_without_both_halves`: `context not reported` with no usage, with no window, `42% · $0.210` with both, `42% · cost not reported` without a price) — `ok`; header and sheet share one `window` computed once (`ui_agent_chat.rs:58-64`) — `ok`; the window follows the spending model and an unresolvable `last_model` borrows nothing (`model_window_follows_the_model_that_spent_the_tokens`) — `ok`; empty `live_diffs` → `not reported` (`modified_rows_count_the_live_diffs`) — `ok`; `Offline` is `StatusTone::Idle`, not `Bad` (`running_rows_name_the_device_and_the_state`) — `ok`; the sparse frame prints no `%` anywhere (`the_sparse_focus_frame_prints_no_percentage`) — `ok`. *Closed:* the figure was not context usage — it read the session sum; 05-07 separates `last_usage` (occupancy) from `usage` (money) and the six new tests pin both the call and the session. See "Gap 1" below. |
| 3 | A thinking block collapses on its own when the answer starts, and stays open when the user opened it | CHAT-03 | ✓ VERIFIED (at the commit transition; see the honest limit on live deltas) | `the_automatic_rule_is_re_evaluated_every_frame` (`ui_session.rs:2144`) asserts the body paints while the reasoning is the last row of a streaming turn, then folds `MessageUpdated` with `Reasoning + Text` and settles until the body is gone — and asserts the answer still paints, so a frame that lost the row cannot pass — `ok`. `a_thinking_block_the_user_opened_stays_open_when_the_answer_starts` (`:2183`) runs on **`Screen::AgentChat`**: it closes the block first (so the click can only open), clicks the header, asserts the body appears, survives an idle settle, survives a *second* `MessageUpdated` with a different answer, and asserts `!app.dirty_persist` — `ok`. `a_relaunched_app_starts_with_every_thinking_block_collapsed` (`:2240`) builds a fresh app and a fresh `egui::Context` and finds no remembered openness — `ok`. The open state is `Id::unique(("thinking-open", key))` in temp storage (`:900`), and `ThinkingBlock` takes `open` as an input forced every frame (`thinking_block.rs:72`) — there is no latch to miss. |
| 4 | A message sent in focus mode appears in the session screen (and vice versa) with no second renderer behind it — one stream implementation serves both | CHAT-04 | ✓ VERIFIED (the structural half is a token scan, not a proof — see the limit) | Structural: `chat_stream::items` (`chat_stream.rs:231-376`) is the only `Part` → row mapping, `chat_items_ui` (`ui_session.rs:761`) is the only `StreamItem` painter and takes `density: Density`, and the two call sites are `:402` (`Density::Roomy`, session) and `ui_agent_chat.rs:254` (`Density::Compact`, focus). `ui_agent_chat.rs`'s production half (`1-340`) contains **zero** `StreamItem::` and **zero** `Part::` (grep). Behavioural: `a_reply_folded_once_paints_on_both_routes` (`screen_tests.rs:813`) folds one reply through the reducer **once** and flips the route on one `Harness`, so a fresh app cannot fake agreement — `ok`. `the_focus_route_composer_posts_through_the_session_composers_path` (`:872`) clicks, types `ship it`, presses Enter, and asserts `pending_send_text == Some("ship it")`, `send_pending.is_some()`, `composer.is_empty()`, the route did not move, the idle session queued nothing, and the folded message paints on both routes — `ok`. The "vice versa" direction (a message sent *on the session screen*) is the same shared state and the session→focus half of the fold test; it is not separately driven from the session composer. |
| 5 | Both a populated and a sparse sidebar draw correctly in both themes and at phone width | CHAT-05 | ✓ VERIFIED as frame + geometry (legibility is manual) | `the_focus_sidebar_draws_populated_and_sparse_at_both_widths_and_both_themes` (`screen_tests.rs:622`) is 2 fixtures × {1440×900 Desktop, 390×844 Phone} × {Dark, Light} = **8 passes**, each asserting 11 (populated) or 7 (sparse) strings only that state paints; the phone leg scrolls the stacked sheet into the frame after asserting the header title is already pinned — `ok`. `the_focus_matrix_covers_both_sidebar_states` (`:709`) keeps two states, two names, exactly one with a negative, and both required fixtures — `ok`. `the_sparse_focus_frame_prints_no_percentage` (`:680`) asserts the frame is a focus frame (title + `context not reported`) and then that no text contains `%` — `ok`. `every_focus_hit_target_meets_the_touch_floor` (`:2843`) walks both fixtures × both themes at 390×844 with a 13-node measured floor, a floor of 11, by-name guards for the composer input **and** the fixture's collapsed row, bounds that row `44 ≤ h ≤ 52`, and scrolls it into the frame first — `ok`. `the_phone_focus_header_compresses_and_never_overlaps` (`:2972`) measures the title's centre at `band_top + 22`, requires the band to contain it, requires height ≤ 28, requires the first row below the band, and requires no interactive node to straddle the band — `ok`. `the_phone_composer_stays_pinned_while_the_sidebar_scrolls` (`:3088`) requires the sheet and transcript to move by the **same** delta (one scroll area) and the composer, model button and title by **zero** — `ok`. |

### Gap 1 — the context figure was cumulative spend, not context occupancy: **CLOSED by 05-07**

**Closed.** `SessionState.last_usage` is now assigned per `Usage` event while `usage` keeps adding; the header figure, the `X of Y tokens` row, the `% of window` row and `model_window`'s presence check all read `last_usage`, while `spent $…` and the header's money half read `usage.cost_usd`; and `context_percent(tokens, window)` no longer takes a `TokenUsage`, so a caller must name the accumulator it passes. Re-derived and reproduced in "Re-verification, 05-07" above: A 84k then B 5k over 200k/100k prints `5% · $0.710`, the same caller pointed at the sum prints `89% · $0.710`, and the earlier adversarial case (A 84k then B 120k, 400k) now prints `30% · $0.710` instead of `51%`. The six new tests (`a_model_switch_does_not_measure_the_new_window_against_old_tokens`, `context_percent_uses_the_last_call_not_the_session_total`, `context_rows_keep_the_live_context_and_the_cumulative_cost_apart`, `the_focus_header_keeps_the_cumulative_cost_while_the_percentage_tracks_the_last_call`, `a_model_switch_frame_reports_the_last_call`, `the_switched_focus_fixture_keeps_the_call_and_the_session_apart`) all pass, and a frame built on the new `focus_after_model_switch` fixture cannot satisfy both readings.

What follows is the original analysis, kept because it is the reason the fix exists and the reason the tests could not see it.

This is not "a test name proves less than it claims"; it is a claim whose data source is the wrong quantity, and every test passes because every fixture folds exactly **one** `Usage` event.

- **The numerator.** `SessionState::apply` handles `EventPayload::Usage` with `self.usage = self.usage.saturating_add(usage); self.last_model = Some(model);` (`reducer.rs:237-240`). `usage` is documented as "Accumulated usage for this session" (`:102-103`) and nothing ever resets it except building a new state. `reducer::tests::usage_accumulates` (`:1038`) asserts 10+3 input and 5+2 output tokens over two events — the accumulation is deliberate and tested.
- **What one event is.** `crates/agent/src/run.rs:248-256` appends one `Usage` event **per provider call**, inside the stream loop; a turn that calls three tools makes several provider calls, so a normal turn folds several events and a long session folds dozens.
- **The denominator.** `model_window` (`chat_sidebar.rs:107-123`) returns `last_model`'s window whenever `usage.total_tokens() > 0`. That is the right model *for the most recent event* and the wrong window for a sum that includes earlier events — including, after a model switch, a different model's tokens.
- **Observed (P6).** Ten calls of 18 000 + 2 000 tokens on `anthropic/claude-sonnet-4` (200 000 window) → `100% · $0.500` while the conversation's actual context is one call's ~20 000 tokens. A's 84 000 then B's 120 000 with `last_model = openai/gpt-5` (400 000) → `51% · $0.710`.
- **Why the tests cannot see it.** `context_label_says_not_reported_without_both_halves`, `context_rows_report_used_max_percent_and_cost` and `the_focus_header_reports_context_or_says_it_is_not_reported` each construct their expectation from a single `usage()` fixture of 70k+14k; `focus_populated` folds one event (`fixtures.rs:670-680`). Under either semantics `84 000 / 200 000 = 42 %`, so the design's worked example stays true and hides the defect.
- **What is *not* wrong.** The absence rules are honest (no `0%`, no `$—`, no derived figure without both halves); the header and the sheet cannot disagree because they receive one `window`; `cost_usd` accumulation *is* honest as a session spend (`spent $0.210`, and the status bar already calls the same number `tokens · $0.21 today`, `status_bar.rs:111-113`); and `model_window`'s no-cross-fallback rule is right.
- **Severity at the time.** 🛑 for CHAT-02 as written ("the sidebar reports context usage"): the one number the section exists to report was systematically overstated in the common multi-call turn and mixed two models after a switch. The wording that could not stand — `42% · …` in a header the design calls "42 % context", and `42% of window` under a `CONTEXT` heading — still cannot stand on a session sum, which is why 05-07 moved the numerator rather than the label.

### Observable truths

| # | Truth | Status | Evidence |
|---|---|---|---|
| 1 | The focus route paints the session's own transcript rows (user prose, agent prose, tool target) | ✓ VERIFIED | `the_focus_route_paints_the_same_prose_and_tool_rows` and `the_focus_route_and_the_session_route_paint_the_same_rows` — `ok` |
| 2 | The column is clamped to 880 px and centred in the space the sheet leaves | ✓ VERIFIED | `the_focus_column_is_clamped_and_centred` — `ok` (≤ 881, ≥ 748, centre ±40) |
| 3 | The header band is 44 px, the title's centre is the band's centre, and nothing below it overlaps it | ✓ VERIFIED | `the_focus_header_is_exactly_44_px` + `the_phone_focus_header_compresses_and_never_overlaps` — `ok` |
| 4 | Compact density changes the row gap and the column only; the session screen stays Roomy | ✓ VERIFIED | `Density` (`ui_session.rs:30-47`) is a `Copy` arg read only by `row_gap()` (`P8`/`P4`, `:793`) and the collapse branch (`:1036`); `grep Density` finds **no** occurrence outside `ui_session.rs` and `ui_agent_chat.rs`, and no `ClientApp` field; `a_compact_row_gap_is_tighter_than_the_roomy_one` and `the_session_route_keeps_its_roomy_card` — `ok` |
| 5 | Boxed rows collapse to one line and expand in place into the session screen's own component; `task` is exempt | ✓ VERIFIED | `a_click_on_a_collapsed_row_expands_the_full_component`, `a_task_card_keeps_its_card_shape_in_compact_density` — `ok`; `collapses_in_compact` names `task` (`ui_session.rs:1326-1332`) |
| 6 | A permission prompt paints above the composer on the focus route | ✓ VERIFIED | `a_permission_prompt_paints_above_the_composer_in_focus_mode` — `ok` (its own proof, not `the_permission_answer_settles_the_card`, which renders `Screen::Session`) |
| 7 | The live status line names only the call actually in flight, and draws neither dot nor sentence otherwise | ✓ VERIFIED | Source rule `in_flight` (`chat_stream.rs:407-449`) + `in_flight_is_only_a_call_no_result_answers_on_an_active_session` (7 rows) `ok`; frames `the_activity_line_names_the_tool_in_flight` (the dot is measured as exactly one non-text shape leaving with the sentence; a newer `edit` takes the line) and `an_idle_or_prose_only_frame_paints_no_activity_line` (prose-after, completed, idle — shape deltas; permission — text) — `ok` |
| 8 | The shell's panels and their toggles are unmounted on the focus route, with a premise | ✓ VERIFIED | `full_screen` (`ui_main.rs:49`) suppresses left/right/terminal/tab-bar/context strip; `the_compact_focus_frame_stacks_and_paints_no_context_strip` first shows `Session` painting `FILES` **and** a seeded-open `TODO`, then asserts neither on `AgentChat`; `the_focus_route_paints_no_panel_toggles` requires `SET` to stay — `ok` |
| 9 | Five sections always paint in order; a blind section is one plain line with no dot | ✓ VERIFIED | `the_five_sections_ship_in_this_order`, `a_section_with_nothing_to_report_keeps_one_plain_line`, `the_blind_sections_carry_no_status_tone`, `a_tone_less_sidebar_paints_no_dot` — `ok`; P5 shows the dot guards go red |
| 10 | The header figure is both halves or the absence; never `0%`, never `$—`; the header and the sheet agree | ✓ VERIFIED | `context_label_says_not_reported_without_both_halves`, `context_percent_rounds_to_the_nearest_whole`, `the_focus_header_reports_context_or_says_it_is_not_reported` (pins `42% · $0.210` **inside the band's rect**, and a `not reported` frame with no `%` at all) — `ok` |
| 11 | The window belongs to the model that spent the tokens; an unresolvable or unloaded one yields the absence | ✓ VERIFIED | `model_window_follows_the_model_that_spent_the_tokens` (selection B, `last_model` A, usage > 0 → A's window; `unknown/model` → `None`; no list → `None`) — `ok` |
| 12 | **The figure is context occupancy** | ✓ VERIFIED (closed by 05-07) | `last_usage` assigned per event (`reducer.rs:250-257`); every occupancy surface reads it; the switch fixture prints `5% · $0.710` and the caller mutation prints `89% · $0.710`; the earlier ten-call case now reads the last call (P7/P8 in "Re-verification") |
| 13 | Modified files come from the live diffs; an empty map is `not reported`, not "no changes" | ✓ VERIFIED | `modified_rows` (`chat_sidebar.rs:234-247`), `modified_rows_count_the_live_diffs`, `the_sparse_focus_fixture_has_nothing_to_report` — `ok` |
| 14 | Running-on names the device and the reported state, and offline is not an error | ✓ VERIFIED | `running_rows` (`:208-222`) with `Offline → StatusTone::Idle`; `running_rows_name_the_device_and_the_state` covers all three states plus the half-known cases — `ok` |
| 15 | A thinking block closes by itself when the answer starts, re-derived every frame | ✓ VERIFIED | `the_automatic_rule_is_re_evaluated_every_frame`, `a_streaming_thinking_block_opens_and_a_finished_one_does_not` — `ok` |
| 16 | A block the user opened stays open across idle frames and later commits | ✓ VERIFIED | `a_thinking_block_the_user_opened_stays_open_when_the_answer_starts` on `AgentChat` — `ok` |
| 17 | Nothing about that choice is persisted; a relaunch starts collapsed | ✓ VERIFIED | `a_relaunched_app_starts_with_every_thinking_block_collapsed`; both keys use `get_temp`/`insert_temp` and nothing in `state.rs` names them; the test also asserts `!dirty_persist` — `ok` |
| 18 | One painter, one walk: no `StreamItem::`/`Part::` in the focus route's production half, and it calls `chat_items_ui` | ✓ VERIFIED (scan is token-based) | `the_focus_route_matches_no_stream_item_variant` — `ok`; P1 shows it going red; P2 records what evades it |
| 19 | One fold paints on both routes, and the focus composer posts through the session composer's path | ✓ VERIFIED | `a_reply_folded_once_paints_on_both_routes`, `the_focus_route_composer_posts_through_the_session_composers_path` — `ok` |
| 20 | The populated and sparse sidebar draw in 2 widths × 2 themes, each declaring strings only it paints | ✓ VERIFIED | `the_focus_sidebar_draws_populated_and_sparse_at_both_widths_and_both_themes` (8 passes) — `ok` |
| 21 | A sparse frame prints no `%` | ✓ VERIFIED | `the_sparse_focus_frame_prints_no_percentage` — `ok` |
| 22 | Every focus hit target is ≥44 px at 390×844, on both boxed-row branches, in both themes, with by-name guards | ✓ VERIFIED | `every_focus_hit_target_meets_the_touch_floor` — `ok` |
| 23 | At 390 the header compresses without overlap, the composer stays pinned, and the sheet shares the transcript's one scroll area | ✓ VERIFIED | `the_phone_focus_header_compresses_and_never_overlaps`, `the_phone_composer_stays_pinned_while_the_sidebar_scrolls` — `ok` |
| 24 | FOUND-10's floor is still measured from a title-only route, `AgentChat` is no longer exempt, and the recorded counts match the tree | ✓ VERIFIED | `floor()` = `fixtures::empty()` on `Screen::FirstRun` (`screen_tests.rs:153-157`); `is_title_only` = `FirstRun` alone (`:165-167`); `the_matrix_covers_every_screen` asserts `!is_title_only(AgentChat)` (`:287-291`); `report_screen_text_counts` printed `FirstRun 34 / Projects 36 / AgentChat 50` at 1440×900 and `FirstRun 15 / Projects 18 / AgentChat 30` at 390×844 — identical to the table above `floor()` |
| 25 | The session screen's density did not move | ✓ VERIFIED | The only `chat_items_ui` call for it is `Density::Roomy` (`ui_session.rs:402`); `Density::default()` is `Roomy`; `the_session_route_keeps_its_roomy_card` requires the card body to paint with nothing to click — `ok` |
| 26 | The composer, queue and permission paths are untouched | ✓ VERIFIED | The phase's only change to them is `fn` → `pub(crate) fn` plus docs (`git diff … \| grep '^-'` on `ui_session.rs`: just the signature lines); `ui/composer.rs` and `ui/permission_prompt.rs` are absent from `git diff --name-only`; `ui::composer` 18/18 unchanged |
| 27 | Escape does not close focus mode, and that assertion can fail | ✓ VERIFIED | `ui_agent_chat.rs:1411-1414` drives `app.handle_shortcuts(ui.ctx())` before `frame_ui`; P3 and P4 both go red with `left: Session, right: AgentChat` |

**Score: 27/27.**

### Required artifacts

| Artifact | Expected | Status | Details |
|---|---|---|---|
| `bins/client/src/ui_agent_chat.rs` (new, 1291 lines) | the route, header, column, activity line, and both D-47/ESC tests | ✓ VERIFIED | `agent_chat_route:41`, `focus_header:164`, `focus_column:226`, `activity_label:317`, `activity_line:350`; **18 tests** (16 + 05-07's 2), 0 stubs |
| `bins/client/src/ui/chat_sidebar.rs` | five sections, the window/percent/cost rules, row builders | ✓ VERIFIED (source fixed by 05-07) | `model_window:107`, `context_percent:141`, `context_label:166`, `context_rows:188`, `running_rows:222`, `modified_rows:248`, `ChatSidebar::new:289`, `show:331`; **12 tests** (10 + 05-07's 2) |
| `ui_session::Density` + parameterised painter | one painter, two densities | ✓ VERIFIED | `:30-47`, `:761-796`, `:1022-1084`, `:1291-1332` |
| `chat_stream::{InFlight, in_flight}` | the line's only source | ✓ VERIFIED | `:378-449`, 7-row unit test |
| `ui/thinking_block.rs` openness as an input | D-53 | ✓ VERIFIED | `open:50`, `open(Some(..))` forced per frame `:72`, `thinking_open:93` |
| `ui_main.rs` shell-panel drop + `FOCUS`-aware toggles | D-24 | ✓ VERIFIED | `full_screen:49`, `top_bar_buttons:541-575` |
| fixtures `focus_populated` / `focus_sparse` (+ 05-07's `focus_after_model_switch`) and their guards | non-vacuous CHAT-05 cases | ✓ VERIFIED | `focus_populated:213`, `focus_after_model_switch:249`, seeds `:674-800`, `the_sparse_focus_fixture_has_nothing_to_report:1003`, `the_populated_focus_fixture_can_answer_all_three_sections:1046`, `the_switched_focus_fixture_keeps_the_call_and_the_session_apart:1117` |
| ten `docs/decisions.md` entries | the judgement calls, with tests | ✓ VERIFIED | ten `## 2026-11-21` headings, `decisions.md:2217-2472`; entry 5 (`:2301`) records what 05-07 corrected and the tenth (`:2449`) records the fix |

### Key links

| From | To | Via | Status | Details |
|---|---|---|---|---|
| session header `FOCUS` button | `Screen::AgentChat` | `router.go` on click | WIRED | `ui_session.rs:327-337`; found by accessible name at 1440 **and** 390 and clicked in `focus_mode_opens_from_the_session_header_and_escape_does_not_close_it` |
| palette `AgentChat` row | `Screen::AgentChat` | `run_palette` | WIRED | `ui_main.rs:1704`, `the_palette_navigates_to_its_screen` — `ok` |
| focus route | `chat_stream::items` → `chat_items_ui(Compact)` | `ui_agent_chat.rs:268-269` | WIRED | one call, one painter; the D-47 scan requires the painter call |
| focus route | prompts via `chat_items_ui`, `composer_ui` | `:246-262` | WIRED | prompts are transcript rows now, so the route passes `answers`/`reveal` to the one painter; `composer_ui` is the same method the session route calls (the merge removed `permissions_ui`) |
| `ChatSidebar` | `SessionState.last_usage` + `usage.cost_usd` + `SettingsState.models` + executor + `live_diffs` | `agent_chat_route:58-105` | WIRED | occupancy from `last_usage`, money from `usage`, one `window` shared with the header |
| activity line | `chat_stream::in_flight` → `ui::message::live_status` | `:243-250`, `:354` | WIRED | `live_status`'s only route caller; the only other caller is `ui/gallery.rs:516` |
| collapsed row | `expanded_tool_run_ui` | `:1082` | WIRED | the same function the roomy route paints |
| thinking header click | egui temp `Id::unique(("thinking-open", key))` | `:900-912` | WIRED | absolute id, temp storage only |
| breadcrumb | `Router::crumb_target` → `Screen::Session` | `router.rs:139-152` | WIRED | the crumb click in the Escape test lands on `Session` |

### Data-flow trace (Level 4)

| Artifact | Data variable | Source | Produces real data | Status |
|---|---|---|---|---|
| header figure | `window` + `session.last_usage.total_tokens()` + `session.usage.cost_usd` | `SettingsState.models` (fetched) + reducer `Usage` events (wire) | yes: last call over its own model's window, cumulative money | ✓ FLOWING (05-07) |
| Context rows | same two | same | same | ✓ FLOWING (05-07) |
| Running-on rows | `session.executor` / `executor_device_id` / `settings_data.devices` | executor status events + device list | yes | ✓ FLOWING |
| Modified-files rows | `session.live_diffs` | live diff events, per turn | yes; empty → `not reported` | ✓ FLOWING |
| Activity line | `in_flight(&session)` | `messages` (committed parts) + session status | yes | ✓ FLOWING |
| Transcript | `items(&session)` | `messages` | yes | ✓ FLOWING |
| Collapsed-row open state | egui temp `("focus-row-open", ItemKey)` | user clicks | in-process by design (D-50) | ✓ FLOWING |
| Thinking open state | egui temp `("thinking-open", ItemKey)` | user clicks + `is_last_item && is_streaming()` | in-process by design (D-53) | ✓ FLOWING |
| Populated fixture seed | one folded `Usage`, one device, one executor, one live diff, a trailing unanswered `read` | `fixtures.rs:651-742`, folded through `apply` | yes, and guarded | ✓ FLOWING |

### Behavioral spot-checks

| Behaviour | Command | Result | Status |
|---|---|---|---|
| The whole client suite is green on the phase's tree | `mbx test -p smutje-client -- --test-threads=1` | first pass 375 passed, 1 ignored; after 05-07 **381 passed, 1 ignored**, 0 failed (40.87 s) | ✓ PASS |
| The D-47 scan reads the production half and goes red on a copied walk | `mbx test -p smutje-client ui_agent_chat::tests::the_focus_route_matches_no_stream_item_variant` (with P1 / P2 applied) | `ok` clean; `FAILED` with P1; `ok` with P2 | ✓ PASS (with a recorded limit) |
| The Escape press reaches `handle_shortcuts` and can fail | same filter (with P3 / P4 applied) | `ok` clean; `FAILED` both times with `left: Session, right: AgentChat` | ✓ PASS |
| A blind section cannot paint a dot | `ui::chat_sidebar::tests::{the_blind_sections_carry_no_status_tone,a_tone_less_sidebar_paints_no_dot}` (with P5) | `ok` clean; `FAILED` both with P5 (`9 shapes against 8 texts`) | ✓ PASS |
| FOUND-10 counts still match the documented table | `report_screen_text_counts -- --ignored --nocapture` | 34/36/50 desktop, 15/18/30 phone — identical to the doc | ✓ PASS |
| The context figure is occupancy | P7 probe through `model_window` + `context_label` (fixture A 84k→B 5k; and A 84k→B 120k) | `5% · $0.710` / `30% · $0.710` (last call), against the forbidden `89% · $0.710` / `51% · $0.710` | ✓ PASS (05-07) |
| The figure's source is the last call, not the session | P8: callers pointed back at `self.session.usage` | `a_model_switch_frame_reports_the_last_call` **FAILED**, frame dumped `"89% · $0.710"`; reverted, diff sha1 unchanged | ✓ PASS (05-07) |
| The wasm pass is blocked | `command -v trunk`, `command -v wasm-bindgen`, `ls -la bins/client/dist` | both not found; bundle dated 10 Nov 13:16 | ? SKIP (blocked, not passed) |
| Two clients on one session | — | needs a broker and a second client | ? SKIP |

### Requirements coverage

| Requirement | Source plan(s) | Description | Status | Evidence |
|---|---|---|---|---|
| CHAT-01 | 05-01, 05-02, 05-04, 05-05 | Same stream at compact density, centred 880 px, 44 px header | ✓ SATISFIED | Truths 1–8; 16 `ui_agent_chat::` passes |
| CHAT-02 | 05-02, 05-04, 05-07 | Sidebar shows context usage, running-on, modified files; blind sections say "not reported" | ✓ SATISFIED | Absences, dots, cost and window attribution verified in the first pass; "context usage" is now the last call over its own model's window (truth 12; gap 1 closed, six tests) |
| CHAT-03 | 05-03 | Thinking collapses when the reply starts | ✓ SATISFIED | Truths 15–17; three `ui_session` tests, two of them on `AgentChat` |
| CHAT-04 | 05-01, 05-04 | One renderer, both directions | ✓ SATISFIED | Truths 18–19; structural scan + two behavioural tests + the composer path |
| CHAT-05 | 05-04, 05-05 | Frame test over populated and sparse sidebar | ✓ SATISFIED | Truths 20–23; 8 matrix passes + the phone floor walk |
| — | orphan check | `grep "Phase 5" .planning/REQUIREMENTS.md` maps only CHAT-01…05; CHAT-06 is backlog | ✓ none orphaned | — |

**Bookkeeping, not code (state as of this pass, 2026-11-21 00:54):** `REQUIREMENTS.md` now reads `CHAT-01…05 … Complete` — the `CHAT-03 … Pending` cell the first pass flagged was flipped during this re-verification (uncommitted), and `ROADMAP.md` now lists 7 plans with `05-06-PLAN.md` ticked and a "Gap closure" wave for 05-07. Still open: `05-07-PLAN.md` is unticked (it has not landed), `.planning/STATE.md` still says "Plan: 6 of 6 executed" and points at the 777-test gate, and `05-VALIDATION.md:200`'s "CHAT-05 flipped … deliberately not done here" now disagrees with the table's `Complete` (flipped in `0acd223`, 05-04). None of these affect the code verdict.

**05-07's record, as found:** the fix is **uncommitted** — `git log e322da3..HEAD` is empty and `05-07-SUMMARY.md` **does not exist**, although the new `docs/decisions.md` entry names it as the home of the observed must-fail. So the code is closed and the paper is not: the orchestrator must commit the six files, write the SUMMARY (or drop that reference), tick `05-07-PLAN.md` and refresh `STATE.md` before the phase can be called done.

### Anti-patterns found

No `TODO`/`FIXME`/`PLACEHOLDER`/`unimplemented!` in any file this phase touched — the only `TODO` matches are assertions about the context strip's real tab label (`ui_agent_chat.rs:549/561`), not marker comments. No `return null`-equivalent, no empty handler, no fetch whose result is dropped.

| File | Line | Pattern | Severity | Impact |
|---|---|---|---|---|
| ~~`ui/chat_sidebar.rs` + `reducer.rs`~~ | `chat_sidebar.rs:107-193`, `reducer.rs:237-240` | cumulative `usage` divided by one model's window | ✅ **Resolved by 05-07** | `last_usage` now supplies the numerator and the presence check; the money keeps `usage`. Kept for the record (gap 1, closed) |
| ~~`ui/chat_sidebar.rs`~~ | now `137-139` | doc: "a call that overran its window reads as `104 %`, which is a fact" | ✅ **Resolved by 05-07** | the sentence is now true: with one call's tokens, >100 % is that call's overrun |
| `ui_agent_chat.rs` | `1357-1364` | the D-47 guard matches the literal substrings `StreamItem::`/`Part::` | ⚠️ Warning | P2 shows an aliased import (`SI::Prose`) passes; the guard is a smoke alarm, not a proof. Its third assertion (`chat_items_ui(` present) still stops the realistic "copy *instead of* the painter" move, and the behavioural tests pin the output |
| `ui_session.rs` / `reducer.rs` | `ui_session.rs:895`, `reducer.rs:381-387` | a streamed delta carries no part kind, so a live reasoning row paints as prose until `MessageUpdated` flips it | ℹ️ Info (Phase 3 model, tested at `reducer.rs:829`) | the auto-collapse happens at commit granularity, so a live turn shows the Thinking block appear already collapsed rather than closing under the reader's eyes. D-53's rule is correct over the states the reducer produces; this bounds what "when the answer starts" means live |
| `ui/screen_tests.rs` | `153-157` | FOUND-10 floor is exactly `Projects − 2` (36 vs 34) at every Desktop size | ℹ️ Info | one lost label on `Projects` (or any label lost from `FirstRun`, which moves the floor down) fails the matrix; documented in the test as "the reason to keep an eye on the welcome route" |
| `ui_agent_chat.rs` | `164-211` | the header prints a percentage without naming the model it is a percentage of | ℹ️ Info | after a selection change but before the new model runs, the sheet shows the old model's tokens against the old model's window while the composer names the new one; defensible (the window is the spender's) but ambiguous — a `of claude-sonnet-4's window` clause would remove the doubt |
| `.planning/REQUIREMENTS.md` / `05-VALIDATION.md` | `154`, `:200` | CHAT-05 was flipped in 05-04 against 05-VALIDATION's own sign-off; CHAT-03's cell was `Pending` until this pass | ℹ️ Info | record only; the CHAT-03 cell now reads `Complete` (uncommitted), the sign-off sentence is historical and should be read as such |
| `docs/decisions.md` | `2316-2321` | "A percentage above 100 is now evidence of a wrong accumulator, not an overrun" | ℹ️ Info (new, 05-07) | disagrees with `context_percent`'s own doc: one call *can* exceed its window, so the accurate sentence is "above 100 is now at worst one call's overrun, never a session sum" |
| `ui/fixtures.rs` | `1050-1054` | `the_populated_focus_fixture_can_answer_all_three_sections` still passes `&app.session.usage` to `model_window` | ℹ️ Info (new, 05-07) | numerically identical with one event, so it passes — but it no longer exercises the route's real input; it should read `last_usage` |

### Honest limits this verification adds to `05-VALIDATION.md`

1. **The one-renderer guard is a token scan.** It reads the production half (split at the first `#[cfg(test)]`), asserts its own premise (`fn agent_chat_route` present), builds its needles from `concat!` fragments so it cannot count itself, and requires `chat_items_ui(` — all confirmed. It does not see an aliased or wildcard-imported `match`. The behavioural half (`the_focus_route_and_the_session_route_paint_the_same_rows`, `a_reply_folded_once_paints_on_both_routes`) is what would have to hold if someone evaded it.
2. **The Escape assertion is falsifiable for every working form of the regression** (P3, P4). The one form it would not catch — navigation inside `if escape {` with `owns_escape()` unchanged — is inert on this route, because nothing owns Escape on `AgentChat`, so it is not a regression that could ship.
3. **The thinking rule is asserted over reducer transitions, not over live deltas** (see the anti-pattern above).
4. **"Same markdown"** is shared-painter, not a markdown-feature assertion on the focus frame.
5. **The `vice versa` direction of CHAT-04** is the session→focus route flip over one state, not a send driven from the session composer.
6. **The phone passes scroll.** The matrix and the floor walk send a wheel before measuring the stacked sheet, and `scroll_page_to_show` refuses to pass until the named node is inside `phone_frame()` — which is stronger than `rect_of`, since AccessKit reports layout rects for culled rows.

### Human verification required

All automated truths pass, so the phase is `human_needed`. **Exactly what a human must still do**, in the order that unblocks acceptance:

1. **Install the browser toolchain and re-run the wasm pass** (the acceptance blocker). `cargo install trunk wasm-bindgen-cli` (or the project's pinned versions), `trunk build --release` in `bins/client`, then serve it and open focus mode: stream one mock turn, expand a collapsed `edit` row, scroll the stacked sheet at 390 px, and check the console. `trunk` and `wasm-bindgen` are not on `PATH`, and `bins/client/dist` is dated 10 Nov 13:16 — before phases 1–5 — so the checked-in bundle tests the wrong code and must not be used. The two `--target wasm32-unknown-unknown` *builds* prove the route compiles; they do not render it.
2. **Read the frame by eye in both themes** at 1440×900 and 390×844, populated and sparse: contrast, rhythm, and whether the 44 px band reads as a header. Record it as a pass or a defect list; nothing in the suite can judge it.
3. **Use a thumb at 390×844** on the collapsed tool row, the composer and the breadcrumb: the tests prove ≥44 px and reachability by wheel, not comfort.
4. **Run two clients on one session** and watch a focus-mode send appear on the other device from the wire.
5. **Type through an IME** in the focus composer (the harness cannot emit `ImeEvent`s).

### Gaps summary

**No open gaps.** The one gap — the sidebar's context figure reading the session's cumulative tokens — is closed: `last_usage` is assigned per `Usage` event, every occupancy surface reads it, `context_percent` is pure over `(tokens, window)`, and the money surfaces keep `usage`. Reproduced at both the fixture (A 84k then B 5k → `5% · $0.710`, with `89% · $0.710` as the forbidden reading) and the earlier adversarial case (A 84k then B 120k → `30%`, not `51%`), and the caller mutation makes the new frame test fail with `89% · $0.710` in the dumped frame. The client suite is 381 passed / 1 ignored, +6 for the six new tests, with no regression in the matrices, the phone walk, the D-47 scan or the Escape test.

What remains is not code: the five manual items above (the browser pass is **blocked**, not passed) and the record — the 05-07 change set is uncommitted, `05-07-SUMMARY.md` is absent (and referenced by the new decisions entry), `05-07-PLAN.md` is unticked, and `STATE.md` still says 6 of 6. `REQUIREMENTS.md`'s `CHAT-03` cell was flipped to `Complete` during this pass, so the three status cells the first pass flagged are down to none — only the 05-07 paperwork is outstanding.

---

_Verified: 2026-11-21T00:54+01:00 (first pass 00:43; re-verified after 05-07 at 00:54)_
_Verifier: gsd-verifier (independent pass; no SUMMARY claim taken on trust)_
