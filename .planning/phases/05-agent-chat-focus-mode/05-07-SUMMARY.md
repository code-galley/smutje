---
phase: 05-agent-chat-focus-mode
plan: 7
subsystem: client-sidebar
tags: [gap-closure, chat-02, usage-accumulators, honesty, verification]
gap_closure: true

# Dependency graph
requires:
  - phase: 05-agent-chat-focus-mode
    provides: "05-02 — the header figure, `context_percent`, `context_rows` and `model_window`, which took the cumulative `usage`"
  - phase: 04-session-interaction-and-shell
    provides: "04-15 — the mid-session model switch, which made `usage(A) / window(B)` reachable"
provides:
  - "`SessionState.last_usage` — the most recent `Usage` event, assigned not accumulated"
  - "every occupancy surface (header %, `X of Y tokens`, `% of window`) reads the last call; money stays cumulative"
  - "a fixture and frame test where two models report usage, so the single-event blind spot cannot return"
affects: ["CHAT-02", "05-VERIFICATION.md", "the status bar's token meter (still cumulative, deliberately)"]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Two accumulators, one event: a session fact and a call fact must not share a field"
    - "A pure `context_percent(tokens, window)` so every call site names its accumulator instead of inheriting one"
    - "A fixture with two `Usage` events, because a suite where every fixture folds one cannot see an accumulation bug"

key-files:
  modified:
    - bins/client/src/reducer.rs
    - bins/client/src/ui/chat_sidebar.rs
    - bins/client/src/ui_agent_chat.rs
    - bins/client/src/ui/fixtures.rs
    - docs/decisions.md

key-decisions:
  - "The context percentage is the last call's occupancy over the window of the model that made that call; the money figure is the session's cumulative spend. They are allowed to come from different accumulators, and a seam test pins it."
  - "`context_percent` takes `(tokens, window)` rather than a `TokenUsage`, so a caller cannot pass the session sum by accident."
  - "The status bar's token meter stays cumulative — it says `today`, which is a session claim, not a context claim."

# Metrics
duration: ~25min
completed: 2026-11-21
---

# 05-07 — The context figure measures the last call, not the session

## The defect

`05-VERIFICATION.md` scored the phase 26/27 and named the one truth that failed:
`SessionState.usage` accumulates **every** `Usage` event (one per provider call),
and the header divided that sum by a single model's `context_window`. Before
04-15 a session could not change models, so the mix was accidentally harmless;
the model switch turned it into a fabrication. The verifier's probe: model A 84k
then model B 120k printed `51% · $0.710` — neither A's nor B's occupancy. Every
test passed because every fixture folded exactly one `Usage` event.

## The fix

- `SessionState` gains `last_usage`, **assigned** per `Usage` event; `usage`
  keeps adding. Both fields carry a doc block stating which accumulator is for
  what, and the `Usage` arm names the defect it prevents.
- `context_percent` is pure over `(tokens, window)`; `context_label` and
  `context_rows` take the last call's tokens plus the session's cost, so the
  percentage and the `X of Y tokens` row agree while `spent $…` stays cumulative.
- `model_window`'s presence check reads `last_usage`, so the denominator follows
  the call whose tokens are in the numerator.
- Fixture `focus_after_model_switch` (A 84k/200k, then B 5k/100k) and an
  end-to-end frame test on `Screen::AgentChat`.

## Verification

| Command | Exit | Result |
|---|---|---|
| `mbx fmt --all -- --check` | 0 | clean |
| `mbx clippy --workspace --all-targets -- -D warnings` | 0 | clean |
| `mbx test --workspace -- --test-threads=1` | 0 | **783 passed, 0 failed, 1 ignored, 54 targets** |
| `mbx build -p smutje-protocol --target wasm32-unknown-unknown` | 0 | 0 warnings |
| `mbx build -p smutje-client --target wasm32-unknown-unknown` | 0 | 0 warnings |
| `mbx deny check` | 0 | advisories ok, bans ok, licenses ok, sources ok |

Six new tests: `context_percent_uses_the_last_call_not_the_session_total`,
`a_model_switch_does_not_measure_the_new_window_against_old_tokens`,
`the_focus_header_keeps_the_cumulative_cost_while_the_percentage_tracks_the_last_call`,
`a_model_switch_frame_reports_the_last_call`,
`context_rows_keep_the_live_context_and_the_cumulative_cost_apart`,
`the_switched_focus_fixture_keeps_the_call_and_the_session_apart`.

**Must-fail, observed:** pointing `context_label`/`context_rows` back at
`self.session.usage` made `a_model_switch_frame_reports_the_last_call` fail with
`"89% · $0.710"` in the frame and `"5% · $0.710"` absent. Reverted; the tree is
byte-identical to the pre-probe state.

## Re-verification

`gsd-verifier` re-checked the single gap and moved the report to
`status: human_needed`, **27/27**, `gaps_remaining: []`, no regressions. It also
caught two things this plan left behind: a fixture guard still reading the
session sum (now `last_usage`), and a decision sentence that contradicted
`context_percent`'s own doc about overruns (now "at worst one call's overrun").

## Remaining

Manual and environmental only, all recorded in `05-VERIFICATION.md`: the browser
pass (blocked — `trunk`/`wasm-bindgen` absent, `dist` predates phases 1–5), an
eyes-on both-theme read at both widths, a real thumb, two clients on one
session, and IME in the focus composer. No code item remains.
