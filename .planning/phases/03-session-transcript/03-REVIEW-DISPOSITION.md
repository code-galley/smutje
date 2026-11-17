---
phase: 03
review: 03-REVIEW.md
titles: json
findings:
  - id: CR-01
    severity: critical
    disposition: fixed
    title: "The markdown cache key omits the type scale, so a font-size change leaves every cached job at the old size"
  - id: CR-02
    severity: critical
    disposition: fixed
    title: "The cache identifies text by byte length, so a replace-in-place at equal length serves the previous job indefinitely"
  - id: WR-01
    severity: warning
    disposition: open
    title: "The T-03-06 caps cover fenced code only; the `Pre` fallback \u2014 where tables land \u2014 is unbounded"
  - id: WR-02
    severity: warning
    disposition: open
    title: "The cache's clear-all eviction makes it worse than no cache once the transcript exceeds 512 items"
  - id: WR-03
    severity: warning
    disposition: open
    title: "`ItemKey` is a process-global salt, but only the `Part` variant is unique across sessions"
  - id: WR-04
    severity: warning
    disposition: open
    title: "The transcript's scroll salt names the session but not the mount, so two mounts of one session share an offset"
  - id: WR-05
    severity: warning
    disposition: open
    title: "Empty inline spans paint nothing, so characters disappear from the rendered text (and `no_input_line_is_lost` cannot see it)"
  - id: WR-06
    severity: warning
    disposition: open
    title: "The composer still advertises two shortcuts nothing implements \u2014 one of which this phase's own decisions forbid"
  - id: WR-07
    severity: warning
    disposition: open
    title: "A reused `call_id` attaches one result to two call rows and drops the other result"
  - id: WR-08
    severity: warning
    disposition: open
    title: "`checkpoints > 0` is an impossible-state guard, and the comment justifying it states the opposite of what the reducer does"
  - id: IN-01
    severity: info
    disposition: open
    title: "A compaction marker whose anchor is absent from `messages` is silently dropped"
  - id: IN-02
    severity: info
    disposition: open
    title: "`starts_message` is computed for the compaction marker and discarded"
  - id: IN-03
    severity: info
    disposition: open
    title: "`fence_job` leaves a blank line under every code block and truncates silently"
  - id: IN-04
    severity: info
    disposition: open
    title: "A cache hit never repairs a short job vector, so the tail is rebuilt every frame"
  - id: IN-05
    severity: info
    disposition: open
    title: "`docs/decisions.md` cites two line numbers that no longer exist"
  - id: IN-06
    severity: info
    disposition: open
    title: "`TranscriptView` is app-global, so `at_bottom` and `jump_to_latest` leak across a session switch"
  - id: IN-07
    severity: info
    disposition: open
    title: "A reconnect-race placeholder keeps `session.updated_at` as its `created_at` and can sort to the wrong place"
open: 15
total: 17
---

# Phase 03: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-01 | critical | fixed | fixed this run: `scale` joined the cache key; `a_same_length_replacement_or_a_scale_change_misses_the_cache` pins it |
| CR-02 | critical | fixed | fixed this run: `text_hash` (FNV-1a) joined the cache key; same test pins the equal-length replacement |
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

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
