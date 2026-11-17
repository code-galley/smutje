# Phase 3: Session transcript - Pattern Map

**Mapped:** 2026-11-17
**Files analyzed:** 13 (2 new, 11 changed)
**Analogs found:** 13 / 13

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `bins/client/src/chat_stream.rs` (new) | model (pure, egui-free) | transform (state → item list) | `bins/client/src/reducer.rs` (pure module + tests) + `ui/diff.rs` (typed row enum with keys) | role-match |
| `bins/client/src/ui/markdown.rs` (new) | utility + painter | transform (text → blocks → one `LayoutJob`) | `bins/client/src/ui/diff.rs` (`parse` → rows → `show_parsed`) | exact |
| `bins/client/src/reducer.rs` | model / reducer | event-driven fold | itself (`apply`, `upsert`, `is_streaming`) | exact |
| `bins/client/src/ui_session.rs` | screen / component | request-response render | itself (`session_view`, `chat_ui`, `part_ui`) | exact |
| `bins/client/src/ui/{tool_line,tool_card,shell_block,thinking_block,message}.rs` | component | render | themselves — signatures are *consumed*, not changed | exact |
| `bins/client/src/ui/text.rs` | utility (pure) | transform (string) | itself + `ui_context.rs::short_change` | exact |
| `bins/client/src/ui_context.rs` | screen / panel | request-response render | itself (`context_tabs`, `context_panel`) | exact |
| `bins/client/src/state.rs` | state enum | — | itself (`ContextTab`, `label()`) | exact |
| `bins/client/src/ui/composer.rs` | component + unit test | render | itself (`placeholder`, tests) | exact |
| `bins/client/src/ui/fixtures.rs` | test fixture | — | itself (`mid_stream`, `permission_pending`) | exact |
| `bins/client/src/ui/screen_tests.rs` | frame test matrix | — | itself (`CASES`, `assert_drew`) | exact |
| `bins/client/src/ui/test_harness.rs` | test harness | — | itself (`Harness::{settle,press,click,render}`) | exact |
| `docs/decisions.md` | doc | — | its own append-only entry format | exact |

Every analog path above is git-tracked source (`git ls-files` verified; `chat_stream.rs` and `ui/markdown.rs` do not exist yet, which is expected).

---

## Pattern Assignments

### 1. `bins/client/src/chat_stream.rs` (new) — pure model + its unit tests

**Analog A:** `bins/client/src/reducer.rs` — the workspace's precedent for "a crate-root module with no egui types, unit-tested without a frame".

Module doc comment and the egui-free contract (lines 1-16):

```rust
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Session event reducer.
//!
//! The server streams typed [`EventPayload`] values over the session WebSocket.
//! This module folds those events into the view state the UI renders. It is
//! deliberately free of networking and egui types so it can be unit tested
//! without a server or a window.

use std::collections::BTreeMap;

use smutje_protocol::{
    EventId, EventPayload, ExecutorStatus, Message, MessageRole, Part, PartId, PermissionPrompt,
    Session, SessionStatus, SyncCheckpointResponse, TokenUsage,
};
```

Register it in `bins/client/src/main.rs` (module list, lines 9-25: `mod api; mod app; … mod reducer; mod state; …`) — crate-root modules go in that alphabetical list, **not** in `ui/mod.rs`.

**Analog B:** `bins/client/src/ui/diff.rs` — a typed, closed model enum + total parser, which is the shape `StreamItem`/`ItemKey` copy.

```rust
// diff.rs:26-52
/// One row of a unified diff, ready to paint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffRow {
    pub kind: DiffKind,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    pub text: String,
}

/// The five kinds a diff row can be (D-32 closes the list).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind { Context, Add, Del, Hunk, File }
```

`diff.rs:54-61` — the `#[must_use] pub fn parse(&str) -> Vec<DiffRow>` entry point, with the doc comment naming the decision that fixed the signature.

**The unit-test shape to copy** — plain `#[cfg(test)] mod tests` with `use super::*`, no `Harness`, no `egui::Context`. `diff.rs:451-469`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hunk_body_line_that_looks_like_a_header_is_a_deletion() {
        let rows = parse("@@ -1,4 +1,4 @@\n a\n-- b\n- c\n d\n");
        let row = rows.iter().find(|row| row.text == "- b")
            .expect("the `-- b` body line must be present");
        assert_eq!(row.kind, DiffKind::Del,
            "a body line beginning `-- ` is a deletion, not a file header: {rows:?}");
    }
```

and `diff.rs:600-641` (`hunk_ranges_cover_every_row_once`) is the template for asserting **indices/order**, which is exactly what the orphan and compaction tests need (`chat_stream::pairing`, `:728-729` in RESEARCH.md's test map).

`reducer.rs:420-467` shows the fixture-builder style for protocol types inside a pure test (`fn ts()`, `fn session()`, `fn text_message(id, text)`), which `chat_stream` tests should reuse rather than repeating `Uuid::from_u128` inline.

**Small-pure-helper variant:** `ui/text.rs:1-10` + `:108-124` — `#[must_use] pub fn` formatters plus three-line tests. Use this for `presentation(tool, done)` if it is table-driven.

---

### 2. `bins/client/src/ui/markdown.rs` (new) — parse + one painter

**Analog:** `bins/client/src/ui/diff.rs` — "one parser, one painter, `LayoutJob` per block". This is the D-32 precedent the research explicitly names.

Parser half (`diff.rs:54-72`) — `#[must_use]`, total, no panics, doc comment stating what the model is closed over:

```rust
/// Parses a unified patch into its numbered rows.
#[must_use]
pub fn parse(patch: &str) -> Vec<DiffRow> { parse_with_remainder(patch).0 }
```

Painter half (`diff.rs:298-342`) — the pattern `markdown::show` must follow: **one `Label` per block, one `LayoutJob`, selection on**:

```rust
pub fn show_parsed(ui: &mut Ui, rows: &[DiffRow], remainder: Option<usize>, colors: &Colors) {
    let font = mono_font(ui);
    let mut job = LayoutJob::default();
    job.wrap.max_width = (ui.available_width() - space::P8 * 2.0).max(120.0);
    for row in rows {
        let (color, background, italics) = row_style(row, colors);
        job.append(&prefix, 0.0, format_text(font.clone(), colors.text_muted, background, false));
        job.append(&format!("{}\n", row.text), 0.0, format_text(font.clone(), color, background, italics));
    }
    egui::Frame::new()
        .fill(colors.bg_raised)
        .stroke(Stroke::new(1.0, colors.border))
        .corner_radius(3)
        .inner_margin(theme::margin(space::P8))
        .show(ui, |ui| { ui.add(Label::new(job).selectable(true)); });
}
```

Note `diff.rs:430-449` (`mono_font`, `format_text`): the font comes from `ui.style().text_styles.get(&TextStyle::Monospace)` and the line height is explicit. `ui-editor`'s `text_format` (`ui_editor.rs:1964-1971`) is the same idea for code.

**Style resolution:** `ui/mod.rs:1-9` states the rule this module must obey — "Pure logic (label and colour selection, truncation, counting) lives in `#[must_use]` helpers next to each component so it can be unit tested without a render pass." So `parse` is a free `pub fn` and only `show` takes a `Ui`.

**Fence colour — the two existing halves (priority 4):**

```rust
// ui_editor.rs:1907-1948 — spans → LayoutJob, the exact lowering markdown needs
fn append_highlighted(job: &mut egui::text::LayoutJob, line: &str,
    highlights: Option<&LineHighlights>, colors: &Colors,
    font_id: &egui::FontId, line_height: f32) {
    let syntax = theme::syntax_for(colors);
    …
        append_range(job, line, start..end,
            highlight_color(span.kind, &syntax, colors), font_id, line_height);
    …
}
```

```rust
// ui_editor.rs:1983-1994 — THE HighlightKind → Color32 table (lift this, do not clone it)
fn highlight_color(kind: HighlightKind, syntax: &Syntax, colors: &Colors) -> Color32 {
    match kind {
        HighlightKind::Keyword => syntax.keyword,
        HighlightKind::String => syntax.string,
        HighlightKind::Number => syntax.number,
        HighlightKind::Comment => syntax.comment,
        HighlightKind::Type | HighlightKind::Property => syntax.type_name,
        HighlightKind::Function => syntax.function,
        HighlightKind::Operator | HighlightKind::Punctuation => colors.text_muted,
        HighlightKind::Variable => colors.text,
    }
}
```

```rust
// theme.rs:457-465 — the palette the table reads
#[must_use]
pub fn syntax_for(colors: &Colors) -> Syntax {
    if is_dark(colors) { dark_syntax() } else { light_syntax() }
}
```

```rust
// crates/editor/src/language.rs:110-116 — the scanner (wasm-clean, never panics)
pub fn highlight_line(
    language: Language,
    line: &str,
    in_block_comment: bool,
) -> (Vec<HighlightSpan>, bool)
```

`Language::from_path(&Path)` exists (`language.rs:36-51`) but there is **no** info-string constructor — the ~6-line `rust|ts|py|go|c` map is client-side (RESEARCH.md Fact 2).

**Constraint on the new file:** `ui/mod.rs` discipline scans apply to everything under `ui/` — no `.strong()` (`ui/mod.rs:132-155`), no raw `Color32::from_rgb(` outside `theme/` (`ui/mod.rs:158-…`). Markdown must take every colour from `Colors`/`Syntax` and every weight from `theme::type_scale(ui.ctx()).text(Weight::…, Role::…)` (`theme.rs:783-790`).

Declare the module in `ui/mod.rs:17-35`'s alphabetical `pub mod` list (between `jj_log_item` and `message`), **not** inside `#[cfg(test)]`.

---

### 3. `bins/client/src/reducer.rs` — three additions

**Analog:** itself. Quote the arms to edit, not the whole file.

State field + checkpoint arm (`reducer.rs:95-96`, `:188-198`):

```rust
/// Last checkpoint reported by the executor.
pub last_checkpoint: Option<SyncCheckpointResponse>,
…
EventPayload::SyncCheckpoint { change, conflicts, pushed } => {
    self.last_checkpoint = Some(SyncCheckpointResponse { change, conflicts, pushed });
}
```

→ `checkpoints: u32` increments in that arm (RESEARCH.md Fact 3).

Compaction marker (`reducer.rs:63-70`, `:163-171`) — gains `before: Option<MessageId>`, stamped in the `MessageCreated` arm (`:117-120`) *before* `upsert`:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactionMarker {
    pub summary: String,
    pub removed_messages: u32,
}
```

The inverted flag to replace (`reducer.rs:234-247`):

```rust
/// Returns the newest streaming text for a live "typing" indicator.
#[must_use]
pub fn is_streaming(&self) -> bool {
    let Some(last) = self.messages.last() else { return false; };
    last.role == MessageRole::Assistant
        && last.parts.iter().all(|part| match part {
            Part::Text { text, .. } => text.is_empty(),
            Part::Reasoning { .. } => true,
            _ => false,
        })
        && self.status() == SessionStatus::Active
}
```

Test shape: `reducer.rs:420-453` builders + `:588-614` (`checkpoint_updates_are_applied`) is the template for `checkpoints` and the compaction anchor; add the `checkpoint.pushed`/`conflicts` assertions style.

---

### 4. `bins/client/src/ui_session.rs` — the transcript painter (priority 2 & 3)

**Current header** (`ui_session.rs:128-142`) — the invented `· streaming` suffix comes from here:

```rust
ui.label(
    RichText::new(format!(
        "{} · {} · {} events{}", agent, model, self.session.event_count,
        if self.session.is_streaming() { " · streaming" } else { "" }
    ))
    .small().color(colors.text_muted),
);
```

**Current scroll surface** (`ui_session.rs:216-224`) — note the constant `"chat-scroll"` salt, which must become `(("transcript", session_id))`:

```rust
ScrollArea::vertical()
    .id_salt("chat-scroll")
    .stick_to_bottom(true)
    .auto_shrink([false, false])
    .show(ui, |ui| {
        self.chat_ui(ui, &colors);
        // Keep the last message clear of the composer edge.
        ui.add_space(space::P12);
    });
```

**The double walk to delete** (`ui_session.rs:489-537`) — `results`/`call_ids` set membership is what `chat_stream` owns:

```rust
let mut results: HashMap<String, ToolResultView<'_>> = HashMap::new();
let mut call_ids: HashSet<String> = HashSet::new();
for message in &self.session.messages { for part in &message.parts { match part {
    Part::ToolCall { call_id, .. } => { call_ids.insert(call_id.clone()); }
    Part::ToolResult { call_id, tool, output, is_error, .. } => {
        results.insert(call_id.clone(), ToolResultView { tool, output, is_error: *is_error });
    }
    _ => {}
} } }
…
if message.role == MessageRole::Tool {
    let unmatched: Vec<&Part> = message.parts.iter()
        .filter(|part| match part {
            Part::ToolResult { call_id, .. } => !call_ids.contains(call_id),
            _ => true,
        }).collect();
    if unmatched.is_empty() { continue; }
    …
}
```

plus the private struct at `:847-851`:

```rust
struct ToolResultView<'a> { tool: &'a str, output: &'a str, is_error: bool }
```

**The item → component arms the model replaces** (`part_ui`, `ui_session.rs:610-701`) — quote these verbatim into the plan's "delete" list:

```rust
match part {
    Part::Text { text, .. } => {
        if text.is_empty() { return; }              // ← keep this rule, in chat_stream
        ui.add(Label::new(RichText::new(text).monospace().color(colors.text))
            .selectable(true).wrap());              // ← becomes ui::markdown::show
    }
    Part::Reasoning { id, text } => {
        if !self.persisted.show_reasoning { hint(ui, &format!("reasoning hidden · {} chars", …)); return; }
        if text.trim().is_empty() { return; }
        CollapsingHeader::new(…)
            .id_salt(("reasoning", id.to_string()))     // ← good key; the painter keeps it via push_id
            .default_open(false)
            .show(ui, |ui| { ui.add(Label::new(…truncate_text(text, 12_000)…)); });
    }
    Part::ToolCall { call_id, tool, input, .. } => self.tool_call_ui(ui, tool, call_id, input, results, colors),
    Part::ToolResult { call_id, tool, output, is_error, .. } =>
        self.tool_result_ui(ui, call_id, tool, output, *is_error, colors),
    Part::FileDiff { id, path, patch, additions, deletions } => {
        CollapsingHeader::new(RichText::new(format!("DIFF · {path}  +{additions} −{deletions}"))…)
            .id_salt(("file-diff", id.to_string()))
            .default_open(true)
            .show(ui, |ui| crate::ui::diff::show_patch(ui, patch, self.persisted.compact_diffs, colors));
    }
}
```

Also delete `compaction_ui` (`:227-264`, Pitfall 9) and `tool_result_ui`/`tool_result_body` (`:777-844`) once `ToolRun` owns the result; keep `permissions_ui` (`:266-322`) and the todo chrome until the context-panel Todo tab lands.

**Component call shapes the painter emits** (all unchanged, all in `ui/`):

| Item | Call |
|---|---|
| `ToolRun` running, read/grep/glob | `ToolLine::new(verb, target).detail(..).failed(bool).show(ui, colors)` — `tool_line.rs:25-70`; `grep_detail`/`glob_detail` at `:75-92` |
| `ToolRun` done, `bash` | `ShellBlock::new(command, output).meta(sandbox_meta(..)).ok(bool).show(ui, colors)` — `shell_block.rs:24-94` |
| `ToolRun` done, edit/write/patch | `ToolCard::new(tag, path).counts(a, r).body(ToolCardBody::Diff { patch, compact }).footer(..).show(ui, colors)` — `tool_card.rs:43-125` |
| `Thinking` | `ThinkingBlock::new(text).seconds(s).default_open(open).show(ui, colors)` — `thinking_block.rs:22-66` (its `.id_salt("thinking")` at `:54` is why every item needs `ui.push_id(item.key())`) |
| `Prose { role: User }` | `ui::message::user_block(ui, colors, |ui| …)` + `UserMessageHeader::new(name, time).origin(..).presence_slot(..).show(ui, colors)` — `message.rs:22-63`, `:100-116` |
| `Prose { role: Agent }` | `AgentMessageHeader::new(mode, model, time).show(ui, colors)` then markdown — `message.rs:76-96` |

Header de-duplication rule (RESEARCH.md Pattern 1): draw the header when `item.message != previous.item.message`.

---

### 5. `bins/client/src/ui/{tool_line,tool_card,shell_block,thinking_block,message}.rs`

**No source change.** They are consumed exactly as quoted above. The only one with a latent defect is `thinking_block.rs:48-56` (constant `.id_salt("thinking")`), and the fix is the caller's `ui.push_id(item.key())`, per RESEARCH.md Pitfall 2 — do not edit the component.

---

### 6. `bins/client/src/ui/text.rs` — `short_change(id, width)`

**Analog:** `ui_context.rs:983-990` (the private copy to lift) and `ui/text.rs:51-60` (the `#[must_use]` + test travel-with-it convention):

```rust
// ui_context.rs:983-990
fn short_change(change_id: &str) -> String {
    let short: String = change_id.chars().take(10).collect();
    if change_id.chars().count() > 10 { format!("{short}…") } else { short }
}
```

```rust
// ui/text.rs:51-60 — the shape the lifted version takes
/// Shortens text to at most `max` characters, ending in an ellipsis.
#[must_use]
pub fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max || max == 0 { return text.to_owned(); }
    let mut shortened: String = text.chars().take(max.saturating_sub(1)).collect();
    shortened.push('…');
    shortened
}
```

Test: `ui/text.rs:112-116` (`shortening_counts_characters`) is the exact template — assert the char boundary, not the byte one.

---

### 7. `bins/client/src/state.rs` + `bins/client/src/ui_context.rs` — `ContextTab::Todo`

**Analog:** `state.rs:162-187` (the enum + `label()`) and `ui_context.rs:25-117` (the tab strip, the switch, the panel dispatch — three places a new tab must be added):

```rust
// state.rs:162-187
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContextTab {
    #[default] Files,
    Editor,
    Diff,
    Sync,
}
impl ContextTab {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self { Self::Files => "FILES", Self::Editor => "EDITOR", Self::Diff => "DIFF", Self::Sync => "JJ" }
    }
}
```

```rust
// ui_context.rs:25-55 — the strip (D-29: also the Compact mount), hard-codes the four tabs
for tab in [ContextTab::Files, ContextTab::Editor, ContextTab::Diff, ContextTab::Sync] { … }
// :63-82 — select_context_tab's per-tab load match
// :111-116 — the panel dispatch
match self.right_tab {
    ContextTab::Files => self.files_panel(ui),
    ContextTab::Editor => self.editor_panel(ui),
    ContextTab::Diff => self.diff_panel(ui),
    ContextTab::Sync => self.sync_panel(ui),
}
```

All three matches are exhaustive over `ContextTab`, so `cargo` will point at every site — but the *strip array* at `:29-34` is not exhaustive and will silently omit the new tab. Name it in the task.

**The list to render** — `ui/todo_list.rs:22-74`, and note the two different `TodoItem` types (`reducer::TodoItem { id, content, status, priority }` vs `ui::todo_list::TodoItem { text, state: TodoState }`). The mapping is a `#[must_use]` free fn, tested like `todo_list.rs:86-103`:

```rust
pub struct TodoItem { pub text: String, pub state: TodoState }   // ui/todo_list.rs:23-29
pub enum TodoState { Pending, InProgress, Done }                 // :12-20
pub fn show(self, ui: &mut Ui, colors: &Colors)                  // :56-73
```

Status strings are `"pending" | "in_progress" | "completed" | "cancelled"` (`reducer.rs:25`, `:31-48`); `ui::todo_list::TodoState` has no `Cancelled`, so the mapping must decide (a cancelled item is `Done` + the reducer's `is_closed`), and record it.

---

### 8. `bins/client/src/ui/composer.rs` — the two copy fixes and the test that guards them (priority 5)

**The copy** (`composer.rs:129-133` and `:162-170`):

```rust
if self.prompt_style {
    for hint in ["tab switch agent", "ctrl+p commands", "esc interrupt"] {   // ← drop "esc interrupt"
        primitives::keycap(ui, hint, colors);
    }
}
…
pub const fn placeholder(prompt_style: bool) -> &'static str {
    if prompt_style {
        "Ask, or type / for commands, @ for files, ! for shell"              // ← drop ", ! for shell"
    } else {
        "Ask, or type / for commands and @ for files"
    }
}
```

**The test that must be rewritten in the same task** (`composer.rs:172-181`) — it asserts the removed string, so it goes red the moment the copy is fixed:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_agent_chat_prompt_mentions_the_shell_escape() {
        assert!(placeholder(true).contains("! for shell"));
        assert!(!placeholder(false).contains("! for shell"));
    }
}
```

Rewrite as an absence assertion (`!placeholder(true).contains("! for shell")`, `!placeholder(true).contains("esc")`), rename it, and add the `docs/decisions.md` entry noting `docs/ui-design.md:135` still documents both hints (roadmap note overrides it).

---

### 9. `bins/client/src/ui/fixtures.rs` — new fixtures

**Analog:** the module's own `Fixture { name, seed }` shape and its "one authed shell, shared session id/title" rule (`fixtures.rs:1-12`, `:36-50`):

```rust
pub struct Fixture { pub name: &'static str, seed: fn(&mut ClientApp) }
impl Fixture {
    pub fn app(&self) -> ClientApp {
        let mut app = ClientApp::from_persisted(Persisted::default());
        (self.seed)(&mut app);
        app
    }
}
pub fn mid_stream() -> Fixture { Fixture { name: "mid_stream", seed: seed_mid_stream } }
```

Seeding style to copy for `compacted()` / `orphan_result()` — `fixtures.rs:148-210`: `let part = |n: u128| PartId::from_uuid(uuid::Uuid::from_u128(n));`, `let at = |s: i64| base + Duration::seconds(s);`, then plain `Message { … parts: vec![Part::…] }`. `SAMPLE_PATCH_TEXT` (`:22-28`) is the diff fixture.

Keep the guard tests (`:227-268`) extended: any new fixture joins `every_fixture_is_authed` and, if it has messages, `the_running_fixtures_have_a_session`.

---

### 10. `bins/client/src/ui/screen_tests.rs` — new signatures / cases

**Analog:** the `Case` struct + `assert_drew` call (`screen_tests.rs:30-64`, `:140-176`, `:257-283`):

```rust
struct Case { screen: Screen, fixture: fn() -> Fixture, signatures: &'static [&'static str] }

Harness::render(&fixture, case.screen, size, theme).assert_drew(&case_name, min, case.signatures);
```

**Matching contract** — `test_harness.rs:251-281`: signatures match by **substring** of a captured galley text, and a case must declare ≥1 signature. Consequence for this phase (Pitfall 3): a `turn N · jj xxxx` assertion is meaningful, but a markdown assertion on the job's whole text is vacuous — the rendered-vs-raw assertions need the `LayoutJob` section colours or a parse unit test.

The **absence** assertion SESSION-06 needs has no helper; write it directly, as `screen_tests.rs:294-316` does with `capture.texts`:

```rust
assert!(!capture.texts.iter().any(|t| t.contains("turn ")),
    "a checkpoint-less session must paint no turn label: {:?}", capture.texts);
```

Floor note: `mid_stream Session 1440×900` is 53 texts today (`screen_tests.rs:80`); the recorded table is a record, not an assertion — the `floor + 2` rule is (`:66-124`). Keep `mid_stream` inside one viewport (Pitfall 4).

---

### 11. `bins/client/src/ui/test_harness.rs` — the frame API for scroll

**What exists** (`test_harness.rs:61-182`):

| API | Signature | Use |
|---|---|---|
| `Harness::new` | `(size: Vec2, theme: ThemeChoice) -> Harness` | fonts, accesskit, id-clash off, theme applied |
| `settle` | `(&mut self, draw: impl FnMut(&mut Ui)) -> Capture` | three passes, last captured |
| `press` | `(&mut self, key: Key, draw) -> Capture` | one synthetic `Event::Key` on pass 0 |
| `click` | `(&mut self, pos: Pos2, draw) -> Capture` | move+press, release, two settles |
| `render` | `(fixture, screen, size, theme) -> Capture` | `fixture.app()` → `router.go` → `frame_ui` |
| `render_with` | `(size, theme, draw) -> Capture` | the must-fail seam |
| `Capture.texts` / `assert_drew` | see above | text-only assertions |

**The gap:** `Harness::input` (`:217-223`) builds `RawInput` with only `screen_rect`; there is **no wheel/trackpad helper**. A SESSION-07 test that un-sticks the scroll needs a `press`-shaped helper injecting `egui::Event::MouseWheel { unit, delta, modifiers }`, added beside `press` (same "event on pass 0, settle after" pattern). RESEARCH.md's Wave 0 already allows this ("only if a scroll test needs synthetic wheel input").

`Capture` carries `shapes`, `text_shapes`, `widgets`, `texts`, `tree` (`:29-41`) — nothing about scroll offsets, so the `at_bottom` assertion must come from the app's own view state after a `settle`, not from `Capture`.

---

### 12. `docs/decisions.md` — append-only entry

**Analog:** the file's own newest entry, `2026-11-17 — One component vocabulary` (tail of `docs/decisions.md`). Format: `## YYYY-MM-DD — Title`, a paragraph naming the decision ids, then a bullet list where each bullet is **bold claim.** *reason*. Newest entries are appended at the bottom (`docs/decisions.md:5-6`).

Entries this phase owes (from RESEARCH.md): the streamed-part-kind flip at commit (Fact 1b), the one-time part reorder or the merge-by-id rule (Fact 1b), hand-rolled markdown + the ATX-heading superset (Fact 2, A6), `todowrite`/`todoread` producing no transcript row (A4), no `ModeToggle` (A7), the composer copy deviation from `docs/ui-design.md:135` (Pitfall 8), and the `Cancelled` → `TodoState` mapping.

---

## Shared Patterns

### SPDX and module docs
Every source file starts with `// SPDX-License-Identifier: AGPL-3.0-or-later` followed by a `//!` module doc that names the decision ids it implements. Sources: `reducer.rs:1-7`, `ui/diff.rs:1-12`, `ui/text.rs:1-10`, `ui/todo_list.rs:1-5`. `docs/decisions.md` uses the HTML-comment SPDX form (`:1`).

### Pure helpers are `#[must_use]` and tested without a frame
`ui/mod.rs:7-9` states the contract; `ui/text.rs:17-106`, `ui/tool_line.rs:73-92`, `ui/shell_block.rs:97-102`, `ui/todo_list.rs:76-84` are the instances. Every one has a `#[cfg(test)] mod tests { use super::*; #[test] fn … }` directly below it. `chat_stream` and `markdown::parse` follow this, not the harness.

### Tokens, never literals (in `ui/`)
- Colours: only `Colors` / `Syntax` (`theme.rs:358-377`, `:457-465`). Raw `Color32` constructors are scan-forbidden under `ui/` (`ui/mod.rs` discipline).
- Emphasis: `theme::type_scale(ui.ctx()).text(Weight::Medium, Role::Code)`; `.strong()` is scan-forbidden under `ui/` (`ui/mod.rs:132-155`). `RichText::small()`/`.color(..)` remain fine (`tool_line.rs:54-67`).
- Spacing: `space::P2|P4|P8|P12|P24` from `theme::space`; semantic names are scan-forbidden (`ui/mod.rs:112-127`).

### egui state keys
Route root salts once (`ui_main.rs:621-632`); a scroll area names its own salt (`ui_session.rs:217`); per-item state is wrapped in `ui.push_id(item.key())` (RESEARCH.md Fact 4 / Pitfall 2). Never key egui state by position or by a constant.

### Component convention
`Struct<'a> { borrowed fields }` + `const fn new(..)` + `const fn` chained setters + `fn show(self, ui: &mut Ui, colors: &Colors)` (`tool_line.rs:13-71`, `shell_block.rs:12-95`, `tool_card.rs:30-126`, `thinking_block.rs:12-67`, `todo_list.rs:43-74`). New components, if any, copy this; this phase mostly *calls* it.

### Command gate (AGENTS.md)
`mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings`, `mbx test -p smutje-client` per plan, `mbx test --workspace` + wasm32 builds + `mbx deny check` at the phase gate. Never plain `cargo`.

---

## No Analog Found

| File | Role | Data Flow | Reason |
|------|------|-----------|--------|
| `chat_stream.rs` (the *derived-stream* half) | model | transform | No module in the client derives a display model from `SessionState`; `reducer.rs` is the nearest pure-module precedent, `ui/diff.rs` the nearest typed-model precedent, and RESEARCH.md Pattern 1–2 supply the item shape and ordering rules. |
| `ui/markdown.rs` (the *markdown* half) | painter | transform | No markdown renderer exists anywhere in the workspace (`grep` returns only `crates/config/src/markdown.rs`, which splits frontmatter). The parse/paint *structure* comes from `ui/diff.rs`; the block model comes from RESEARCH.md Fact 2. |
| SESSION-07 wheel injection | test harness | event-driven | `Harness` can inject keys and clicks only; a synthetic wheel event helper does not exist and must be added to `test_harness.rs`. |

## Metadata

**Analog search scope:** `bins/client/src/`, `bins/client/src/ui/`, `crates/editor/src/`, `crates/protocol/src/`, `docs/`
**Files scanned:** 24 (all git-tracked; mirror/gitignored paths avoided)
**Pattern extraction date:** 2026-11-17
