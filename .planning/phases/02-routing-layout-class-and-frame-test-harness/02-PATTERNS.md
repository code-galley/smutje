# Phase 2: Routing, layout class and frame-test harness — Pattern Map

**Mapped:** 2026-11-17
**Files analyzed:** 16 (4 new, 12 changed/new-by-split)
**Analogs found:** 15 / 16 (only the AccessKit assertion has no codebase precedent — no `accesskit`/`widget_info` call exists anywhere in `bins/client/src` today)

Every analog path below is git-`ls-files`-tracked source under `bins/client/src/`; no gitignored mirror path is named.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|
| `bins/client/src/router.rs` *(new)* | state / router | request-response (per-frame derivation) | `state.rs:145-190` (`Dialog`, `ContextTab::label`) + `theme.rs:439-441` (`is_phone_width`) | exact for the enum shape, role-match for the derivation |
| `bins/client/src/ui/diff.rs` *(new)* | utility (parse) + component (paint) | transform → paint | `components.rs:275-496` (the code being moved) | exact — this is a move, not an invention |
| `bins/client/src/ui/test_harness.rs` *(new, `#[cfg(test)]`)* | test utility | batch (N passes → capture) | `ui/gallery.rs:711-811` (`lay_out`) | role-match — same primitives, new assertions |
| `bins/client/src/ui/fixtures.rs` *(new, `#[cfg(test)]`)* | test fixture data | static/transform | `ui/gallery.rs:33-41` (const fixture strings) + `reducer.rs:73` (`SessionState` derives `Default`) | role-match |
| `bins/client/src/ui/text.rs` *(new, implied by RESEARCH §5.2 step 3)* | utility | transform | `components.rs:224-273` (`format_*`, `shorten`, `first_line`, `role_label`, `platform_name`) | exact — pure moves |
| `bins/client/src/app.rs` | shell / state | request-response (frame) | itself, `app.rs:647-696` (`impl eframe::App for ClientApp::ui`) | exact |
| `bins/client/src/state.rs` | state | CRUD (enum narrowing) | itself, `state.rs:145-162` (`Dialog`) | exact |
| `bins/client/src/ui/mod.rs` | config (module list) + test (source scan) | — | itself, `ui/mod.rs:17-35` (module list) and `:48-405` (`mod discipline`) | exact |
| `bins/client/src/ui/gallery.rs` | component (test surface) | paint | itself, `gallery.rs:264-541` (sections) + `:711-811` (tests) | exact |
| `bins/client/src/ui_main.rs` | shell / controller | request-response | itself, `ui_main.rs:22-105` (`main_ui` panels) + `:504-512` (`central`) | exact |
| `bins/client/src/ui_session.rs` | controller | streaming | itself, `ui_session.rs:85-125` (`session_view`) | exact |
| `bins/client/src/ui_settings.rs` | controller | request-response | itself, `ui_settings.rs:165-215` (`settings_ui`, `Window` → route body) | exact |
| `bins/client/src/ui_context.rs` | controller | request-response | itself, `ui_context.rs:600-641` (`sync_file_ui` diff tab) | exact |
| `bins/client/src/ui_editor.rs` | controller | file-I/O | itself, `ui_editor.rs:1999-2061` (`live_diff_hunks_ui`) | exact |
| `bins/client/src/ui/primitives.rs` | component library | paint | itself, `primitives.rs:125-143`, `:198-213` | exact |
| `bins/client/src/components.rs` | utility + component (retired) | transform + paint | — (disappears; content moves per table below) | n/a |
| `bins/client/src/main.rs` | config | — | itself, `main.rs:6-25` | exact |

---

## Pattern Assignments

### `bins/client/src/router.rs` (state / router, per-frame derivation) — NEW

**Analogs:** `state.rs:145-162` for the enum shape and `Default`; `theme.rs:439-441` + `theme.rs:1634-1656` for the pure width function and its boundary test.

**Enum shape** (`state.rs:145-162`) — copy this derive set and the doc-comment-on-every-variant style. `ContextTab::label()` (`state.rs:180-190`) is the precedent for a `LayoutClass` companion accessor if one is needed:

```rust
/// Modal dialog currently open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dialog {
    /// No dialog.
    #[default]
    None,
    /// Create a project.
    CreateProject,
    ...
}
```

`Screen` must add `Hash` on top of that set (RESEARCH §3.2 — `AsIdSalt` is `Hash + Debug`, `id_salt.rs:7-9`), so:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Screen { #[default] Projects, Session, Settings, AgentChat, FirstRun }
```

**Pure derivation** (`theme.rs:437-441`) — same `#[must_use]`, same doc-comment naming the decision ID and the exact comparison:

```rust
/// Whether the window is narrow enough to take the phone step (D-07).
#[must_use]
pub fn is_phone_width(ctx: &egui::Context) -> bool {
    ctx.viewport_rect().width() < PHONE_WIDTH
}
```

`LayoutClass::from_width(width: f32) -> Self` is the context-free version of this: `< 600.0` → `Phone`, `< 900.0` → `Compact`, else `Desktop`. `PHONE_WIDTH` is `const PHONE_WIDTH: f32 = 600.0;` (`theme.rs:614`) — **private** to `theme.rs` today, so either make it `pub` and reuse it here, or restate the literal and let the frame test (`theme.rs:1638`) and the router test pin the same boundary. Do not invent a second exported constant name.

**Boundary test** (`theme.rs:1634-1656`) — the template for FOUND-02's test. Note it asserts *both* sides of the threshold and names the width in the failure message:

```rust
/// D-07: the phone step is +1 below 600 px and nothing at or above it,
/// and re-applying at the new width lands in the same frame.
#[test]
fn phone_width_flips_at_600() {
    let ctx = egui::Context::default();
    for (width, expected_phone) in [(599.0, true), (601.0, false)] {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 844.0),
                )),
                ..Default::default()
            },
            |_| {},
        );
        output.textures_delta.clear();
        assert_eq!(is_phone_width(&ctx), expected_phone, "width {width}");
        ...
    }
}
```

The router test needs no `Context::run_ui` at all — `from_width` takes `f32`. Use `[(599.0, Phone), (600.0, Compact), (899.0, Compact), (900.0, Desktop)]` (D-28 names 599/600 and 899/900) and assert exactly one class per width.

---

### `bins/client/src/ui/diff.rs` (utility + component, transform → paint) — NEW

**Analog:** `components.rs:275-496`. This is a relocation plus four documented fixes (RESEARCH §4.4), not new design.

**Row model to start from** (`components.rs:275-305`): drop `sign` (the kind is the sign) and drop `Note` (D-32 closes the list at five kinds; the plan must pick `no_newline: bool` on the row or a muted `Context` row and record it):

```rust
/// A parsed unified-diff line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub sign: char,
    pub text: String,
    pub kind: DiffKind,
}
```

**Parser skeleton to copy** (`components.rs:307-389`) — keep the `lines()` split (CRLF-safe per RESEARCH §4.4 p.5) and `parse_hunk_header`/`range_start` unchanged (`:391-405`); fix the statefulness (`--- `/`+++ ` only outside a hunk), reset counters per file, and treat `\ No newline…` as metadata:

```rust
#[must_use]
pub fn parse_unified(patch: &str) -> Vec<DiffLine> {
    let mut lines = Vec::new();
    let mut old = 0_u32;
    let mut new = 0_u32;

    for raw in patch.lines() {
        if raw.starts_with("@@") {
            if let Some((start_old, start_new)) = parse_hunk_header(raw) {
                old = start_old.saturating_sub(1);
                new = start_new.saturating_sub(1);
            }
            ...
```

**Paint function to move verbatim** (`components.rs:441-496`) — same signature shape, same `Frame`, same truncation, so the five call sites keep their appearance:

```rust
/// Renders a unified diff with line numbers and `+`/`-` markers.
pub fn render_diff(ui: &mut Ui, patch: &str, compact: bool, colors: &Colors) {
    let lines = parse_unified(patch);
    let lines = if compact { compact_context(lines) } else { lines };
    let font = mono_font(ui);
    let mut job = LayoutJob::default();
    job.wrap.max_width = (ui.available_width() - space::P8 * 2.0).max(120.0);
    ...
    Frame::new()
        .fill(colors.bg_raised)
        .stroke(Stroke::new(1.0, colors.border))
        .corner_radius(3)
        .inner_margin(theme::margin(space::P8))
        .show(ui, |ui| { ui.add(Label::new(job).selectable(true)); });
}
```

`MAX_DIFF_LINES = 3_000` (`components.rs:17`), `compact_context` (`:407-439`) and `mono_font`/`format_text` (`:498-…`) move with it. `show(ui, &rows, colors)` takes pre-parsed rows, so `render_diff`'s parse-inside-paint becomes the caller's job.

**Consumer test to mirror** (`ui/tool_card.rs:146-161`) — `count_changes` stays in the tool card but must match on `diff::DiffKind`:

```rust
#[test]
fn counts_ignore_headers_and_context() {
    let patch =
        "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,3 @@\n keep\n-gone\n+new\n+also";
    assert_eq!(count_changes(patch), (2, 1));
}
```

Add RESEARCH §4.3's invariant test beside it: `diffy::create_patch(a, b).hunks().len() == rows.iter().filter(|r| r.kind == DiffKind::Hunk).count()`.

**Call sites to repoint** (5 total, measured): `ui/tool_card.rs:111`, `ui_context.rs:551`, `ui_context.rs:632`, `ui_session.rs:690`, `ui_settings.rs:903`. All pass `self.persisted.compact_diffs` — that `bool` stays at the call site (RESEARCH §4.2).

---

### `bins/client/src/ui/test_harness.rs` (test utility, batch render) — NEW, `#[cfg(test)]`

**Analog:** `ui/gallery.rs:711-743` — the only working headless `run_ui` loop in the tree.

**Copy this shape, then extend it** (the two-frame loop, the explicit `set_fonts`, the `textures_delta.clear()` that stops epaint's drop panic):

```rust
fn lay_out(width: f32, height: f32, palette: &Colors) {
    let ctx = egui::Context::default();
    // The gallery paints the bundled faces by name, so the test installs the
    // same definitions the client installs at startup; without them every
    // named family is missing and the weight ladder cannot be laid out.
    ctx.set_fonts(theme::font_definitions());
    let mut gallery = Gallery::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(width, height),
        )),
        ..Default::default()
    };
    // Two frames: the first allocates ids and sizes, the second runs with
    // the scroll area and collapsing headers already sized.
    for _ in 0..2 {
        let mut output = ctx.run_ui(input.clone(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                gallery.show(ui, palette);
            });
        });
        output.textures_delta.clear();
    }
}
```

Differences the harness must add, each traceable to RESEARCH §2.4/§2.5:
- `ctx.enable_accesskit();` **after** `set_fonts`, before the first pass (otherwise `Capture::tree` is `None` and every accesskit assertion silently passes).
- `ctx.options_mut(|o| o.warn_on_id_clash = false);` — the debug painter's `"🔥 Double use…"` text would *raise* the text count and let a blank screen pass.
- **three** passes, not two (focus/tree settle, `id_next_frame` is one-frame delayed).
- `theme::apply(&ctx, choice, size, accent)` per theme instead of passing a `&Colors` — the harness renders the real route bodies, so the theme must be installed in the context.

The shape walk (RESEARCH §2.2) has no existing analog: recurse `Shape::Vec`, push `t.galley.job.text.clone()` on `Shape::Text`, collect into `BTreeSet<String>`. `Capture`'s field names are Discretion; D-35 fixes only the four counts. Follow the module-doc convention every `ui/` file uses (`ui/primitives.rs:1-5`, `ui/tabs.rs:1-5`): SPDX line, then a `//!` block naming the decision IDs.

**Failure-message convention to match** (`gallery.rs:788-799`): name the case in the panic text rather than letting an index panic speak.

---

### `bins/client/src/ui/fixtures.rs` (test fixture data) — NEW, `#[cfg(test)]`

**Analogs:** `ui/gallery.rs:33-41` (fixture strings as module consts) and the builder chains the gallery uses to construct components from plain data (`gallery.rs:264-541`).

```rust
/// A sample patch, small enough to read and large enough to show both signs.
const SAMPLE_PATCH: &str = "@@ -12,7 +12,8 @@\n fn main() {\n-    println!(\"hi\");\n+    println!(\"ahoy\");\n+    sail();\n }\n";
```

D-36 fixes the fixture *names* (`empty`, `mid_stream`, `permission_pending`, `settings`, …); the seeding depth is Discretion. Construct from plain structs only — `reducer::SessionState` derives `Default` (`reducer.rs:73`) so `SessionState { messages: vec![…], ..Default::default() }` works; `smutje_protocol::Message` (`crates/protocol/src/model.rs:268-285`) and `PermissionPrompt` (`crates/protocol/src/event.rs:120-132`) are plain structs with no constructors to fight. Fixtures must not use the terminal as their text source (RESEARCH §2.2 — `Shape::Callback` text is unreachable).

---

### `bins/client/src/ui/text.rs` (utility, transform) — NEW (implied by RESEARCH §5.2 step 3)

**Analog:** `components.rs:222-273` — pure moves, no signature changes.

```rust
/// Shortens text to at most `max` characters, ending in an ellipsis.
#[must_use]
pub fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max || max == 0 {
        return text.to_owned();
    }
    let mut shortened: String = text.chars().take(max.saturating_sub(1)).collect();
    shortened.push('…');
    shortened
}
```

Keep the char-vs-byte semantics: the existing test `shortening_counts_characters` pins `shorten("abcdef", 3) == "ab…"` (RESEARCH §5.2 note). Move `format_tokens`, `format_cost`, `format_bytes`, `first_line`, `role_label`, `platform_name`, `session_status_style` here.

---

### `bins/client/src/app.rs` (shell, request-response frame) — CHANGED

**Analog:** itself. The frame already has the shape D-24 needs — `poll_all` runs before any route draws, and no route owns session state:

```rust
impl eframe::App for ClientApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        ...
        self.poll_all(&ctx);
        self.handle_shortcuts(&ctx);
        self.apply_theme(&ctx, false);
        self.persist_if_dirty(frame);

        if self.is_authed() {
            self.main_ui(ui);
            self.dialogs_ui(&ctx);
            self.palette_ui(&ctx);
        } else {
            self.login_ui(ui);
        }
        self.toasts_ui(&ctx, self.now);
    }
}
```

Changes: add `pub router: crate::router::Router` beside `pub dialog: Dialog` (`app.rs:108-109`), initialise in `ClientApp::new` (`app.rs:152-…`), and let the router decide `main_ui`'s body. `Dialogs_ui` (`ui_main.rs:894-903`) loses its `Dialog::Settings` arm. The hand-rolled Esc branch at `app.rs:451-460` is the one to replace (`egui::Modal::should_close`, RESEARCH §1.6). **Do not** add any `close_session` (`app.rs:306`) call to a route transition.

---

### `bins/client/src/state.rs` (state, enum narrowing) — CHANGED

**Analog:** itself, `state.rs:145-162`. Delete exactly one variant and its doc comment:

```rust
pub enum Dialog {
    ...
    /// Settings.
    Settings,
    ...
}
```

D-26 supersedes ROADMAP's note (which said Phase 6) — remove it now. Nothing else in `Dialog` moves; `Dialog::Gallery` and `Dialog::Executors` stay.

---

### `bins/client/src/ui/mod.rs` (module list + source scan) — CHANGED

**Analog:** itself. Add to the module list at `ui/mod.rs:17-35`, keeping alphabetical placement:

```rust
pub mod composer;
...
pub mod diff;          // new
...
#[cfg(test)]
pub(crate) mod fixtures;
#[cfg(test)]
pub(crate) mod test_harness;
```

**The `components::` scan** goes in the existing `#[cfg(test)] mod discipline` (`ui/mod.rs:48-405`) and reuses `rs_files_under` (`:54-69`). Follow the module's own documented invariant (`:44-47`): *the needle is built with `concat!` from fragments, never written whole*. This is load-bearing — `mod.rs` lives inside `src/`, the scan's root.

Self-match gate + walk, copied from `no_strong_in_ui` (`:129-155`):

```rust
fn components_needle() -> String { concat!("components", "::").to_owned() }

#[test]
fn no_components_module_references() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");

    let scan_source = std::fs::read_to_string(src.join("ui").join("mod.rs"))
        .expect("read ui/mod.rs");
    assert_eq!(
        scan_source.matches(&components_needle()).count(), 0,
        "ui/mod.rs carries its own needle whole — rebuild it with concat!"
    );

    let mut offenders = Vec::new();
    for file in rs_files_under(&src) {
        let source = std::fs::read_to_string(&file).expect("read src source");
        for (index, line) in source.lines().enumerate() {
            if line.contains(&components_needle()) {
                offenders.push(format!("{}:{}: {}", file.display(), index + 1, line.trim()));
            }
        }
    }
    assert!(offenders.is_empty(), "…\n{}", offenders.join("\n"));
}
```

Root it at `src/` (not `src/ui/`) — 8 of the 10 offenders live outside `ui/` (RESEARCH §5.1). No allowlist once `components.rs` is gone.

---

### `bins/client/src/ui_main.rs` (shell, request-response) — CHANGED

**Analog:** itself. `main_ui` (`:22-105`) is already the panel-mounting site D-29 needs; the change is replacing `let narrow = ui.available_width() < 720.0;` (`:25`) with the router's layout class, and routing the central body.

Panel mounting today (`:27-105`, abridged to the load-bearing parts):

```rust
Panel::top("smutje-top")
    .exact_size(size::TOP_BAR)
    .frame(chrome_frame(&colors))
    .show(ui, |ui| self.top_bar(ui, narrow));
...
if self.left_open {
    Panel::left("smutje-left")
        .default_size(size::SIDEBAR)
        .size_range(190.0..=380.0)
        .resizable(true)
        .frame(sidebar::frame(&colors))
        .show(ui, |ui| self.sidebar(ui));
}
if self.right_open {
    Panel::right("smutje-right")
        .default_size(size::CONTEXT_PANEL)
        .size_range(300.0..=760.0)
        .resizable(true)
        .frame(side_panel_frame(&colors))
        .show(ui, |ui| self.context_panel(ui));
}
...
CentralPanel::default_margins()
    .frame(Frame::new().fill(colors.bg_app).inner_margin(theme::margin(space::P12)))
    .show(ui, |ui| self.central(ui));
```

Compact = `Panel::right("smutje-right").show_collapsible(ui, &mut self.right_open, |ui| self.context_panel(ui));` — `self.right_open` (`app.rs:126`) already exists, so no new state (RESEARCH §3.3). Phone = skip the `Panel::left` block and keep the existing `narrow` bottom-tab branch (`:42-55`).

**Route dispatch** (`:504-512`) — the line to replace, plus the id salt from RESEARCH §3.4:

```rust
fn central(&mut self, ui: &mut Ui) {
    if self.selected_session.is_some() {
        self.session_view(ui);
    } else if let Some(project) = self.selected_project_meta().cloned() {
        self.project_overview(ui, project);
    } else {
        self.welcome_ui(ui);
    }
}
```

becomes

```rust
ui.push_id(self.router.screen(), |ui| match self.router.screen() { … });
```

**Breadcrumb** (`ui_main.rs:118-155` via `ui/top_bar.rs:40-46`) is the back path (D-25): `TopBarAction::Crumb(_)` currently opens the sidebar; it must now set the screen. The last crumb *is* the current screen — `TopBar::new(&crumbs)` documents that (`top_bar.rs:62-65`).

---

### `bins/client/src/ui_settings.rs` (controller, request-response) — CHANGED

**Analog:** itself. `settings_ui(ctx)` (`:165`) is a `Window` over a live session; `Dialog::Settings` is set by `open_settings` (`:18-24`):

```rust
pub fn open_settings(&mut self) {
    self.dialog = Dialog::Settings;
    self.settings_data.category = SettingsCategory::Account;
    ...
}
```

Change `self.dialog = Dialog::Settings;` → `self.router.go(Screen::Settings);` and rewrite `settings_ui` as a route body taking `&mut Ui` instead of `&egui::Context`. The `Window::new("Settings")` wrapper (`:174-182`) goes; the inner `egui::Panel::left("settings-categories")` (`:198-210`) survives unchanged — RESEARCH §3.4 confirms `Panel` nesting inside a route works. The `narrow = viewport.width() < 640.0` (`:169`) threshold is one of the six to collapse (FOUND-02): keep the *branch* (combo box vs side panel) but derive it from `LayoutClass`, not a local `640.0`.

---

### `bins/client/src/ui_session.rs` / `ui_context.rs` / `ui_editor.rs` / `ui_login.rs` / `ui_terminal.rs` / `ui_executor.rs` (controllers) — CHANGED

These are the `components::` migration surface (59 / 40 / 25 / 21 / 17 / 9 / 6 references, RESEARCH §5.1) plus the `render_diff` call sites.

**The Colors pattern every one of them already uses** — no new convention, just keep it:

```rust
pub fn session_view(&mut self, ui: &mut Ui) {
    let colors = theme::colors(ui.ctx());
    ...
    let narrow = ui.available_width() < 540.0;   // ui_session.rs:107 — one of the six thresholds
```

`session_view` (`ui_session.rs:85`) becomes the `Screen::Session` body — callable from `main_ui`'s dispatch with no ownership change (D-24). Its `render_diff` call (`:690`) repoints to `ui::diff::show`.

`sync_file_ui` (`ui_context.rs:600-641`) is the session diff tab's diff renderer and shows the call-site shape the migration must preserve (`self.persisted.compact_diffs` stays a `bool` argument):

```rust
CollapsingHeader::new(RichText::new("patch").small().color(colors.text_muted))
    .id_salt(("sync-diff", &file.path))
    .default_open(true)
    .show(ui, |ui| {
        components::render_diff(ui, &file.patch, self.persisted.compact_diffs, colors);
    });
```

`live_diff_hunks_ui` (`ui_editor.rs:1999-2005`) keeps its signature and returns the same `Vec<(usize, bool)>`; only its body's data source moves to `diff::parse` (D-33): print this hunk's rows windowed to 6 lines instead of `hunk.new.lines().take(6)`.

---

### `bins/client/src/ui/primitives.rs` (component library, paint) — CHANGED

**Analog:** itself — this is where D-37's roles and labels land, because the constructors are here.

**The exact gap** (RESEARCH §1.3): these allocate with `Sense::click()` and are therefore focusable and already in the AccessKit tree, but with `Role::Unknown` and no label:

```rust
// primitives.rs:125-143 — Avatar: interactive, unlabelled
pub fn show(self, ui: &mut Ui, colors: &Colors) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(self.diameter, self.diameter), egui::Sense::click());
    ...
    response
}
```

```rust
// primitives.rs:198-213 — pill: interactive, unlabelled
        .response
        .interact(egui::Sense::click())
```

Same defect at `ui/sidebar.rs:177` (`row`), `ui/sidebar.rs:208` (`dashed_button`), `ui/top_bar.rs:222` (palette button), `ui/executor_option.rs:132` (`response.interact(Sense::click())`).

**The fix pattern** — `Response::widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label))` (RESEARCH §1.2), called on the response before returning it. For the selected tab (`ui/tabs.rs:36-40`) use `WidgetInfo::selected(Role::Tab, true, active, label)`, which is the one constructor that carries selection state:

```rust
let response = ui.add(
    egui::Button::new(RichText::new(*label).small().color(color))
        .fill(egui::Color32::TRANSPARENT)
        .stroke(Stroke::NONE),
);
```

Do **not** put it on `Role::Label` nodes — egui turns that label into `set_value`, so a naive `node.label().is_none()` check reads it as unlabelled (RESEARCH §1.2).

`chip`/`keycap`/`section` duplicates arrive here from `components.rs` (`:70`, `:211`, `:19`). Delete the old ones rather than re-exporting: `primitives::chip` (`:186`) and `primitives::keycap` (`:216`) are already identical.

---

### `bins/client/src/ui/gallery.rs` (test surface) — CHANGED

**Analog:** itself. Three edits:
1. Adopt the harness: replace `lay_out` (`:719-743`) with `test_harness::render…`, keeping the three existing tests' *coverage* (`:749-780`) — RESEARCH §2.5-6 warns the four FOUND-10 sizes include 900×900 and 390×844, i.e. both breakpoints, so assert per size and name the layout class in the failure message.
2. Add a "Diff" section beside `conversation` (`:402-514`) that draws the same `SAMPLE_PATCH` (`:34`) through `ui::diff::show` — this is what makes success criterion 5's "the gallery paints from the same module" true.
3. Keep the `group(ui, title, colors, add_contents)` helper (`:544-551`) for any new section.

---

### `bins/client/src/components.rs` (retired) — DELETED, content split

**No analog needed** — the destination per helper is RESEARCH §5.1's table. The moves that are *not* mechanical:

| Helper (`components.rs`) | Destination | Trap |
|---|---|---|
| `hint` `:31` | `primitives::hint` | 65 call sites — largest single edit after `render_diff` |
| `section` `:19` | `primitives::section_label` `:169` | compare visuals first; `section` uses `.strong()`, forbidden by FOUND-03's scan |
| `chip` `:70`, `keycap` `:211` | delete (duplicates of `primitives::chip` `:186` / `::keycap` `:216`) | — |
| `dot` `:81` | `primitives::StatusDot` + `StatusTone` | vocabulary change, not a rename |
| `parse_unified`, `DiffKind`, `DiffLine`, `compact_context`, `render_diff`, `mono_font`, `format_text` | `ui/diff.rs` | land first, alone (RESEARCH §5.2 step 1) |
| `emblem` `:39` | move to `primitives` | embeds the brand PNG — not `Avatar` |
| `shorten` `:258` | `ui/text.rs` | char semantics pinned by test |
| `clickable_row` `:154` | evaluate against `sidebar::row` (`:175`) | both allocate + click; may already be one pattern |

Delete `mod components;` from `main.rs:8` last. Land the `ui/mod.rs` scan after the deletion so it is green on its first run.

---

## Shared Patterns

### Colours reach a screen through one call
**Source:** `theme.rs:415-420`
**Apply to:** every route body and fixture-driven render
```rust
pub fn colors(ctx: &egui::Context) -> Colors {
    match ctx.theme() {
        Theme::Dark => dark().with_accent(accent(ctx), true),
        Theme::Light => light().with_accent(accent(ctx), false),
    }
}
```
Call sites do `let colors = theme::colors(ui.ctx());` (`ui_session.rs:86`, `ui_context.rs:460`, `ui_main.rs:24`). Components take `&Colors`, never `&Context`.

### Component constructor shape
**Source:** `ui/shell_block.rs:15-40`, `ui/executor_option.rs`, `ui/tool_card.rs:41-84`
**Apply to:** any helper moved out of `components.rs` and any new fixture-facing component
```rust
pub struct ShellBlock<'a> { command: &'a str, meta: Option<&'a str>, .. }

impl<'a> ShellBlock<'a> {
    #[must_use]
    pub const fn new(command: &'a str, output: &'a str) -> Self { .. }
    #[must_use]
    pub const fn meta(mut self, meta: &'a str) -> Self { .. }
    pub fn show(self, ui: &mut Ui, colors: &Colors) { .. }
}
```
`#[must_use] const fn` builders, then `show(self, ui, colors)`. `show` returning `Option<Response>` / `Option<usize>` / `Vec<…>` is the existing convention for "the caller may need the interaction" (`tool_card.rs:86`, `tabs.rs:25`, `ui_editor.rs:2005`).

### Id salting at the route root
**Source:** RESEARCH §3.4 (no current analog — the client has one screen)
**Apply to:** exactly one place, `ui_main.rs::central`
```rust
ui.push_id(self.router.screen(), |ui| match self.router.screen() { … });
```
Once per route. Salting individual components would break `Tabs`/`CollapsingHeader` cross-frame state. `Screen` needs `Hash + Debug` for `AsIdSalt`.

### Source-scan discipline
**Source:** `ui/mod.rs:44-69`
**Apply to:** the new `components::` scan, and to any scan a later plan in this phase adds
```rust
/// Invariant for every scan here: the needle is built with `concat!` from
/// fragments, never written whole — this module lives inside the tree it
/// walks, so a whole needle would count itself and no compliant tree could
/// ever pass.
```
Plus the self-match assertion (`:135-139`) and a `visited > 0` guard (`:273-276`).

### File header
**Source:** every file under `bins/client/src/` (e.g. `ui/tabs.rs:1-5`)
**Apply to:** every new file
```rust
// SPDX-License-Identifier: AGPL-3.0-or-later
//! <one line> (`docs/ui-design.md` §N).
```
`AGENTS.md` requires the SPDX line; `#[cfg(test)]` files carry it too (`ui/gallery.rs:1`).

### Verification
`mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings`, `mbx test -p smutje-client` per task; `mbx test --workspace` and `mbx build -p smutje-client --target wasm32-unknown-unknown` per plan. Never plain `cargo` (`AGENTS.md:12`). `test_harness`/`fixtures` must stay invisible to wasm.

---

## No Analog Found

| File / concern | Role | Data Flow | Reason |
|---|---|---|---|
| `Capture::assert_controls_are_labelled` body | test utility | — | No `accesskit`/`widget_info` call exists anywhere in `bins/client/src` (verified by grep). Build it from RESEARCH §1.4: walk `TreeUpdate.nodes`, `egui::accessibility::is_input(role)` for membership, `node.label()` (and `value()` for `Role::Label`) for the label. |
| `Capture::activate_by_keyboard` | test utility | — | No keyboard-driven test exists. Copy RESEARCH §1.5: feed `egui::Event::Key { key: Key::Tab, … }` through `RawInput.events`, several frames per press, then `Key::Enter` for the synthetic click (`context.rs:1758-1764`). |
| `Capture` shape walk (`Shape::Vec` recursion → `galley.job.text`) | test utility | — | The gallery test never inspects shapes. RESEARCH §2.2 gives the exact enum paths. |

## Discretion Items the Planner Should Pin in the Plan

These are open by D-28…D-37's Discretion list; the plan should name one answer each so tasks do not diverge:

- `LayoutClass` in `router.rs` vs `theme.rs` (RESEARCH recommends `router.rs`; `theme.rs` is already 1974 lines).
- Whether `PHONE_WIDTH` becomes `pub` or the literal is restated in `from_width`.
- Collapsed context panel at 720–900: `Panel::show_collapsible` with the existing `right_open` (recommended, zero new state) vs a separate overlay.
- `\ No newline at end of file` as `no_newline: bool` on the row vs a muted `Context` row.
- Harness module path is fixed (`ui/test_harness.rs`, ROADMAP); `fixtures.rs` beside it.
- `Router.previous` — needed only if a route has no crumb to fall back on (D-25 says the breadcrumb is the only way back).

## Metadata

**Analog search scope:** `bins/client/src/**` (49 tracked `.rs` files), plus `crates/protocol/src/model.rs`, `crates/protocol/src/event.rs` for fixture field lists.
**Files read:** 18 (full or targeted ranges) — `ui/mod.rs`, `ui/gallery.rs`, `ui/tool_card.rs`, `ui/primitives.rs`, `ui/tabs.rs`, `ui/top_bar.rs`, `ui/sidebar.rs`, `ui/executor_option.rs`, `ui/shell_block.rs`, `components.rs`, `app.rs`, `state.rs`, `theme.rs`, `theme/fonts.rs`, `ui_main.rs`, `ui_settings.rs`, `ui_session.rs`, `ui_context.rs`, `ui_editor.rs`, `reducer.rs`, `main.rs`.
**Tracked-source gate:** every analog path verified present in `git ls-files bins/client/src`; no mirror/runtime path used.
**Pattern extraction date:** 2026-11-17
