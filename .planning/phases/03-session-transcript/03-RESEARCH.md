# Phase 3: Session transcript - Research

**Researched:** 2026-11-17
**Domain:** egui 0.37 client — derived stream model, markdown subset, honest header, bottom-pinned scrolling
**Confidence:** MEDIUM (four load-bearing facts are HIGH; the markdown strategy recommendation is MEDIUM and needs a checkpoint)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

- **D-38:** `chat_stream` is a **crate-root module, free of egui types**: `pub enum StreamItem` and `pub fn items(&SessionState) -> Vec<StreamItem>`. The roadmap names `chat_stream::items` as this phase's real deliverable; keeping it outside `ui/` makes Phase 5's reuse structural rather than a convention, and lets it be unit-tested without a frame. — **Reversibility:** costly — Phase 5 consumes the same function and the whole transcript, including its frame tests, is written against the item shapes.
- **D-39:** The item list is **keyed by part id, and the streaming text is the same item as the text it becomes**. When a part is committed the item keeps its identity, so nothing reflows or re-keys and per-item state (scroll anchor, selection) survives the commit. This requires the reducer to keep the part id stable across commit — a research question, not an implementation detail to invent.
- **D-40:** **One `StreamItem::ToolRun` per call**, carrying `result: Option<&ToolResult>`. The compact row is the same item before and after the result lands. A result whose call is missing becomes its own `StreamItem::OrphanResult` at the position it arrived, so roadmap criterion 2's "the orphan in its real place" falls out of ordering rather than a special case.
- **D-41:** **History is items; open state is chrome.** Items are `Prose`, `Thinking`, `ToolRun`, `OrphanResult`, `FileDiff`, `CompactionMarker`. The **todo list** is a state snapshot and the **permission prompt** is an open question, so both are drawn from `SessionState` as chrome — the prompt pinned above the composer, the todo list in the context panel — instead of becoming rows that scroll away. The one thing a user must answer cannot be the thing they have to hunt for. — **Reversibility:** costly — moving a permission prompt into the stream later changes the screen's layout, the frame-test signatures and Phase 4's inline-answer flow.

### the agent's Discretion

- The exact `StreamItem` variant names and whether references or owned clones are carried.
- Whether `items` returns borrowed slices (`&str`, `&ToolCall`) or owned strings, and how the caller's lifetime is expressed.
- How the compaction marker is recognised in the part stream, and what it carries (a count, a timestamp, or nothing).
- Whether `Prose` and `Thinking` are one variant with a flag or two variants.
- The module's doc-comment boundary: what belongs in `chat_stream` versus the screen's paint helpers.

### Deferred Ideas (OUT OF SCOPE)

- Markdown rendering strategy (hand-rolled subset vs a crate) and the unsupported-block fallback — **not** out of scope: research and planning must decide it against SESSION-03 and the AGPL/deny constraint. (The CONTEXT `deferred` list defers the *decision to research*, not the work.)
- The `turn N · jj <change>` header sources and the idle presentation — SESSION-06, settled in this research (§ Fact 3) but still a planning decision.
- Scroll pinning detection, the jump-to-latest affordance and per-session scroll state — SESSION-07, settled in this research (§ Fact 4).
- The composer, inline permission answering, resizable panels and per-session drafts — **Phase 4**.
- Compact focus-mode density and the sidebar — **Phase 5**.

</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| SESSION-01 | Live streaming text, tool rows and cards, shell blocks, thinking blocks, todo list and permission prompts, driven by the event stream | Fact 1 (part-id stability makes in-place streaming real); § StreamItem shape; § Architecture Patterns (one walk, tool-run pairing); § Common Pitfalls 1–4 |
| SESSION-02 | Tool calls pair with their results in one derived stream model, including orphan results and compaction placement | Fact 1 + § Ordering rules (pair by `call_id` in one pass; orphan by set membership; compaction anchored to the next `MessageCreated`); the reducer change in Fact 3a |
| SESSION-03 | Agent prose renders as markdown for the documented subset | Fact 2 (no renderer today; licence/wasm analysis of pulldown-cmark 0.13.6, comrak 1.0.0, egui_commonmark 0.26.0; hand-rolled estimate; syntax colour from `smutje_editor::highlight_line` + `theme::syntax_for`) |
| SESSION-06 | The chat header reports real state (`turn N · jj <change>` from the last checkpoint) and never invents activity | Fact 3 (only `SessionState.last_checkpoint` exists; no `Turn` type; `is_streaming()` is inverted; ModeToggle cannot act) |
| SESSION-07 | The stream sticks to the bottom only when already at the bottom, with a jump-to-latest affordance | Fact 4 (egui 0.37 `ScrollAreaOutput`/`State` field visibility, `stick_to_bottom`, `scroll_to_rect`, id-salt rule) |

</phase_requirements>

## Summary

Phase 3 is the read side of the session: one pure function from `SessionState` to a list of items, one transcript painter over that list, a markdown subset, an honest header and bottom-pinned scroll. The four facts the plans depend on are all settled below, from source read this session:

1. **Part ids are stable across commit.** The agent mints one `text_part` and one `reasoning_part` per step (`crates/agent/src/run.rs:227-228`), emits every delta with those ids (`:238`, `:242`), and rebuilds the committed parts vector with the *same* ids (`:262-274`). Storage writes them back verbatim (`UPDATE messages SET parts = $2`, `crates/storage/src/lib.rs:569-573`). The client's `apply_delta` looks parts up by id (`bins/client/src/reducer.rs:284`) and never mints one. **D-39 is implementable as written** — with one caveat about the *kind* of a streamed part flipping at commit (Fact 1b).
2. **There is no markdown renderer in the workspace.** `pulldown-cmark` 0.13.6 (MIT), `comrak` 1.0.0 (BSD-2-Clause) and `egui_commonmark` 0.26.0 (MIT OR Apache-2.0) all pass `deny.toml`'s allow-list and all compile for wasm32. Recommendation: hand-roll `ui/markdown.rs` (`parse(&str) -> Vec<Block>` + `show`) because the subset is line-oriented, the "unsupported block renders as preformatted" requirement is cheapest as our own default arm, and syntax colour is already available from `smutje_editor::highlight_line` + `theme::syntax_for` with no new dependency. The crate route stays open with exact versions if the planner prefers it.
3. **The turn number does not exist yet, and the current liveness flag is inverted.** `SessionState` carries `last_checkpoint: Option<SyncCheckpointResponse>` (`reducer.rs:95-96`) — `change.change_id`, `conflicts`, `pushed` — and nothing else about turns. The server appends exactly one `SyncCheckpoint` per agent turn (`bins/server/src/turn.rs:159-176`), so `turn N` is the count of checkpoints folded, which a fresh open reconstructs because the client replays the whole event log (`routes/ws.rs:96`). `SessionState::is_streaming()` (`reducer.rs:236-247`) is true only *before* the first token and false while text streams — it must be replaced, not reused.
4. **egui 0.37 does not expose "am I stuck to the bottom"; it implements the behaviour.** `State.offset`/`max_offset` are private (`scroll_area.rs:34`, `:39`) but `ScrollAreaOutput` exposes `content_size` and `inner_rect` (`:159-175`), so "at bottom" is `content_size.y - inner_rect.height() - state.clamped_offset().y <= ε`. `stick_to_bottom(true)` un-sticks on any user scroll and re-sticks when the offset reaches the end (`:1685-1692`), and the first frame of a long transcript *does* land at the bottom because `scroll_stuck_to_end` defaults to `TRUE` (`:92`) and `end()` forces the offset to the end (`:1409-1412`). `show_rows` is unusable (uniform row height only, `:1087-1093`).

**Primary recommendation:** build `bins/client/src/chat_stream.rs` first as a pure, unit-tested model over `&SessionState`, then rewrite `ui_session.rs`'s `chat_ui`/`message_ui`/`part_ui`/`tool_call_ui`/`tool_result_ui` as a single painter over `items()`, wrapping each item in one `ui.push_id(item.key())`. Land markdown as `ui/markdown.rs` with a total parser whose default arm is preformatted. Make three small reducer additions (`checkpoints: u32`, compaction anchor, honest `streaming` flag). Keep `stick_to_bottom(true)` and add a jump button driven by the previous frame's `ScrollAreaOutput`.

## Critical Facts (answer these before planning)

### Fact 1 — Part-id stability across commit (D-39 depends on it)

**Answer: the committed part keeps the id its deltas carried. D-39 needs no amendment.**

The trace, end to end:

| Step | Where | What happens to the id |
|------|-------|------------------------|
| Mint | `crates/agent/src/run.rs:227-228` | `let text_part = new_part_id(); let reasoning_part = new_part_id();` — once per step, **before** streaming |
| Stream | `run.rs:236-243` | `StreamEvent::TextDelta(delta) => … self.emit_delta(assistant_id, text_part, delta)` — the same id on every delta |
| Wire | `crates/protocol/src/event.rs:43-50` | `PartDelta { message_id, part_id, delta }` |
| Fold | `bins/client/src/reducer.rs:284-292` | `message.parts.iter_mut().find(|part| part.id() == part_id)` — appends; on a miss, creates `Part::Text { id: part_id, … }` at `:297-300` |
| Commit | `run.rs:262-282` | `parts.push(Part::Text { id: text_part, text: text.clone() })` and `Part::Reasoning { id: reasoning_part, … }` — **the same values** |
| Persist | `crates/storage/src/lib.rs:566-573` | `UPDATE messages SET parts = $2` with `serde_json::to_value(&parts)` — no rewriting |
| Replace | `reducer.rs:303-323` (`merge_parts = false`) | `*existing = message` — the parts vector is replaced, but every surviving part arrives with the id the client already had |

`new_part_id` is `PartId::from_uuid(Uuid::new_v4())` (`run.rs:889-891`) and is called on exactly three sites: the two above and once per tool call (`run.rs:276-281`) — tool-call ids never stream, so they have no stability obligation.

**Consequence for `items()`:** keying by `PartId` is sound; the item that showed half a sentence is the item that shows the finished sentence.

**Fact 1b — two caveats that must be handled, not discovered at frame-test time.**

- **The kind of a streamed part can flip at commit.** `PartDelta` carries no part kind (`event.rs:43-50`), so the reducer has to guess, and it guesses text: *"The delta stream does not say whether a new part is text or reasoning. Text is the safer default; `message_updated` replaces the parts with the authoritative typed version once streaming ends."* (`reducer.rs:294-296`). A reasoning delta therefore creates `Part::Text { id: reasoning_part }`, and the commit turns that same id into `Part::Reasoning`. The **id** is stable (D-39 holds); the **variant** is not. `items()` cannot know either, so the plan must accept and test that a `StreamItem::Prose` for a reasoning part becomes `StreamItem::Thinking` at the commit, keeping its key and its position. The cheapest mitigation if that flip is unacceptable is out of scope this milestone (it needs a part-kind field on `PartDelta`, i.e. a protocol change) — record it in `docs/decisions.md` instead.
- **Order within a message is re-derived at commit.** During streaming, `parts` order is first-delta order; the commit always builds `[Reasoning, Text, ToolCall…]` (`run.rs:262-282`). A provider that streams a sentence before its reasoning reorders the two items once. If the planner wants D-39's "nothing reflows" literally, the change is in `upsert`'s `merge_parts = false` arm: merge by id (server content wins, client order preserved) instead of `*existing = message`. That is a four-line rule with a reducer test; otherwise document the one-time reorder.

### Fact 2 — Markdown without breaking the licence gate (SESSION-03)

**There is no markdown renderer anywhere in the workspace today.** `grep -rn "pulldown\|comrak\|markdown\|egui_commonmark" --include=Cargo.toml --include=*.rs` returns only `crates/config/src/markdown.rs`, which splits YAML frontmatter off agent/command files — it does not render. The client paints prose as `RichText::new(text).monospace()` (`bins/client/src/ui_session.rs:628-632`).

**Candidates, verified against the crates.io registry this session:**

| Crate | Latest | Licence | MSRV | Published | wasm32 | Licence gate (`deny.toml`) |
|-------|--------|---------|------|-----------|--------|---------------------------|
| `pulldown-cmark` | 0.13.6 | MIT | 1.71.1 | 2026-10-30 | pure Rust; deps `bitflags`, `memchr`, `unicase` (+ optional `pulldown-cmark-escape`, `getopts`, `serde`) | **passes** — `MIT` is in `[licenses] allow` (`deny.toml:38`) |
| `comrak` | 1.0.0 | BSD-2-Clause | 1.89 | 2026-11-17 | pure Rust; deps `caseless`, `finl_unicode`, `memchr-n`, `phf`, `rustc-hash`, `smallvec`, `typed-arena` (+ optional `syntect`, which is where a C dep would enter) | **passes** — `BSD-2-Clause` is allowed (`deny.toml:39`) |
| `egui_commonmark` | 0.26.0 | MIT OR Apache-2.0 | 1.95 | 2026-10-15 | depends on `egui 0.37.0`, `egui_extras 0.37.0`, `pulldown-cmark 0.13` — exactly our versions | **passes** — `MIT`, `Apache-2.0` both allowed |

All three are long-established (211M / 10.5M / 2.4M lifetime downloads, repos on the canonical GitHub orgs listed above); none is a slop risk. `crates.io` reports no `postinstall`-style hook for any of them (Rust has none).

**Judgement on the three:**

- `egui_commonmark` — rejected. It brings its own styling vocabulary, its own link-opening behaviour (a `webbrowser`/`opener` path the wasm build must not take) and its own policy for unknown constructs, which fights `docs/ui-design.md` §2.2–§2.4 tokens and criterion 3's fallback rule. It also pulls `egui_commonmark_backend` + `image` for its optional features.
- `comrak` — rejected as disproportionate. A 1.0 released today, a GFM extension surface we do not render, `syntect` one feature flag away from an `onig` C dependency, and nothing in the phase needs GFM.
- `pulldown-cmark` — the defensible crate route: MIT, tiny dep tree, parser-only (`default-features = false` keeps the HTML renderer and its escaping crate out), and the licence gate already allows it.

**Judgement on hand-rolling (recommended).** The documented subset — paragraphs, lists, inline code, fenced code with syntax colour, links, blockquotes — is a *line-oriented block scanner plus a single-line inline scanner*, not CommonMark:

- Blocks: blank-line-separated paragraphs; `- ` / `* ` / `1. ` lists with nesting by indent; `> ` blockquotes; ```` ``` ```` fences with an info string; everything else → preformatted. ~120 lines, and the default arm *is* criterion 3's "unsupported block renders as preformatted rather than disappearing".
- Inline: `` ` ``, `[text](dest)`, `**bold**` / `*italic*`, `\` escape. ~120 lines.
- Paint: one `LayoutJob` per block, `TextFormat` from `theme::text(weight, role)` (`theme.rs:783`), with a cache so a 500-message transcript is not re-parsed every frame. ~150 lines.
- Honest hard parts: emphasis that spans a soft line break, a link destination containing `)`, nested lists deeper than two, tabs and CRLF inside fences. None of them can panic or lose text if the default arm is preformatted, which is why the total-fallback design is a *feature* of the hand-rolled option rather than a coincidence.

**Where syntax colour comes from (already in the workspace, no new dependency):** `smutje_editor` exports `language::highlight_line(Language, &str, bool) -> (Vec<HighlightSpan>, bool)` (`crates/editor/src/language.rs:112-116`) and is wasm-clean by design (`crates/editor/src/lib.rs:9-14`); `bins/client/src/ui_editor.rs:1907-1948` already turns those spans into a `LayoutJob` via `theme::syntax_for(colors)` (`theme.rs:459`) and `highlight_color(kind, &Syntax, &Colors)` (`ui_editor.rs:1983-1994`). The fence painter needs only: (a) a `Language` from the info string — the crate has `Language::from_path` only (`language.rs:36`), so map `rust|ts|tsx|js|py|go|c` in the client, ~6 lines; (b) `highlight_color` lifted out of `ui_editor.rs` into `theme` (or `ui/markdown.rs`) so there is one `HighlightKind → Color32` table, not two.

**One deliberate superset:** render ATX headings (`#`, `##`, `###`) instead of falling back to preformatted. Agent prose uses them constantly, `### Foo` painted literally reads as a bug, and the arm is five lines (one `Text` at `Role::DialogTitle`/`Role::PageTitle`, weight `Bold`). Note it in `docs/decisions.md` as "supporting more than §4.1 lists is allowed; supporting less is not". The fallback set stays explicit: tables, images, HTML blocks, footnotes, reference links.

### Fact 3 — `turn N · jj <change>` from the last checkpoint (SESSION-06)

**What exists today.** There is no `Turn` type and no `Checkpoint` type. The only turn-bearing record on the client is the last sync checkpoint:

```rust
// bins/client/src/reducer.rs:95-96
    /// Last checkpoint reported by the executor.
    pub last_checkpoint: Option<SyncCheckpointResponse>,
```

```rust
// crates/protocol/src/sync.rs:121-131
/// Result of a checkpoint or snapshot operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncCheckpointResponse {
    /// The checkpointed change.
    pub change: SyncChange,
    /// Conflicts present after the snapshot.
    #[serde(default)]
    pub conflicts: Vec<SyncConflict>,
    /// Whether the change was pushed to the authoritative remote.
    pub pushed: bool,
}
```

and `SyncChange` carries `change_id: String`, `commit_id: String`, `description`, `author_name`, `author_email`, `timestamp: DateTime<Utc>`, `bookmarks: Vec<String>`, `conflicted: bool` (`crates/protocol/src/sync.rs:26-46`).

**Where the turn number comes from.** The server appends exactly one `SyncCheckpoint` per completed agent turn, after the turn's messages (`bins/server/src/turn.rs:159-176`). Therefore `turn N` = the number of `SyncCheckpoint` payloads folded into this `SessionState`. That count is reconstructible on a cold open because the client connects with `after = None` and the server replays the entire event log (`bins/server/src/routes/ws.rs:95-100`, `let mut last_sent = query.after.unwrap_or(0);`), and the reducer folds events in log order (`bins/client/src/live.rs:273-288`). Required reducer addition:

```rust
/// Completed agent turns, i.e. checkpoints applied. The header's `turn N`.
pub checkpoints: u32,
```

incremented in the `EventPayload::SyncCheckpoint` arm next to `last_checkpoint` (`reducer.rs:188-198`). No protocol change, no server change.

**What §4.1 requires and what is honest.**

- §4.1 (`docs/ui-design.md:152`): *"Chat header: session title, ModeToggle, right-aligned `turn 6 · jj change kxqz`."* §9.1's wireframe (`:305`) shortens it to `turn 6 · jj kxqz`, and the HTML mock (`:621`) to `turn 6 · jj change kxqz`.
- With a checkpoint: `turn {checkpoints} · jj {short_change_id}`. The design prints four characters (`kxqz`); `ui_context.rs:983-989` has a private `short_change` that truncates to ten and appends `…`. Lift it to `ui::text` with an explicit width (`short_change(id, 4)` for the header, `10` in the jj log) rather than writing a second copy.
- Without a checkpoint yet: render **nothing** on the right. `turn 0 · jj —` would be an invented fact; SESSION-06 forbids it. A frame test should assert the absence (`!texts.iter().any(|t| t.contains("turn "))`), which is the only assertion that catches a fabricated default.
- When idle: the header shows the same facts and no activity. The current header appends `" · streaming"` from `SessionState::is_streaming()` (`ui_session.rs:134-138`), and that function is **inverted**: `reducer.rs:236-247` returns true only when the last message is assistant **and every part is empty text or reasoning** — so it is true before the first token and false for the entire time text is actually arriving. Two honest repairs, pick one:
  - delete the suffix and let `primitives::status_chip` (`primitives.rs:414-417`), which renders `Session.status` verbatim, be the only activity signal; or
  - redefine `is_streaming()` over a flag the reducer sets on `PartDelta` and clears on `MessageUpdated` — an exact statement of "the server is mid-message" with no guessing.
- Do **not** add the ModeToggle. §4.1 shows it, but `Session.agent` is create-only this milestone (REQUIREMENTS.md:97, SESSION-11 deferred), so a `ModeToggle` (`ui/mode_toggle.rs:55-60`, an interactive segmented control) would be a control that cannot act — exactly the "lying control" the milestone's Out of Scope table rejects (`REQUIREMENTS.md:121`). Show the agent name as a read-only chip, or leave it in the subtitle.
- Extra honest facts available on the same record and worth one line: `checkpoint.pushed == false` → "local only" (already the wording at `ui_context.rs:772-783`), `!checkpoint.conflicts.is_empty()` → a conflict count. Skip both in the header (the jj panel already reports them) but do not contradict them.

### Fact 4 — Bottom-pinned scrolling in egui 0.37 (SESSION-07)

Verified from the vendored source at
`~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/egui-0.37.0/src/containers/scroll_area.rs`.

**What is public and what is not.**

```rust
// scroll_area.rs:28-34 — fields are private
pub struct State {
    offset: Vec2,        // no `pub`
    max_offset: Vec2,   // no `pub`
    …
```

```rust
// scroll_area.rs:159-175
pub struct ScrollAreaOutput<R> {
    pub inner: R,
    pub id: Id,
    pub state: State,
    pub content_size: Vec2,
    pub inner_rect: Rect,
}
```

Accessors on `State` are `clamped_offset() -> Vec2`, `unclamped_offset() -> Vec2`, `overscroll() -> Vec2` (`:121-149`) — there is **no** `max_offset()` and **no** `is_at_bottom()`.

**The APIs the phase needs, with signatures:**

| API | Signature | Source |
|-----|-----------|--------|
| `stick_to_bottom` | `pub fn stick_to_bottom(self, stick: bool) -> Self` | `scroll_area.rs:725-727` |
| `id_salt` | `pub fn id_salt(self, id_salt: impl AsIdSalt) -> Self` | `scroll_area.rs:552-554` |
| `vertical_scroll_offset` | `pub fn vertical_scroll_offset(self, offset: f32) -> Self` | `scroll_area.rs:578-580` |
| `show` | `pub fn show<R>(self, ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> ScrollAreaOutput<R>` | `scroll_area.rs:1063-1069` |
| `show_rows` | `pub fn show_rows<R>(self, ui: &mut Ui, row_height_sans_spacing: f32, total_rows: usize, add_contents: impl FnOnce(&mut Ui, Range<usize>) -> R) -> ScrollAreaOutput<R>` | `scroll_area.rs:1087-1093` |
| `Ui::scroll_to_rect` | `pub fn scroll_to_rect(&self, rect: Rect, align: Option<Align>)` | `ui.rs:1525-1527` |
| `Ui::scroll_to_cursor` | `pub fn scroll_to_cursor(&self, align: Option<Align>)` | `ui.rs:1567-1569` |
| `AsIdSalt` | `pub trait AsIdSalt: Hash + Debug {}`, blanket-impl'd | `id_salt.rs:7-9` |

**`show_rows` is not usable here.** It assumes one uniform `row_height_sans_spacing` for every row (`:1094-1108`); transcript rows are a paragraph, a 4-line card, a 20-line shell block and a one-line tool row. Use `show` (or `show_viewport` if a later phase needs the range).

**(a) Detecting "already at the bottom" before a frame appends.** You cannot ask egui; compute it from the last frame's output:

```rust
let out = ScrollArea::vertical()
    .id_salt(("transcript", session_id))
    .stick_to_bottom(true)
    .auto_shrink([false, false])
    .show(ui, |ui| { … });

// content_size.y - inner_rect.height() is max_offset.y, which State hides.
let at_bottom = out.content_size.y - out.inner_rect.height() - out.state.clamped_offset().y <= 0.5;
```

Store `at_bottom` in the transcript view state; the *button* is drawn after `show` (an overlay), so it can use this frame's value directly.

**(b) Keeping the view pinned while at the bottom.** Do not reimplement it. `stick_to_bottom(true)` is exactly criterion 5: the offset follows new content while `state.scroll_stuck_to_end` is true, any user scroll clears it (`:970`, `:1376`, `:1567`), and it is recomputed at the end of each frame as *offset == available_offset, or content shorter than the viewport* (`:1685-1692`), so scrolling back down re-arms it. Two behaviours worth pinning in a test, because they are what make the phase's first frame correct:

- On the first frame of a *long* transcript, `scroll_stuck_to_end` defaults to `TRUE` (`:92`), so `end()` forces `state.offset[d] = content_size[d] - inner_rect.size()[d]` (`:1409-1412`) — the transcript opens at the newest message, not at the top.
- Explicit offset requests suppress the re-stick for that frame (`:1673-1676`), which is why the jump path below lands cleanly.

**(c) Jump-to-latest that does not yank.** A flag on the transcript view state, consumed inside the closure on the frame after the click:

```rust
// In TranscriptView (crate::app state), not persisted:
pub jump_to_latest: bool,
```

```rust
if self.transcript.jump_to_latest
    && let Some(last) = last_item_rect
{
    ui.scroll_to_rect(last, Some(egui::Align::BOTTOM));
    self.transcript.jump_to_latest = false;
}
```

`last_item_rect` is `ui.min_rect()` captured after the final item is painted (or the last item's `Response.rect`). `scroll_to_rect` sets `offset_target` and animates (`ui.rs:1525-1527`); once the animation reaches the end the recompute at `:1685-1692` re-arms sticking, so the next token follows again. **Do not** use `vertical_scroll_offset(f32::INFINITY)`: `:823` assigns the value straight into `state.offset`, and the content is laid out at that offset for the frame before `:1668` clamps it.

"No yank" while scrolled up needs nothing extra: the offset is already stuck-free, so appended items paint below the viewport and the view does not move.

**The id-salt requirement.** `ScrollArea`'s id is `ui.make_persistent_id(id_salt)` (`scroll_area.rs:813-814`); with no salt it falls back to the constant `"scroll_area"`. Because that id is parent-scoped, two *routes* cannot collide (the route root already salts by screen, `ui_main.rs:622-632`), but two scroll areas in the **same** parent do — and the clash is silent in the harness, which sets `warn_on_id_clash = false` (`test_harness.rs:65`). The transcript must therefore name its own key so two mounted transcripts — Phase 5's focus mode over the session, a phone sheet, or a future split view — cannot share an offset:

```rust
.id_salt(("transcript", session_id))   // SessionId: Hash + Debug (protocol/src/ids.rs:12)
```

The same rule applies one level down: **wrap every `StreamItem` in exactly one `ui.push_id(item.key())`.** Without it, `ui/thinking_block.rs:54`'s constant `.id_salt("thinking")` makes every thinking block in the transcript share one collapsed/expanded state — a defect that is invisible with the gallery's single sample and immediate with two reasoning parts, and it is also what keeps per-item collapsed state, text selection and any future anchor stable across a commit (D-39).

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|-----------|-------------|----------------|-----------|
| Protocol part → stream item mapping | `chat_stream` (crate-root, egui-free) | — | D-38: pure, unit-testable, Phase 5's only entry point |
| Tool call ↔ result pairing, orphan detection, compaction placement | `chat_stream` | — | D-40 and criterion 2 are ordering facts; the painter must never guess (`ui_session.rs:520-536` does the set membership today and must lose it) |
| Item → pixels (prose, cards, rows, blocks) | `ui_session.rs` + `ui/*` components | `chat_stream` (presentation predicate only, egui-free) | Components already exist and take plain data (`ui/mod.rs:1-15`) |
| Markdown subset parsing | `ui/markdown.rs` (`parse` / `show`) | `smutje_editor::highlight_line` for fences | One parser, one painter — the `ui/diff.rs` precedent |
| Stream content (prose/todos/permissions) | `reducer::SessionState` | — | The event stream is the only source; nothing is derived from REST that the stream does not also carry |
| Turn number and jj change | `reducer::SessionState` (count + `last_checkpoint`) | `ui::text::short_change` for the label | The server emits one checkpoint per turn (`turn.rs:159-176`) |
| Scroll physics and stickiness | egui `ScrollArea` | `ClientApp` transcript view state (jump flag, `at_bottom`) | Don't reimplement kinetic/sticky scroll |
| Scroll state lifetime | egui memory keyed by the salted id | — | Survives unmount/remount for free (D-24's "scroll survives the swap") |
| Permission prompt + todo list | `ui_session.rs` chrome / `ui_context.rs` panel | `reducer::SessionState` | D-41: the things the user must act on are never rows that scroll away |

## Standard Stack

### Core (already in the workspace — nothing to install)

| Library | Version | Purpose in this phase | Why standard here |
|---------|---------|----------------------|-------------------|
| `egui` / `eframe` | 0.37 | `ScrollArea`, `CollapsingHeader`, `LayoutJob`, AccessKit | Pinned by `Cargo.toml:76-78` |
| `smutje-protocol` | path | `Part`, `Message`, `ToolCall`/`ToolResult`, `SyncCheckpointResponse` | The only wire model |
| `smutje-editor` (default features) | path | `highlight_line`, `Language`, `HighlightKind` | Already wasm-clean by design (`crates/editor/src/lib.rs:9-14`) |
| `crate::theme` | in-tree | `Colors`, `Role`/`Weight`/`TypeScale`, `space`, `syntax_for` | §2.2–§2.4 tokens, Phase 1's contract |

### Supporting

| Library | Version | Purpose | When to use |
|---------|---------|---------|-------------|
| `pulldown-cmark` | 0.13.6 | CommonMark parser | **Only if** the planner rejects the hand-rolled parser; `default-features = false` |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Hand-rolled `ui/markdown.rs` | `pulldown-cmark` 0.13.6 (MIT) | Correct CommonMark for free, but you still own the event→egui lowering, the block model and the fallback policy; the fallback ("unknown → pre") is harder to prove total over an event stream than over our own line scanner |
| Hand-rolled `ui/markdown.rs` | `egui_commonmark` 0.26.0 | Zero rendering work, but its own styling, its own link-opening and its own unknown-construct policy; fights §2.2–§2.4 and criterion 3 |
| Hand-rolled `ui/markdown.rs` | `comrak` 1.0.0 (BSD-2) | GFM breadth we never render; `syntect` one feature from a C dependency |
| `ScrollArea::show` | `ScrollArea::show_rows` | Impossible: uniform row height only (`scroll_area.rs:1087-1093`) |
| eframe's `Response::rect` for the jump target | `Ui::scroll_to_cursor(Some(Align::BOTTOM))` | Same effect with no rect bookkeeping; `scroll_to_rect` is chosen because it survives an empty trailing item |

**Installation (crate route only):**

```toml
# bins/client/Cargo.toml — [dependencies]
pulldown-cmark = { version = "0.13", default-features = false }
```

**Version verification:** `pulldown-cmark` 0.13.6 / MIT / MSRV 1.71.1 / published 2026-10-30, read from the crates.io registry API this session. `egui` 0.37.0 and `egui_extras` 0.37.0 are the workspace pins (`Cargo.toml:76-78`).

## Package Legitimacy Audit

> The `gsd_run query package-legitimacy check` seam is **not available in this checkout** (`gsd-core/bin/gsd-tools.cjs` is absent and `gsd_run` is not on `PATH`). Verdicts below come from the crates.io registry API (existence, licence, MSRV, publish date, owner repo) plus download counts, and are tagged accordingly. If the planner's environment has the seam, re-run it before the first install.

| Package | Registry | Age (first publish) | Downloads (lifetime / recent) | Source Repo | Verdict | Disposition |
|---------|----------|--------------------|-------------------------------|-------------|---------|-------------|
| `pulldown-cmark` 0.13.6 | crates.io | 2015-06-04 (11 yrs) | 211.4M / 74.4M | github.com/raphlinus/pulldown-cmark | OK | Approved **if** the crate route is chosen |
| `comrak` 1.0.0 | crates.io | 2017-04-07 (9 yrs) | 10.6M / 3.6M | github.com/kivikakk/comrak | OK (1.0.0 published 2026-11-17) | Not recommended |
| `egui_commonmark` 0.26.0 | crates.io | 2022-02-09 (4 yrs) | 2.4M / 0.7M | github.com/lampsitter/egui_commonmark | OK | Not recommended |

**Packages removed due to [SLOP] verdict:** none.
**Packages flagged as suspicious [SUS]:** none.

*No package name in this research came from a web search or memory alone; every one was confirmed against the registry and its declared licence in this session.*

## Architecture Patterns

### System Architecture Diagram

```text
        server event log ──WS replay (after=None)──┐
                                                     v
  REST GET /messages ──history──────────────────> reducer::SessionState
                                                     │  messages: Vec<Message>  (created_at order)
                                                     │  compacted: Vec<CompactionMarker>
                                                     │  last_checkpoint / checkpoints
                                                     │  permissions / todos / live_diffs
                                                     v
                                          chat_stream::items(&SessionState)
                                                     │  Vec<StreamItem>  (keyed by PartId / compaction anchor)
                                                     v
                      ┌──────────────────────────────┴───────────────────────────┐
                      v                                                          v
            ui_session transcript painter                          header / chrome readers
        (one ui.push_id(key) per item)                          (turn N · jj <change>, status chip)
                      │                                                          │
                      ├── ui/markdown::parse(text) -> Vec<Block> ──┐               │
                      │        └─ fenced code ── smutje_editor::highlight_line    │
                      │                                          └─ theme::syntax_for
                      v
        egui ScrollArea(id_salt=("transcript", session_id), stick_to_bottom(true))
                      │
                      └── ScrollAreaOutput ──> at_bottom ──> "Jump to latest" overlay
                                                                  │ click
                                                                  v
                                                     scroll_to_rect(last, Align::BOTTOM)
```

Reading the diagram for the primary use case: a token arrives → `live.poll` folds it into `SessionState` → `items()` re-derives the same list with the same keys → the transcript repaints the one item whose text grew → because the user was at the bottom, `ScrollArea` moved the offset by the delta → no reload, no re-key, no jump.

### Recommended Project Structure

```text
bins/client/src/
├── chat_stream.rs      # NEW. StreamItem, ItemKey, items(&SessionState), presentation(tool, done)
├── reducer.rs          # + checkpoints: u32, + compaction anchor, + honest streaming flag
├── ui_session.rs       # rewritten to paint items(); header; chrome (permissions, todos-out)
├── ui/
│   ├── markdown.rs     # NEW. parse(&str) -> Vec<Block>, show(&[Block], ui, colors), fence cache
│   └── (unchanged: tool_line, tool_card, shell_block, thinking_block, message, primitives)
└── ui_context.rs       # + a Todo tab (D-41 places the todo list here)
```

### Pattern 1: `StreamItem` shape (what the four decisions imply)

Pure, borrowed, egui-free; `items` takes `&SessionState` and returns items holding `&'a` slices of it.

```rust
// bins/client/src/chat_stream.rs  (sketch — the plan owns the final names)
pub enum ItemKey {
    Part(PartId),
    Compaction(usize),   // index into SessionState.compacted; the only key with no part id
}

pub enum StreamItem<'a> {
    /// Assistant markdown prose, or the user's own message (role decides the ground).
    Prose { key: ItemKey, message: MessageId, role: MessageRole, text: &'a str },
    /// Model reasoning; paints as a collapsible block.
    Thinking { key: ItemKey, message: MessageId, text: &'a str },
    /// One call, with its result if it has landed. Always exactly one item per call.
    ToolRun { key: ItemKey, message: MessageId, call: ToolRef<'a>, result: Option<ToolResultRef<'a>> },
    /// A result whose call is not in the conversation.
    OrphanResult { key: ItemKey, message: MessageId, result: ToolResultRef<'a> },
    /// A `Part::FileDiff` part. Protocol-legal, not produced by today's server (see Pitfall 6).
    FileDiff { key: ItemKey, message: MessageId, path: &'a str, patch: &'a str, additions: u32, deletions: u32 },
    /// A compaction boundary, placed immediately before the message it preceded.
    CompactionMarker { key: ItemKey, summary: &'a str, removed_messages: u32 },
}
```

Three shape decisions the decisions force, plus one they imply:

- **`message: MessageId` on every item.** The design's user block and agent block each carry a header ("Jonas · from phone · 14:02", "Smtuje · build agent"), and a message has many parts. Without the message id on the item, a three-part assistant message repeats its header three times. The painter draws the header when `item.message != previous.item.message`.
- **`ItemKey` is not `PartId` for everything.** The compaction marker has no part id; `Compaction(index)` keeps it stable across frames (matching by (summary, count) would re-key if two identical compactions ever occurred).
- **`Prose` carries `role`.** D-41's enumeration omits the user message entirely, and a transcript cannot exist without one. `role` on the existing variant is the cheapest faithful extension: it keeps the variant list exactly as D-41 wrote it and lets the painter choose the bubble (`ui/message.rs:100-118` `user_block`) versus markdown.
- **`presentation(tool, done) -> Presentation` lives in `chat_stream`, not the painter.** Criterion 1 asks for "a compact row that resolves into a card or shell block"; whether it resolves is a pure function of the tool name and whether a result exists, so it belongs where it can be unit-tested and where Phase 5 reuses it:

  | Tool | While running | On result |
  |------|---------------|-----------|
  | `bash` | `ToolLine` (`→ bash …`) | `ShellBlock` (`ui/shell_block.rs`) |
  | `edit`, `write`, `multiedit`, `patch` | `ToolCard` with header only | `ToolCard` with `ToolCardBody::Diff` + footer |
  | `task` | `ToolLine` | `TaskCard` (`ui/task_card.rs`) |
  | `read`, `grep`, `glob`, `list`, `webfetch` | `ToolLine` | `ToolLine` with `detail` (`tool_line::grep_detail` / `glob_detail`) |
  | `todowrite`, `todoread` | *(no row — the list is chrome, D-41)* | *(no row)* |

  The last row is a decision, not an accident: D-41 makes the todo list a state snapshot drawn from `SessionState`, and a `todowrite` row that resolves into nothing is noise. If the planner wants the calls visible, `ToolLine` with `detail("wrote 3 items")` is the honest alternative — but then a frame test must pin the choice.

### Pattern 2: Ordering rules (criterion 2)

One pass, no special cases after it:

1. **Index results first.** Walk every message's parts once; build `HashMap<&str /*call_id*/, (&Part /*ToolResult*/, MessageId)>`. Duplicate `call_id`s: first wins (the current code's `HashMap::insert` keeps the last — pick one and test it).
2. **Walk messages in `SessionState.messages` order** (already `created_at`-sorted by `upsert`, `reducer.rs:322`), parts in `parts` order.
3. **`Part::ToolCall`** → emit `ToolRun` with `result` looked up from the index. The result renders *at the call's position*, even though it arrived in a later `MessageRole::Tool` message. That is what makes the row "resolve in place with no reload".
4. **`Part::ToolResult` whose `call_id` is in the index** → emit nothing (it was already attached in step 3).
5. **`Part::ToolResult` whose `call_id` is not in the index** → `OrphanResult` at this position. This is D-40's rule and it replaces `ui_session.rs:520-536` (`call_ids`/`unmatched`), which must be deleted, not shadowed.
6. **`Part::Text` / `Part::Reasoning` / `Part::FileDiff`** → `Prose` / `Thinking` / `FileDiff` in place. Empty text parts emit nothing (`ui_session.rs:620-622` does this today; keep it — a fresh message has an empty text part).
7. **Compaction markers** are threaded in from the anchor (see below), never appended blindly.

**Compaction placement — the one reducer change criterion 2 forces.** `CompactionMarker { summary, removed_messages }` (`reducer.rs:63-70`) has no position, and `SessionCompacted { summary, removed_messages }` (`event.rs:88-94`) has no id, index or timestamp the reducer ever sees (`live.rs:284` passes only `event.payload`). The position is nonetheless recoverable: the agent compacts **immediately before it creates the step's assistant message** (`run.rs:180-198`, then `append_message` at `:216-223`), so in the log the compaction event is followed by a `MessageCreated`. Anchor it there:

```rust
// reducer.rs — CompactionMarker gains one field
pub struct CompactionMarker {
    pub summary: String,
    pub removed_messages: u32,
    /// The first message created after this marker; `None` while nothing followed.
    pub before: Option<MessageId>,
}
```

with the reducer stamping `before` on the next `MessageCreated` (in the `EventPayload::MessageCreated` arm, before `upsert`). This is correct in **both** orderings of the cold-open race — live, and replay-after-history — because a replayed `MessageCreated` still arrives in log order even when the message is already in `messages`. A marker with `before == None` renders at the end, which is the honest place for "compacted, then nothing happened".

### Anti-Patterns to Avoid

- **A second walk in the painter.** `ui_session.rs` must not iterate `messages` again for results, counts or `call_ids`; `items()` is the only walk (D-38/D-40, Phase 5's contract).
- **Keying egui state by position.** `CollapsingHeader::id_salt(("reasoning", id.to_string()))` was right (`ui_session.rs:651`); `id_salt("thinking")` (`thinking_block.rs:54`) is not, and neither is any index-based key. One `push_id(item.key())` per item.
- **Re-parsing markdown every frame for every item.** Cache per `(ItemKey, text.len())`; only the streaming item is re-parsed per frame.
- **Reaching into `SessionState` from the painter for anything but chrome.** Permissions and todos yes (D-41); history no.
- **A fabricated `turn 0` / `jj —` / pulsing dot.** SESSION-06 is a "say nothing rather than guess" requirement.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Sticky/kinetic scroll and offset clamping | Your own `follow` bool + manual offset math | `ScrollArea::stick_to_bottom(true)` + `ScrollAreaOutput` | Rubber-banding, momentum, wheel/trackpad and re-stick-on-return are already implemented and tested in `scroll_area.rs:1409-1412, 1665-1692` |
| Syntax highlighting | A regex colouriser for fences | `smutje_editor::highlight_line` + `theme::syntax_for` | Already handles comments/strings/numbers/keywords, never panics, wasm-clean (`language.rs:104-116`) |
| Unified diff parsing (the FileDiff item body) | Anything new | `ui::diff::parse` / `show_patch` (D-32) | One parser for the tool card, the diff tab and the editor |
| Text selection in prose | Custom pointer selection | `Label::new(job).selectable(true)` | Already the pattern (`ui_session.rs:628-632`) |
| Tool-call/result correlation | Per-part lookahead in the painter | `chat_stream::items`' single index pass | D-40 |
| Markdown → egui styling | Per-token widgets | One `LayoutJob` per block | A `Label` per inline span creates N widgets, N AccessKit nodes, and ragged line heights |

**Key insight:** the only genuinely new parsing in this phase is the markdown subset; everything else is composition of parts that already exist and are already tested. Even the markdown's hardest part — syntax colour — is an existing export.

## Runtime State Inventory

Not a rename/refactor phase. Skipped by design.

## Common Pitfalls

### Pitfall 1: `is_streaming()` reads as "streaming" but means "not yet writing"

**What goes wrong:** the header's activity suffix is true before the first token and false while text arrives; a test written against the name passes while the UI lies.
**Why it happens:** `reducer.rs:236-247` requires *all* parts to be empty text or reasoning.
**How to avoid:** replace the body (see Fact 3) and pin it with a reducer test: `PartDelta` → `is_streaming() == true`; `MessageUpdated` → `false`.
**Warning signs:** a streaming fixture where the suffix disappears exactly when text appears.

### Pitfall 2: `thinking_block`'s constant id salt collapses every reasoning block together

**What goes wrong:** two `Thinking` items in one transcript share `CollapsingHeader` state; expanding one expands both.
**Why it happens:** `ui/thinking_block.rs:54` hardcodes `.id_salt("thinking")`.
**How to avoid:** wrap each item in `ui.push_id(item.key())` — no component change needed, and it also protects any state a card grows later. A frame test with two reasoning parts and one expanded must not show two expanded bodies.
**Warning signs:** the gallery passes (one sample) and the transcript does not.

### Pitfall 3: a markdown assertion that only checks the text is vacuous

**What goes wrong:** `assert_drew` matches substrings of `Shape::Text` galley texts (`test_harness.rs:262-281`, `:371-384`), and a `LayoutJob` label contributes one galley whose `.text` is the whole block. Asserting `"inline code"` is present proves the text was painted, not that markdown ran — a painter that dumps the raw source would pass.
**Why it happens:** `walk()` records `text.galley.job.text` and nothing else.
**How to avoid:** two layers. Unit-test `markdown::parse` on its block/span structure (no frame), and add at least one frame assertion that distinguishes rendered from raw: e.g. the source `**bold**` must paint `bold` **without** the asterisks, and a table row `| a | b |` must paint **with** its pipes (the fallback). Optionally extend `Capture` with the `LayoutJob` section colours for one dedicated test (`out.shapes` carries them), but do not make every screen test colour-aware.
**Warning signs:** a markdown test that would still pass if `parse` returned one `Pre` block containing everything.

### Pitfall 4: clipping makes a lower-item signature absent, not failing

**What goes wrong:** the harness renders `mid_stream` at 1440×900; if the fixture grows past the viewport, a signature for the *first* message is clipped and the test fails with a confusing "signature is absent" — or worse, a `min_texts` floor silently drops.
**Why it happens:** `egui::Label` paints only when `ui.is_rect_visible`, and the gallery's own tests document exactly this (`ui/gallery.rs:816-820`, `:853-857`). With `stick_to_bottom`, the **bottom** is visible and the **top** is not.
**How to avoid:** keep `mid_stream` short enough to fit one viewport in both themes at 900×900; put any tall-transcript assertion in a dedicated 6000 px capture, as the gallery does.
**Warning signs:** a Session case that passes at 1440×900 and fails at 390×844 with an absent top signature.

### Pitfall 5: `show_rows` looks like the obvious optimisation and cannot work

**What goes wrong:** swapped in for perf, it computes `min_row`/`max_row` from a single `row_height_sans_spacing` (`scroll_area.rs:1087-1108`) and paints every item at the wrong y.
**How to avoid:** `show`. If the transcript ever needs windowing, it needs measured heights stored per key, which is a different (unplanned) change.

### Pitfall 6: `StreamItem::FileDiff` has no production source

**What goes wrong:** a plan asserts "file diffs appear in the transcript during a turn", and no fixture or live session ever shows one; or a plan drops the variant and later meets a protocol-legal part with no arm.
**Why it happens:** the agent emits diffs as `EventPayload::FileDiff` (`run.rs:519-535`) into `SessionState.live_diffs` (`reducer.rs:172-187`), never as a `Part::FileDiff`. `Part::FileDiff` is only *read* (`crates/agent/src/context.rs:94`, `:118`), painted (`ui_session.rs:682`) and seeded in the fixture (`ui/fixtures.rs:199-205`).
**How to avoid:** keep the variant — `items()` must be total over `Part` — derive it from the part, and state in the plan that a live turn's diffs surface in the context panel's Diff tab (`live_diffs`), not as transcript rows. The fixture exercises the row; production simply never sends it this milestone.
**Warning signs:** a requirement or plan sentence promising live transcript diffs.

### Pitfall 7: the cold-open replay duplicates streamed text for a few frames

**What goes wrong:** opening a session with `after = None` replays the whole event log (`routes/ws.rs:96`) while `GET /messages` loads the same messages (`app.rs:396-399`). If history lands first, each replayed `PartDelta` appends to text that is already complete (`reducer.rs:284-292`), doubling the paragraph until the message's own `MessageUpdated` replaces it (`:316-318`).
**Why it happens:** the reducer has no notion of "this part already came from an authoritative source".
**How to avoid:** know that it self-heals at the end of the replay (the log always ends a message's stream with `MessageUpdated`, `run.rs:288-296`), so criterion 2 is safe; add a reducer test that converges (`apply_history` then a full delta replay then `MessageUpdated` → authoritative text) so a future change cannot make it permanent. Do not "fix" it with a heuristic such as suffix matching.
**Warning signs:** a mid-turn open that shows doubled text *after* the stream settles.

### Pitfall 8: the composer copy fixes break their own unit test

**What goes wrong:** removing `esc interrupt` (`ui/composer.rs:131`) and `! for shell` (`:166`) leaves `the_agent_chat_prompt_mentions_the_shell_escape` (`:176-180`) asserting the removed string and failing the phase gate.
**How to avoid:** rewrite that test in the same task as the copy edit, asserting the *absence* (`!placeholder(true).contains("! for shell")`, `!placeholder(true).contains("esc")`), and note that `docs/ui-design.md:135` still documents both hints — the roadmap note overrides it, so record the deviation in `docs/decisions.md` (AGENTS.md requires it).
**Warning signs:** `cargo test -p smutje-client` red on a test nobody touched.

### Pitfall 9: the compaction banner has two homes

**What goes wrong:** the marker becomes a stream row *and* `compaction_ui` (`ui_session.rs:227-264`) keeps drawing the chrome banner above the transcript, so a compaction appears twice — once at the top, once in place.
**How to avoid:** delete `compaction_ui` in the same change that adds `StreamItem::CompactionMarker`; keep the `outcome.compacted` toast (`app.rs:534-536`) as the only out-of-stream notice.

### Pitfall 10: the header's change-id truncation disagrees with the jj log

**What goes wrong:** the header prints four characters (`kxqz` per §4.1) and the jj log prints ten (`ui_context.rs:983-989`), and a reader reconciles two "different" changes.
**How to avoid:** one helper, explicit width: `ui::text::short_change(id, width)`; header `4`, log `10`. Both derive from the same `SyncChange.change_id`.

## Code Examples

### Reading "at bottom" and jumping (egui 0.37, verified signatures)

```rust
// Source: egui-0.37.0/src/containers/scroll_area.rs:725-727, :159-175; src/ui.rs:1525-1527
let out = egui::ScrollArea::vertical()
    .id_salt(("transcript", session_id))
    .stick_to_bottom(true)
    .auto_shrink([false, false])
    .show(ui, |ui| {
        let mut last = None;
        for item in &items {
            ui.push_id(item.key(), |ui| {
                self.paint_item(ui, item, &colors);
            });
            last = Some(ui.min_rect());
        }
        if self.transcript.jump_to_latest
            && let Some(rect) = last
        {
            ui.scroll_to_rect(rect, Some(egui::Align::BOTTOM));
            self.transcript.jump_to_latest = false;
        }
    });

let at_bottom =
    out.content_size.y - out.inner_rect.height() - out.state.clamped_offset().y <= 0.5;
self.transcript.at_bottom = at_bottom;
```

### Markdown block model with a total fallback (criterion 3)

```rust
// Source: subset fixed by ROADMAP.md Phase 3 criterion 3; painted from theme::text
pub enum Block<'a> {
    Paragraph(Vec<Span<'a>>),
    Heading(usize, Vec<Span<'a>>),   // deliberate superset: agent prose uses ###
    ListItem { depth: usize, marker: ListMarker, spans: Vec<Span<'a>> },
    Quote(Vec<Span<'a>>),
    Code { lang: &'a str, lines: Vec<&'a str> },
    Pre(Vec<&'a str>),               // the fallback: unknown blocks never disappear
}

pub fn parse(text: &str) -> Vec<Block<'_>>;   // total: every input line lands in exactly one block
```

```rust
// Fenced code → colour: both halves already exist in the workspace.
// Source: crates/editor/src/language.rs:112-116; bins/client/src/ui_editor.rs:1983-1994
let (spans, _carry) = smutje_editor::highlight_line(language_for(lang), line, carry);
for span in spans {
    job.append(&line[span.range.clone()], 0.0,
        text_format(font.clone(), theme::syntax_color(span.kind, &colors), line_height));
}
```

### Pairing and orphan detection in one pass

```rust
// Source: replaces bins/client/src/ui_session.rs:489-536 (the painter's set membership)
let results: HashMap<&str, &Part> = state.messages.iter()
    .flat_map(|m| m.parts.iter())
    .filter_map(|p| match p { Part::ToolResult { call_id, .. } => Some((call_id.as_str(), p)), _ => None })
    .collect();

for message in &state.messages {
    for part in &message.parts {
        match part {
            Part::ToolCall { call_id, .. } => match results.get(call_id.as_str()) {
                Some(result) => ToolRun { result: Some(result), .. },
                None         => ToolRun { result: None, .. },
            },
            Part::ToolResult { call_id, .. } if results.contains_key(call_id.as_str()) => { /* attached above */ }
            Part::ToolResult { .. } => OrphanResult { .. },
            …
        }
    }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact on this phase |
|--------------|------------------|--------------|---------------------|
| `components.rs` monospace prose painting | `ui/` components with real weight families and roles | Phase 1 / Phase 2 (FOUND-03, FOUND-11) | Markdown must go through `theme::text(weight, role)`; no `RichText::strong()` remains in `ui/` |
| Diff parsing in six modules | One `ui::diff::parse` + `show_patch` | Phase 2 (D-32) | The `FileDiff` item body has no work to do |
| Per-screen auto ids | Route-root `ui.push_id(screen)` | Phase 2 (D-24) | The transcript still needs its own `("transcript", session_id)` salt |
| "Activity" inferred from a heuristic | Only what the server reported | This phase (SESSION-06) | Delete the invented suffix; count checkpoints; render nothing without one |

**Deprecated/outdated:**
- `ui_session.rs`'s direct part walk (`:619-701`) and the `ToolResultView`/`call_ids` machinery (`:489-536`, `:847-851`) — superseded by `chat_stream::items`.
- `SessionState::is_streaming()` as written — superseded by a delta-set flag or removed.
- `docs/ui-design.md:135`'s `esc interrupt` / `! for shell` hints — removed by this phase's copy fixes; the design doc line stays as history, the deviation goes in `docs/decisions.md`.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Hand-rolling the markdown subset is ~250–350 production lines and is the better trade than `pulldown-cmark` | Fact 2 | The plan under-scopes the parser and the phase overruns; the crate route is a one-line `Cargo.toml` change if the user prefers it — **confirm before planning locks it** |
| A2 | `turn N` = count of `SyncCheckpoint` events, i.e. completed turns | Fact 3 | If the design means "the turn now running", N is off by one while a turn streams; cheap to change (render `checkpoints + 1` while streaming) but must be decided |
| A3 | Four characters is the right header truncation for `jj <change>` | Fact 3 | Purely cosmetic; §4.1's mock is `kxqz` but the jj log uses ten (`ui_context.rs:983-989`) |
| A4 | `todowrite`/`todoread` tool calls should not become transcript rows | Pattern 1 | If the user wants them visible, the presentation table gains one row and a frame test |
| A5 | A user message is `StreamItem::Prose` with `role == User`, not a new variant | Pattern 1 | D-41's enumeration is otherwise missing the user message entirely; a separate variant is equally cheap and changes Phase 5's match |
| A6 | ATX headings are a legitimate superset of the documented subset | Fact 2 | Falling back would paint `### Foo` literally, which reads as a bug; the criterion is a floor, not a ceiling |
| A7 | No `ModeToggle` in the header this phase | Fact 3 | §4.1 draws one; SESSION-11/REQUIREMENTS defer mid-session agent switching, so it cannot act |

**If this table is non-empty, the planner must route A1, A2 and A5 through a `checkpoint:human-verify` task before the plans lock them.**

## Open Questions (RESOLVED)

All four were settled at plan time; each line now names the decision or plan that settles it, so nothing here is still open.

1. **Hand-rolled markdown vs `pulldown-cmark`** — What we know: the subset is line-oriented, the fallback is a default arm, the crate is MIT/wasm-clean/0.13.6. What is unclear: how much the user values CommonMark correctness for edge cases (nested emphasis, links with parens) over zero new dependencies. **Resolved:** D-42 (hand-rolled `ui/markdown.rs`, no new dependency), implemented by plan `03-02`. The `pulldown-cmark` pin below stays as the documented fallback, so flipping remains one `Cargo.toml` line.
2. **Does `turn N` mean "completed turns" or "the running turn"?** **Resolved:** completed turns, counted as folded `SyncCheckpoint` events (assumption A2), implemented by plan `03-05` and recorded in `docs/decisions.md` by plan `03-08`; the off-by-one is covered by plan `03-08`'s manual pass.
3. **Does the transcript row for a `Part::FileDiff` ever ship visible in this milestone?** **Resolved:** the arm ships for totality only, implemented by plan `03-01`; live diffs stay in the context panel's Diff tab, and the fixture is the only source until the protocol emits the part. No plan promises a live transcript diff.
4. **`Todo` tab vs a section inside the existing jj/Diff panel.** `ContextTab` has Files/Editor/Diff/Sync and no Todo (`state.rs:164-187`); §4.1 lists a Todo tab. **Resolved:** add `ContextTab::Todo` rendering `ui::todo_list::TodoList` mapped from `reducer::TodoItem` (two different `TodoItem` types — the mapping is `TodoItem::from_status`, tested), implemented by plan `03-06`; the strip array that a compile error cannot protect is named there.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|-------------|-----------|---------|----------|
| `mbx` (Cargo shim) | Every build/test/clippy/fmt/deny command | ✓ | `/home/caos/.cargo/bin/mbx` | none — plain `cargo` can have `target/` evicted mid-build (`AGENTS.md:12`) |
| Rust toolchain | — | ✓ | 1.95.0 pinned, `wasm32-unknown-unknown` installed (`rust-toolchain.toml`) | — |
| `egui`/`eframe` source (vendored) | Reading `ScrollArea` semantics | ✓ | 0.37.0 in `~/.cargo/registry/src/index.crates.io-*/egui-0.37.0` | — |
| `cargo-deny` | `mbx deny check` | ✓ (via mbx) | `deny.toml` present | — |
| Network (crates.io) | Only if the crate route is chosen | ✓ (queried this session) | — | hand-rolled parser needs no network |
| Postgres test container | Not required by this phase | — | — | — |

**Missing dependencies with no fallback:** none.
**Missing dependencies with fallback:** `pulldown-cmark` is not installed, but nothing in the phase requires it.

## Sources

### Primary (HIGH — vendored crate source read this session)
- `~/.cargo/registry/src/index.crates.io-*/egui-0.37.0/src/containers/scroll_area.rs` — `State` private fields (`:28-39`), `State::default` with `scroll_stuck_to_end: TRUE` (`:92`), accessors (`:121-149`), `ScrollAreaOutput` (`:159-175`), `id_salt` (`:552-554`), `vertical_scroll_offset` (`:578-580`), `stick_to_bottom` (`:725-727`), `show` (`:1063-1069`), `show_rows` (`:1087-1093`), `end()` offset assignment (`:823`), forced stick (`:1409-1412`), clamp/`max_offset` (`:1665-1671`), stuck recompute (`:1673-1692`)
- `…/egui-0.37.0/src/ui.rs` — `scroll_to_rect` (`:1525-1527`), `scroll_to_cursor` (`:1567-1569`)
- `…/egui-0.37.0/src/id_salt.rs` — `AsIdSalt` blanket impl (`:7-9`)

### Primary (in-repo, read this session)
- `crates/protocol/src/model.rs:190-264` — `Part` enum and `Part::id`
- `crates/protocol/src/event.rs:28-116` — `EventPayload`, incl. `PartDelta` (`:43-50`) and `SessionCompacted` (`:88-94`)
- `crates/protocol/src/sync.rs:26-46`, `:121-131` — `SyncChange`, `SyncCheckpointResponse`
- `crates/protocol/src/ids.rs:12`, `:48-58` — `Hash + Debug + Display` on every id
- `crates/agent/src/run.rs:227-228`, `:236-243`, `:262-296`, `:598-616`, `:889-891` — part-id mint/stream/commit, `new_part_id`; `:180-198` — compaction before the step's message
- `crates/storage/src/lib.rs:566-573` — `UPDATE messages SET parts = $2`
- `bins/server/src/routes/ws.rs:93-100` — subscribe-before-replay, `after.unwrap_or(0)`
- `bins/server/src/turn.rs:159-176` — one `SyncCheckpoint` per completed turn
- `bins/client/src/live.rs:273-288` — event fold (payload only, no envelope)
- `bins/client/src/app.rs:396-408` — history + connect with `after = state.last_event_id`
- `bins/client/src/reducer.rs:63-70`, `:72-101`, `:114-200`, `:236-247`, `:284-301`, `:303-323` — `CompactionMarker`, `SessionState`, fold arms, `is_streaming`, `apply_delta`, `upsert`
- `bins/client/src/ui_session.rs:216-224` (ScrollArea), `:227-264` (compaction chrome), `:474-537` (`chat_ui`), `:610-701` (`part_ui`), `:847-851` (`ToolResultView`)
- `bins/client/src/ui/composer.rs:131`, `:162-170`, `:176-180` — the two copy fixes and their test
- `bins/client/src/ui/thinking_block.rs:13-65` — `ThinkingBlock`, constant id salt (`:54`)
- `bins/client/src/ui/tool_line.rs`, `ui/tool_card.rs`, `ui/shell_block.rs`, `ui/message.rs`, `ui/todo_list.rs`, `ui/primitives.rs` — component signatures
- `bins/client/src/ui/test_harness.rs:262-281`, `:371-384` — `assert_drew` and text capture
- `bins/client/src/ui/fixtures.rs:76-225` — `mid_stream`, `permission_pending`
- `bins/client/src/ui/screen_tests.rs:38-64`, `:120-124`, `:257-283` — the matrix, the floor, the session states
- `bins/client/src/ui_editor.rs:1907-1994` — `append_highlighted`, `highlight_color`
- `crates/editor/src/language.rs:36-116` — `Language::from_path`, `highlight_line`, `HighlightKind`
- `bins/client/src/ui_context.rs:757-784`, `:983-989` — checkpoint card, `short_change`
- `bins/client/src/state.rs:164-187` — `ContextTab` (no Todo)
- `bins/client/src/ui_main.rs:621-661` — route-root `push_id(screen)`, `session_route`
- `deny.toml:33-50` — the licence allow-list
- `docs/ui-design.md:148-156` (§4.1), `:118-141` (§3), `:299-337` (§9.1), `:621` (header mock)
- `.planning/ROADMAP.md:114-131` — Phase 3 goal, criteria, notes

### Secondary (MEDIUM)
- crates.io registry API (`/api/v1/crates/{pulldown-cmark,comrak,egui_commonmark}` and `/dependencies`) — versions, licences, MSRV, publish dates, download counts, dependency lists, read this session

## Metadata

**Confidence breakdown:**
- Part-id stability (Fact 1): HIGH — mint, stream, commit and persistence read end to end.
- Markdown: HIGH on "nothing exists" and on the three candidates' licence/version/wasm facts; MEDIUM on the hand-rolled recommendation (A1).
- Header facts (Fact 3): HIGH on what exists and where the turn count comes from; A2/A3 are presentation choices.
- Scroll (Fact 4): HIGH — signatures and the sticky state machine read from the vendored source.
- Pitfalls: MEDIUM-HIGH — 1, 2, 7, 8 and 9 are read from code; 3, 4 and 5 are read from the harness and the gallery's own documented limits.
- Validation: HIGH on the harness's capabilities; the scroll "does not yank" judgement is manual by nature.

**Research date:** 2026-11-17
**Valid until:** 2026-12-17 (stable: egui 0.37 is pinned; the crates.io facts are the only moving part)

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | Rust `#[test]` (no external runner); 151 existing tests in `bins/client` |
| Config file | none — tests are inline `#[cfg(test)]` modules; the frame harness is `bins/client/src/ui/test_harness.rs` (test-only, `#[cfg(test)]` per `ui/mod.rs:39-44`) |
| Quick run command | `mbx test -p smutje-client` |
| Full suite command | `mbx test --workspace` |

### Phase Requirements → Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| SESSION-01 | `items()` emits Prose/Thinking/ToolRun/FileDiff for a streamed turn, in `parts` order | unit | `mbx test -p smutje-client chat_stream::` | ❌ Wave 0 (`chat_stream.rs`) |
| SESSION-01 | A `PartDelta` for a known part grows the same item key (no re-key on commit) | unit | `mbx test -p smutje-client reducer::` + `chat_stream::` | ❌ Wave 0 |
| SESSION-01 | `mid_stream` paints prose, a tool row and a diff row at 1440×900 both themes | frame | `mbx test -p smutje-client ui::screen_tests::` | ✅ (`screen_tests.rs:257-283`) — needs new signatures |
| SESSION-02 | A result in a later `Tool` message attaches to its `ToolRun` at the call's index | unit | `mbx test -p smutje-client chat_stream::pairing` | ❌ Wave 0 |
| SESSION-02 | A result with no call becomes `OrphanResult` **between** the neighbouring items | unit (assert indices) | same | ❌ Wave 0 |
| SESSION-02 | A compaction marker renders immediately before the message it preceded, both live and replay-after-history | unit + reducer | same + `reducer::compaction_is_anchored` | ❌ Wave 0 (field does not exist) |
| SESSION-03 | `parse` maps the subset to blocks and every unknown line to `Pre` (nothing disappears) | unit | `mbx test -p smutje-client ui::markdown::` | ❌ Wave 0 |
| SESSION-03 | `**bold**` paints without asterisks; a table row paints with its pipes | frame | `mbx test -p smutje-client ui::markdown::` (dedicated capture) | ❌ Wave 0 |
| SESSION-03 | Fenced code paints ≥2 distinct syntax colours | frame (read `LayoutJob` sections) | same | ❌ Wave 0 |
| SESSION-06 | `turn N · jj xxxx` from the checkpoint, and **absent** without one | frame | `mbx test -p smutje-client ui::screen_tests::` | ❌ Wave 0 (needs a checkpointed fixture) |
| SESSION-06 | No activity text when idle with a finished turn | frame | same | ❌ Wave 0 |
| SESSION-07 | `stick_to_bottom(true)` + the `at_bottom` expression agree with `ScrollAreaOutput` on a short and a long transcript | unit (harness, synthetic wheel event) | `mbx test -p smutje-client ui_session::` | ❌ Wave 0 |
| SESSION-07 | Two transcripts with different session ids keep different offsets | unit (harness) | same | ❌ Wave 0 |
| — | Copy fixes: no `esc`, no `!` in the composer | unit | `mbx test -p smutje-client ui::composer::` | ✅ (`composer.rs:176-180`) — must be **rewritten** to assert absence |

### Sampling Rate

- **Per task commit:** `mbx fmt --all` then `mbx clippy --workspace --all-targets -- -D warnings`.
- **Per plan merge:** `mbx test -p smutje-client` (fast loop; the model, markdown and frame tests all live there).
- **Phase gate (before `/gsd-verify-work`):**
  ```bash
  mbx fmt --all
  mbx clippy --workspace --all-targets -- -D warnings
  mbx test --workspace
  mbx build -p smutje-client --target wasm32-unknown-unknown
  mbx build -p smutje-protocol --target wasm32-unknown-unknown
  mbx deny check
  ```
  The wasm32 client build is not optional: `chat_stream.rs`, `ui/markdown.rs` and the transcript painter all compile into the wasm binary, and `test_harness`/`fixtures`/`screen_tests` must stay invisible to it (`#[cfg(test)]`). `deny` runs because the phase may add a dependency.

### Wave 0 Gaps

- [ ] `bins/client/src/chat_stream.rs` — `StreamItem`, `ItemKey`, `items`, `presentation`; unit tests for order, pairing, orphan index and compaction anchor
- [ ] `bins/client/src/ui/markdown.rs` — `parse`/`show`/fence cache; tests for the subset, the fallback, and a "no input line is lost" property test over odd inputs
- [ ] `reducer.rs` — `checkpoints: u32`, `CompactionMarker.before`, honest `is_streaming`; tests for each
- [ ] `ui/fixtures.rs` — two new fixtures: `compacted()` (a marker between messages) and `orphan_result()` (a `Tool` message with no call); extend `mid_stream` with a `Part::Reasoning` and a markdown-bearing text part
- [ ] `ui/test_harness.rs` — only if a scroll test needs synthetic wheel input; otherwise reuse `click`/`settle`
- [ ] `ui/text.rs` — `short_change(id, width)` lifted from `ui_context.rs:983-989`
- [ ] `ui_context.rs` + `state.rs` — `ContextTab::Todo` and the `reducer::TodoItem → ui::todo_list::TodoItem` mapping
- [ ] No framework install needed — the harness and the fixtures exist.

### Manual-Only Items

- **Scroll feel under a live stream** (wheel/trackpad, momentum, rubber-band): the harness can inject wheel events but cannot judge "does not yank". Manual pass: open a long session mid-stream, scroll up two screens, let a turn run, confirm the view does not move and the jump control appears and lands at the bottom.
- **Markdown legibility in both themes** at 1440×900 and 390×844: contrast tokens are already gated (FOUND-07) but a blockquote's tint and a code fence's ground need an eye.
- **The 700–900 px context-panel overlay from Phase 2** is re-checked here because the transcript gains a pinned permission prompt above the composer in that band.
- **Browser build**: the roadmap's acceptance pattern requires a manual pass on desktop **and** browser for every screen phase (`.planning/ROADMAP.md:18`).

### Nyquist Check

Every requirement has at least one automated assertion, and the three that could hide behind a vacuous frame test have a unit-level assertion as well:

| Requirement | Automated | Non-vacuous because |
|-------------|-----------|---------------------|
| SESSION-01 | unit + frame | the unit test asserts item **keys and order**, not just presence; the frame test names a string only the item paints |
| SESSION-02 | unit | asserts **indices** for the orphan and the marker, and both cold-open orderings for the anchor |
| SESSION-03 | unit + frame | the unit test asserts the block enum; the frame test asserts rendered-vs-raw (no asterisks, pipes retained, ≥2 syntax colours) |
| SESSION-06 | frame + unit | asserts the exact `turn N · jj <change>` string **and its absence** without a checkpoint — the absence is what catches a fabricated default |
| SESSION-07 | unit + manual | the flag/offset agreement is automated; "does not yank" is manual with a named script |

No requirement is manual-only. No requirement's only evidence is a string-containment frame assertion.

## RESEARCH COMPLETE
