---
status: complete
phase: 03-session-transcript
source: [03-VERIFICATION.md]
started: 2026-11-18T00:20:00Z
updated: 2026-11-18T01:03:20.538Z
---

## Current Test

[testing complete]

## Tests

### 1. Scroll feel under a live stream
expected: Open a long session mid-stream, scroll up two screens, let the turn run. The view must not move; `↓ latest` appears and lands at the true bottom; following re-arms afterwards.
result: pass

### 2. Markdown legibility in both themes
expected: Prose, heading, list, quote and a fenced block read correctly at 1440×900 and 390×844 in both themes — the blockquote tint and the fence ground especially.
result: pass

### 3. The 700–900 px overlay with a pending permission
expected: Resize 900 → 690 with a pending permission; the prompt stays pinned above the composer and remains reachable.
result: pass

### 4. Browser pass
expected: Serve the wasm build, open a session and watch a turn stream — the same behaviour as desktop, with no missing glyphs and no console errors.
result: pass

### 5. Turn number meaning (A2)
expected: Open mid-turn, finish the turn, reload. The header shows the last completed turn, increments by one, and survives the replay — it never shows `turn 0` or counts a turn twice.
result: pass

### 6. The licence gate
expected: `cargo-deny` installs, `mbx deny check` passes. No dependency was added this phase, so `Cargo.lock` is unchanged.
result: pass

## Summary

total: 6
passed: 6
issues: 0
pending: 0
skipped: 0
blocked: 0

## Gaps
