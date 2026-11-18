---
phase: 04
review: 04-REVIEW.md
titles: json
findings:
  - id: CR-01
    severity: critical
    disposition: fixed
    title: "`classify` consumes the frame's Enter globally, so the command palette's Enter dies and a draft posts from any field"
  - id: CR-02
    severity: critical
    disposition: fixed
    title: "Settled permission cards are cleared only by `SyncCheckpoint`, which many sessions never receive \u2014 the list is neither turn-bounded nor bounded at all"
  - id: CR-03
    severity: critical
    disposition: fixed
    title: "A message queued because a post was in flight is flushed into the turn that post started"
  - id: WR-01
    severity: warning
    disposition: open
    title: "A send in flight on a session switch is dropped with no recovery"
  - id: WR-02
    severity: warning
    disposition: open
    title: "The panel write-back is gated on \"any pointer down anywhere\", so a clamped window is persisted \u2014 and it flushes to disk every frame of a drag"
  - id: WR-03
    severity: warning
    disposition: open
    title: "The phone touch floor misses the tabs the walk does not visit \u2014 21 px file rows and four `.small_button`s"
  - id: WR-04
    severity: warning
    disposition: open
    title: "The phone pill reports 44 px but the interactive band is clipped"
  - id: WR-05
    severity: warning
    disposition: open
    title: "A prompt answered from this client never renders as a settled card \u2014 it vanishes"
  - id: WR-06
    severity: warning
    disposition: open
    title: "A failed permission POST leaves the card permanently \"answered\""
  - id: WR-07
    severity: warning
    disposition: open
    title: "`composers` is not cleared on logout or on a new login, unlike every other per-account field"
  - id: WR-08
    severity: warning
    disposition: open
    title: "The queue can stall forever because nothing requests a repaint for it"
  - id: WR-09
    severity: warning
    disposition: open
    title: "`FocusRequest` is not scoped to a session and its token check cannot fire"
  - id: WR-10
    severity: warning
    disposition: open
    title: "The terminal height is persisted per class only, while the panel id is salted per role \u2014 the 230 px default is unreachable"
  - id: IN-01
    severity: info
    disposition: open
    title: "Two `Composer`s with `session: None` share one id"
  - id: IN-02
    severity: info
    disposition: open
    title: "`send_plan`'s `streaming` parameter is dead by design"
  - id: IN-03
    severity: info
    disposition: open
    title: "`theme::terminal_height`, `TerminalRole::Editor`'s 230 px, and stale `#[allow(dead_code)]`s"
  - id: IN-04
    severity: info
    disposition: open
    title: "`PanelPrefs.phone.*` and `compact.right` are written or read by nothing"
  - id: IN-05
    severity: info
    disposition: open
    title: "`FocusTarget::SessionMention` has no constructor"
  - id: IN-06
    severity: info
    disposition: open
    title: "`TranscriptView.at_bottom` is write-only in the product"
  - id: IN-07
    severity: info
    disposition: open
    title: "`seed_open_flags` runs once, for whichever class happens to be first"
open: 17
total: 20
---

# Phase 04: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-01 | critical | fixed | fixed this run: the Enter decision is gated on `has_focus(composer_id)`; `enter_belongs_to_another_field_while_it_has_the_focus` pins it |
| CR-02 | critical | fixed | fixed this run: `MAX_SETTLED_PERMISSIONS` caps the list when no checkpoint clears it; `the_settled_list_stays_bounded_without_a_checkpoint` pins it |
| CR-03 | critical | fixed | fixed this run: a draft send with a queue arms the grace deadline before the spawn; `a_draft_send_with_a_queue_arms_the_grace_deadline` pins it |
| WR-01 | warning | open | - |
| WR-02 | warning | open | - |
| WR-03 | warning | open | - |
| WR-04 | warning | open | - |
| WR-05 | warning | open | - |
| WR-06 | warning | open | - |
| WR-07 | warning | open | - |
| WR-08 | warning | open | - |
| WR-09 | warning | open | - |
| WR-10 | warning | open | - |
| IN-01 | info | open | - |
| IN-02 | info | open | - |
| IN-03 | info | open | - |
| IN-04 | info | open | - |
| IN-05 | info | open | - |
| IN-06 | info | open | - |
| IN-07 | info | open | - |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
