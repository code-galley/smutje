---
phase: 02
review: 02-REVIEW.md
titles: json
findings:
  - id: CR-01
    severity: critical
    disposition: fixed
    title: "The global Escape consume kills vim mode and every editor Escape popup"
  - id: CR-02
    severity: critical
    disposition: fixed
    title: "At phone width a routed destination is only drawn when the mobile tab is Chat"
  - id: WR-01
    severity: warning
    disposition: open
    title: "`crumb_target`'s arithmetic disagrees with how the crumb list is built"
  - id: WR-02
    severity: warning
    disposition: open
    title: "The composer's `widget_info` downgrades the multiline text input's role"
  - id: WR-03
    severity: warning
    disposition: open
    title: "`primitives::clickable_row` is still an unnamed interactive node"
  - id: WR-04
    severity: warning
    disposition: open
    title: "The `MAX_DIFF_LINES` cap silently truncates counts and the editor's hunk cards"
  - id: WR-05
    severity: warning
    disposition: open
    title: "`assert_controls_are_labelled` passes when the frame has no interactive nodes"
  - id: WR-06
    severity: warning
    disposition: open
    title: "The \"one width breakpoint\" scan is narrower than the invariant it names"
  - id: WR-07
    severity: warning
    disposition: open
    title: "The Settings category nav is now inside the scroll area"
  - id: WR-08
    severity: warning
    disposition: open
    title: "A stale `#[allow(dead_code)]` hides two dead router items"
  - id: IN-01
    severity: info
    disposition: open
    title: "Avatars are announced as buttons but do nothing"
  - id: IN-02
    severity: info
    disposition: open
    title: "The FOUND-10 matrix never renders a Compact frame"
  - id: IN-03
    severity: info
    disposition: open
    title: "`shell_floor - 1` can panic with an overflow instead of a diagnostic"
  - id: IN-04
    severity: info
    disposition: open
    title: "`text::shorten` does not honour `max == 0` (pre-dates the diff)"
  - id: IN-05
    severity: info
    disposition: open
    title: "`live_diff_hunks_ui` keeps an unused `path` parameter"
open: 13
total: 15
---

# Phase 02: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-01 | critical | fixed | fixed in this run: owns_escape() guards the consume; escape_belongs_to_the_focused_widget_when_nothing_is_open pins it |
| CR-02 | critical | fixed | fixed in this run: Phone draws any non-Session route; a_phone_destination_draws_over_any_selected_tab pins it |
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

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
