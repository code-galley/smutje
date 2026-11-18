# Phase 4: Session interaction and shell - Pattern Map

**Mapped:** 2026-11-18
**Files analyzed:** 14 (0 new modules required, 14 changed)
**Analogs found:** 14 / 14

Every analog path below is git-tracked source (`git ls-files` verified for all of them).
No new module is recommended: the queue lives in `state.rs`, the `@` source in
`editor_util.rs`, the `/` vocabulary in `ui_main.rs` (derived), and the key
decision in `ui/composer.rs`. Adding a `ui/queue.rs` or `ui/mention.rs` would
create a second vocabulary for state that already has a home (mirrors
Anti-Pattern "a second composer", `04-RESEARCH.md:635`).

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `bins/client/src/ui/composer.rs` | component + pure key classifier | request-response (key → `Submit`) + transform (`suggest`) | itself (builder chain + `show` + test mod) + `ui_main.rs::palette_ui` (key consumption over a filtered list) | exact (self) / role-match (palette) |
| `bins/client/src/ui_session.rs` | screen / chrome | request-response render + stream render | itself (`permissions_ui`, `composer_ui`, `session_view`) | exact |
| `bins/client/src/ui_main.rs` | shell / panel mounting | layout composition (mount) + command dispatch | itself (`main_ui`, `palette_actions`, `run_palette`) | exact |
| `bins/client/src/state.rs` | model / persisted config | persistence (serde blob), lenient | itself (`Persisted`, `deserialize_accent`, frozen-blob test) | exact |
| `bins/client/src/reducer.rs` | reducer / model | event-driven fold | itself (`apply` arms, `CompactionMarker` accumulation) | exact |
| `bins/client/src/app.rs` | controller / state owner | request-response + client-side queue | itself (`select_session`, `send_current_message`, `handle_shortcuts`) | exact |
| `bins/client/src/theme.rs` | config / tokens | transform (token → egui style) | itself (`size` mod, `apply`, `is_phone_width`) | exact |
| `bins/client/src/ui/permission_prompt.rs` | component | request-response (click → answer) | itself | exact |
| `bins/client/src/ui/test_harness.rs` | test utility | event injection | itself (`press`, `click`, `wheel`, `label_center`, `tab_until_focused`) | exact |
| `bins/client/src/ui/fixtures.rs` | test fixture | seed (data only) | itself (`Fixture`, `seed_permission_pending`) | exact |
| `bins/client/src/ui/screen_tests.rs` | frame test matrix | assertion | itself (`CASES`, `the_running_session_states_all_draw`) | exact |
| `bins/client/src/editor_util.rs` | utility (pure) | transform (fuzzy rank) | `ui_editor.rs::collect_project_paths` (the walk to lift) + its own `rank_files` | role-match |
| `bins/client/src/ui/text.rs` | utility (pure) | transform (label table) | itself (`session_status_style`) + `ui_session.rs::permission_label` (the table to move) | exact |
| `docs/decisions.md` | doc | — | its own append-only dated entry format | exact |

---

## Pattern Assignments

### 1. `ui/composer.rs` — the key decision and the popup (priority 1)

**Analog A (itself):** builder + `show` returning an action struct, `ui/composer.rs:13-33`, `71-119`.

The existing contract the planner must preserve and extend — `ComposerAction` is
the seam the screen reads; new outcomes (`queue`, `Submit`) belong in this shape,
not in `ui_session.rs`:

```rust
// ui/composer.rs:13-33
/// What the composer did this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ComposerAction {
    pub send: bool,
    pub pick_model: bool,
    pub pick_agent: bool,
}

pub struct Composer<'a> {
    text: &'a mut String,
    queued: Option<&'a str>,
    agent: &'a str,
    model: &'a str,
    prompt_style: bool,
    enabled: bool,
}
```

The widget call the popup must replace (`CompletionPopup::show` wraps this same
`TextEdit`), and the **AccessKit label declaration pattern** every new control
must copy (`widget_info` on the `response`, `ui/composer.rs:106-117`):

```rust
// ui/composer.rs:106-117
let response = ui.add_enabled(
    enabled,
    egui::TextEdit::multiline(self.text)
        .desired_rows(2)
        .frame(egui::Frame::NONE)
        .hint_text(placeholder(self.prompt_style))
        .desired_width(ui.available_width()),
);
response.widget_info(|| {
    egui::WidgetInfo::labeled(egui::Role::TextInput, enabled, "Message")
});
```

The queued line that must generalise to `message::meta_line` (`ui/composer.rs:78-85`):

```rust
// ui/composer.rs:78-85
if let Some(queued) = self.queued {
    ui.label(
        RichText::new(format!("Queued from {queued}"))
            .small()
            .color(colors.accent_tint_text),
    );
    ui.add_space(space::P2);
}
```

Pure-function-beside-the-component precedent (the unit-testable half, no frame):
`placeholder()` at `ui/composer.rs:166-174` with its test at `:176-192`.

**Analog B (the key/filter precedent):** `ui_main.rs::palette_ui`, `1249-1349`.
It consumes arrows/Enter at `ctx` level *before* the field is added and keeps a
`selected` index clamped to `count` (`1255-1282`) — that is the shape the
`popup_was_open` gate and the `/` index reset must follow, except the popup
consumes its own keys (research Fact 1/Fact 2, `04-RESEARCH.md:112-134`,
`169-193`).

**Do not copy:** `ui_session.rs:416-427`'s `consume_key(Modifiers::NONE, Enter)`
and the `ends_with('\n')` pop (`:419-424`) — they eat Shift+Enter (Pitfall 1).

### 2. `ui/permission_prompt.rs` — props and the "waiting" lie (priority 2)

**Analog:** itself. Props to extend, `ui/permission_prompt.rs:39-76`:

```rust
// ui/permission_prompt.rs:39-48
pub struct PermissionPrompt<'a> {
    title: &'a str,
    reason: &'a str,
    /// Who answered, if anybody has.
    answered_by: Option<&'a str>,
    answer: Option<PermissionAnswer>,
    compact: bool,
}
```

The no-buttons-when-answered gate (`:99-101`) and the hardcoded choice table
(`:103-112`) — the table becomes a `choices(&[PermissionDecision])` builder and
the labels move to one `ui::text` table:

```rust
// ui/permission_prompt.rs:99-112
if self.answer.is_some() {
    return;
}

let choices: &[PermissionAnswer] = if self.compact {
    &[PermissionAnswer::Once, PermissionAnswer::Deny]
} else {
    &[PermissionAnswer::Once, PermissionAnswer::Session,
      PermissionAnswer::Always, PermissionAnswer::Deny]
};
```

The exact defect (`:151-159`) — the last arm swallows `(None, Some(answer))`,
which is what today's server produces (`decided_by: None`):

```rust
// ui/permission_prompt.rs:153-159
pub fn status_line(answered_by: Option<&str>, answer: Option<PermissionAnswer>) -> String {
    match (answered_by, answer) {
        (Some(who), Some(answer)) => format!("{} by {who}", answer.label()),
        (Some(who), None) => format!("answered by {who}"),
        (None, _) => "waiting · any editor can answer".to_owned(),
    }
}
```

Test shape to add beside it: `ui/permission_prompt.rs:165-176`
(`an_unanswered_prompt_says_who_may_answer` is the negative that must stay true).

### 3. `ui_main.rs` — panel mounting, ids, terminal height (priority 3)

**Analog:** itself. The three mounts to re-key, `ui_main.rs:82-120`:

```rust
// ui_main.rs:97-120
if !compact && self.right_open {
    Panel::right("smutje-right")
        .default_size(size::CONTEXT_PANEL)
        .size_range(300.0..=760.0)
        .resizable(true)
        .frame(side_panel_frame(&colors))
        .show(ui, |ui| self.context_panel(ui, false));
}
if self.terminal.open {
    Panel::bottom("smutje-terminal-panel")
        .default_size(280.0)          // ← 168 session / 230 editor (§2.3)
        .size_range(120.0..=520.0)
        .resizable(true)
        .frame(/* … */)
        .show(ui, |ui| self.terminal_panel(ui));
}
```

The id salt is the whole per-class requirement: the tuple goes where the string
literal is, `Panel::bottom(("smutje-terminal-panel", class, role))` — same
mechanism as the already-salted scroll area in §5 and the route root below.
Panel mounting is decided only by `LayoutClass` (`ui_main.rs:31-42`, D-28/D-29);
the Phone branch mounts `smutje-mobile-tabs` + `smutje-status` and never the
terminal panel — the bottom-panel `Terminal|Problems` tabs replace nothing there.

The route-root salt that already exists and is the precedent for salting:
`ui_main.rs:621-633`:

```rust
// ui_main.rs:621-633
fn central(&mut self, ui: &mut Ui) {
    let screen = self.router.screen();
    ui.push_id(screen, |ui| match screen {
        Screen::Projects => self.projects_route(ui),
        Screen::Session => self.session_route(ui),
        // …
    });
}
```

Collapse writers to route through `Persisted` (they exist, only persistence is
missing): top-bar `RIGHT`/`TERM` at `ui_main.rs:319-349`, context `×` at
`ui_context.rs:100-116`.

### 4. `state.rs` — `Persisted` and the lenient-deserializer pattern (priority 4)

**Analog:** itself, Phase 1's accent field. The whole shape to copy for new
panel/queue/draft fields — `#[serde(default)]` on the struct, a hand-written
`Default`, and a `deserialize_with` for anything that could come from a different
build (`state.rs:29-72`):

```rust
// state.rs:29-48
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Persisted {
    pub server_url: String,
    // …
    /// Deserialized leniently: a blob from a build that names an unknown
    /// swatch degrades to the default instead of failing the whole blob and
    /// dropping the stored token with it (T-01-04).
    #[serde(default, deserialize_with = "deserialize_accent")]
    pub accent: AccentSwatch,
```

```rust
// state.rs:98-106
fn deserialize_accent<'de, D>(deserializer: D) -> Result<AccentSwatch, D::Error>
where D: serde::Deserializer<'de> {
    Ok(AccentSwatch::deserialize(deserializer).unwrap_or_default())
}
```

The frozen-blob test to mirror (it asserts the *rest* of the blob survives, not
just the new field) — `state.rs:883-909`:

```rust
// state.rs:890-908
#[test]
fn legacy_settings_without_an_accent_load() {
    let legacy = r#"{"server_url": "https://example.invalid", "token": "tok-123",
                     "theme": "light", "font_size": 14.0}"#;
    let persisted: Persisted = serde_json::from_str(legacy).expect("legacy blob loads");
    assert_eq!(persisted.token, "tok-123");
    assert_eq!(persisted.accent, AccentSwatch::Rust);
    // …
}
```

New shapes (`PanelPrefs` per `LayoutClass`, `SessionComposer { draft, queue }`,
`QueuedMessage`) are plain data structs with `Default`, declared in this file;
`Persisted` gains only the panel/collapse map. Non-persisted per-run state stays
on `ClientApp` — the comment at `app.rs:77-81` states the rule ("a scroll
position belongs to the mounted view, and `Persisted` is the device's
preferences").

### 5. `ui/test_harness.rs` — what each new helper must mirror (priority 5)

**Analog:** itself. Pass-count discipline is the load-bearing part of every
helper; a new helper that guesses its pass count produces a test that passes on
a slow machine.

- `press` — 3 passes, key on pass 0, `Modifiers::NONE` hardcoded
  (`test_harness.rs:94-112`). The new `press_with(key, modifiers)` is this
  function with the modifiers hoisted to a parameter; the comment "Focus lands
  on the frame *after* the key" must stay.
- `click` — 4 passes: move+press together, release alone (the frame where
  `clicked()` is true), then settle (`:114-149`).
- `wheel` — pointer move first (the area only consumes when
  `rect_contains_pointer`), then `TouchPhase::Start` + `Move` so the delta is
  applied in one frame (`:151-192`).
- `label_center` — topmost node whose `label()` **or** `value()` matches; returns
  a *centre* (`:269-299`). `rect_of(label)` is the same filter returning the
  `Rect`; keep the "label or value" rule or role-`Label` text is unreachable.
- `tab_until_focused` — currently **private to the test module** (`:563-586`);
  promote to a `Harness` method, same body, same `None`-on-failure contract.
- `settle`/`render`/`render_with` — `render_with` is the two-mounted-screen test's
  seam (`:218-225`); Pitfall 8 says two `ClientApp`s inside one closure.
- Coverage guard to copy in the phone-height test: count the checked nodes and
  assert `> 0` (`:540-545`), and exclude exactly `Role::ScrollBar` and
  `Role::Splitter` by name (Pitfall 7).

```rust
// test_harness.rs:286-299 (label_center — the filter rect_of reuses)
pub fn label_center(&self, label: &str) -> Option<Pos2> {
    let tree = self.tree.as_ref()?;
    tree.nodes.iter()
        .filter(|(_, node)| node.label() == Some(label) || node.value() == Some(label))
        .filter_map(|(_, node)| node.bounds())
        .map(|bounds| Pos2::new(
            ((bounds.x0 + bounds.x1) * 0.5) as f32,
            ((bounds.y0 + bounds.y1) * 0.5) as f32))
        .min_by(|l, r| l.y.total_cmp(&r.y))
}
```

### 6. `ui_main.rs::palette_actions()` — the `/` derivation source (priority 6)

**Analog:** itself. Every client-local command is already enumerated here and
already dispatched by `run_palette`; `/` must be a projection of this list, not a
second list. Shape (`ui_main.rs:1516-1541`):

```rust
// ui_main.rs:1516-1541
#[derive(Debug, Clone)]
struct PaletteAction { label: String, hint: String, kind: PaletteActionKind }

#[derive(Debug, Clone)]
enum PaletteActionKind {
    Project(ProjectId), Session(SessionId), NewProject, NewSession, Refresh,
    FocusInput, Files, Diff, Sync, ToggleLeft, Settings, AgentChat, FirstRun,
    Gallery, Executors, Logout,
}
```

Builder + dispatcher (`ui_main.rs:1351-1445` builds, `:1447-1487` dispatches).
Add `slash: Option<&'static str>` to `PaletteAction` on the command-kind entries
only (project/session entries are not commands). The totality test lands in the
existing `#[cfg(test)] mod tests` at `ui_main.rs:1596-1660`, which already
reaches a private `PaletteActionKind` via `use super::*` — a `/`-name →
`run_palette`-arm assertion therefore belongs in this file, not in
`ui/composer.rs`, unless `PaletteActionKind` is made `pub(crate)`.

Note the trap: the palette's own key handling uses
`consume_key(Modifiers::NONE, …)` (`ui_main.rs:1255-1260`) — fine for a modal
list, wrong for the composer's send path.

### 7. `ui_session.rs` — composer placement, salted ids, resolved cards

**Analog:** itself. The chrome order (D-41) and the composer's panel, which must
keep its position but route through `ui::composer` and gain a salted id
(`ui_session.rs:240-254`):

```rust
// ui_session.rs:240-254
// D-41: the prompt is chrome outside the scroll area, pinned above the
// composer, because the one thing a user must answer cannot be
// something they have to hunt for.
self.permissions_ui(ui, &colors);

Panel::bottom("smutje-composer")        // → ("smutje-composer", session_id)
    .resizable(false)
    .frame(Frame::new().fill(colors.bg_panel) /* … */)
    .show(ui, |ui| self.composer_ui(ui, &colors));
```

The code to **delete** (the broken copy) — key handling, the newline pop and the
single-reader focus bool, `ui_session.rs:408-442`:

```rust
// ui_session.rs:408-442
let ime_active = ui.input(|input| { /* ImeEvent Preedit/Commit */ });
let plain_enter = !ime_active
    && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
if plain_enter {
    if self.composer.ends_with('\n') { self.composer.pop(); /* … */ }
    if !self.composer.trim().is_empty() && self.send_pending.is_none() {
        self.send_requested = true;
    }
}
let response = ui.add(TextEdit::multiline(&mut self.composer) /* … */);
if self.focus_composer {          // ← the one reader; becomes take_focus(target)
    response.request_focus();
    self.focus_composer = false;
}
```

The hand-rolled permission card to replace with the component
(`ui_session.rs:330-386`), and the label table to move out
(`ui_session.rs:869-878`):

```rust
// ui_session.rs:869-878
fn permission_label(decision: PermissionDecision) -> &'static str {
    match decision {
        PermissionDecision::AllowOnce => "Allow once",
        PermissionDecision::AllowSession => "Allow session",
        PermissionDecision::AllowAlways => "Allow always",
        PermissionDecision::DenyOnce => "Deny once",
        PermissionDecision::DenySession => "Deny session",
        PermissionDecision::DenyAlways => "Deny always",
    }
}
```

The already-correct salted transcript id is the pattern to extend to the
composer: `ScrollArea::vertical().id_salt(("transcript", session_id))`
(`ui_session.rs:270-273`), with the "two mounted transcripts" rationale in the
comment at `:262-266`. The flush point is `poll_session`
(`ui_session.rs:52-110`), where every other promise is polled.

### 8. `reducer.rs` — `resolved`, the queue's trigger, and the fold

**Analog:** itself. The two arms to change (`reducer.rs:148-155`) — note `..`
currently discards `decision` **and** `decided_by`:

```rust
// reducer.rs:148-155
EventPayload::PermissionAsked { prompt } => {
    self.permissions.retain(|p| p.request_id != prompt.request_id);
    self.permissions.push(prompt);
}
EventPayload::PermissionResolved { request_id, .. } => {
    self.permissions.retain(|p| p.request_id != request_id);
}
```

Add `resolved: Vec<ResolvedPermission>` to `SessionState` beside `permissions`
(`reducer.rs:61-95`, doc-comment-per-field style), and clear it in the
`SyncCheckpoint` arm (`:202-216`) — the same arm that already sets
`streaming = false`, i.e. the "turn is over" point the flush keys on.

The two predicates the submit decision must reuse, never re-derive
(`reducer.rs:238-261`):

```rust
// reducer.rs:238-261
pub fn status(&self) -> SessionStatus {
    self.session.as_ref().map_or(SessionStatus::Active, |s| s.status)
}
pub fn is_streaming(&self) -> bool {
    self.streaming && self.status() == SessionStatus::Active
}
```

`status()` defaulting to `Active` is itself Pitfall 3's trap: the submit function
needs "is the session *known*" (`self.session.session.is_some()`), not
`status()` alone. Accumulator precedent for a Vec (append, bound, clear):
`compacted`/`CompactionMarker` (`reducer.rs:44-59`, `:176-185`).

### 9. `app.rs` — `FocusRequest`, the composers map, composer-scoped Cmd+Enter

**Analog:** itself. Fields to add beside their neighbours (`app.rs:90-97`):

```rust
// app.rs:90-97
/// Composer contents.
pub composer: String,
// …
/// Request keyboard focus for the composer next frame.
pub focus_composer: bool,
/// Set by the send shortcut.
pub send_requested: bool,
/// Text currently in flight, restored if sending fails.
pub pending_send_text: Option<String>,
```

`FocusRequest { target, token }` replaces `focus_composer`; `request_focus` /
`take_focus` go next to the other small app helpers (`app.rs:289-335`:
`set_credentials`, `toast*`, `note_error`). The three writers that must call
`request_focus(FocusTarget::SessionComposer)` instead of assigning the bool:
`ui_session.rs:439-442` (now a read), `ui_terminal.rs:296-305`,
`ui_editor.rs:750-760`, `ui_main.rs:1454-1457` (the `FocusInput` arm).

`select_session` (`app.rs:373-415`) is where the draft/queue swap goes — it
already saves per-session state:

```rust
// app.rs:377-384
if let Some(previous) = self.selected_session {
    self.session_cache.insert(previous, self.session.clone());
}
self.close_session();
self.selected_session = Some(session_id);
```

`close_session` (`app.rs:338-348`) clears `composer` — it must swap through
`composers`, not clear the buffer. `send_current_message` (`app.rs:418-438`) is
the single send site the queue and `Submit` route through; it already records
`pending_send_text` and clears optimistically.

The shortcut to make composer-scoped (`app.rs:510-516`) — note it uses the same
logical-match `consume_key` and fires from anywhere in the app:

```rust
// app.rs:510-516
let send = ctx.input_mut(|input| {
    input.consume_key(Modifiers::COMMAND, Key::Enter)
        || input.consume_key(Modifiers::CTRL, Key::Enter)
});
if send && self.selected_session.is_some() && !self.composer.trim().is_empty() {
    self.send_requested = true;
}
```

`owns_escape()` (`app.rs:462-470`) must **not** gain the mention popup — the
popup closes itself on `key_pressed(Escape)` without consuming (research
Fact 2's Escape-ownership note, `04-RESEARCH.md:195`).

### 10. `theme.rs` — the phone step at one site

**Analog:** itself. Token block (`theme.rs:86-102`) — `TOUCH_TARGET = 44.0` and
`PHONE_BUTTON = 48.0` already exist; new `TERMINAL_SESSION = 168.0` /
`TERMINAL_EDITOR = 230.0` belong in this same `size` module.

The one-line lever (`theme.rs:911-919`) inside `apply`, which `app.rs:271-287`
already re-runs when `is_phone_width(ctx)` flips:

```rust
// theme.rs:911-919
style.spacing.item_spacing = vec2(space::P8, space::P4);
style.spacing.button_padding = vec2(space::P8, space::P4);
style.spacing.interact_size = vec2(space::P24, space::P24);   // ← y → TOUCH_TARGET on phone
style.spacing.indent = space::P16;
```

`is_phone_width` (`theme.rs:453-455`) delegates to `LayoutClass::from_width` —
the anti-pattern in `04-RESEARCH.md:640` forbids an `available_width()` threshold
in the composer; the class is the only owner.

Hand-painted targets that bypass `interact_size` need their own floor, using the
same `if is_phone_width { size::TOUCH_TARGET } else { … }` shape; the enumerable
list is `04-RESEARCH.md:416-429` (context tab chips `ui_context.rs:30-61`, the
`×` at `:108`, the jump overlay `ui_session.rs:309-326`, header buttons,
`primitives::primary_button`/`danger_button` at `ui/primitives.rs:205-223`, and
the palette rows at `ui_main.rs:1324`).

### 11. `ui/fixtures.rs` — new named states

**Analog:** itself. `Fixture` is a name + a seed function; `app()` is the only
constructor (`fixtures.rs:58-73`):

```rust
// fixtures.rs:58-73
pub struct Fixture {
    pub name: &'static str,
    seed: fn(&mut ClientApp),
}
impl Fixture {
    pub fn app(&self) -> ClientApp {
        let mut app = ClientApp::from_persisted(Persisted::default());
        (self.seed)(&mut app);
        app
    }
}
```

New fixtures `permission_resolved`, `queued_message`, `draft`, `two_sessions`
follow this seed shape (`fixtures.rs:292-305` is the model — build on
`seed_mid_stream`, set one field, adjust the session status). Data only: the doc
header at `:1-12` forbids seeding the terminal, and fixtures must stay
`#[cfg(test)]`-invisible to wasm (`ui/mod.rs:40-45`).

### 12. `ui/screen_tests.rs` — the session state table

**Analog:** itself. Two shapes to extend: the `Case`/`CASES` table (`:32-67`) and
the per-state loop that already covers five session states in one test
(`:249-295`):

```rust
// screen_tests.rs:269-294
for (fixture, signature, min) in [
    (fixtures::empty(), "No session is open.", shell_floor - 1),
    (fixtures::mid_stream(), "Add retries to the push path.", shell_floor + 2),
    (fixtures::permission_pending(), "Run the test suite?", shell_floor + 2),
    // …
] {
    let case_name = format!("{} Session 1440×900 Desktop {theme:?}", fixture.name);
    Harness::render(&fixture, Screen::Session, size, theme)
        .assert_drew(&case_name, min, &[signature]);
}
```

The 6-state × 2-theme × 2-size table generalises this loop; the floor comes from
`floor(size, theme)` (`:123-127`) and the "every screen exactly once" guard
(`:218-247`) is the precedent for a "every required session state appears once"
assertion. `assert_drew` matches **substrings** (`test_harness.rs:304-331`).

### 13. `editor_util.rs` — the `@` candidate walk

**Analog:** `ui_editor.rs::collect_project_paths` (`ui_editor.rs:1011-1034`) —
lift as `pub fn project_paths(files: &FilesState) -> Vec<String>`; the input type
is `state::FilesState` (`state.rs:303-320`, `root: Option<FileTree>`,
`dirs: HashMap<String, FileTree>`):

```rust
// ui_editor.rs:1027-1033
let mut paths = Vec::new();
if let Some(root) = &self.files.root {
    walk(&root.entries, &self.files.dirs, &mut paths);
}
paths.sort();
paths.dedup();
paths
```

It lands beside `rank_files` (`editor_util.rs:152-173`), which is already the
workspace's one fuzzy ranker — `mention_suggestions` is
`rank_files(query, &paths).into_iter().take(50)`.

### 14. `ui/text.rs` — one label table

**Analog:** itself. `session_status_style` (`ui/text.rs:108-118`) is the house
pattern for a label+colour table with a doc comment and a pure signature; the
module already imports `smutje_protocol` (`:13`), so `permission_decision_label`
needs no new import and no new module:

```rust
// ui/text.rs:108-118
#[must_use]
pub fn session_status_style(status: SessionStatus, colors: &Colors) -> (&'static str, Color32) {
    match status {
        SessionStatus::Active => ("WORKING", colors.accent),
        // …
    }
}
```

### 15. `docs/decisions.md`

Append-only, `## YYYY-MM-DD — <claim as a sentence>` followed by bullets that each
state the decision, the reason, and the test that pins it. The tail of the file
(`docs/decisions.md`, `2026-11-17 — The composer advertises only what exists`) is
the model: it names the deviation, the file/line it deviates from, and the test
name. Phase 4 owes entries for: 168/230 terminal heights, `/`-from-palette, phone
floor via `interact_size`, `resolved` cleared at `SyncCheckpoint`, flush on
`SyncCheckpoint` with `Idle` fallback, `FocusRequest`, and the A3
decided-by-absence reading.

---

## Shared Patterns

### Id salting (apply to every text edit, panel and scroll area this phase touches)
**Source:** `ui_session.rs:270-273` (`id_salt(("transcript", session_id))`) and
`ui_main.rs:621-633` (`push_id(screen)`).
**Rule:** the salt carries `Screen` (already done at the route root), the session
id where a second session view can mount, and `LayoutClass` where the panel
survives a restart. `ui/screen_tests.rs`/`test_harness` disable egui's id-clash
warning (`test_harness.rs:65`), so a missing salt fails silently — the only proof
is a two-mounted-screens assertion.

### AccessKit labelling (apply to every new control)
**Source:** `ui/composer.rs:115-117` (`response.widget_info(|| WidgetInfo::labeled(...))`).
`assert_controls_are_labelled` (`test_harness.rs:356-386`) fails any focusable
node with `Role::Unknown` or no name, so a hand-painted control must declare
both.

### Pure-logic-beside-the-component (apply to submit decision, suggest, labels)
**Source:** `ui/composer.rs:166-192` (`placeholder` + test), `ui/text.rs:108-118`.
The popup's `suggest` half and the `Submit` decision must be `#[must_use]`-free
plain functions testable without a `Context`; only the wiring needs a frame
(`04-VALIDATION.md:74`).

### Error/absence copy (apply to every new empty or failed state)
**Source:** `ui_session.rs:232-238` (`notice_banner` when a permission is
expected but absent) and `ui_main.rs:649-661` ("No session is open.").
An absence is a sentence naming what is missing, never a disabled control. The
`@` popup's empty state must say "no loaded file matches" (research A6).

### Phone hit floor (apply to all new/edited controls)
**Source:** `theme.rs:913` for stock widgets; `size::TOUCH_TARGET`
(`theme.rs:97`) for hand-painted rects; the 44 px `min_size` precedent at
`ui_main.rs:585`.

---

## No Analog Found

None. Every file this phase touches already exists and carries its own precedent;
the genuinely new logic (submit decision, client-side queue, panel-prefs blob)
has an in-file shape to copy as noted above.

## Metadata

**Analog search scope:** `bins/client/src` (all 24 top-level modules + `ui/`),
plus `docs/decisions.md`. No server, protocol or crate work is in scope.
**Files scanned:** 22 (the 14 above plus `ui/message.rs`, `ui/primitives.rs`,
`ui/mod.rs`, `ui_context.rs`, `ui_editor.rs`, `ui_editor.rs::collect_project_paths`,
`ui/text.rs`, `ui_main.rs::tests`).
**Tracked-source check:** `git ls-files` verified for every analog path named.
**Pattern extraction date:** 2026-11-18
