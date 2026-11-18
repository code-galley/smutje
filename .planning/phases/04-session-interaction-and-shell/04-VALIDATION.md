---
phase: "4"
slug: "session-interaction-and-shell"
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-11-18"
---

# Phase 4 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Seeded from `04-RESEARCH.md` § Validation Architecture.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust `#[test]`, inline `#[cfg(test)]` modules; 240 client tests at Phase 3 close |
| **Config file** | none — the module tree is the suite; the frame harness is `ui/test_harness.rs` |
| **Quick run command** | `mbx test -p smutje-client` |
| **Full suite command** | `mbx test --workspace` |
| **Phase gate** | `mbx fmt --all`; `mbx clippy --workspace --all-targets -- -D warnings`; `mbx test --workspace`; both wasm32 builds; `mbx deny check` |

The wasm32 client build is not optional here: `ui/composer.rs` gains `egui::CompletionPopup`, `theme.rs` gains the phone step, and `Persisted` grows fields — all compiled into the wasm binary, while `test_harness`/`fixtures` must stay `#[cfg(test)]`.

---

## Sampling Rate

- **Per task commit:** `mbx fmt --all && mbx clippy --workspace --all-targets -- -D warnings`
- **Per plan:** `mbx test -p smutje-client`
- **Per wave:** `mbx test --workspace` + both wasm32 builds
- **Phase gate:** the six commands above

---

## Per-Requirement Verification Map

| Req | Behavior | Type | Command | Exists |
|-----|----------|------|---------|--------|
| SESSION-04 | Ask → Resolve leaves `permissions` empty and `resolved` holding decision + (absent) decider | unit | `mbx test -p smutje-client reducer::` | ❌ W0 |
| SESSION-04 | A replayed log (Ask → Resolve → Checkpoint) ends with no open prompt | unit | same | ❌ W0 |
| SESSION-04 | `status_line(None, Some(decision))` is not "waiting" | unit | `mbx test -p smutje-client ui::permission_prompt::` | ❌ the arm does not exist |
| SESSION-04 | Answering from the screen posts and the card settles with no buttons | frame | `mbx test -p smutje-client ui::screen_tests::` | ❌ W0 fixture |
| SESSION-05 | Enter sends, Shift+Enter inserts `\n`, no bare-modifier mismatch | unit | `mbx test -p smutje-client ui::composer::` | ❌ W0 |
| SESSION-05 | Enter is `Ignore` while the mention popup is open | unit | same | ❌ W0 |
| SESSION-05 | `@pu` + Enter replaces the word; Shift+Enter does not accept | frame | same | ❌ W0 |
| SESSION-05 | `/` offers client-local names only, each mapping to a handled action | unit | `mbx test -p smutje-client ui::composer::slash` | ❌ W0 |
| SESSION-05 | A send while a turn runs goes to `queue` with its author; `Idle` sends | unit + frame | `mbx test -p smutje-client ui::composer::` | ❌ W0 |
| SESSION-05 | Each session keeps its own draft across a switch | unit | `mbx test -p smutje-client state::` | ❌ W0 |
| SESSION-08 | Panel id salt differs per `LayoutClass`; terminal default 168 (Session) / 230 (Editor) | unit | `mbx test -p smutje-client ui_main::` | ❌ W0 |
| SESSION-08 | A panel's size equals `Persisted` on the first frame and after a resize, at two classes | frame | `mbx test -p smutje-client ui::screen_tests::` | ❌ W0 |
| SESSION-08 | Collapse booleans round-trip per class; a frozen old blob still parses | unit | `mbx test -p smutje-client state::persisted` | ❌ W0 |
| SESSION-08 | The bottom panel offers Terminal and Problems; Problems lists open diagnostics honestly | frame | `mbx test -p smutje-client ui::screen_tests::` | ❌ W0 |
| SESSION-09 | Session at 1440×900 **and** 390×844, both themes, five states | frame | `mbx test -p smutje-client ui::screen_tests::the_session_states` | ❌ the table |
| SESSION-09 | The composer sits above the status bar at phone width | frame | same | ❌ W0 `rect_of` |
| SESSION-09 | Every interactive node at 390×844 is ≥44 px tall (excluding `ScrollBar`/`Splitter`), with a checked count | frame | same | ❌ W0 |
| SESSION-09 | No interactive node overlaps the composer's `TextInput` rect | frame | same | ❌ W0 |
| SESSION-09 | Two mounted session views keep focus and scroll independent | frame | `mbx test -p smutje-client ui::screen_tests::two_screens` | ❌ W0 |
| — | `focus_composer` is gone; nothing reads it | scan | `mbx test -p smutje-client` | ❌ W0 |
| — | Existing discipline scans still pass | scan | `mbx test -p smutje-client ui::discipline` | ✅ |

---

## Wave 0 Requirements

- [ ] `ui/test_harness.rs` — `press_with(key, modifiers)`, `type_text(&str)`, `drag(from, to)`, `rect_of(label)`. Prove `drag` works on `Panel`'s resize handle first; if it does not, inject `egui::PanelState` through `insert_persisted` and move the drag itself to the manual list.
- [ ] `reducer.rs` — the `resolved` permission record, the client-side queue, per-session composer drafts.
- [ ] `state.rs` — `Persisted` panel sizes and collapse booleans, keyed per `LayoutClass`, with a lenient deserializer for old blobs.
- [ ] `ui/fixtures.rs` — `permission_resolved` and a two-session fixture.
- [ ] The popup's `suggest` half must be a pure function before it is a widget (so `/` names are testable without a frame).

---

## Manual-Only Items

| Behavior | Why manual | Steps |
|----------|------------|-------|
| Panel drag feel and the resize handle's hit area | The harness can inject a drag, but "does the handle grab where a hand expects" is judgement | Drag both handles at 1440 and 900; the cursor should change and the split track the pointer |
| `@` popup placement while typing a long line | Anchoring under a wrapped caret is visual | Type a long mention at 390 px and at 1440; the list must not cover the caret or leave the screen |
| Phone hit targets in practice | The frame test proves ≥44 px geometry, not reachability with a thumb | Walk the session at 390×844: composer, tabs, permission buttons |
| Browser pass | Roadmap acceptance requires desktop **and** browser for every screen phase | Serve the wasm build; send, queue, answer a permission |

None of the four is a requirement's only proof — each has an automated half.

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 120s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
