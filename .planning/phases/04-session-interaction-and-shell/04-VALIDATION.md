---
phase: "4"
slug: "session-interaction-and-shell"
status: complete
nyquist_compliant: true
wave_0_complete: true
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

**Gate result at phase close (2026-11-18).** Five of the six commands pass at
this checkout: fmt, clippy at `-D warnings` (whole workspace, all targets),
`mbx test --workspace` (314 client tests, 1 ignored plus every other crate's
suite), and both wasm32 builds. `mbx deny check` **cannot run in this
environment** — `cargo deny` is not installed (`error: no such command: deny`,
recorded the same way by plan 04-03). This phase adds no dependency and touches
no manifest, so the licence set is unchanged from the last tree where the
command was available; the omission is an environment gap, not a waiver. The
wasm32 client build's one warning (`Api::patch_json` unused) is pre-existing and
recorded in `deferred-items.md`.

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
| SESSION-04 | Ask → Resolve leaves `permissions` empty and `resolved` holding decision + (absent) decider | unit | `mbx test -p smutje-client reducer::` | plan 01 |
| SESSION-04 | A replayed log (Ask → Resolve → Checkpoint) ends with no open prompt | unit | `mbx test -p smutje-client reducer::` | plan 01 |
| SESSION-04 | `status_line(None, Some(decision))` is not "waiting" | unit | `mbx test -p smutje-client ui::permission_prompt::` | plan 01 |
| SESSION-04 | Answering from the screen posts and the card settles with no buttons | frame | `mbx test -p smutje-client ui::screen_tests::the_permission_answer` | plan 01 |
| SESSION-05 | Enter sends, Shift+Enter inserts `\n`, no bare-modifier mismatch | unit | `mbx test -p smutje-client ui::composer::` | plan 03 |
| SESSION-05 | Enter is `Ignore` while the mention popup is open | unit | `mbx test -p smutje-client ui::composer::` | plan 03 |
| SESSION-05 | `@pu` + Enter replaces the word; Shift+Enter does not accept | frame | `mbx test -p smutje-client ui::composer::` | plan 03 |
| SESSION-05 | `/` offers client-local names only, each mapping to a handled action | unit | `mbx test -p smutje-client ui_main::` | plan 03 |
| SESSION-05 | A send while a turn runs goes to `queue` with its author; `Idle` sends | unit + frame | `mbx test -p smutje-client app::` | plan 04 |
| SESSION-05 | A second queued message waits for the next turn instead of being posted into the turn the first started | unit | `mbx test -p smutje-client app::` | plan 04 |
| SESSION-05 | Each session keeps its own draft across a switch | unit | `mbx test -p smutje-client app::` | plan 04 |
| SESSION-08 | Panel id salt differs per `LayoutClass`; terminal default 168 (Session) / 230 (Editor) | unit | `mbx test -p smutje-client ui_main::` and `theme::` | plan 06 |
| SESSION-08 | Two persisted sizes give two different panel sizes at one class, and two class values give none | frame | `mbx test -p smutje-client ui::screen_tests::the_terminal_panel_opens_at_the_persisted_size` | plan 07 |
| SESSION-08 | Collapse booleans round-trip per class; a frozen old blob still parses | unit | `mbx test -p smutje-client state::` | plan 06 |
| SESSION-08 | The bottom panel offers Terminal and Problems; Problems lists open diagnostics honestly | frame | `mbx test -p smutje-client ui::screen_tests::the_bottom_panel` | plan 07 |
| SESSION-09 | Session at 1440×900 **and** 390×844, both themes, **seven** states | frame | `mbx test -p smutje-client ui::screen_tests::the_session_states` | plan 09 |
| SESSION-09 | The composer sits above the whole bottom chrome (tab strip and status bar) at phone width | frame | `mbx test -p smutje-client ui::screen_tests::the_composer_sits` | plan 08 |
| SESSION-09 | Every interactive node at 390×844 is ≥44 px tall (excluding `ScrollBar`/`Splitter`) on all **seven** `MobileTab` variants — Sessions, Chat, Files, Editor, Terminal, Diff and jj — each reached by clicking the shell's tab bar, on a **populated** screen (seeded working-copy diff, live diff with hunk buttons, jj change, reasoning block), with a per-tab checked count and disclosure-by-label guards for the Diff and Chat bodies | frame | `mbx test -p smutje-client ui::screen_tests::every_phone_hit_target` | plan 08, 04-16 |
| SESSION-09 | No interactive node overlaps the composer's `TextInput` rect | frame | `mbx test -p smutje-client ui::screen_tests::nothing_overlaps` | plan 08 |
| SESSION-09 | Two mounted session views keep focus and scroll independent | frame | `mbx test -p smutje-client ui::screen_tests::two_mounted` | plan 05 |
| — | `focus_composer` is gone; nothing reads it | scan | `mbx test -p smutje-client ui::discipline::` | plan 05 |
| — | Existing discipline scans still pass | scan | `mbx test -p smutje-client ui::discipline::` | ✅ |

---

## Wave 0 Requirements

- [x] `ui/test_harness.rs` — `press_with(key, modifiers)`, `type_text(&str)`, `drag(from, to)`, `rect_of(label)`. Prove `drag` works on `Panel`'s resize handle first; if it does not, inject `egui::PanelState` through `insert_persisted` and move the drag itself to the manual list. **Proved: `dragging_the_context_panel_changes_where_its_controls_are` moved the shipped right-panel splitter, so the injection fallback was not needed.**
- [x] `reducer.rs` — the `resolved` permission record, the client-side queue, per-session composer drafts. **Owned by plan 01 (`resolved`) and plan 04 (queue, drafts).**
- [x] `state.rs` — `Persisted` panel sizes and collapse booleans, keyed per `LayoutClass`, with a lenient deserializer for old blobs. **Owned by plan 06.**
- [x] `ui/fixtures.rs` — `permission_resolved` and a two-session fixture. **Owned by plans 01 (`permission_resolved`), 04 (`queued_message`), 05 (`long_transcript`, `two_session_apps`).**
- [x] The popup's `suggest` half must be a pure function before it is a widget (so `/` names are testable without a frame). **Owned by plan 03.**
- [x] The four harness helpers (`press_with`, `type_text`, `drag`, `rect_of`). **Owned by plan 02**, which also proved `drag` on the shell's own splitter, so plan 07's drag write-back stayed automated.

---

## Manual-Only Items

| Behavior | Why manual | Steps |
|----------|------------|-------|
| Panel drag *feel* | The harness can inject a drag and `a_dragged_size_is_persisted_and_reopened` proves the write-back, but "does the handle grab where a hand expects" is judgement. Plan 02's probe **passed**, so there is no injection gap to carry | Drag both handles to their limits at 1440 and 900; the cursor should change and the split track the pointer. Then quit: each class returns at its own size, and 168 is the terminal's first-run value |
| The queue's flush across a real turn | The automated half is `flush_ready`'s branch test, not the race with `active_sessions` (Pitfall 4) | Send while a turn runs, watch the queued line, confirm an assistant reply follows with no second action; queue two and confirm the second is answered after the turn the first started |
| IME composition on a real platform | The harness cannot emit `ImeEvent`s | Type with a CJK IME, press Enter mid-composition, confirm it commits rather than sends, then that Shift+Enter still newlines |
| `@` popup placement while typing a long line | Anchoring under a wrapped caret is visual | Type a long mention at 390 px and at 1440; the list must not cover the caret or leave the screen |
| Phone hit targets in practice | `every_phone_hit_target_meets_the_touch_floor` proves ≥44 px geometry, not reachability with a thumb | Walk the session at 390×844: composer, tabs, permission buttons |
| A permission answered on another device | Needs two clients and a real broker | Answer from a second client; this one settles with the decision and no name, and no button left to press |
| Visual legibility of the settled card, the queued line and the popup | The contrast matrix covers tokens, not composition | Both themes at 390×844 and at 1440×900 |
| Browser pass | Roadmap acceptance requires desktop **and** browser for every screen phase | Serve the wasm build; send, queue, answer a permission |

Every requirement in this phase has an automated assertion in the map above. The
rows here are the things a headless frame cannot show — judgement (drag feel),
platform behaviour (IME, a second device) and visual composition — and each row
says which automated assertion is its neighbour. **No requirement's only proof is
a manual row**: SESSION-04 is pinned by `the_permission_answer_settles_the_card`
and the `permission_resolved` frame case, SESSION-05 by `send_plan`/`flush_ready`
plus the composer and queue tests, SESSION-08 by the panel-size and drag tests,
and SESSION-09 by the 28-case table and the AccessKit walks.

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 120s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** automated gate green at 2026-11-18 (`mbx fmt`, `mbx clippy -D
warnings`, `mbx test --workspace`, both wasm32 builds; `mbx deny check`
unavailable in this environment and recorded above). The manual-only rows remain
open for a human and no requirement depends on one of them alone.
