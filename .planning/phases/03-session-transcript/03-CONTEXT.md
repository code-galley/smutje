# Phase 3: Session transcript - Context

**Gathered:** 2026-11-17
**Status:** Ready for planning

<domain>
## Phase Boundary

A user watching a turn sees the conversation as it happens. This phase delivers the **derived stream model** — one pure mapping from the protocol's parts to the components the transcript draws — and the transcript screen that consumes it: streamed prose, tool rows that resolve into cards, markdown for the documented subset, an honest `turn N · jj <change>` header, and scroll that only follows when the user is already at the bottom.

Phase 3 is the read side of the session. The composer, inline permission answering, resizable panels and per-session drafts are Phase 4; the compact focus mode is Phase 5. Neither may fork this model.

</domain>

<decisions>
## Implementation Decisions

### The stream model
- **D-38:** `chat_stream` is a **crate-root module, free of egui types**: `pub enum StreamItem` and `pub fn items(&SessionState) -> Vec<StreamItem>`. The roadmap names `chat_stream::items` as this phase's real deliverable; keeping it outside `ui/` makes Phase 5's reuse structural rather than a convention, and lets it be unit-tested without a frame. — **Reversibility:** costly — Phase 5 consumes the same function and the whole transcript, including its frame tests, is written against the item shapes.
- **D-39:** The item list is **keyed by part id, and the streaming text is the same item as the text it becomes**. When a part is committed the item keeps its identity, so nothing reflows or re-keys and per-item state (scroll anchor, selection) survives the commit. This requires the reducer to keep the part id stable across commit — a research question, not an implementation detail to invent.
- **D-40:** **One `StreamItem::ToolRun` per call**, carrying `result: Option<&ToolResult>`. The compact row is the same item before and after the result lands. A result whose call is missing becomes its own `StreamItem::OrphanResult` at the position it arrived, so roadmap criterion 2's "the orphan in its real place" falls out of ordering rather than a special case.
- **D-41:** **History is items; open state is chrome.** Items are `Prose`, `Thinking`, `ToolRun`, `OrphanResult`, `FileDiff`, `CompactionMarker`. The **todo list** is a state snapshot and the **permission prompt** is an open question, so both are drawn from `SessionState` as chrome — the prompt pinned above the composer, the todo list in the context panel — instead of becoming rows that scroll away. The one thing a user must answer cannot be the thing they have to hunt for. — **Reversibility:** costly — moving a permission prompt into the stream later changes the screen's layout, the frame-test signatures and Phase 4's inline-answer flow.

### Settled after research (amendments)
- **D-42:** **Markdown is hand-rolled** in `ui/markdown.rs` (`parse` + `show`), no new dependency. The documented subset is line-oriented, criterion 3's "an unsupported block never disappears" *is* the parser's default arm, and syntax colour already exists (`smutje_editor::highlight_line` + `theme::syntax_for`, wasm-clean). `pulldown-cmark` (MIT) and `comrak` (BSD-2) were verified AGPL-compatible and wasm32-clean and remain the fallback if the hand-rolled parser proves too large — but the phase ships no dependency. — **Reversibility:** reversible — swapping the parser later touches one module.
- **D-43:** **D-41 amended: the user's own messages are items.** `StreamItem::Prose { role: User | Agent, … }` — one markdown-capable block whose role drives the bubble/bar chrome. The item list stays flat and ordered, and a user message and an agent paragraph are the same shape to the painter. D-41's enumeration is superseded only in this respect; history-as-items versus open-state-as-chrome stands.

### Agent's Discretion
- The exact `StreamItem` variant names and whether references or owned clones are carried.
- Whether `items` returns borrowed slices (`&str`, `&ToolCall`) or owned strings, and how the caller's lifetime is expressed.
- How the compaction marker is recognised in the part stream, and what it carries (a count, a timestamp, or nothing).
- Whether `Prose` and `Thinking` are one variant with a flag or two variants.
- The module's doc-comment boundary: what belongs in `chat_stream` versus the screen's paint helpers.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Design contract
- `docs/ui-design.md` §4.1 — the session view: transcript layout, tool row → card resolution, the header's facts, and the composer's place.
- `docs/ui-design.md` §3 — the components this phase composes (`ToolLine`, `ToolCard`, `ShellBlock`, `ThinkingBlock`, `PermissionPrompt`, `TodoList`).
- `docs/ui-design.md` §2.2–§2.4 — the type, colour and spacing tokens every component consumes.

### Prior phase decisions that bind here
- `.planning/phases/02-routing-layout-class-and-frame-test-harness/02-CONTEXT.md` — D-24 (a destination replaces the screen and the session keeps streaming), D-29/D-31 (what each layout class drops), D-32/D-33 (one diff model, consumed by the session diff tab), D-35/D-36 (the frame harness and its shared fixtures), D-37 (AccessKit roles and labels are asserted from the harness).
- `.planning/phases/01-typography-and-design-tokens/01-CONTEXT.md` — D-05/D-06 (roles, not sizes), D-08 (line-height ratios, which the transcript's prose must respect).

### Project contract
- `.planning/REQUIREMENTS.md` — SESSION-01, SESSION-02, SESSION-03, SESSION-06, SESSION-07 are this phase's contract.
- `.planning/ROADMAP.md` — Phase 3 details and notes; the notes name `chat_stream::items` and the two copy fixes (no `esc interrupt` hint, no `!` advertisement).
- `AGENTS.md` — `mbx` for every Cargo command, SPDX headers, decisions log, no protocol changes.
- `crates/protocol/src/model.rs` — `Part`, `Message`, `ToolCall`, `ToolResult` and the compaction representation the model maps from.
- `bins/client/src/reducer.rs` — `SessionState` (messages, permissions, session, and the streaming state the mapping reads).

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `bins/client/src/ui/` — `tool_line`, `tool_card`, `shell_block`, `thinking_block`, `todo_list`, `message` and `primitives` already draw every component this phase arranges; the gallery proves each one paints.
- `bins/client/src/ui/diff.rs` (Phase 2) — the one parser/painter for `FileDiff` parts.
- `bins/client/src/ui/test_harness.rs` + `ui/fixtures.rs` (Phase 2) — `mid_stream()` and `permission_pending()` already exist and are the phase's frame-test fixtures.
- `bins/client/src/ui/screen_tests.rs` (Phase 2) — the 40-case matrix already renders `Screen::Session` at four sizes in both themes.

### Established Patterns
- `ui_session.rs` renders parts directly today (`Part::Text` at `:619`, `Part::Reasoning` at `:634`, `Part::ToolCall` at `:665`, `Part::ToolResult` at `:673`, `Part::FileDiff` at `:682`) — that direct mapping is what `chat_stream` replaces.
- An orphan result is already detected by set membership (a `ToolResult` whose `call_id` is absent, `ui_session.rs:524`); the model must own that rule, not the painter.
- **There is no markdown renderer in the client today** — SESSION-03 is net-new work with a licensing question if a crate is added.

### Integration Points
- `bins/client/src/reducer.rs` — `SessionState` is the input; the part-id stability D-39 depends on is here.
- `bins/client/src/ui_session.rs` — the screen that consumes `items`; it also owns the header and the scroll area.
- `bins/client/src/app.rs` — the frame, and the id salt the transcript's scroll state must sit under.

</code_context>

<specifics>
## Specific Ideas

- "The orphan in its real place" and "the compaction marker in its real place" are ordering facts: the model decides them, the painter never guesses.
- Two copy fixes land in this phase: no `esc interrupt` hint, and no `!` advertisement in the composer area.
- Phase 5 consumes `chat_stream::items` unchanged; a fork is a defect, not a refactor.

</specifics>

<deferred>
## Deferred Ideas

- Markdown rendering strategy (hand-rolled subset vs a crate) and the unsupported-block fallback — not discussed here; research and planning must decide it against SESSION-03 and the AGPL/deny constraint.
- The `turn N · jj <change>` header sources and the idle presentation — SESSION-06, to be settled in research/planning.
- Scroll pinning detection, the jump-to-latest affordance and per-session scroll state — SESSION-07, same.
- The composer, inline permission answering, resizable panels and per-session drafts — Phase 4.
- Compact focus-mode density and the sidebar — Phase 5.

</deferred>

---

*Phase: 03-Session transcript*
*Context gathered: 2026-11-17*
