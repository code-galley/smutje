# Phase 4: Session interaction and shell - Research

**Researched:** 2026-11-18
**Domain:** egui/eframe 0.37 client — composer key handling and mentions, inline permission answers, resizable/collapsible panels, focus routing, phone hit targets
**Confidence:** HIGH (every load-bearing mechanism below was read in the vendored `egui-0.37.0`/`eframe-0.37.0` source **and** four of them were confirmed by running a probe test in this workspace; two remaining facts are MEDIUM and named in the Assumptions Log)

> **There is no `04-CONTEXT.md`.** Unlike Phases 1–3 this phase was never discussed, so the planner has
> no user-locked decisions to honour beyond the roadmap notes and the decisions inherited from Phases 2
> and 3. Every discretionary choice below is therefore marked either **recommended** (with the evidence)
> or **needs a decision entry** (Assumptions Log → `checkpoint:human-verify`). `AGENTS.md` requires each
> of those to land in `docs/decisions.md` in the same phase that ships it.

## Constraints inherited (no CONTEXT.md — these bind instead)

### From `.planning/ROADMAP.md:149-162` (Phase 4 details and notes, verbatim)

- **Goal**: "The session screen becomes usable rather than readable — a user can answer a permission, send and queue a message, and arrange the panels they need."
- **Depends on**: Phase 3.
- **Requirements**: SESSION-04, SESSION-05, SESSION-08, SESSION-09.
- **Notes**: "Correct the terminal height to the design's 168 (session) / 230 (editor) from today's 280 and record it. Ids must be salted by screen from this phase on — two mounted chat screens must not share a scroll offset or a composer focus. `FocusRequest { target, token }` replaces the single `focus_composer` bool; the global Cmd/Ctrl+Enter path becomes composer-scoped."

### From Phase 3's decisions (`03-CONTEXT.md`, all still binding here)

- **D-41**: history is items, **open state is chrome** — the permission prompt is pinned above the composer, the todo list lives in the context panel. Phase 4 must not move the prompt into the stream.
- **D-42**: markdown is hand-rolled; **no new dependency** this milestone unless one is proven necessary.
- **D-43**: the user's own message is `StreamItem::Prose { role: User }`.
- **D-38/D-39/D-40**: one `chat_stream::items` walk, keyed by part id.

### From Phase 2's decisions

- **D-24**: a destination replaces the screen and the session keeps consuming; **scroll position, composer draft, panel sizes and an in-flight turn survive the swap**. That is the sentence this phase has to make true for drafts and panels.
- **D-29/D-31**: Drop order per class — Compact collapses the context panel to its strip (overlay between 720–900), Phone drops the sidebar and turns the bottom panel into a sheet *via the mobile tab bar*. The terminal panel keeps its size at Compact.
- **D-30**: **the layout class decides which panels are mounted, not how tight they are.** Phone *hit targets* are a §2.3 rule, not a density input; do not turn them into a new geometry knob.
- **D-35/D-36/D-37**: the harness is the acceptance surface; fixtures name the states; roles and labels are asserted from the AccessKit tree.
- **D-28**: `LayoutClass::from_width` is the only breakpoint (`router.rs:45-87`).

### From `AGENTS.md`

- Every Cargo command through `mbx`; never plain `cargo`. SPDX header on every new file. Record non-obvious decisions in `docs/decisions.md`. No protocol or server work this milestone. Postgres default; wasm32 for protocol and client.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| SESSION-04 | Answer a permission prompt inline; the answered state survives history reload | F4 — the protocol already carries `decision` + `decided_by`; the server writes `None` so "who" is an honest absence; the event log makes reload safe; `ui/permission_prompt.rs:153-159` currently *lies* when the decision is known but the decider is not |
| SESSION-05 | `@` file mentions, `/` client-local commands, queue while the agent runs with its author shown, one draft per session | F1 (the key mechanism), F2 (`egui::CompletionPopup` — built in to 0.37), F5 (there is **no** server-side queue; the client must hold and flush it), F6 (mention candidates and `/` vocabulary) |
| SESSION-08 | Context panel (Files/Diff/jj/Todo) and bottom panel (Terminal/Problems) resizable, collapsible, persisted per device class | F3 — `PanelState` is already persisted to disk by eframe **if the panel id is salted by device class**; the collapse booleans are ours and are not persisted at all; the terminal default is 280 today (`ui_main.rs:110`) |
| SESSION-09 | The session screen has a frame test over empty, mid-stream and permission-pending states in both themes and at phone width | Validation Architecture — the matrix exists (`ui/screen_tests.rs:38-160`) but only `mid_stream` runs at 390×844, and the harness has no modifier keys, no text input and no drag; three new helpers are Wave 0 |
</phase_requirements>

## Summary

Phase 4 is the first phase in this milestone whose work is mostly **not rendering**. Four mechanics decide it, and all four were settled against source or by execution rather than assumed:

1. **Enter vs Shift+Enter is a `matches_logically` problem, and today's composer is broken.** `InputState::consume_key(Modifiers::NONE, Key::Enter)` uses `Modifiers::matches_logically`, which **ignores extra Shift and Alt**. A probe run in this workspace showed `consume_key(NONE, Enter)` returns `true` for a Shift-held Enter, and a headless `TextEdit` run showed that consuming it first stops the newline: `"abc"` instead of `"abc\n"`. So `ui_session.rs:416-427` sends on **both** Enter and Shift+Enter, and its `ends_with('\n')` pop is dead code for the key path. The fix is to consume only a genuinely unmodified Enter (`modifiers.is_none()`), before the widget, and let the `TextEdit`'s default `return_key` (which is `NONE+Enter` matched logically, i.e. it already treats Shift+Enter as a newline) do the rest.
2. **egui 0.37 ships the `@` popup.** `egui::CompletionPopup` (re-exported at the crate root) wraps a `TextEdit`, detects the word under the caret, consumes ArrowUp/Down, the accept keys and Escape **only while open and only with `modifiers.is_none()`**, replaces the word on accept, and closes on Escape. A probe confirmed: Enter on `"@pu"` → `"@push.rs"` and `accepted` reported; Shift+Enter → `"@pu\n"` with no accept; ArrowDown+Enter → the second suggestion. One widget serves both `@` and `/` — the `suggest` closure decides. Nothing needs hand-rolling, and no dependency is added.
3. **Panel size persistence already exists and is keyed wrongly.** `PanelState` is stored with `insert_persisted` (`panel.rs:43-65`) and eframe — with the `persistence` feature the client already enables (`bins/client/Cargo.toml:24`) — writes the whole egui `Memory` to disk every 30 s and reloads it at startup (`epi.rs:237-239`, `epi_integration.rs:490-493`, `winit_integration.rs:69`). A resized panel therefore survives a restart **today**, keyed by `scope_id.with_salt(id_salt)` (`panel.rs:974-976`). What it is *not* is per device class: `Panel::bottom("smutje-terminal-panel")` is one id across Desktop and Compact. The requirement is met by salting the salt, not by inventing storage — though the collapse booleans are ours and must be persisted explicitly.
4. **There is no queue on the server, and a mid-turn message is never answered.** `POST /messages` stores and publishes immediately, then calls `maybe_start`, which **returns without a turn** when one is already running and logs "message left for the next turn" (`turn.rs:37-46`). Nothing re-checks when the turn ends: `run_turn` holds a local `messages` snapshot (`run.rs:148-155`) and ends. So "queues a message while the agent runs" must be a **client-side** queue, flushed after the turn, with the author shown from what the client actually knows (`Author.display_name`; the server currently fills it from a single dev user, `routes/messages.rs:57-62`).

**Primary recommendation:** build the composer's behaviour into `ui/composer.rs` once (key decision as a pure function, `egui::CompletionPopup` for `@` and `/`, a `QueuedMessage` line), then wire `ui_session.rs` to it; add `FocusRequest { target, token }` and a per-session `SessionComposer { draft, queue }` in one state change; retain resolved permissions in `SessionState` and drive the prompt through `ui/permission_prompt.rs` (fixing its "waiting" lie); salt every panel and text-edit id by screen **and** session; and land `LayoutClass`-salted panel ids plus `Persisted.panels` for the collapse booleans. Then the frame tests: a 6-state × 2-theme × 2-size session table, a phone hit-target walk over the AccessKit tree, and a two-mounted-screens test for focus and scroll.

## Critical Facts (answer these before planning)

### Fact 1 — Enter vs Shift+Enter in egui 0.37 (SESSION-05's first clause)

**Answer: `TextEdit::return_key` alone cannot express "Enter sends, Shift+Enter newlines", because every modifier match in egui is *logical*, not exact. The mechanism that works is: consume a strictly unmodified Enter before the widget, and let the widget's default `return_key` handle Shift+Enter — except while the mention popup is open, where `CompletionPopup` consumes the Enter itself.**

The three source facts, then the executed proof.

**(a) `matches_logically` ignores extra Shift and Alt.** `egui-0.37.0/src/data/input/modifiers.rs:211-220`:

```rust
// egui-0.37.0/src/data/input/modifiers.rs:211-220
pub fn matches_logically(&self, pattern: Self) -> bool {
    if pattern.alt && !self.alt { return false; }
    if pattern.shift && !self.shift { return false; }
    self.cmd_ctrl_matches(pattern)
}
```

A pattern that does *not* ask for shift therefore matches an event that has shift. `consume_key` is built on it (`input_state/mod.rs:711-745`, doc: *"This uses `Modifiers::matches_logically` to match modifiers, meaning extra Shift and Alt modifiers are ignored"*), and so is `TextEdit`'s newline handling.

**(b) A multiline `TextEdit` inserts a newline on Enter *and* Shift+Enter by default.** `builder.rs:129-160` sets `return_key: Some(KeyboardShortcut::new(Modifiers::NONE, Key::Enter))` for `TextEdit::multiline`, and `builder.rs:1321-1333` matches it logically then inserts `"\n"`. `Event::Text` newlines are dropped (`builder.rs:1289-1298`), and paste is a separate arm (`builder.rs:1259-1272`), so neither IME nor paste is disturbed by any of this.

**(c) Events are only "consumed" by `retain`/`consume_key`; `filtered_events` clones.** `input_state/mod.rs:926-932` — so the *only* way to stop the `TextEdit` seeing a key is to remove it from `input.events` before the widget runs (`ui_session.rs` already does this at `:414-420`).

**Executed proof (a throwaway integration test run through `mbx test` in this workspace, then deleted):**

| case | resulting buffer |
|------|------------------|
| no consume, Enter | `"abc\n"` — newline inserted |
| no consume, Shift+Enter | `"abc\n"` — **also** a newline |
| `consume_key(NONE, Enter)` first, Enter | `"abc"` — consumed, no newline |
| `consume_key(NONE, Enter)` first, Shift+Enter | `"abc"` — **consumed too, so no newline** |

and

| probe | result |
|-------|--------|
| `consume_key(NONE, Enter)` with `{}` | `true` |
| `consume_key(NONE, Enter)` with `{shift}` | `true` |
| `consume_key(NONE, Enter)` with `{alt}` | `true` |
| `consume_key(NONE, Enter)` with `{ctrl}` | `false` |
| `consume_key(COMMAND, Enter)` with a real Ctrl event (`ctrl+command`) | `true` |
| exact `modifiers.is_none()` match with `{shift}` | `false` |

**Where `Modifiers::matches_logically` matters, precisely:** (i) `InputState::consume_key`/`consume_shortcut` — the composer's current send check and `app.rs`'s global Cmd/Ctrl+Enter; (ii) `TextEdit::return_key` — which is why Shift+Enter newlines by default; (iii) it does **not** matter in `CompletionPopup`, which hand-rolls an exact match (`completion.rs:407-427`).

**What `ui/composer.rs` does today:** nothing — `ui/composer.rs:106-114` adds a bare `TextEdit::multiline` and never inspects keys, so the *gallery's* composer sends nothing and newlines on both keys. All the key handling lives in `ui_session.rs:388-455`, which is the broken copy.

**The exact mechanism to implement** (three rules, in this order, inside the composer):

```rust
// 1. Ask the popup first: it consumes Arrow/Enter/Tab/Escape only while it is open.
let popup_was_open = self.mention_open;                  // recorded from last frame's CompletionOutput
// 2. Consume a STRICTLY unmodified Enter, only when the popup was closed and no IME is composing.
let send = !popup_was_open && !ime_active && ui.input_mut(|input| {
    let mut hit = false;
    input.events.retain(|event| {
        let match_ = matches!(
            event,
            egui::Event::Key { key: egui::Key::Enter, modifiers, pressed: true, .. }
                if modifiers.is_none()
        );
        hit |= match_;
        !match_
    });
    hit
});
// 3. Let the widget see Shift+Enter: its default return_key inserts "\n", and paste/IME are untouched.
let out = egui::CompletionPopup::new(id).show(ui, TextEdit::multiline(&mut self.text), suggest);
self.mention_open = out.is_open;
```

Two notes the plan must carry:

- **Do not keep the `ends_with('\n')` pop** (`ui_session.rs:419-424`). With an exact match no newline can be inserted by the send path, so the pop only hides a bug; deleting it turns the Shift+Enter case into a real assertion.
- **The IME guard stays** (`ui_session.rs:408-414`): a `ImeEvent::Preedit{text: non-empty}` or `Commit` in the same frame means the Enter belonged to a composition. egui's own completion popup documents the same one-frame lag ("The popup starts intercepting keys the frame after it opens"), so the `popup_was_open` gate is idiomatic, not a hack.

### Fact 2 — A keyboard-navigable popup: what the workspace does and what egui 0.37 offers (SESSION-05's `@` clause)

**Answer: use `egui::CompletionPopup` (already inside the pinned egui). The workspace's existing anchored overlays are `egui::Area` + `anchor()` by hand; `egui::Popup` is the newer, correct primitive and is what `CompletionPopup` is built on.**

**What exists today:**

| Surface | Mechanism | File:line |
|---------|-----------|-----------|
| Command palette | `egui::Area::new(Id::unique("smutje-palette")).anchor(Align2::CENTER_TOP, …).order(Order::Foreground)`, keys consumed at `ctx` level **before** the field is added | `ui_main.rs:1249-1345` (`:1285-1289` the area, `:1254-1260` the three `consume_key` calls) |
| Compact context overlay | `egui::Area` anchored `RIGHT_TOP`, `Order::Foreground` | `ui_main.rs:142-163` |
| Toasts | `egui::Area`, `interactable(false)` | `app.rs:703-731` |
| Editor completion / hover / locations | `egui::Area` + `Id::unique`, `Order` | `ui_editor.rs:1598`, `:1699` |
| Modals | `egui::Window` (`Dialog::*`), plus `egui::Modal` is available (used nowhere yet) | `ui_main.rs:1088`, `:1167`; `ui_executor.rs:88` |

**What 0.37 offers, with signatures:**

| API | Signature / note | Source |
|-----|------------------|--------|
| `egui::CompletionPopup` | `new(id: Id)`, `.word_boundary(impl Fn(char)->bool)`, `.align(RectAlign)`, `.max_height(f32)`, `.accept_keys(impl Into<Vec<Key>>)`, `.show(ui, TextEdit, suggest: impl FnOnce(&CompletionQuery)->Vec<Suggestion>) -> CompletionOutput` | `widgets/text_edit/completion.rs:169-404`; re-exported `lib.rs:533-537` |
| `egui::Suggestion` | `new(insert)`, `.content(impl IntoAtoms)`, `.description(impl Into<WidgetText>)` | `completion.rs:15-49` |
| `egui::CompletionQuery` | `{ text: &str, word: &str, word_range: Range<CharIndex> }`, `is_at_start()` | `completion.rs:52-69` |
| `egui::CompletionOutput` | `{ text_edit: TextEditOutput, accepted: Option<Suggestion>, is_open: bool }` | `completion.rs:71-81` |
| `Popup` | `Popup::new(id, ctx, anchor, layer_id)`, `.open(bool)`, `.open_bool(&mut bool)`, `.open_memory(SetOpenCommand)`, `.close_behavior(PopupCloseBehavior)`, `.align(RectAlign)`, `.align_alternatives(&[RectAlign])`, `.width(f32)`, `.show(closure)` | `containers/popup.rs:165-560` |
| `PopupAnchor` | `ParentRect(Rect)`, `Pointer`, `PointerFixed`, `Position(Pos2)`; `From<&Response>`, `From<Rect>`, `From<Pos2>` | `popup.rs:24-64` |
| Popup dismissal | closes on `Escape` via `ctx.input(|i| i.key_pressed(Key::Escape))` — **not consumed**, so the app's own Escape owner still sees it | `popup.rs:693` |
| `Area` | the legacy route; `anchor`, `order`, `interactable`, `Id::unique` | `containers/area.rs` |

**Why `CompletionPopup` is the right answer and not a convenience:**

- It consumes ArrowUp/ArrowDown/accept-keys/Escape **before** the `TextEdit` runs (`completion.rs:256-270`) and **only when `state.open`** — exactly the "does not reach the `TextEdit`" requirement, with the correct narrowness.
- Its consumption is exact (`modifiers.is_none()`, `completion.rs:411-427`), so **Shift+Enter still reaches the field** — which is the behaviour Fact 1 needs and the reason not to hand-roll this.
- It anchors to the `TextEdit`'s response with `RectAlign::TOP_START` (popup's bottom-left at the field's top-left, i.e. **above** the field — correct for a composer at the bottom of the screen) and falls back to the flipped alignment when there is no room (`completion.rs:338-344`; `RectAlign::TOP_START` = `{parent: LEFT_TOP, child: LEFT_BOTTOM}`, `emath/src/rect_align.rs:46-49`).
- It keeps focus in the field while the popup is open, and disables focus-surrender while the pointer is over the popup (`completion.rs:282-300`).
- Accepting replaces `word_range` in the buffer and restores the caret (`completion.rs:378-394`).

**The one shape decision:** one `CompletionPopup` per composer, `suggest` dispatching on the word:

```rust
let id = crate::ui::composer::composer_id(session_id);   // Id::unique(("composer", session_id))
CompletionPopup::new(id).show(ui, TextEdit::multiline(text), |query| {
    if let Some(rest) = query.word.strip_prefix('@') {
        mention_suggestions(rest, &candidates)          // rank_files, see F6
    } else if let Some(rest) = query.word.strip_prefix('/') {
        if query.is_at_start() { slash_suggestions(rest) } else { Vec::new() }
    } else {
        Vec::new()
    }
});
```

`query.word` includes the `@`/`/` (verified: the probe printed `word="@pu"`), so the inserted text must include the sigil too (`Suggestion::new("@crates/sync/src/push.rs")`), or the accept will replace the word with a bare path and lose the marker.

**Executed proof** (throwaway probe, three passes, real `Context`): `"@pu"` + Enter → buffer `"@push.rs"`, `accepted = Some("@push.rs")`; `"@pu"` + Shift+Enter → buffer `"@pu\n"`, `accepted = None`; `"@"` + ArrowDown + Enter → `"@push_test.rs"`. `query.is_at_start()` was `true` for the `@` word at position 0.

**Escape ownership.** `app.rs:466-497` consumes Escape only when `owns_escape()` is true (`palette.open || dialog != Dialog::None`). A `CompletionPopup` closes itself on `key_pressed(Escape)` without consuming, so a mention popup needs **no** change to `owns_escape` — do not add it there, or Escape would stop closing the palette first.

### Fact 3 — Panel persistence per device class (SESSION-08)

**Answer: the resized size is already persisted to disk, per panel id, by eframe — as long as the id is salted by device class. The *collapse* booleans are the app's own state and are persisted nowhere today. Recommended shape: salt the panel ids with `LayoutClass`, and put the booleans (and, if you want a single source of truth, the sizes) in `Persisted`.**

**How a panel size survives (read end to end):**

| Step | Where | What happens |
|------|-------|--------------|
| Store | `panel.rs:43-65` | `PanelState { outer_rect }.store(ui, id)` → `ctx.data_mut(|d| d.insert_persisted(bar_id, self))` |
| Serialize | `panel.rs:41-42` | `#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]`; egui's `serde` comes in with eframe's `persistence` |
| Persist | `eframe/src/native/epi_integration.rs:490-493` | on every autosave, `epi::set_value(storage, STORAGE_EGUI_MEMORY_KEY, &mem)` |
| Reload | `eframe/src/native/winit_integration.rs:69` | `load_egui_memory(storage).unwrap_or_default()` at startup |
| Read | `panel.rs:1112-1125` | `outer_size()` = `PanelState::load(id)` clamped to `size_range`, **else** `default_outer_size` |

Preconditions, all already true: `eframe = { features = ["persistence", "glow"] }` (`bins/client/Cargo.toml:24`); `App::persist_egui_memory()` defaults to `true` (`eframe/src/epi.rs:262-264`) and is not overridden; autosave every 30 s (`epi.rs:237-239`) and a save on exit.

**What the id is.** `panel.rs:974-976`: `parent_ui.scope_id().with_salt(IdSalt::new(id_salt))`, and `AsIdSalt` is blanket-implemented for every `Hash + Debug` type (`id_salt.rs:7-9`) — so a tuple is a valid salt. `Id::unique` hashes with fixed seeds `(1,2,3,4)` (`id.rs:80-100`), i.e. it is stable across runs, unlike `Id::unique` on a counter.

**What is wrong today, per requirement word:**

| Requirement word | Today | Evidence |
|------------------|-------|----------|
| *resizable* | true for the terminal and the context panel | `ui_main.rs:90-114` (`default_size`, `size_range`, `resizable(true)`) |
| *per device class* | **false** — one id for the terminal at both Desktop and Compact | `ui_main.rs:109` `Panel::bottom("smutje-terminal-panel")` |
| *collapsible* | true (`right_open`, `terminal.open`, context `×`), but `right_open` is hardcoded `true` and `terminal.open` starts `false`, neither persisted | `app.rs:229-231`, `state.rs:865`, `ui_context.rs:112-119` |
| *same size after a restart* | true via egui memory; untestable headlessly | Fact 3 table above |
| *168 (session) / 230 (editor)* | **false** — 280 | `ui_main.rs:110`; design `docs/ui-design.md:104` |

**Recommended persisted shape** (`state.rs:33-112`; `Persisted` is already `#[serde(default)]` with a `Default` impl, so new fields are backward compatible and a frozen-blob test is cheap):

```rust
/// Panel geometry per device class (SESSION-08). Sizes are what the user last
/// dragged to; the open flags are what they last collapsed.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PanelPrefs {
    pub right: f32,
    pub terminal: f32,
    pub right_open: bool,
    pub terminal_open: bool,
}
pub struct PanelLayout { pub desktop: PanelPrefs, pub compact: PanelPrefs, pub phone: PanelPrefs }
```

with the panel ids becoming e.g. `Panel::bottom(("smutje-terminal-panel", class, terminal_role))` where `terminal_role ∈ {Session, Editor}` selects 168 vs 230, and `Panel::right(("smutje-right", class))`.

**The one hazard to decide, because it decides the test.** egui memory wins from frame 2 onward (`outer_size()` reads `PanelState` first), so a `Persisted` size is only a *fallback*. Two coherent options:

- **(A) Recommended — `Persisted` is the truth, memory is a per-run cache.** On the first frame after startup, before showing a panel, drop the stale memory entry (`ctx.data_mut(|d| d.remove::<egui::PanelState>(id))`, computed from the same id helper the panel uses), so `default_size(persisted)` applies; write the observed size back into `Persisted` when it changes (the panel's `InnerResponse.response.rect` is the panel's *outer* rect — `panel.rs:865-870`). Cost: ~10 lines + an id helper. Benefit: one source of truth, a frame test that can assert `Persisted.panels.desktop.terminal == 168` on the first frame and after a drag, and independence from a serialization format that egui warns it may change ("This happens on when we break the format, e.g. when updating egui", `epi.rs:1108-1109`).
- **(B) Minimal — rely on egui memory, salt the ids, persist only the booleans.** Two lines. Correct on a machine that never updates egui; the size resets silently after an egui bump, and the only automated assertion left is "the id salt includes the class".

Either way: **do not** write the size back every frame unconditionally — a clamped panel in a small window would persist the clamp. Gate the write on the observed value differing from the stored one by more than half a point *and* the pointer being over the resize edge (or simply on `class == Desktop`). Note `Panel`'s returned `response` does **not** carry `dragged()`; the resize response is local (`panel.rs:887-902`), so `dragged()` is not available to the caller — that is why the comparison is the practical trigger.

**Collapse already exists; only persistence is missing.** The context panel's `×` sets `right_open = false` (`ui_context.rs:112-119`), the top-bar `RIGHT`/`TERM` toggles are `ui_main.rs:319-349`, and Compact drives `context_overlay_open` instead (D-29/D-31). Those three booleans per class are the whole "collapsible" work.

### Fact 4 — Permission answering and reload (SESSION-04)

**Answer: the wire format already carries everything criterion 1 asks for, but the server currently fills `decided_by` with `None`. "Keeps it answered" is therefore satisfied *structurally* (the event log replays Ask → Resolve in order); "shows who decided" can only be shown when the event names someone, and today it never does. The client must (a) retain the decision, (b) render the decision without a name honestly, and (c) route the prompt through the §3 component, whose `status_line` currently reports "waiting" for an answered prompt.**

**The event.** `crates/protocol/src/event.rs:52-68`:

```rust
    PermissionResolved {
        /// Id of the prompt that was answered.
        request_id: String,
        /// The decision that won.
        decision: PermissionDecision,
        /// Who answered, when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decided_by: Option<Author>,
    },
```

and `PermissionPrompt { request_id, tool, description, choices: Vec<PermissionDecision>, any_editor }` (`event.rs:104-117`), `PermissionDecision { AllowOnce, AllowSession, AllowAlways, DenyOnce, DenySession, DenyAlways }` (`event.rs:138-152`).

**Who records the answer.** The route (`bins/server/src/routes/permissions.rs:17-33`) validates ownership and calls `broker.resolve(session_id, &request_id, decision)` — **the `AuthContext` is dropped on the floor**. The broker then appends `EventPayload::PermissionResolved { request_id, decision, decided_by: None }` (`bins/server/src/agent_support.rs:262-282`) and publishes it, then sets the session back to `Active`.

**What the client does with it today.** `reducer.rs:148-155`:

```rust
            EventPayload::PermissionAsked { prompt } => {
                self.permissions.retain(|p| p.request_id != prompt.request_id);
                self.permissions.push(prompt);
            }
            EventPayload::PermissionResolved { request_id, .. } => {
                self.permissions.retain(|p| p.request_id != request_id);
            }
```

The `..` drops both the decision and the decider, so the answered state is *forgotten*, and `permissions_ui` (`ui_session.rs:330-387`) then draws nothing for it.

**Does a reload re-ask?** No, in three independent ways, each verified:

1. The prompt is asked once per broker call (`agent_support.rs:224-253`), and the prompt+resolution sit in the *event log* as two rows; nothing re-emits `PermissionAsked`.
2. A cold open replays the whole log: `routes/ws.rs:93-100` subscribes then replays from `after.unwrap_or(0)`, and the reducer folds payloads in log order (`live.rs:273-288`). So `Asked` then `Resolved` arrive in order and the prompt ends removed.
3. `apply_history` (`reducer.rs:231-236`) touches only messages; a REST history reload leaves `permissions` exactly as it was. The `REFRESH` button therefore cannot resurrect a prompt.

**What the plan must change:**

- `SessionState` gains a retained record, e.g. `resolved: Vec<ResolvedPermission { prompt: PermissionPrompt, decision: PermissionDecision, decided_by: Option<Author> }>`, populated from the `permissions` entry being removed. Keep the `prompt` so the settled card can still show its title and reason (criterion 1 says the *resolved prompt* shows who decided, not a toast).
- **Bound it.** A replayed long session would otherwise pin N settled cards above the composer forever. Clear `resolved` in the `SyncCheckpoint` arm (turn over) — the replay order is `… Ask, Resolve, …, Checkpoint`, so at most the current turn's prompts survive. Record the choice in `docs/decisions.md`.
- **Fix the component's lie.** `ui/permission_prompt.rs:153-159` has `(None, _) => "waiting · any editor can answer"`, so a prompt with a known decision and an unknown decider reads as **still waiting**. Add the arm: `(None, Some(answer)) => format!("{} · who is not reported", answer.label())` (or "decided elsewhere"). This is the exact state today's server produces, so it is not a hypothetical.
- **Drive the buttons from the server's `choices`.** The component hardcodes `Once | Session | Always | Deny` (`ui/permission_prompt.rs:103-112`) while the broker offers `AllowOnce | AllowSession | DenyOnce | DenySession` (`agent_support.rs:229-235`) — so "Always for project" is a control the server never asks for, and "Deny for this session" cannot be expressed. The session's hand-rolled card already does the honest thing (`ui_session.rs:346-364` iterates `prompt.choices`). Give the component a `choices(&[PermissionDecision])` builder (it is `ui/`, which already imports `smutje_protocol` in `text.rs:13` and `primitives.rs:8`) and delete the duplicate label table (`ui_session.rs:869-878`).
- **Keep the "you just answered" case local only.** Answering optimistically shows `answered("you", decision)` until the `PermissionResolved` arrives, at which point the event wins. Never persist that locally: another editor may have answered first (`any_editor: true`), and the client cannot know.

**Consequence for criterion 1's wording.** "The resolved prompt shows who decided" is only fully satisfiable if the *server* records the decider, which this milestone forbids. The honest reading, supported by the design's own copy (`docs/ui-design.md:259`: "first answer wins and the card then shows who answered") is: show the decision always, and the name when the event carries one. The research records this as the phase's one requirement-vs-milestone conflict; see Assumptions Log A3.

### Fact 5 — Optimistic send and queue (SESSION-05's queue clause)

**Answer: there is no client-side message id and no server echo of one, so an optimistic bubble can only be reconciled by the message the server returns or by the `MessageCreated` event. More decisively, there is no queue anywhere in the system: a message posted mid-turn is stored, published, and then never answered. The queue must be client-side, flushed after the turn, and the author it shows is the one fact the client owns.**

**The send path, field by field.**

| Question | Answer | Evidence |
|----------|--------|----------|
| Is there a client-side message id? | **No.** `PostMessageRequest { text, role, author }` — no idempotency key | `crates/protocol/src/api.rs:47-56` |
| Does the server echo one? | It returns the stored `Message` **and** the appended `Event` | `api.rs:58-65`; `routes/messages.rs:88-97` |
| Is anything inserted optimistically today? | **No.** The draft is cleared before the response and nothing appears until the event lands; on failure the text is restored from `pending_send_text` | `app.rs:399-424`; `ui_session.rs:65-79` |
| Can the client tell its own message apart? | Only by `author.user_id` / text — the server fills `author` from a single `dev_user` (`display_name` from `state.dev_user`), and `device_id` is left `None` | `routes/messages.rs:55-62` |
| Is a duplicate fold safe? | Yes — both the POST response and the WS `MessageCreated` are folded through `upsert`, which merges by id | `reducer.rs:317-369` |
| What starts the turn? | `if starts_turn { maybe_start(...) }` on `role == User` | `routes/messages.rs:94-96` |
| What happens if a turn is already running? | `maybe_start` returns early: *"turn already running; message left for the next turn"* | `turn.rs:37-46` |
| Does anything start the next turn? | **No.** `run_turn` ends after the checkpoint; the agent loop's `messages` is a local snapshot taken once | `turn.rs:64-180`; `run.rs:148-155` |
| How does the client know a turn ended? | `SessionUpdated{status: Idle}` — `AgentLoop::run` sets `Active` on entry and `Idle` on exit, and the store publishes a `SessionUpdated` event for each | `run.rs:133-147`; `agent_support.rs:84-113` |
| And a second, later signal? | `SyncCheckpoint`, appended once per completed turn *after* `run()` returns | `turn.rs:159-176` |

**Recommended client shape.**

```rust
// state.rs — one composer per session, so the draft and the queue share a lifetime
#[derive(Debug, Clone, Default)]
pub struct SessionComposer {
    /// What the user typed, restored when they come back to this session.
    pub draft: String,
    /// Messages written while the agent was busy (SESSION-05).
    pub queue: Vec<QueuedMessage>,
}
#[derive(Debug, Clone)]
pub struct QueuedMessage {
    pub text: String,
    /// The only author fact the client owns: who typed it here, and where.
    pub author: String,       // `me.display_name`, else "you"
    pub device: Option<String>, // `persisted.device_name`, for "from phone"-style copy
    pub queued_at: f64,        // `app.now`
}
```

`ClientApp.composer: String` stays as the *active* buffer (10+ call sites depend on it: `app.rs:399-424`, `ui_terminal.rs:296-305`, `ui_editor.rs:750-760`, `ui_main.rs:1452-1457`), and `select_session`/`close_session` (`app.rs:333-360`) swap it through `composers: HashMap<SessionId, SessionComposer>` — that is the whole "draft per session" requirement, and D-24 already promises it survives a route change.

**Send decision (one function, one test):**

```rust
pub enum Submit { Send, Queue, Ignore }
fn submit_action(status: SessionStatus, known: bool, send_pending: bool, text: &str) -> Submit
```

- unknown session metadata → **Send** (`SessionState::status()` defaults to `Active`, `reducer.rs:238-244`, so "unknown" must not be read as "busy" or the queue would never flush);
- `SessionStatus::Active` and (`is_streaming()` or a send is in flight) → **Queue**;
- `WaitingForPermission` → **Queue** (the turn is alive; posting would strand the message exactly as in the table above);
- otherwise → **Send**.

**Flush.** In `poll_session` (where every other promise is polled, `ui_session.rs:38-100`): when the queue is non-empty, nothing is in flight, and the session has gone `Idle`, pop the front and post it. **Trigger on `SyncCheckpoint` rather than on `SessionUpdated{Idle}`,** because the checkpoint is emitted after the whole turn (messages + status) and the `Idle` event is emitted *inside* `AgentLoop::run` before the turn's checkpoint work — and because `active_sessions` is only cleared in the spawned task's tail (`turn.rs:58-61`), there is a microsecond window in which a flush could hit `maybe_start` while the session is still marked active and be silently left for a turn that never comes. The checkpoint is strictly later; if a turn *failed* there is no checkpoint, so fall back to `Idle` (the error arm sets it, `turn.rs:55`). Record this ordering in `docs/decisions.md` and cover it with a manual check.

**Author rendering.** `ui/composer.rs:78-85` already paints `"Queued from {queued}"`. Generalise to `message::meta_line(name, device, time)` so the queued line reads exactly like a message header (§3's `Composer` copy: "Queued from Ana: …"). For *another* editor's mid-turn message there is no queue to read: the honest display is the derived one — a user message that has no assistant message after it — and the stream already shows it at its position; do not invent a second "pending" flag the server never sent.

### Fact 6 — `FocusRequest`, id salting, hit targets, and the harness (the phase's cross-cutting work)

**`focus_composer` has six writers and one reader.** `app.rs:97` (field), `:230` (init), `:435` (after a send), `ui_terminal.rs:304` (send output to agent), `ui_editor.rs:759` (send selection to agent), `ui_main.rs:1456` (palette "Focus message input"), `ui_session.rs:469` (the Focus button), read once at `ui_session.rs:439-442`. A bool cannot say *which* composer, so with two mounted chat screens the last writer wins and both composers may request focus in the same frame.

Recommended shape (the roadmap's `{ target, token }`, with the target carrying the identity so it also disambiguates):

```rust
// app.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusTarget { SessionComposer, SessionMention, ChatComposer /* Phase 5 */ }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusRequest { pub target: FocusTarget, pub token: u64 }

impl ClientApp {
    pub fn request_focus(&mut self, target: FocusTarget) {
        self.focus_token = self.focus_token.wrapping_add(1);
        self.focus = Some(FocusRequest { target, token: self.focus_token });
    }
    /// Take the request if it is this target's — the token makes it one-shot.
    pub fn take_focus(&mut self, target: FocusTarget) -> bool {
        if self.focus.is_some_and(|request| request.target == target) {
            self.focus = None;
            true
        } else { false }
    }
}
```

The token is what makes it one-shot (a request cannot fire twice if a screen forgets to clear it), and the target is what makes it screen-scoped. `FocusTarget::SessionMention` exists because accepting a mention can require the popup to be re-focused after the insert.

**Ids that are still unsalted in `ui_session.rs`.** One, and it is exactly the composer:

| Site | Id today | Needed |
|------|----------|--------|
| `ui_session.rs:246` | `Panel::bottom("smutje-composer")` | `("smutje-composer", session_id)` |
| composer `TextEdit` (`ui_session.rs:428-436`) | none (auto id) | `composer_id(session_id)` — also required by `CompletionPopup` |
| `ui_session.rs:271` | `("transcript", session_id)` | already correct (Phase 3) |

`ui_main.rs:626` already salts the route root by `Screen`, so two routes cannot collide; two *mounted session views of different sessions* can, and that is the case the roadmap note names. Below the composer, `ui/thinking_block.rs:54`'s constant salt is already handled by `push_id(item.key())`. The context panel's scroll salts (`ui_context.rs:162,424,569,888`) are safe today because only one context panel mounts per frame (the Compact overlay replaces the inline panel, `ui_main.rs:98-163`) but become a defect the moment Phase 5's sidebar mounts a second file tree — salt them by project when touching them.

**The two-mounted-screens test** (automated, cheap, and it is the roadmap note's own acceptance):

```rust
// two apps, two sessions, one frame — Harness::render_with is enough
Harness::render_with(size, ThemeChoice::Dark, |ui| {
    ui.horizontal(|ui| { app_a.session_view(ui); app_b.session_view(ui); });
});
```

then assert (a) `ctx.memory(|m| m.has_focus(composer_id(a)))` differs from `composer_id(b)` after `app_a.request_focus(FocusTarget::SessionComposer)`, and (b) a `harness.wheel` over A's transcript leaves `app_b.transcript.offset` unchanged. Both are real assertions against the two requirements named in the note ("must not share a scroll offset or a composer focus").

**Phone hit targets.** `docs/ui-design.md:105`: "Phone: minimum touch target 44 px; primary buttons 48–52 px tall". `theme::size::TOUCH_TARGET = 44.0` (`theme.rs:97`), and the phone body size step already re-applies on crossing 600 px (`app.rs:270-290` keys `applied_theme` on `is_phone_width`, D-07). **That is the cheapest lever:** `theme.rs:913` sets `style.spacing.interact_size = vec2(space::P24, space::P24)` (24 px) — make the y component `TOUCH_TARGET` when `is_phone_width(ctx)`, and every stock `Button`/`TextEdit`/`ComboBox` on the screen gains the floor at one site, in the same function that already runs at the boundary.

Custom-painted targets bypass `interact_size` and must be fixed individually. Audit at 390×844:

| Control | Height today | Verdict | Evidence |
|---------|-------------|---------|----------|
| Sidebar rows | 44 / 46 | ok | `sidebar.rs:194-196` |
| Sidebar "+ New project" (`small_button`) | ~18–24 | **under** | `sidebar.rs:99` |
| Sidebar "+ New session" dashed | 36 | **under** | `sidebar.rs:236-241` |
| Mobile tab buttons | 44 (`min_size`) | ok | `ui_main.rs:585` |
| `Tabs` strip (used by the gallery, not the session) | ~24 (button + `.small()`) | **under** | `ui/tabs.rs:36-40` |
| Context panel tab chips + `×` | ~24 / ~18 | **under** | `ui_context.rs:41-58`, `:114` |
| Jump-to-latest overlay | 28 (fixed rect) | **under** | `ui_session.rs:309-330` |
| Header `↻`/`RECONNECT`/`REFRESH` buttons | ~24 | **under** | `ui_session.rs:150-190` |
| Permission buttons (`primary_button`/`danger_button`) | ~24 (`interact_size`) | **under** | `ui/primitives.rs:205-223` |
| Composer SEND / Focus / model chips | ~24 | **under** | `ui_session.rs:456-498`; `ui/composer.rs:156-163` |
| Palette rows | 28 | **under** (different screen; scope it) | `ui_main.rs:1329` |
| Panel resize handle | `Role::Splitter`, a 1-px edge | exempt by construction | `panel.rs:1200-1203` |

Criterion 5's "nothing overlaps the composer" is also assertable: with the mention popup closed, no other interactive AccessKit node's rect may intersect the composer `TextInput`'s rect. That needs a `Capture::rect_of(label)` helper beside `label_center` (which returns a *centre*, `test_harness.rs:286-299`).

**What the frame harness can and cannot do** (`ui/test_harness.rs`, read whole):

| Capability | Present | Consequence for this phase |
|-----------|---------|----------------------------|
| `settle`, `render`, `render_with`, `render_gallery` | yes | a whole shell from a fixture |
| `press(Key)` | yes — **but always `Modifiers::NONE`** (`:99-105`) | **cannot** send Shift+Enter or Cmd+Enter → Wave 0 `press_with(key, modifiers)` |
| `click(pos)` | yes (4 passes, press+release) | buttons, tabs, permission answers |
| `wheel(pos, delta)` | yes (with `TouchPhase::Start`) | scroll isolation between two transcripts |
| `tab_until_focused` (private, in the test module) | yes | focus ordering; promote it to a `Harness` method if a screen test needs it |
| `label_center`, `assert_drew`, `assert_controls_are_labelled`, `focus_label` | yes | the phone-height walk reuses the tree |
| text input (`Event::Text`) | **no** | cannot type a draft → Wave 0 `type_text(&str)` |
| pointer drag | **no** | cannot drag a resize handle → Wave 0 `drag(from, to)` (or accept the injection path from Fact 3) |
| double-click, long-press, IME events | **no** | IME stays manual |
| screenshot / pixel diff | never (by design, D-35) | visual legibility is manual |

### Fact 7 — The `@` candidate set and the `/` vocabulary (the honesty half of SESSION-05)

**`@` candidates.** There is no project-wide search endpoint: `GET /projects/{id}/tree?path=` returns one directory (`routes/files.rs`), and the client loads directories lazily (`FilesState.dirs`, `state.rs:305-330`). Two existing helpers already solve the hard part:

- `ui_editor.rs:1011-1034` `collect_project_paths` — walks `files.root` + `files.dirs` into a sorted, deduped list of file paths (the editor's finder uses it via `finder_paths`, `ui_editor.rs:1005`).
- `editor_util.rs:154-173` `rank_files(pattern, candidates) -> Vec<String>` — an existing fuzzy ranker.

**Recommendation:** lift `collect_project_paths` into `editor_util` as `pub fn project_paths(files: &FilesState) -> Vec<String>` (one walk, two call sites), and let `mention_suggestions` be `rank_files(query, &paths).into_iter().take(50)`. Two honesty obligations:

- The candidate set is **only what this client has loaded**. The empty state must say "no loaded file matches `@…`", not "no file matches". (The tree root is loaded on project select, `ui_main.rs` → `load_tree_root`, so top-level files always work; deeper paths appear once the user expands — or once Phase 4 pre-loads, which is a scope decision, not a research one.)
- Merge the paths the *session* already names — `session.live_diffs` keys and the `path` field of edit-family tool calls — so a file the agent just touched is mentionable even when its directory was never expanded. Both are plain `SessionState` data.

**`/` commands.** "Client-local actions only" is answerable without inventing a second command system: `ui_main.rs:1350-1425` `palette_actions() -> Vec<PaletteAction>` already enumerates every command the client can perform, each with a handler behind `run_palette` (`:1435-1500`). Derive the `/` list from the command-kind entries (`NewSession`, `NewProject`, `Refresh`, `FocusInput`, `Files`, `Diff`, `Sync`, `ToggleLeft`, `Settings`, `AgentChat`, `FirstRun`, `Executors`, `Gallery`, `Logout`) with a `slash: Option<&str>` field, and a test asserting every offered `/` name resolves to a `PaletteActionKind` that `run_palette` handles — so the popup can never advertise a command that does nothing.

**Deliberately *not* offered:** server-side prompt commands. The server expands `/name args` against the project's OpenCode config (`commands::expand_slash_command`, `bins/server/src/commands.rs:15-27`, called from `routes/messages.rs:64-70`), so a `/review` that is not client-local still does the right thing as **text**. The popup offering only client-local names is therefore honest and lossless: unknown `/…` is just a message.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|-----------|-------------|----------------|-----------|
| Enter/Shift+Enter decision | `ui/composer.rs` (pure key fn + the widget) | — | One composer serves session and Phase 5; the decision is testable without a frame |
| `@` mention + `/` command popup | `egui::CompletionPopup` inside `ui/composer.rs` | `editor_util::project_paths` + `rank_files` (candidates), `palette_actions` (commands) | Don't hand-roll a widget egui ships; candidates are a pure function of `FilesState` |
| Draft and queue lifetime | `ClientApp` (`composers: HashMap<SessionId, SessionComposer>`) | `SessionState` (status, streaming) | State that outlives a route belongs to the app (D-24); the queue is client-authored, not folded from events |
| Queue flush | `ClientApp::poll_session` | `SessionState` (Idle/checkpoint) | It is a side effect on the network path, where every other promise is polled |
| Permission prompt rendering | `ui/permission_prompt.rs` | `ui_session.rs` chrome slot (D-41) | §3 component is the single implementation; Phase 9 wraps it in a modal |
| Permission answered state | `reducer::SessionState.resolved` | the event log (authority) | The fold decides; the client never persists a decision |
| Panel geometry + collapse | `ClientApp.persisted.panels` (per `LayoutClass`) | egui `PanelState` (fast path) / `Panel::size_range` | Persistence is the app's; layout physics is egui's |
| Panel mounting | `ui_main.rs` keyed on `LayoutClass` (D-29) | — | Unchanged rule; only the ids and defaults change |
| Focus routing | `ClientApp.focus: Option<FocusRequest>` | `composer_id(session)` | One-shot token + screen-scoped target |
| Phone hit-target floor | `theme::apply` (`interact_size.y`) | per-component `min_size` for hand-painted rects | One place already re-runs at the 600 px boundary |

## Standard Stack

**No package is installed by this phase.** Everything below is already in the tree or inside the pinned egui.

### Core (already present)

| Library | Version | Purpose in this phase | Why standard here |
|---------|---------|----------------------|-------------------|
| `egui` / `eframe` | 0.37 (`Cargo.toml:73-75`) | `CompletionPopup`, `Popup`, `Panel`/`PanelState`, `TextEdit`, `InputState` | Pinned; `persistence` already on (`bins/client/Cargo.toml:24`) |
| `smutje-protocol` | path | `PermissionDecision`, `PermissionPrompt`, `Author`, `SessionStatus` | The only wire model; `PermissionResolved` already carries the decider |
| `crate::theme` | in-tree | `Colors`, `space`, `size::TOUCH_TARGET`, `is_phone_width` | §2.3 tokens; the phone step already re-applies at 600 px |

### Supporting

| Library | Version | Purpose | When to use |
|---------|---------|---------|-------------|
| `crate::editor_util` | in-tree | `rank_files` for `@` suggestions | always — it is the existing fuzzy ranker |
| `crate::ui::message` | in-tree | `meta_line` / `UserMessageHeader` for the queued author line | always |
| `crate::ui::text` | in-tree | `session_status_style`, `short_change` | unchanged |

### Alternatives Considered

| Instead of | Could use | Tradeoff |
|-----------|-----------|----------|
| `egui::CompletionPopup` | `egui::Popup` + a hand-rolled list | You then own word detection, key consumption, selection reset, scroll-to-selected and the accept-replace. The built-in already gets Shift+Enter right (`completion.rs:411-427`); a hand-rolled copy is where that bug comes back |
| `egui::CompletionPopup` | `egui::Area` anchored under the caret | What the palette does (`ui_main.rs:1285`); needs manual Escape, manual focus retention, manual geometry. Only worth it if the popup must be detached from the field |
| Consume Enter before the widget | `TextEdit::return_key(None)` + manual `"\n"` insertion at the cursor | You must reproduce selection replacement and caret movement by hand; the default `return_key` already does it correctly for Shift+Enter |
| `Persisted` panel sizes (Fact 3 option A) | egui `Memory` only (option B) | Two lines vs ~10, but the size is untestable and silently resets if egui changes `PanelState`'s serde shape |

**Installation:** none.

## Package Legitimacy Audit

> **Not applicable — this phase installs no package.** Verified two ways: (1) the design's own rule is "no new dependency unless the phase proves it needs one" (D-42's precedent), and `egui::CompletionPopup` removes the only candidate (a completion-popup crate); (2) `bins/client/Cargo.toml` and the workspace `[workspace.dependencies]` are untouched by every recommendation above.

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| *(none)* | — | — | — | — | — | — |

**Packages removed due to [SLOP] verdict:** none.
**Packages flagged as suspicious [SUS]:** none.

*No package name in this research came from a web search. `egui::CompletionPopup` was read in the vendored `egui-0.37.0` source and re-exported at `lib.rs:533-537`.*

## Architecture Patterns

### System Architecture Diagram

```text
                      keystrokes (one frame)                       session events (WS + REST)
                                 │                                        │
                                 v                                        v
                    ┌────────────────────────┐                 reducer::SessionState
                    │ app.handle_shortcuts   │                 ├ messages / todos / live_diffs
                    │ (Cmd+Enter: focus-gated)│                ├ permissions   (open)
                    └───────────┬────────────┘                 ├ resolved      (this turn)
                                │                              ├ status / streaming / checkpoints
                                v                              └ last_checkpoint
                     ┌──────────────────────────────────────────────┐
                     │ ui::composer::Composer::show                 │
                     │  1 consume UNMODIFIED Enter  ──► Submit ────┼──► Send  ─► POST /messages
                     │     (skipped when popup was open)            │    Queue ─► SessionComposer.queue
                     │  2 CompletionPopup::show(TextEdit)           │
                     │     ├ consume arrows/Enter/Tab/Escape *only* │
                     │     │  while open (modifiers.is_none())      │
                     │     ├ word "@…" ─► rank_files(project_paths) │
                     │     ├ word "/…" ─► palette_actions (slash)   │
                     │     └ accept ─► replace word, restore caret  │
                     │  3 queued line  ◄── SessionComposer.queue    │
                     └───────────────┬──────────────────────────────┘
                                     │ ComposerAction { send, queue, pick_model, accepted }
                                     v
                  ┌──────────────────────────────────┐        ┌────────────────────────────┐
                  │ ui_session chrome (D-41)         │        │ ui_main panels (LayoutClass)│
                  │  PermissionPrompt (open)         │        │  right  ("" ,class) 340      │
                  │   └ PermissionAnswer ─► POST     │        │  bottom ("" ,class,role)     │
                  │  PermissionPrompt (resolved)     │        │         168 | 230           │
                  │   └ "Allowed once · who?"        │        │  ids ▸ eframe Memory ▸ disk  │
                  └──────────────┬───────────────────┘        └──────────────┬─────────────┘
                                 v                                           v
                     transcript ScrollArea                       Persisted.panels (per class)
                     ("transcript", session_id)                  + theme::apply(interact_size.y)
                                 │                                           │
                                 └────────────► frame harness ◄──────────────┘
                                       (assert_drew, label_center, tree walk)
```

Reading it for the primary use case: a keystroke arrives → the composer decides (popup first, then a strictly unmodified Enter) → Send posts and the queued/optimistic line renders immediately; if the turn is live the text goes into that session's queue and the composer shows who queued it; the turn's checkpoint flushes the queue; the permission card above the composer is answered with one click, becomes a settled card naming the decision, and the resolution is folded into `SessionState.resolved` so a reloaded log replays it as answered.

### Recommended Project Structure

```text
bins/client/src/
├── ui/composer.rs        # + key decision (pure), CompletionPopup, queued line, phone sizes
├── ui/permission_prompt.rs # + choices(&[PermissionDecision]), fixed status_line, answered state
├── ui/primitives.rs      # + touch-sized button constructors / min_hit helper
├── ui/text.rs            # + permission_decision_label (one label table)
├── editor_util.rs        # + project_paths(&FilesState) (lifted from ui_editor.rs:1011)
├── app.rs                # + focus: Option<FocusRequest>, focus_token, composers map
├── state.rs              # + SessionComposer/QueuedMessage, Persisted.panels, BottomTab
├── reducer.rs            # + resolved: Vec<ResolvedPermission>, cleared on SyncCheckpoint
├── ui_session.rs         # composer via ui::composer, salted ids, resolved prompts, flush
├── ui_main.rs            # panel ids salted by class, 168/230, bottom panel Terminal|Problems
├── theme.rs              # + TERMINAL_SESSION/TERMINAL_EDITOR, phone interact_size
├── ui/fixtures.rs        # + permission_resolved(), queued_message(), draft(), two_sessions()
└── ui/test_harness.rs    # + press_with, type_text, drag, rect_of
```

### Pattern 1: one key decision, one testable function

**What:** a pure `fn compose_keys(input: &mut InputState, popup_was_open: bool) -> KeyAction { Send | Newline | Ignore }` (or an equivalent `Submit` enum) in `ui/composer.rs`, called once before the widget.
**When to use:** always — the frame test then only has to prove the wiring, and the four key cases are unit tests over a real `egui::InputState` (`events` is `pub`, `input_state/mod.rs:327`, and `InputState::default()` is public).

```rust
// Unit-testable without a Context; the modifiers are the whole story.
fn send_pressed(input: &mut egui::InputState, popup_was_open: bool) -> bool {
    if popup_was_open { return false; }
    let mut hit = false;
    input.events.retain(|event| {
        let match_ = matches!(
            event,
            egui::Event::Key { key: egui::Key::Enter, modifiers, pressed: true, .. }
                if modifiers.is_none()
        );
        hit |= match_;
        !match_
    });
    hit
}
```

### Pattern 2: chrome is a list of two states

**What:** the permissions slot renders `SessionState.permissions` (open, interactive) **then** `SessionState.resolved` (settled, muted), both through `ui::permission_prompt::PermissionPrompt`.
**When to use:** always. It keeps D-41 ("open state is chrome") and makes criterion 1's "shows who decided" a rendering fact rather than a toast that disappears.

```rust
for prompt in &state.permissions {
    if let Some(answer) = PermissionPrompt::new(&prompt.description, &prompt.tool)
        .choices(&prompt.choices)
        .show(ui, &colors) { self.answer_permission(session_id, &prompt.request_id, answer); }
}
for settled in &state.resolved {
    let _ = PermissionPrompt::new(&settled.prompt.description, &settled.prompt.tool)
        .answered(settled.decided_by.as_ref().map(|a| a.display_name.as_deref()).flatten(), settled.decision.into())
        .show(ui, &colors);   // answer.is_some() ⇒ no buttons (permission_prompt.rs:99-101)
}
```

### Pattern 3: panel ids carry the class, the size lives in `Persisted`

**What:** `panel_salt(kind, class)` returns the tuple used by both the `Panel` constructor and the first-frame memory eviction; `Persisted::panels(class)` supplies `default_size`.
**When to use:** for every resizable panel whose size the user can change (right context panel, bottom terminal). Fixed-size panels (`exact_size`) need only the class-in-id rule for their own internal scroll state.

### Anti-Patterns to Avoid

- **A second composer.** Extending `ui_session.rs`'s inline composer instead of `ui/composer.rs` guarantees Phase 5 forks it. Phase 5's criterion 4 forbids a second *stream* renderer; a second composer is the same defect one level down.
- **`consume_key(Modifiers::NONE, Key::Enter)` anywhere in the composer path.** It eats Shift+Enter (executed, Fact 1). If a call site must use `consume_key`, the pattern has to be `COMMAND`-like or an exact `retain`.
- **A "pending"/"queued" flag invented on the wire model.** The server sends no such thing; derived facts only (`is_streaming()`, unanswered user messages).
- **Persisting a permission decision locally.** Another editor may have answered first.
- **A `Debug` tab in the bottom panel** because §4.1 lists one. There is no debugger (spec Phase 8); Terminal/Problems only, and the absence recorded.
- **`available_width()` thresholds for the phone variant.** The composer sits inside panels, so `available_width` at 390 px is much less than 390; D-28/D-30 say the class comes from the viewport width (`theme::is_phone_width(ctx)`), and `ui_session.rs:134,390` already carries two ad-hoc thresholds (540/520) that should collapse into the class check.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| `@` completion list, key handling, accept-replace | A popup + `Area` + per-key match | `egui::CompletionPopup` (`completion.rs:169-404`) | Exact modifier matching, one-frame lag documented, scroll-to-selected, caret restore, Escape dismissal — all already correct |
| Anchoring a popup to a widget | `Area::anchor` + measured offsets | `Popup::from_response` / `PopupAnchor` (`popup.rs:24-64`) | Handles layer order, clipping, flipping when there is no room |
| Fuzzy file matching for mentions | A new scorer | `editor_util::rank_files` (`editor_util.rs:154-173`) | Already used by the editor finder; one ranking rule |
| Permission button labels | A fourth `match` on `PermissionDecision` | `ui::text::permission_decision_label` (lifted from `ui_session.rs:869-878`) | One table; the component and the card cannot drift |
| Panel resize physics + persisted size | A `dragged` bool and manual widths | `Panel` + `PanelState` (`panel.rs:372-410`, `:887-902`, `:1112-1125`) | Drag-to-collapse, clamping, `size_range`, AccessKit splitter actions are all implemented |
| Phone touch-target floor per widget | `.min_size` sprinkled at 12 call sites | `theme::apply`'s `interact_size` (already re-run at 600 px, `app.rs:270-290`) | One site covers every stock widget; custom rects are then a short, enumerable list |
| Author label for a queued message | A new formatter | `ui::message::meta_line` (`message.rs:139-144`) | Same string as a message header, so the queued line and the delivered message read alike |
| Deriving "busy" | A new timer or flag | `SessionState::is_streaming()` + `status()` (`reducer.rs:238-261`) | Already repaired in Phase 3; inventing a second predicate is Pitfall 1 all over again |

**Key insight:** the only genuinely new *logic* in this phase is the submit decision and the queue; every other mechanism (popup, panel persistence, permission prompt, touch floor) already exists in egui or in the workspace, and the phase is mostly about wiring them honestly.

## Runtime State Inventory

Not a rename/refactor phase. Skipped by design.

## Common Pitfalls

### Pitfall 1: `matches_logically` makes "Shift+Enter" a silent no-op

**What goes wrong:** the composer consumes the Shift+Enter event, sends the draft, and the user's newline never appears — the very behaviour criterion 2 names, inverted.
**Why it happens:** `consume_key(Modifiers::NONE, …)` matches with extra Shift/Alt (executed, Fact 1); the current `ends_with('\n')` pop hides the symptom.
**How to avoid:** exact match (`modifiers.is_none()`), and delete the pop.
**Warning signs:** a unit test for Shift+Enter that asserts on `send_requested == false` only, without asserting the buffer grew a `\n`.

### Pitfall 2: the popup and the send key fight for Enter

**What goes wrong:** Enter accepts a mention *and* sends the half-typed message, or Enter sends when the user meant to accept.
**Why it happens:** two consumers of the same event, and whichever runs first wins; `CompletionPopup` is documented to start intercepting the frame *after* it opens.
**How to avoid:** the `popup_was_open` gate (Fact 1). Accept egui's documented one-frame lag: the Enter that opens the popup belongs to the field.
**Warning signs:** a test that opens the popup and sends Enter in the same frame and expects an accept.

### Pitfall 3: the queue never flushes because "unknown" reads as "busy"

**What goes wrong:** a message queued on a session whose metadata has not arrived never sends.
**Why it happens:** `SessionState::status()` defaults to `SessionStatus::Active` (`reducer.rs:238-244`).
**How to avoid:** queue only on a *known* `Active`/`WaitingForPermission`; send when `session.is_none()`.
**Warning signs:** a fixture with no `session` set and a queue that never drains.

### Pitfall 4: the flush hits a turn that is still registered

**What goes wrong:** the queued POST is stored and then left unanswered, exactly like a naive mid-turn send (Fact 5).
**Why it happens:** `maybe_start` bails while `active_sessions` holds the session (`turn.rs:37-46`), and that set is cleared in the spawned task's tail (`turn.rs:58-61`), after the `Idle` event.
**How to avoid:** flush on `SyncCheckpoint` (later in the same task), fall back to `Idle` for failed turns; record the ordering.
**Warning signs:** a queued message that becomes a `MessageCreated` with no assistant reply after it.

### Pitfall 5: settled permission cards pile up above the composer

**What goes wrong:** after a reload the whole log replays, and every prompt ever asked renders as a pinned settled card — the composer is pushed off the bottom of the screen.
**Why it happens:** `resolved` is append-only by nature.
**How to avoid:** clear `resolved` in the `SyncCheckpoint` arm (bounded by turn) and cap defensively.
**Warning signs:** `permission_pending` fixture passes, a two-turn fixture with two prompts does not.

### Pitfall 6: the component says "waiting" for an answered prompt

**What goes wrong:** criterion 1's own screen reports the opposite of the truth.
**Why it happens:** `permission_prompt.rs:153-159`'s last arm is `(None, _)`, which swallows `(None, Some(decision))` — the exact state the server produces (`decided_by: None`).
**How to avoid:** add the missing arm and a unit test for it.
**Warning signs:** a settled card whose meta line contains the word "waiting".

### Pitfall 7: the phone-height test passes because everything is exempt

**What goes wrong:** an AccessKit walk that skips `Role::ScrollBar` *and* everything it cannot measure reports success while every button is 24 px.
**Why it happens:** `is_input(role)` plus a lenient role filter (`test_harness.rs:356-386`).
**How to avoid:** assert a **minimum count of checked nodes** in the same test (the gallery's label test already does this, `:540-545`), and exclude exactly `Role::ScrollBar` and `Role::Splitter` by name.
**Warning signs:** a phone assertion that passes before `theme::apply` is changed.

### Pitfall 8: the two-mounted-screens test shares one app

**What goes wrong:** the test cannot mount two session views, so it asserts nothing about the collision the roadmap note names.
**Why it happens:** `session_view` takes `&mut self`.
**How to avoid:** two `ClientApp`s in one `render_with` closure (each `fixture.app()`), with distinct `selected_session`.
**Warning signs:** a test that renders one screen twice and calls it isolation.

### Pitfall 9: a persisted panel size that never applies

**What goes wrong:** `Persisted.panels.terminal` is written but the panel opens at the memory value, so the field looks dead and the test cannot see it.
**Why it happens:** `outer_size()` prefers `PanelState` over `default_size` (`panel.rs:1112-1125`).
**How to avoid:** option A's first-frame eviction, or option B (no field at all). Do not ship a field that loses.
**Warning signs:** a test that writes `Persisted` and asserts the *frame*, passing only on the first-ever run.

### Pitfall 10: the terminal height correction regresses the editor

**What goes wrong:** 280 → 168 shrinks the editor's terminal too, and §2.3 wants 230 there.
**Why it happens:** one `Panel::bottom` serves both.
**How to avoid:** key the default *and* the id on the screen role (Session vs Editor), and pin both numbers in a test.
**Warning signs:** a single `TERMINAL_HEIGHT` constant.

## Code Examples

All snippets below use signatures verified against the vendored sources cited beside them.

### The composer's key decision and its four cases (unit-testable, no frame)

```rust
// Source: egui-0.37.0/src/data/input/modifiers.rs:211-220 (matches_logically),
//         src/widgets/text_edit/builder.rs:1321-1333 (return_key insert),
//         src/widgets/text_edit/completion.rs:411-427 (exact-match consumption).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Submit { Send, Newline, Ignore }

pub fn classify(input: &mut egui::InputState, popup_was_open: bool) -> Submit {
    // The popup owns Enter/arrows/Tab/Escape while it is open; it consumes them
    // itself (exact modifiers), so this returns Ignore and lets it work.
    if popup_was_open { return Submit::Ignore; }
    let mut send = false;
    let mut newline = false;
    for event in &input.events {
        if let egui::Event::Key { key: egui::Key::Enter, modifiers, pressed: true, .. } = event {
            if modifiers.is_none() { send = true; } else if modifiers.shift { newline = true; }
        }
    }
    if send {
        input.events.retain(|event| !matches!(
            event,
            egui::Event::Key { key: egui::Key::Enter, modifiers, pressed: true, .. }
                if modifiers.is_none()
        ));
        Submit::Send
    } else if newline { Submit::Newline /* left in place: the TextEdit inserts it */ }
    else { Submit::Ignore }
}
```

### The composer's popup wiring

```rust
// Source: egui-0.37.0/src/widgets/text_edit/completion.rs:240-404, :71-81.
let id = crate::ui::composer::composer_id(session_id);       // Id::unique(("composer", session_id))
let out = egui::CompletionPopup::new(id)
    .align(egui::RectAlign::TOP_START)                       // above the field; flips when there is no room
    .accept_keys([egui::Key::Enter, egui::Key::Tab])          // the default, stated
    .show(ui, egui::TextEdit::multiline(&mut self.text), |query| {
        if let Some(rest) = query.word.strip_prefix('@') {
            crate::editor_util::rank_files(rest, &candidates)
                .into_iter().take(50)
                .map(|path| egui::Suggestion::new(format!("@{path}")))
                .collect()
        } else if let Some(rest) = query.word.strip_prefix('/') {
            if query.is_at_start() { slash_suggestions(rest) } else { Vec::new() }
        } else { Vec::new() }
    });
self.mention_open = out.is_open;
if let Some(picked) = out.accepted { /* nothing else to do: the word was replaced in-place */ }
```

### A phone-sized action button

```rust
// Source: theme.rs:913 (interact_size) + size::TOUCH_TARGET (theme.rs:97);
//         app.rs:270-290 re-applies the theme when `is_phone_width` flips.
// theme::apply, one line, covers every stock widget:
style.spacing.interact_size = egui::vec2(space::P24, if is_phone { size::TOUCH_TARGET } else { space::P24 });

// Hand-painted rects (sidebar dashed button, jump overlay, tab chips) need their own floor:
let height = if theme::is_phone_width(ui.ctx()) { size::TOUCH_TARGET } else { 28.0 };
```

### A panel whose size survives a restart, per class

```rust
// Source: egui-0.37.0/src/containers/panel.rs:372-410 (default_size/size_range),
//         :1112-1125 (outer_size prefers PanelState), :974-976 (id = scope_id.with_salt).
let salt = ("smutje-terminal-panel", layout_class, terminal_role);
if first_frame {                                  // option A: Persisted is the truth
    let id = egui::Panel::bottom(salt).id_for_test(ui);   // a small helper over scope_id().with_salt
    ctx.data_mut(|data| data.remove::<egui::PanelState>(id));
}
let response = egui::Panel::bottom(salt)
    .default_size(prefs.terminal)                 // 168 (Session) / 230 (Editor)
    .size_range(120.0..=520.0)
    .resizable(true)
    .show(ui, |ui| self.terminal_panel(ui));
let observed = response.response.rect.height();   // outer rect, panel.rs:865-870
if (observed - prefs.terminal).abs() > 0.5 { /* write back + dirty_persist */ }
```

### Retaining a resolved permission

```rust
// Source: crates/protocol/src/event.rs:52-68; reducer.rs:148-155 (the arms being replaced).
EventPayload::PermissionResolved { request_id, decision, decided_by } => {
    if let Some(index) = self.permissions.iter().position(|p| p.request_id == request_id) {
        let prompt = self.permissions.remove(index);
        self.resolved.push(ResolvedPermission { prompt, decision, decided_by });
    }
}
// and, in the SyncCheckpoint arm (turn over): self.resolved.clear();
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact on this phase |
|--------------|------------------|--------------|----------------------|
| `consume_key(NONE, Enter)` for "Enter sends" | An exact `modifiers.is_none()` match, with the widget owning Shift+Enter | This phase (criterion 2 makes it observable) | The first real fix of a shipped UX regression (`df337ff`, 2026-11-10) |
| `egui::Area` for every overlay | `egui::Popup` for anchored menus; `CompletionPopup` for fields | egui 0.37 | 0.37 ships the popup the mention list needs; no crate |
| A single `focus_composer: bool` | `FocusRequest { target, token }` | This phase (roadmap note) | Makes two mounted chat screens possible (Phase 5) |
| `Panel` sizes only in egui `Memory` | Class-salted ids + `Persisted` | This phase (SESSION-08) | Criterion 3 becomes assertable |
| 280 px terminal everywhere | 168 session / 230 editor | This phase (roadmap note, §2.3) | Recorded in `docs/decisions.md` |
| A permission prompt that vanishes when answered | Open list + settled list, decision + optional decider | This phase (SESSION-04) | The card can say what happened |

**Deprecated/outdated:**
- `ui_session.rs:388-455`'s inline key block and `:419-424`'s newline pop — superseded by the composer's key decision.
- `ui_session.rs:330-387`'s hand-rolled permission card — superseded by `ui/permission_prompt.rs` with `choices`.
- `ui_session.rs:869-878` `permission_label` — moved to `ui::text` as the one table.
- `app.rs:487-515`'s unconditional Cmd/Ctrl+Enter — becomes composer-scoped.
- `ui_main.rs:110`'s `default_size(280.0)`.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | The phone touch floor is best applied globally through `theme::apply`'s `interact_size.y`, with per-rect fixes only for hand-painted targets | F6 | If the global floor is rejected (density worry), the alternative is 12 `.min_size` call sites and five custom rects — more code, same test |
| A2 | Panel sizes should live in `Persisted` (option A) rather than only in egui memory (option B) | F3 | Option B is correct-but-untestable; if chosen, criterion 3's only automated evidence is an id-shape test and the restart check is manual |
| A3 | **"The resolved prompt shows who decided" cannot be fully satisfied without a one-line server change** (`decided_by` is `None` from `agent_support.rs:272-276`), so the plan renders the decision always and the name only when the event carries it | F4 | If the user wants the name always, the milestone's "no server work" rule must be waived for a single field that already exists on the wire |
| A4 | The terminal height is keyed on the *screen role* (session vs editor), so the bottom panel has two ids and two remembered sizes | Pitfall 10 | A single 168 across the app is simpler but contradicts §2.3's 230 for the editor |
| A5 | `/` commands are derived from `palette_actions()` rather than a hand-written list | F7 | If derived, a palette command without a slash name is silently unaddressable; the test must assert the mapping is total over the chosen set |
| A6 | `@` candidates are the loaded tree + session-touched paths, with an honest empty state | F7 | A user expecting repo-wide search sees a smaller list; the alternative needs a server search endpoint (out of scope) |
| A7 | Settled permission cards are cleared when the turn ends | Pitfall 5 | If kept forever, a long session pushes the composer off-screen on reload |
| A8 | A queued message flushes on `SyncCheckpoint`, with `Idle` as the failed-turn fallback | F5 | If the flush races `active_sessions`, the message is stranded and the user must send it twice |

**Every assumption above is a decision the milestone has not yet taken.** `A3` is the one that changes what a success criterion can mean, and `A1`/`A2` change the shape of two plans. Route them through a `checkpoint:human-verify` task before the plans lock, and write each outcome into `docs/decisions.md`.

## Open Questions (RESOLVED)

> Resolved at plan time. Each answer is the one the plans implement; the plan number is where it lands.

1. **Does the phase pre-load subdirectories so `@` is useful on a fresh session?**
   - What we know: only `files.root` is fetched on project select; deeper paths require expanding a directory (`state.rs:305-330`).
   - What's unclear: whether one extra recursive fetch is acceptable scope (it is a client-side loop over `GET /tree`, N requests).
   - Recommendation: ship without it, and make the empty state name the limitation; add pre-loading only if the manual pass finds `@` unusable.
   - **RESOLVED (plan 03):** no pre-loading. The candidate set is `editor_util::mention_paths` — the loaded tree plus the paths the session has touched — and the unmatched-`@` copy says "no **loaded** file matches", so the limitation is stated rather than papered over.

2. **Does the editor's "send output to the agent" path need the queue too?**
   - What we know: `ui_terminal.rs:296-305` and `ui_editor.rs:750-760` write straight into `self.composer` and request focus, so they interact with the draft/queue split.
   - What's unclear: whether these should force a Send or leave the text as a draft.
   - Recommendation: write the draft, never auto-send — an action that silently spends a turn is worse than one extra keystroke.
   - **RESOLVED (plans 04 and 05):** it writes the draft and calls `request_focus(FocusTarget::SessionComposer)`; nothing auto-sends, so the queue is never involved on that path.

3. **Problems tab content scope.**
   - What we know: diagnostics exist per open editor tab (`state.rs:520`, aggregated from the LSP routes), nothing aggregates them.
   - What's unclear: whether the tab lists only open tabs' diagnostics (honest but partial) or needs a project-wide source that does not exist.
   - Recommendation: open tabs only, with "No diagnostics reported for open files." as the empty state, and no Debug tab.
   - **RESOLVED (plan 07):** open tabs only, `problems_rows(&EditorState)` as the aggregation, the empty-state sentence naming open files, and no Debug tab — recorded in `docs/decisions.md` by plan 09.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| `mbx` | every build/test/clippy/fmt/deny command | ✓ | 1.30.0 at `/home/caos/.cargo/bin/mbx` | none — plain `cargo` lets mbx's gc evict `target/` mid-build (`AGENTS.md:12`) |
| Rust toolchain | — | ✓ | `x86_64-unknown-linux-gnu` + `wasm32-unknown-unknown` installed | — |
| egui/eframe sources (vendored) | reading `Panel`/`TextEdit`/`CompletionPopup`/`Popup` semantics | ✓ | `egui-0.37.0`, `eframe-0.37.0`, `egui-winit-0.37.0` in `~/.cargo/registry/src/index.crates.io-*/` | — |
| `cargo-deny` | `mbx deny check` (no dependency changes expected, still part of the gate) | ✓ via mbx | `deny.toml` present | — |
| Postgres test container | not required — this phase touches no server code | — | — | — |
| Network | not required — no package is added | — | — | — |

**Missing dependencies with no fallback:** none.
**Missing dependencies with fallback:** none.

## Validation Architecture

### Test Framework

| Property | Value |
|----------|-------|
| Framework | Rust `#[test]` (no external runner); 240 `#[test]` fns under `bins/client/src`, 533 workspace-wide |
| Config file | none — inline `#[cfg(test)]` modules; the frame harness is `bins/client/src/ui/test_harness.rs` (`#[cfg(test)]` per `ui/mod.rs:57-61`) |
| Quick run command | `mbx test -p smutje-client` |
| Full suite command | `mbx test --workspace` |

### Phase gate (the exact `mbx` commands, `AGENTS.md:12,15`)

```bash
mbx fmt --all
mbx clippy --workspace --all-targets -- -D warnings
mbx test --workspace
mbx build -p smutje-client --target wasm32-unknown-unknown
mbx build -p smutje-protocol --target wasm32-unknown-unknown
mbx deny check
```

The wasm32 client build is **not optional** here: `ui/composer.rs` gains `egui::CompletionPopup`, `theme.rs` gains the phone step, and `Persisted` grows fields — all of it compiles into the wasm binary, and `test_harness`/`fixtures` must stay invisible to it (`#[cfg(test)]`). `deny` runs because every phase gate runs it, even though no dependency changes.

### Phase Requirements → Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|--------------|
| SESSION-04 | `PermissionAsked` then `PermissionResolved` leaves `permissions` empty and `resolved` holding the decision and the (absent) decider | unit | `mbx test -p smutje-client reducer::` | ❌ Wave 0 (`resolved` does not exist) |
| SESSION-04 | A replayed log (Ask → Resolve → Checkpoint) ends with no open prompt and no settled card | unit | same | ❌ Wave 0 |
| SESSION-04 | `status_line(None, Some(decision))` is not "waiting" | unit | `mbx test -p smutje-client ui::permission_prompt::` | ✅ file exists, ❌ the arm does not |
| SESSION-04 | Answering from the screen posts the decision and the card becomes settled, with no buttons | frame (`click` on "Allow once") | `mbx test -p smutje-client ui::screen_tests::` | ❌ Wave 0 (`permission_resolved` fixture) |
| SESSION-05 | Enter sends, Shift+Enter inserts `\n`, neither sends on a bare modifier mismatch | unit over a real `InputState` | `mbx test -p smutje-client ui::composer::` | ❌ Wave 0 |
| SESSION-05 | Enter is `Ignore` while the mention popup was open (popup wins) | unit | same | ❌ Wave 0 |
| SESSION-05 | `@pu` + Enter replaces the word and reports the accept; Shift+Enter does not accept | frame (`type_text` + `press_with`) | same | ❌ Wave 0 |
| SESSION-05 | `suggest` returns client-local `/` names only, and every name maps to a handled `PaletteActionKind` | unit | `mbx test -p smutje-client ui::composer::slash` | ❌ Wave 0 |
| SESSION-05 | A send while `Active`/`WaitingForPermission` goes to `queue` and renders the author; `Idle` sends | unit (`submit_action`) + frame | `mbx test -p smutje-client ui::composer::` | ❌ Wave 0 |
| SESSION-05 | Switching sessions keeps each draft (A's text survives a round trip to B) | unit | `mbx test -p smutje-client state::` | ❌ Wave 0 (`composers` map) |
| SESSION-08 | The panel id salt differs per `LayoutClass`; the terminal default is 168 at Session and 230 at Editor | unit | `mbx test -p smutje-client ui_main::` or `theme::` | ❌ Wave 0 |
| SESSION-08 | A panel's observed size equals `Persisted` on the first frame and after a drag, at two classes | frame (`drag` or injected `PanelState`) | `mbx test -p smutje-client ui::screen_tests::` | ❌ Wave 0 (`drag` helper) |
| SESSION-08 | `right_open`/`terminal_open` round-trip through `Persisted` per class; a frozen old blob still parses | unit (+ a checked-in JSON) | `mbx test -p smutje-client state::persisted` | ❌ Wave 0 |
| SESSION-08 | The bottom panel offers Terminal and Problems, and Problems lists the open tabs' diagnostics honestly | frame | `mbx test -p smutje-client ui::screen_tests::` | ❌ Wave 0 |
| SESSION-09 | Session at 1440×900 **and** 390×844, both themes, for `empty`/`mid_stream`/`permission_pending`/`compacted`/`orphan_result` | frame | `mbx test -p smutje-client ui::screen_tests::the_session_states` | ✅ harness, ❌ the 390×844 × 5 × 2 table |
| SESSION-09 | The composer sits above the status bar at phone width | frame (`rect_of` comparison) | same | ❌ Wave 0 (`rect_of`) |
| SESSION-09 | Every interactive node at 390×844 is ≥44 px tall (excluding `ScrollBar`/`Splitter`), with a minimum checked count | frame (AccessKit walk) | same | ❌ Wave 0 |
| SESSION-09 | No interactive node overlaps the composer's `TextInput` rect (popup closed) | frame | same | ❌ Wave 0 |
| SESSION-09 | Two mounted session views: focus and scroll stay independent | frame (two apps, `wheel`) | `mbx test -p smutje-client ui::screen_tests::two_screens` | ❌ Wave 0 |
| — | `focus_composer` is gone; nothing reads the old bool | unit/source scan | `mbx test -p smutje-client` | ❌ Wave 0 |
| — | The existing discipline scans still pass (no `strong()` in `ui/`, no raw colours, all 13 rungs) | source scan | `mbx test -p smutje-client ui::discipline` | ✅ |

### Sampling Rate

- **Per task commit:** `mbx fmt --all` then `mbx clippy --workspace --all-targets -- -D warnings`.
- **Per plan merge:** `mbx test -p smutje-client` — every assertion above lives in the bin crate.
- **Per wave:** `mbx test --workspace` plus the two wasm32 builds (the composer and `theme.rs` are compiled into the wasm binary, so a `std`-only slip must fail there, not at the phase gate).
- **Phase gate (before `/gsd-verify-work`):** the six commands listed above.

### Wave 0 Gaps

- [ ] `ui/test_harness.rs` — `press_with(key, modifiers)` (Shift+Enter, Cmd+Enter), `type_text(&str)` (`Event::Text`), `drag(from, to)` (pointer press → moves → release), `rect_of(label) -> Option<Rect>` (node bounds, beside `label_center`). **Prove `drag` works on `Panel`'s resize handle first**; if it does not, fall back to injecting `egui::PanelState` through `insert_persisted` and treat the drag itself as manual.
- [ ] `ui/fixtures.rs` — `permission_resolved()` (a settled prompt with `decided_by` and without), `queued()` (a session with one queued message), `draft()` (a session with per-session drafts), `two_sessions()` (two apps, two session ids).
- [ ] `state.rs` — `SessionComposer`, `QueuedMessage`, `Persisted.panels` (+ frozen-blob test), `BottomTab`.
- [ ] `reducer.rs` — `ResolvedPermission`, the two-fold arms, the checkpoint clear.
- [ ] `app.rs` — `FocusRequest`/`FocusTarget`/`focus_token`, `composers` map, `request_focus`/`take_focus`.
- [ ] `ui/composer.rs` — `composer_id(session)`, the key decision, `CompletionPopup`, the queued line, the phone sizes.
- [ ] `ui/permission_prompt.rs` — `choices(&[PermissionDecision])`, the missing `status_line` arm.
- [ ] `editor_util::project_paths` — lifted from `ui_editor.rs:1011-1034`, with the finder repointed.
- [ ] `theme.rs` — `TERMINAL_SESSION`/`TERMINAL_EDITOR`, the phone `interact_size` step.
- [ ] No framework install needed — the harness, the fixtures and the scans already exist.

### Manual-Only Items

- **The queue's flush across a real turn** — a synthetic `SessionUpdated`/`SyncCheckpoint` proves the branch, not the race (Pitfall 4). Manual: send while a turn runs, watch the queued line, confirm an assistant reply follows without a second user action.
- **IME composition on a real platform** — the harness cannot emit `ImeEvent`s. Manual: type with a CJK IME, press Enter mid-composition, confirm it commits rather than sends, and that Shift+Enter still newlines after the commit.
- **Panel resize *feel*** — drag the terminal and the context panel to their limits, cross 900 px in both directions, restart, and confirm each class comes back at its own size and that 168/230 are the initial values.
- **Permission answered on another device** — answer from a second client and confirm this one shows the decision (and, honestly, no name), with no button left to press.
- **Visual legibility of `empty` / `mid-stream` / `permission-pending` at 390×844 in both themes** — the contrast matrix is already gated (FOUND-07); a settled card's tint, the queued line's colour and the popup's ground need an eye.
- **Browser build** — the roadmap's acceptance pattern requires a manual pass on desktop **and** browser for every screen phase (`.planning/ROADMAP.md:18`). The popup's positioning and the touch floor are the two things most likely to differ.

### Nyquist Check

Every requirement has at least one automated assertion whose failure is not satisfiable by a vacuous frame:

| Requirement | Automated | Non-vacuous because |
|-------------|-----------|---------------------|
| SESSION-04 | unit (reducer) + unit (label) + frame | the reducer test asserts the *decision value* survives and that a replayed log ends with zero open prompts; the frame test clicks a specific button and then asserts the settled meta line, which no unanswered render can produce |
| SESSION-05 | unit (keys) + unit (`submit_action`) + frame (popup accept) | the key test asserts the *buffer contents* after Shift+Enter (`\n` present) and `Send` absent, i.e. both halves; the popup test asserts the replaced word, not merely that the popup drew |
| SESSION-08 | unit (ids/defaults/serde round-trip) + frame (observed size) | the id test compares two produced `egui::Id`s; the frame test compares a number against `Persisted`, so a wrong default fails by value |
| SESSION-09 | frame × (5 states × 2 sizes × 2 themes) + the AccessKit walks | the phone-height walk asserts a minimum number of *checked* nodes (Pitfall 7), and the two-screen test asserts cross-instance state, which a single-mount render cannot fake |

No requirement is manual-only. Two behaviours are **partly** manual — the queue's live flush and IME — and both have an automated branch test plus a named manual script above.

## Sources

### Primary (HIGH — vendored source read this session, and four probes executed)

- `~/.cargo/registry/src/index.crates.io-*/egui-0.37.0/src/data/input/modifiers.rs` — `matches_logically` (`:211-220`), `matches_exact` (`:253-260`), `cmd_ctrl_matches` (`:300-325`)
- `…/egui-0.37.0/src/input_state/mod.rs` — `count_and_consume_key`/`consume_key` (`:711-745`), `pub events: Vec<Event>` (`:327`), `filtered_events` (`:926-932`), `InputState::default` (`:340-366`)
- `…/egui-0.37.0/src/widgets/text_edit/builder.rs` — `multiline` + default `return_key` (`:129-160`), `Event::Paste` (`:1259-1272`), `Event::Text` newline filter (`:1289-1298`), `return_key` insert (`:1321-1333`), IME arm (`:1382`)
- `…/egui-0.37.0/src/widgets/text_edit/completion.rs` — `Suggestion` (`:15-49`), `CompletionQuery` (`:52-69`), `CompletionOutput` (`:71-81`), `CompletionPopup::show` (`:240-404`), `consume_unmodified_key` (`:407-427`)
- `…/egui-0.37.0/src/widgets/text_edit/output.rs:1-30` — `TextEditOutput` fields
- `…/egui-0.37.0/src/containers/popup.rs` — `PopupAnchor` (`:24-64`), `Popup` builders (`:165-560`), show + Escape close (`:547-710`)
- `…/egui-0.37.0/src/containers/panel.rs` — `PanelState` load/store (`:43-65`), `default_size`/`size_range`/`exact_size` (`:372-410`), `show_collapsible` (`:454-520`), `show_switched` (`:566-700`), outer rect + state store (`:860-925`), resize response (`:887-902`), `outer_size` (`:1112-1125`), `id` (`:974-976`), splitter AccessKit node (`:1200-1216`)
- `…/egui-0.37.0/src/id.rs:80-100` — `Id::unique` with fixed seeds; `src/id_salt.rs:7-9` — `AsIdSalt` blanket impl
- `…/egui-0.37.0/src/style.rs:1568-1570` — stock `button_padding` / `interact_size`
- `…/emath-0.37.0/src/rect_align.rs:44-62` — `RectAlign::TOP_START`
- `…/egui-winit-0.37.0/src/lib.rs:548-569` — `command = ctrl` on non-mac (why Cmd+Enter tests must use `Modifiers::COMMAND`)
- `…/eframe-0.37.0/src/epi.rs` — `persist_egui_memory` default `true` (`:262-264`), `auto_save_interval` 30 s (`:237-239`), RON storage (`:1102-1123`); `src/native/epi_integration.rs:490-493` saves `Memory`; `src/native/winit_integration.rs:69` loads it
- **Executed probes** (throwaway `#[test]` in `bins/client/tests/`, run via `mbx test`, then deleted): `consume_key` modifier matrix; `TextEdit::multiline` newline behaviour with and without a prior consume; `CompletionPopup` accept / Shift+Enter pass-through / ArrowDown+Enter selection

### Primary (in-repo, read this session)

- `bins/client/src/ui_session.rs` — composer block (`:388-455`), permissions chrome (`:330-387`), transcript salt (`:271`), composer panel (`:246`), jump overlay (`:309-330`), `permission_label` (`:869-878`)
- `bins/client/src/ui/composer.rs` — `ComposerAction` (`:13-22`), the `TextEdit` (`:106-117`), queued line (`:78-85`), placeholder (`:165-174`)
- `bins/client/src/ui/permission_prompt.rs` — `answered` (`:63-69`), no-buttons-when-answered (`:99-101`), `choices` (`:103-112`), `status_line` (`:151-159`)
- `bins/client/src/app.rs` — fields (`:70-145`), `from_persisted` (`:191-250`), `apply_theme` key (`:262-290`), `close_session`/`select_session` (`:333-390`), `send_current_message` (`:395-425`), `handle_shortcuts` (`:460-515`), `persist_if_dirty` (`:621-634`), `frame_ui` (`:659-670`), `App::ui` (`:734-752`)
- `bins/client/src/reducer.rs` — `SessionState` (`:61-95`), permission arms (`:148-155`), `apply_history` (`:231-236`), `status`/`is_streaming` (`:238-261`), `upsert` (`:317-369`)
- `bins/client/src/state.rs` — `Persisted` (`:33-112`), `ContextTab` (`:164-187`), `FilesState` (`:305-330`), `PaletteState` (`:492-511`), `EditorState` (`:626-660`), `TerminalState` (`:833-852`)
- `bins/client/src/ui_main.rs` — panel mounting (`:36-170`), top-bar toggles (`:282-349`), mobile tabs (`:551-600`), route salt (`:621-633`), palette (`:1249-1345`), `palette_actions` (`:1350-1425`)
- `bins/client/src/ui_context.rs` — `context_tabs` (`:30-62`), `context_panel` + `×` (`:99-127`), `todo_panel` (`:129-160`)
- `bins/client/src/ui_editor.rs:1005`, `:1011-1034` — `finder_paths`, `collect_project_paths`
- `bins/client/src/editor_util.rs:154-173` — `rank_files`
- `bins/client/src/ui/test_harness.rs` — `Capture` (`:29-41`), `press` (`:94-112`), `click` (`:121-149`), `wheel` (`:160-192`), `label_center` (`:286-299`), `assert_drew` (`:312-331`), `assert_controls_are_labelled` (`:356-386`), `focus_label` (`:197-204`), `sizes` (`:251-258`)
- `bins/client/src/ui/fixtures.rs` — fixture list (`:101-160`), `seed_permission_pending` (`:292-303`), checkpoint builders (`:430-460`)
- `bins/client/src/ui/screen_tests.rs` — matrix (`:38-160`), session states (`:257-300`)
- `bins/client/src/ui/mod.rs:57-70`, `:80-558` — module list and the discipline scans a new file must satisfy
- `bins/client/src/theme.rs` — `space` (`:43-68`), `size` (`:86-102`), `is_phone_width` (`:453-455`), `apply`/spacing (`:871-918`)
- `bins/client/src/router.rs:45-140` — `LayoutClass`, `Router`
- `bins/client/Cargo.toml:24` — `eframe` with `persistence`
- `crates/protocol/src/event.rs` — `PermissionResolved` (`:52-68`), `PermissionPrompt` (`:104-117`), `PermissionDecision` (`:138-152`)
- `crates/protocol/src/api.rs:47-65` — `PostMessageRequest`/`PostMessageResponse`
- `bins/server/src/routes/messages.rs:40-97` — create + `maybe_start`
- `bins/server/src/routes/permissions.rs:17-33` — the `AuthContext` dropped before `broker.resolve`
- `bins/server/src/agent_support.rs:84-113`, `:190-300` — `set_session_status` event, `ask`, `decided_by: None`
- `bins/server/src/turn.rs:20-62`, `:159-176` — `maybe_start`/`active_sessions`/"left for the next turn", checkpoint
- `crates/agent/src/run.rs:133-147`, `:148-155` — `Active`/`Idle`, the local `messages` snapshot
- `bins/server/src/commands.rs:15-27` — `expand_slash_command`
- `docs/ui-design.md:104-105` (terminal heights, phone touch target), `:118-141` (§3 components), `:148-156` (§4.1), `:256-281` (§6 behaviour, §7 egui notes)

### Secondary (MEDIUM)

- `.planning/phases/03-session-transcript/03-RESEARCH.md` — the scroll salt and harness limits carried forward
- `.planning/phases/02-routing-layout-class-and-frame-test-harness/02-CONTEXT.md` — D-24…D-37
- `docs/decisions.md` — the copy fixes and the "only what exists" rule this phase extends

## Metadata

**Confidence breakdown:**
- Enter/Shift+Enter and the popup (F1, F2): **HIGH** — four executed probes plus the vendored source; the one residual uncertainty (a platform integration that reports modifier state differently for `Event::Key`) is covered by a Wave 0 test.
- Panel persistence (F3): **HIGH** on the mechanism (eframe source read end to end); **MEDIUM** on the recommended option A vs B split, which is A2.
- Permissions (F4): **HIGH** on the wire format, the fold and the replay order; **MEDIUM** only on what "shows who decided" may mean given A3.
- Send/queue (F5): **HIGH** on every field and on the absence of a server queue; **MEDIUM** on the flush trigger (A8).
- Hit targets and harness capability (F6): **HIGH** — sizes read from source, capability read from the harness itself.
- Pitfalls: **HIGH** for 1, 2, 5, 6, 7, 10 (read or executed); **MEDIUM** for 3, 4, 8, 9 (derived from ordering or from API shape, each with a named test).

**Research date:** 2026-11-18
**Valid until:** 2026-12-18 (stable — egui is pinned; `Persisted`'s shape is the only moving part, and the frozen-blob test pins it)

## RESEARCH COMPLETE
