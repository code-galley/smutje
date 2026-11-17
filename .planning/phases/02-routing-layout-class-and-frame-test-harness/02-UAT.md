---
status: testing
phase: 02-routing-layout-class-and-frame-test-harness
source: [02-VERIFICATION.md]
started: 2026-11-17T17:25:00Z
updated: 2026-11-17T17:25:00Z
---

## Current Test

number: 1
name: The 700–900 px reflow walk
expected: |
  Nothing is unreachable; the context tab strip reopens the panel as an overlay;
  the breadcrumb still walks back; no panel content is clipped.
awaiting: user response

## Tests

### 1. The 700–900 px reflow walk
expected: Open a session and resize 900 → 860 → 800 → 760 → 700 → 690 px. Nothing is unreachable; the context tab strip reopens the panel as an overlay; the breadcrumb still walks back; no panel content is clipped.
result: [pending]

### 2. The gallery's visual weight
expected: Open the gallery at 1440×900 in both themes and compare padding, underline, hierarchy, the migrated chip weight/radius and the primary button's ink against docs/ui-design.md §3. The gallery still reads as the §3 component set, and the two weight/colour changes recorded in 02-08/02-09 are acceptable.
result: [pending]

### 3. The licence gate
expected: `cargo-deny` installs, `mbx deny check` passes, and `Cargo.lock` is unchanged for this phase.
result: [pending]

## Summary

total: 3
passed: 0
issues: 0
pending: 3
skipped: 0
blocked: 0

## Gaps
