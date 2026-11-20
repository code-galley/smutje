---
phase: "5"
slug: "agent-chat-focus-mode"
status: gate-run
nyquist_compliant: true
wave_0_complete: true
created: "2026-11-21"
---

# Phase 5 — Validation Strategy

> Closing plan 05-06. This file records what the gate printed, not what the phase
> intended. Every command below was run from the repo root through `mbx`; every
> acceptance cell names a test that exists in this tree.

---

## 1. What this phase promises

`.planning/ROADMAP.md` §Phase 5, quoted:

1. Focus mode shows the same conversation at compact density, centred at 880 px
   under a 44 px header, with the same tool rows, markdown and permission prompts
   as the session screen.
2. The sidebar reports context usage, what the turn is running on, and the
   modified files; any section the backend cannot answer says "not reported"
   rather than showing a plausible number.
3. A thinking block collapses on its own when the answer starts, and stays open
   when the user opened it.
4. A message sent in focus mode appears in the session screen (and vice versa)
   with no second renderer behind it — one stream implementation serves both.
5. Both a populated and a sparse sidebar draw correctly in both themes and at
   phone width.

**Requirements:** CHAT-01, CHAT-02, CHAT-03, CHAT-04, CHAT-05
(`.planning/REQUIREMENTS.md:40-44`).

**The two constraining decisions:** D-47 — `chat_stream::items` stays the only
part→row mapping and the item painter is parameterised by density, never
duplicated; a second walk is a phase failure. D-48 — compact density changes
gutters, row spacing and the 880 px column only; not type scale, roles, colours
or the composer. (Both re-read from `05-CONTEXT.md`; the nine closing entries are
in `docs/decisions.md` under `2026-11-21`.)

---

## 2. Test Infrastructure

`AGENTS.md` forbids plain `cargo`: `target/` is a symlink into mbx's cache, so a
`cargo` run escapes its accounting and mbx's gc can evict the live target
directory mid-build. The phase gate is therefore six `mbx` commands, verbatim:

```bash
mbx fmt --all
mbx clippy --workspace --all-targets -- -D warnings
DOCKER_HOST=unix:///Users/scheffel.m/.rd/docker.sock mbx test --workspace -- --test-threads=1
mbx build -p smutje-protocol --target wasm32-unknown-unknown
mbx build -p smutje-client --target wasm32-unknown-unknown
mbx deny check
```

`-- --test-threads=1` is the gate's form because two suites share state that
parallel execution interleaves: the client's frame tests share egui context and
`Harness` state, and the storage/server suites share one Postgres container. The
fourth and fifth commands are not optional: every file this phase changed is
compiled into the browser build, while `test_harness`/`fixtures`/`screen_tests`
are `#[cfg(test)]` and must stay invisible to it.

---

## 3. The gate, as run (2026-11-21, from the repo root)

| # | Command | Exit | What it printed |
|---|---------|------|-----------------|
| 1 | `mbx fmt --all` | **0** | no diff; `git status --short` shows no reformatted file (only the pre-existing untracked `animation-sample/`, untouched) |
| 2 | `mbx clippy --workspace --all-targets -- -D warnings` | **0** | 0 diagnostics (`-D warnings` would have failed the build); `Finished dev profile` |
| 3 | `mbx test --workspace -- --test-threads=1` | **0** | **54 targets: 777 passed, 0 failed, 1 ignored**. Client suite: **375 passed, 0 failed, 1 ignored** of 376 run in 42.74 s |
| 4 | `mbx build -p smutje-protocol --target wasm32-unknown-unknown` | **0** | `Finished dev profile` |
| 5 | `mbx build -p smutje-client --target wasm32-unknown-unknown` | **0** | `Finished dev profile` |
| 6 | `mbx deny check` | **0** | `advisories ok, bans ok, licenses ok, sources ok` |

The one ignored client test is `ui::screen_tests::report_screen_text_counts`
(`bins/client/src/ui/screen_tests.rs:219`,
`#[ignore = "reports counts; run with --ignored --nocapture"]`) — the human's
counts-reporting probe, which asserts nothing, not a skipped requirement.

**Focus-specific filters, same run:**

| Filter | Result |
|--------|--------|
| `mbx test -p smutje-client ui_agent_chat::` | 16 passed, 0 failed |
| `mbx test -p smutje-client ui::screen_tests::` | 38 passed, 0 failed, 1 ignored |
| `mbx test -p smutje-client ui::chat_sidebar::` | 10 passed, 0 failed |
| `mbx test -p smutje-client ui_session::tests::a_` | 12 passed, 0 failed |
| `mbx test -p smutje-client ui::discipline::` | 9 passed, 0 failed |

**The structural guard is in the run:** `the_focus_route_matches_no_stream_item_variant`
is one of the 16 `ui_agent_chat::` passes. It reads the production half of
`ui_agent_chat.rs` and fails on any `StreamItem::` or `Part::` in it, so no second
walk shipped behind the frame tests' back.

### Repairs made at the gate, and their observed failures

**1. The Escape half of `focus_mode_opens_from_the_session_header_and_escape_does_not_close_it`
was vacuous (05-05's sibling had the same shape).** `ClientApp::frame_ui` does
not call `handle_shortcuts` — the Escape owner is `eframe::App::ui`
(`app.rs:1222`) — so the press asserted nothing.

- *Before the repair*: with `handle_shortcuts` temporarily sabotaged to do
  `router.go(Screen::Session)` on Escape while on `AgentChat`, the test **passed**
  (`1 passed; 0 failed`), which is the proof it measured nothing.
- *After the repair*: the press runs `app.handle_shortcuts(ui.ctx())` before
  `frame_ui` (the same prologue as `app.rs:1317` and
  `screen_tests::the_phone_exit_is_the_breadcrumb_only`). Against the same
  sabotage it **failed**:

  ```text
  ---- ui_agent_chat::tests::focus_mode_opens_from_the_session_header_and_escape_does_not_close_it stdout ----
  thread '...' panicked at bins/client/src/ui_agent_chat.rs:1266:13:
  assertion `left == right` failed: 1440×900: Escape must not close focus mode — it never navigates (D-27, D-44)
    left: Session
   right: AgentChat
  test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 375 filtered out
  ```

- The sabotage was reverted; `git diff bins/client/src/app.rs` is empty and the
  test passes in the gate above. **No assertion was weakened**; the change makes
  the assertion real. Recorded in the SUMMARY and in `docs/decisions.md` entry 8.

No other repair was needed: clippy, the suites and both wasm builds were green on
the tree as inherited from waves 1–4.

---

## 4. Acceptance table

Every test below exists in the named file. `mbx test -p smutje-client <name>` is
the re-run command for each.

| # | ROADMAP criterion | Req | Named test(s) — and what fails if the claim is false | File |
|---|-------------------|-----|------------------------------------------------------|------|
| 1 | Same conversation, compact, 880 px, 44 px header, same tool rows/markdown/prompts, §4.2's live line | CHAT-01 | `the_focus_route_and_the_session_route_paint_the_same_rows` — both routes must paint the user's line, the agent's paragraph and the `read` row's target; a focus route with no transcript, or a compact density that loses a row type, fails. `the_focus_column_is_clamped_and_centred` — a 1400 px composer, a lost sheet, a still-mounted left panel or a doubled pad all land outside the 40 px bound. `the_focus_header_is_exactly_44_px` — a 60 px header moves the title's centre 8 pt. `a_click_on_a_collapsed_row_expands_the_full_component` — no clickable row, a hidden count, or a second component instead of the session screen's own fails. `the_activity_line_names_the_tool_in_flight` — a missing sentence, or a dot left behind, fails the shape delta. `an_idle_or_prose_only_frame_paints_no_activity_line` — a line on prose-only, completed, idle or permission frames fails. `a_permission_prompt_paints_above_the_composer_in_focus_mode` — a prompt scrolled into the transcript or painted below the input fails (this route's own proof; `the_permission_answer_settles_the_card` renders `Screen::Session` and is **not** cited here). | `ui/screen_tests.rs`, `ui_agent_chat.rs` |
| 2 | Sidebar reports context, running-on, modified files; blind sections say "not reported" | CHAT-02 | `context_label_says_not_reported_without_both_halves` — a `0%`, a percentage with no window, or `$—` for an absent price fails. `the_focus_header_reports_context_or_says_it_is_not_reported` — a stale figure after the data goes away, or `not reported` painted only in the sheet, fails; it also pins `42% · $0.210` inside the band. `the_blind_sections_carry_no_status_tone` — a dot on LSP/MCP or presence fails. `the_sparse_focus_frame_prints_no_percentage` — any `%` on the sparse fixture fails. | `ui/chat_sidebar.rs`, `ui_agent_chat.rs`, `ui/screen_tests.rs` |
| 3 | Thinking collapses when the answer starts, stays open if opened | CHAT-03 | `the_automatic_rule_is_re_evaluated_every_frame` — a one-shot latch that a later re-render misses fails. `a_thinking_block_the_user_opened_stays_open_when_the_answer_starts` — an automatic rule that overrides the user's click fails. `a_relaunched_app_starts_with_every_thinking_block_collapsed` — state that leaks into `Persisted` (surviving relaunch) fails. | `ui_session.rs` |
| 4 | One renderer, both directions | CHAT-04 | `the_focus_route_matches_no_stream_item_variant` — any `StreamItem::`/`Part::` in the focus route's production half, or a route that stops calling `chat_items_ui`, fails. `a_reply_folded_once_paints_on_both_routes` — a second renderer that disagrees about one fold fails. `the_focus_route_composer_posts_through_the_session_composers_path` — a forked submit/queue path fails. | `ui_agent_chat.rs`, `ui/screen_tests.rs` |
| 5 | Populated + sparse, both themes, phone width | CHAT-05 | `the_focus_sidebar_draws_populated_and_sparse_at_both_widths_and_both_themes` — the 8-case sheet (2 fixtures × 2 widths × 2 themes); a section missing from any case fails. `every_focus_hit_target_meets_the_touch_floor` — any interactive node under 44 px at 390×844, on either fixture, in either theme, fails (with by-name guards that the composer and the collapsed row were measured). `the_phone_focus_header_compresses_and_never_overlaps` — a wrapped title, a figure outside its band, or a first row above the band fails. `the_phone_composer_stays_pinned_while_the_sidebar_scrolls` — a second scroll area (unequal deltas for the sheet and transcript) or a composer/header that moves fails. | `ui/screen_tests.rs` |

**Requirement crosswalk:** CHAT-01 → row 1; CHAT-02 → row 2; CHAT-03 → row 3;
CHAT-04 → row 4; CHAT-05 → row 5. Each row is 1:1 with a requirement and each
requirement has a row; no row is empty and no requirement's only proof is manual.

**Rows I could not fill:** none. The plan also names `the_permission_answer_settles_the_card`
as *not* evidence for the focus route (it renders `Screen::Session`); it is
excluded by name above rather than substituted.

---

## 5. Manual-only items

| Behavior | Why manual | Status |
|----------|------------|--------|
| Both-theme legibility and composition of the focus frame at 1440 and 390 | The tests prove strings paint above a floor and that geometry holds; they cannot judge contrast in composition, rhythm or whether the eye reads the header as a header | **Unrun** — no human pass recorded for this phase |
| A thumb on a real device | The collapsed rows and the crumb are proven ≥44 px from the AccessKit tree and measured rects, not proven comfortable or reachable one-handed | **Unrun** |
| The browser/wasm pass | `mbx build -p smutje-client --target wasm32-unknown-unknown` proves the route compiles, not that it renders. `trunk`/`wasm-bindgen` are not installed in this environment (recorded in Phase 4 and unchanged), and the checked-in `bins/client/dist` predates phases 1–5 | **Blocked, not passed** — the roadmap's desktop **and browser** acceptance is half-met |
| Two clients on one session (send on one route, observe on the other, across devices) | Needs a real broker and a second client; `a_reply_folded_once_paints_on_both_routes` proves the shared renderer, not the wire | **Unrun** |
| IME composition in the focus composer | The harness cannot emit `ImeEvent`s (Phase 4's row, unchanged) | **Unrun** |

### Honest limits

- **The live status line ships, and its dot does not pulse.** §4.2 draws a pulsing
  dot; `activity_line` passes a constant `0.25` (full accent through the
  component's own alpha), and motion plus reduced-motion are **A11Y-05's**
  (Phase 9). A still accent dot makes the same claim; the pulse is the missing
  motion, and this file records it as unshipped rather than implied.
- **The line's subject is only the in-flight call's own tool and target.** It
  never narrates prose, never guesses a path, and is `None` unless the session is
  server-`Active`. That is deliberately narrower than "what the agent is doing":
  no prose, no phase name, no token count (the claim SESSION-06 removed).
- **Two §4.2 rows remain absent for the honest-absence reason.** The auto-compact
  threshold and the sandbox meta line have no reporting endpoint; entry 6 in
  `docs/decisions.md` records that a hard-coded number would be fabricated state.
- **Presence is backlog (CHAT-06).** "In this session" ships as `not reported`;
  no presence channel exists.
- **The focus route's scroll position is not persisted.** It is a route, not a
  preference (D-46); "In this session" memory is egui temp storage only.
- **What the walk does not measure:** contrast (the Phase 1 matrix covers tokens,
  not pairings introduced by this composition), font rasterisation at device
  scale, real LLM streaming (the suites use the mock provider/fixtures, per
  `AGENTS.md`), reduced motion, and anything the browser would paint.
- **One pre-existing untracked directory** (`animation-sample/`) is present in the
  working tree and was not created, needed or committed by this plan.

---

## Validation Sign-Off

- [x] All six gate commands pass, run through `mbx`, with exit status and counts
      recorded verbatim in §3
- [x] One acceptance row per ROADMAP criterion, each naming tests that exist
- [ ] CHAT-05 flipped / phase marked complete — **deliberately not done here**:
      the orchestrator runs independent verification next
- [x] No assertion weakened; the one repair is recorded with its before/after
      failure text in §3

**Approval:** automated gate green at 2026-11-21 (`mbx fmt`, `mbx clippy -D
warnings`, `mbx test --workspace -- --test-threads=1`, both wasm32 builds, `mbx
deny check`). The manual-only rows remain open for a human; the browser pass is
blocked by missing tooling and a stale bundle, and is recorded as **unrun**, not
as a pass.
