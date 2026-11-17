---
phase: "3"
slug: "session-transcript"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-11-17"
---

# Phase 3 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Seeded from `03-RESEARCH.md` § Validation Architecture.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust `#[test]`, inline `#[cfg(test)]` modules; 151 client tests at Phase 2 close |
| **Config file** | none — the module tree is the suite; the frame harness is `ui/test_harness.rs` (`#[cfg(test)]` per `ui/mod.rs`) |
| **Quick run command** | `mbx test -p smutje-client` |
| **Full suite command** | `mbx test --workspace` |
| **Wasm check** | `mbx build -p smutje-client --target wasm32-unknown-unknown` (not optional: `chat_stream`, `ui/markdown` and the transcript painter compile into the wasm binary; harness/fixtures must stay `#[cfg(test)]`) |

---

## Sampling Rate

- **After every task commit:** `mbx fmt --all && mbx clippy --workspace --all-targets -- -D warnings`
- **After every plan:** `mbx test -p smutje-client`
- **Before `/gsd-verify-work`:** `mbx test --workspace`, both wasm32 builds, and `mbx deny check` (the phase may add a dependency)

---

## Per-Requirement Verification Map

| Req | Behavior | Type | Command | Exists |
|-----|----------|------|---------|--------|
| SESSION-01 | `items()` emits Prose/Thinking/ToolRun/FileDiff in `parts` order | unit | `mbx test -p smutje-client chat_stream::` | ❌ W0 |
| SESSION-01 | A delta for a known part grows the same item key (no re-key at commit) | unit | `mbx test -p smutje-client chat_stream::` | ❌ W0 |
| SESSION-01 | `mid_stream` paints prose, a tool row and a diff row at 1440×900 both themes | frame | `mbx test -p smutje-client ui::screen_tests::` | ✅ needs new signatures |
| SESSION-02 | A later `Tool` message's result attaches at its call's index | unit | `mbx test -p smutje-client chat_stream::` | ❌ W0 |
| SESSION-02 | A result with no call becomes `OrphanResult` **between** its neighbours (assert indices) | unit | same | ❌ W0 |
| SESSION-02 | A compaction marker lands immediately before the message it preceded, live and replay | unit + reducer | same | ❌ W0 (field absent) |
| SESSION-03 | `parse` maps the subset to blocks and every unknown line to `Pre` | unit | `mbx test -p smutje-client ui::markdown::` | ❌ W0 |
| SESSION-03 | `**bold**` paints without asterisks; a table row keeps its pipes | frame (dedicated capture) | same | ❌ W0 |
| SESSION-03 | A fenced block paints ≥2 distinct syntax colours | frame (read `LayoutJob` sections) | same | ❌ W0 |
| SESSION-06 | `turn N · jj xxxx` from the checkpoint, and **absent** without one | frame | `mbx test -p smutje-client ui::screen_tests::` | ❌ W0 (needs a checkpointed fixture) |
| SESSION-06 | No activity text when idle after a finished turn | frame | same | ❌ W0 |
| SESSION-07 | `stick_to_bottom(true)` + the at-bottom expression agree with `ScrollAreaOutput` on short and long transcripts | unit (harness) | `mbx test -p smutje-client ui_session::` | ❌ W0 |
| SESSION-07 | Two transcripts with different session ids keep different offsets | unit (harness) | same | ❌ W0 |
| Copy | No `esc` hint, no `!` advertisement | unit | `mbx test -p smutje-client ui::composer::` | ✅ must be **rewritten** to assert absence |

---

## Wave 0 Requirements

- [ ] `bins/client/src/chat_stream.rs` — `StreamItem`, `ItemKey`, `items`, `presentation`; tests for order, pairing, orphan index, compaction anchor
- [ ] `bins/client/src/ui/markdown.rs` — `parse`/`show`/fence cache; subset, fallback, and a "no input line is lost" property test
- [ ] `reducer.rs` — `checkpoints: u32`, compaction anchor, honest `is_streaming`
- [ ] `ui/fixtures.rs` — `compacted()` and `orphan_result()`; extend `mid_stream` with a reasoning part and a markdown-bearing text part
- [ ] `ui/text.rs` — `short_change(id, width)` lifted from `ui_context.rs`
- [ ] `ui_context.rs` + `state.rs` — `ContextTab::Todo` and the `TodoItem` mapping
- [ ] No framework install — the harness and fixtures already exist

---

## Manual-Only Items

| Behavior | Why manual | Steps |
|----------|------------|-------|
| Scroll feel under a live stream | The harness can inject wheel events but cannot judge "does not yank" | Open a long session mid-stream, scroll up two screens, let a turn run; the view must not move, the jump control appears and lands at the bottom |
| Markdown legibility, both themes, 1440×900 and 390×844 | Tokens are contrast-gated; a blockquote's tint and a code fence's ground need an eye | Compare against `docs/ui-design.md` §3 |
| The 700–900 px context overlay, re-checked | The transcript gains a pinned permission prompt in that band | Resize 900 → 690 with a pending permission; the prompt stays reachable |
| Browser build | Roadmap acceptance requires desktop **and** browser for every screen phase | Serve the wasm build, open a session, watch a turn stream |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 120s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
