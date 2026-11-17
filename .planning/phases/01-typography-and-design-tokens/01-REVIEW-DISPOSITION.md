---
phase: 01
review: 01-REVIEW.md
titles: json
findings:
  - id: CR-01
    severity: critical
    disposition: open
    title: "Composer's unscoped `consume_key(NONE, Enter)` steals Enter from every later widget and makes Shift+Enter send"
  - id: WR-01
    severity: warning
    disposition: open
    title: "The selected accent swatch is never applied to egui's `Visuals`, so half the UI stays Rust"
  - id: WR-02
    severity: warning
    disposition: open
    title: "`has_pending()` omits five in-flight promises, so the executor switcher can sit on \"No executors reported yet.\""
  - id: WR-03
    severity: warning
    disposition: open
    title: "Diffs, the editor and the terminal all use a line height the design contract does not allow"
  - id: WR-04
    severity: warning
    disposition: open
    title: "Two parallel widget sets ship with the same names and different typography"
  - id: WR-05
    severity: warning
    disposition: open
    title: "The body-size preference does not scale four headline sizes"
  - id: WR-06
    severity: warning
    disposition: open
    title: "The chrome budget test stops one point below the highest base the app can reach"
  - id: WR-07
    severity: warning
    disposition: open
    title: "The terminal WebSocket token travels in the query string"
  - id: WR-08
    severity: warning
    disposition: open
    title: "`ThinkingBlock` cannot be used twice in one conversation \u2014 its collapsing id is a constant"
  - id: IN-01
    severity: info
    disposition: open
    title: "`line_of` and `line_of_char` are the same function"
  - id: IN-02
    severity: info
    disposition: open
    title: "`unreachable_promise`'s doc comment says the opposite of what happens"
  - id: IN-03
    severity: info
    disposition: open
    title: "`presence_never_collides_with_the_agent` only checks the default accent"
  - id: IN-04
    severity: info
    disposition: open
    title: "The phone-step test skips the boundary it names"
  - id: IN-05
    severity: info
    disposition: open
    title: "`every_spacing_rung_is_used` is satisfied by the gallery's own rows"
  - id: IN-06
    severity: info
    disposition: open
    title: "Two `dead_code` reasons are stale"
  - id: IN-07
    severity: info
    disposition: open
    title: "Closing a tab leaves its in-flight requests and agent-edit bookkeeping behind"
  - id: IN-08
    severity: info
    disposition: open
    title: "Necessity \u2014 `Text::with_line_ratio` has zero call sites"
  - id: IN-09
    severity: info
    disposition: open
    title: "Necessity \u2014 three \u00a72.3 constants exist only to be drawn by the gallery"
  - id: IN-10
    severity: info
    disposition: open
    title: "The wasm boot path still fails silently on a missing DOM node"
  - id: IN-11
    severity: info
    disposition: open
    title: "The colour scan's \"every colour is a token\" claim does not see CSS hex strings"
open: 20
total: 20
---

# Phase 01: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-01 | critical | open | - |
| WR-01 | warning | open | - |
| WR-02 | warning | open | - |
| WR-03 | warning | open | - |
| WR-04 | warning | open | - |
| WR-05 | warning | open | - |
| WR-06 | warning | open | - |
| WR-07 | warning | open | - |
| WR-08 | warning | open | - |
| IN-01 | info | open | - |
| IN-02 | info | open | - |
| IN-03 | info | open | - |
| IN-04 | info | open | - |
| IN-05 | info | open | - |
| IN-06 | info | open | - |
| IN-07 | info | open | - |
| IN-08 | info | open | - |
| IN-09 | info | open | - |
| IN-10 | info | open | - |
| IN-11 | info | open | - |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved.
Re-running the gate keeps every row it can.
