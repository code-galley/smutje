# Phase 2: Routing, layout class and frame-test harness — Research

**Researched:** 2026-11-17
**Domain:** egui 0.37 / eframe 0.37 client architecture — routing, responsive layout class, AccessKit, headless frame capture, unified-diff presentation
**Confidence:** HIGH for the egui/AccessKit API facts (read from the vendored 0.37.0 source this session); MEDIUM for the diff-parser edge cases (documentation-backed, not probed against fixtures yet)

## User Constraints (from CONTEXT.md)

### Locked Decisions

- **D-24:** A full-screen destination replaces the whole screen, and the session behind it keeps consuming its event stream. Scroll position, composer draft, panel sizes and any in-flight turn survive the swap and are restored on return. No screen owns session state or tears it down on entry. — **Reversibility:** costly — undoing it means giving every screen its own state and teaching the session to pause, which touches the event reducer and every frame test.
- **D-25:** The top-bar breadcrumb is the only way back from a full-screen destination. No Back button, no second navigation vocabulary; the current screen is the last crumb. This keeps the deviation already recorded in `docs/decisions.md`.
- **D-26:** `Screen` carries all five routes in this phase (`Projects`, `Session`, `Settings`, `AgentChat`, `FirstRun`). `Screen::Settings` renders today's settings content moved out of `Dialog::Settings`, and that dialog variant is deleted **now**, not in Phase 6 — one destination, no duplicate vocabulary. Phase 6 rebuilds the content inside the same route.
- **D-27:** Esc dismisses the topmost modal (create project, new session, confirm undo, permission prompt) and nothing else. It never navigates, so it cannot drop a half-typed form or a running turn.
- **D-28:** `LayoutClass::from_width(w)` is a pure per-frame derivation: `< 600` → Phone, `< 900` → Compact, otherwise Desktop. No cached field, no resize-event plumbing, no persistence; the frame test asserts 599/600 and 899/900 directly.
- **D-29:** Compact collapses the right context panel (Files / Diff / jj log / Todo) to its tab strip; the sidebar and the bottom panel keep their size. Phone additionally hides the sidebar and turns the bottom panel into a sheet. Desktop is unchanged. One drop per breakpoint, in that order.
- **D-30:** The layout class decides **which panels are mounted, not how tight they are**. Type scale, gutters and row heights stay the Phase 1 values at every class. Compact density is a Phase 5 (Agent chat focus mode) concern and must not become a second global geometry input.
- **D-31:** Between 720 and 900 px the context panel is collapsed but still opens as an overlay over the main column. Today's 720 boundary therefore becomes *inline vs overlay*, not *present vs gone* — nothing is unreachable at 800 px. This is the user-visible consequence the roadmap asked to be manually checked.
- **D-32:** `ui/diff.rs` owns both halves: `parse(text) -> Vec<DiffRow>` and `show(ui, &rows, colors)`. `DiffRow { kind: Context | Add | Del | Hunk | File, old_no: Option<u32>, new_no: Option<u32>, text: String }` — flat unified rows, one parse pass. The tool card, the session diff tab, the editor hunk view and the gallery all consume it; nothing else parses a patch.
- **D-33:** The editor keeps its side-by-side layout and derives both gutters from the same rows (`old_no` left, `new_no` right); the hunk toolbar's counts come from the same rows. One parser, two presentations — the editor owns no second parse of its own buffer.
- **D-34:** `components.rs` is retired **in this phase**, not frozen: every helper a screen still uses is replaced by the `ui/` equivalent or moved into `ui/`, its call sites are migrated in the same change, and a source scan fails on a new `components::` reference. FOUND-11's "migrated rather than duplicated".
- **D-35:** The harness returns a capture — shape count, text-galley count, widget count, and the sorted list of visible strings — and a screen test fails on zero shapes **and** on fewer than its declared minimum of distinct galley texts. A panel that paints only a border fails; no rasteriser and no screenshot diffing is involved.
- **D-36:** One shared `fixtures` module beside the harness provides the representative states (`empty`, `mid_stream`, `permission_pending`, `settings`, …). Every screen test names the fixture it renders, so "representative states" means the same thing in every phase that reuses it.
- **D-37:** AccessKit roles and labels are set in the component constructors and asserted from the harness's accesskit tree: every interactive node carries a role and a non-empty label. The two roadmap-named cases — the icon-only button and the selected tab — must also be reachable and activatable from the keyboard. The full keyboard-only sweep and streamed-output live regions remain Phase 9's.

### Agent's Discretion

- The harness module's exact path (`ui/test_harness.rs` is fixed by the roadmap) and the capture struct's field names beyond the four counts.
- `Screen` and `LayoutClass` variant names, and whether `LayoutClass` lives in `theme.rs` or beside the router.
- The tab-strip shape the collapsed context panel becomes, and whether the overlay is an `egui::Area`, a `Window` or a panel.
- Fixture function names and how much of a state each one seeds.
- Where the `components::` scan is rooted and how its allowlist is expressed (the Phase 1 scan module already has `rs_files_under`).

### Deferred Ideas (OUT OF SCOPE)

- Compact density / tighter gutters — Phase 5 (Agent chat focus mode), not a global layout-class input.
- Full keyboard-only sweep, focus order and live regions for streamed output — Phase 9 (Accessibility and the both-theme sweep).
- Panel sizes persisting per device class across a restart — Phase 4 (Session interaction and shell).
- The real Settings form (providers, devices, appearance) — Phase 6, inside the route D-26 creates.

## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| FOUND-01 | Client navigates through a `Screen` state value and one router; Settings, Agent chat and First run are screens, not windows or dialogs | §4 routing; `TopBarAction::Crumb(usize)` already exists (`ui/top_bar.rs:41`); `Dialog::Settings` at `state.rs:155` is the variant D-26 deletes |
| FOUND-02 | A layout class (Desktop / Compact / Phone) is derived from width at two breakpoints and drives panel layout | §4.2; `LayoutClass::from_width` mirrors `theme::is_phone_width` (`theme.rs:439-441`, `PHONE_WIDTH` at `theme.rs:614`); `Panel::show_collapsible` is the collapse primitive |
| FOUND-08 | Unified-diff parsing and painting live in one module consumed by the tool card, the session diff tab, the editor hunk view and the gallery | §5; today `components::parse_unified` (`components.rs:309`), `components::render_diff` (`components.rs:442`), `DiffLine`/`DiffKind` (`components.rs:277`, `:292`) |
| FOUND-09 | Interactive components expose AccessKit roles and labels; icon-only buttons carry a label | §2; `Response::widget_info` + `WidgetInfo::labeled`; every focusable widget already gets a node, so the gap is exactly the role/label |
| FOUND-10 | A headless harness renders a screen from fixtures at 1440×900, 1280×720, 900×900 and 390×844 in both themes | §3; `Context::run_ui` + shape walk; the gallery's existing two-frame `lay_out` (`ui/gallery.rs:719-743`) is the working pattern |
| FOUND-11 | The legacy `components.rs` helpers used by screens are retired in favour of `ui/`, with call sites migrated rather than duplicated | §6; 10 files call `components::` (59 + 40 + 30 + 25 + 21 + 17 + 9 + 6 + 4 + 2 references), plus `mod components;` in `main.rs:8` |

## Summary

**Primary recommendation:** add three modules and one scan, and change nothing else structurally: `bins/client/src/router.rs` (`Screen`, `LayoutClass`, `Router`), `bins/client/src/ui/diff.rs` (`DiffRow`, `parse`, `show`), and `bins/client/src/ui/test_harness.rs` + `ui/fixtures.rs` (both `#[cfg(test)] pub(crate) mod`). Wrap each route body in `ui.push_id(screen, …)`. Delete `components.rs` last, in the same plan as the `components::` scan.

The single hardest constraint discovered this session: **`egui::Context`'s AccessKit tree is off by default.** `ContextImpl` derives `Default` and `is_accesskit_enabled: bool` is a plain field (`egui-0.37.0/src/context.rs:451`), set only by `Context::enable_accesskit` (`:4234`). A harness that forgets the call gets `platform_output.accesskit_update == None` and every `if let Some(update) = …` assertion silently passes. That is the one line that decides whether FOUND-09 is tested or merely claimed.

Second: **`egui::eframe::App::ui` takes a `&mut eframe::Frame`** (`eframe-0.37.0/src/epi.rs:185`), and `CreationContext` has a private `window` field on native (`:88`), so `ClientApp::new` cannot be constructed in a unit test. The harness therefore cannot render `ClientApp`; the route bodies must be callable from fixture data alone. This is an architectural constraint on the router's shape, not a testing detail.

Third: **auto-generated widget ids are position-based, not screen-based.** `Ui::next_auto_id` is `Id::unique(self.next_auto_id_salt)` (`egui-0.37.0/src/ui.rs:924-926`) where the salt seeds from the parent Ui's unique id and increments per widget, so two screens drawn at the same tree position share ids — and therefore share scroll offsets, `CollapsingHeader` state and `TextEdit` state. Salt per screen.

Fourth: **shapes are produced before tessellation**, so every label a screen paints is reachable as `Shape::Text(TextShape { galley })` with `galley.job.text` intact. No renderer, no font atlas upload and no `ctx.tessellate` call is needed for the "distinct visible strings" assertion — provided `ctx.set_fonts(theme::font_definitions())` runs first, as the gallery test already does.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|--------------|----------------|-----------|
| Route selection (`Screen`) | App shell (`router.rs`) | — | One value decides the whole frame; nothing else may branch on destination |
| Panel mounting per width class | App shell — `main_ui` | `ui/` components | The shell owns `Panel`s today (`ui_main.rs:27-105`); components must stay state-free |
| Layout class derivation | `theme.rs` or `router.rs` (pure fn) | — | D-28 requires a pure function of width, testable without a frame |
| Diff parse | `ui/diff.rs` (pure) | — | One parse pass; no I/O, no egui types in `parse` |
| Diff paint | `ui/diff.rs::show` | Screens call it | Screens must not know about row kinds |
| Accessibility metadata | Component constructors (`ui/*`) | — | D-37 fixes it at the constructor, not at the call site |
| Frame capture + assertions | `ui/test_harness.rs` (`cfg(test)`) | — | Bin-crate-only tests; `eframe::Frame` unavailable |
| Fixture data | `ui/fixtures.rs` (`cfg(test)`) | `reducer::SessionState` | Fixtures are plain data; `SessionState` is already `Default` (`reducer.rs:74-101`) |

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `egui` | 0.37 (workspace pin, vendored 0.37.0) | Immediate-mode UI, `Context::run_ui`, `Panel`, `Modal`, AccessKit | Already the client's only UI framework |
| `eframe` | 0.37 | Host integration, `App::ui` | Already in use; note `ui` (not `update`) in 0.37 |
| `accesskit` | 0.25.2 (transitive, non-optional in egui) | `Role`, `Node`, `TreeUpdate`, `Action` | Re-exported as `egui::Role` and `egui::accesskit` |
| `epaint` | 0.37 | `Shape`, `TextShape`, `Galley`, `TexturesDelta` | Re-exported wholesale as `egui::epaint` |
| `diffy` | 0.4.2 (already a workspace dep, used by `crates/editor`) | Editor text diff → `Hunk` char ranges → patch text | The editor's apply path already depends on it; `Patch: Display` (`diffy-0.4.2/src/patch/mod.rs:123`) feeds the one parser |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| `chrono` | 0.4 (already a dep) | Fixture timestamps for `Message.created_at` | Fixtures only |
| `uuid` | 1 (already a dev-dep) | Fixture ids if `MessageId`/`SessionId` are `newtype`d strings | Fixtures only |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Bespoke capture (D-35) | `egui_kittest` 0.37.0 (`query by label`, `Harness::key_press`, AccessKit-based) | First-party from the same `emilk/egui` repo, 0.37.0 released, ~119k downloads/wk, legitimacy verdict `OK`. It solves "find by label" and "keyboard press" for free, but its snapshot mode needs `wgpu` and it adds a dependency tree to a repo with `mbx deny check` and AGPL constraints. D-35's capture contract (shape count, galley count, sorted strings) is **not** what kittest provides. Recommend: build the bespoke harness; adopt kittest only if keyboard traversal in §2.4 proves fiddly, and record it in `docs/decisions.md` first. |
| `str::lines()` for splitting a patch | `split_inclusive('\n')` | `lines()` drops the terminator and normalises `\r\n` (`[CITED: doc.rust-lang.org/std/primitive.str.html#method.lines]`); `split_inclusive` keeps `\r` and forces manual stripping at every call site |
| New `LayoutClass` module | Extend `theme.rs` | Discretion: `theme.rs` is already 1974 lines; a small `router.rs` keeps the route enum and the class together |

**Installation:** none — Phase 2 adds no dependency.

## Package Legitimacy Audit

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| `egui_kittest` | crates.io | since 2024-12-16 | 118,919/wk | github.com/emilk/egui | `OK` | **Not added** — evaluated as an alternative only |

**Packages removed due to SLOP verdict:** none.
**Packages flagged as suspicious:** none.

Phase 2 installs nothing. Every crate it touches is already in the workspace lockfile.

## 1. AccessKit in egui 0.37

### 1.1 What exists, and what is off by default

| Fact | Evidence |
|------|----------|
| `accesskit` is a **non-optional** dependency of egui 0.37 | `[dependencies.accesskit] version = "0.25.0"` with no `optional = true` (`egui-0.37.0/Cargo.toml:92-93`) |
| Tree generation is **off by default**; `ContextImpl` derives `Default` and the flag is a plain `bool` | `is_accesskit_enabled: bool` at `context.rs:451`, inside `#[derive(Default)] struct ContextImpl {` (`:402`) |
| You turn it on per-`Context` | `pub fn enable_accesskit(&self) { self.write(\|ctx\| ctx.is_accesskit_enabled = true); }` (`context.rs:4234-4236`); `disable_accesskit` at `:4240` |
| The tree is built every pass while enabled | `if self.is_accesskit_enabled { … viewport.this_pass.accesskit_state = Some(AccessKitPassState { … }) }` (`context.rs:561-570`) |
| The tree arrives in `PlatformOutput`, not `FullOutput` directly | `pub accesskit_update: Option<accesskit::TreeUpdate>` (`data/output.rs:185`) |
| `TreeUpdate` is built from this pass's nodes | `context.rs:3181-3205`, ending `platform_output.accesskit_update = Some(accesskit::TreeUpdate { nodes, tree: Some(accesskit::TreeInfo::new(root_id)), tree_id: accesskit::TreeId::ROOT, focus: focus_id })` |
| `WidgetInfo.role` is `accesskit::Role`, not a separate enum | `pub role: Role,` (`data/output.rs:574`) |
| `WidgetType` still resolves as a deprecated alias of `Role` | `pub type WidgetType = Role;` (`lib.rs:659`) |

### 1.2 Setting a role and a label

```rust
// egui-0.37.0/src/data/output.rs:700-712
impl WidgetInfo {
    pub fn new(role: Role) -> Self { … }
    pub fn labeled(role: Role, enabled: bool, label: impl ToString) -> Self { … }
    pub fn selected(role: Role, enabled: bool, selected: bool, label: impl ToString) -> Self { … }
}
```

`Response::widget_info` is the call site:

```rust
// egui-0.37.0/src/response.rs:951-977 (abridged)
pub fn widget_info(&self, make_info: impl Fn() -> crate::WidgetInfo) {
    let event = if self.clicked() { … } else if self.changed() { … } else { None };
    if let Some(event) = event {
        self.output_event(event);           // also fills the node
    } else {
        self.ctx.accesskit_node_builder(self.id, |builder| {
            self.fill_accesskit_node_from_widget_info(builder, make_info());
        });
        self.ctx.register_widget_info(self.id, make_info);
    }
}
```

Inside `fill_accesskit_node_from_widget_info`: `builder.set_role(info.role)` and `builder.set_label(label)` — **except** `Role::Label`, where the label becomes `set_value` (`response.rs:1016-1026`). A label widget with `Role::Label` will therefore look unlabelled to a naive `node.label().is_none()` check; check `value()` too, or exclude `Role::Label` from label assertions.

`Response::labelled_by(id)` names a control after another widget's label (`response.rs`, `Response::labelled_by`), and egui flattens `labelled_by` chains before emitting the tree (`context.rs:4969-4997`, `flatten_labelled_by`).

### 1.3 The critical property: every focusable widget already has a node

```rust
// egui-0.37.0/src/context.rs:1562-1567
if allow_focus && w.sense.is_focusable() {
    // Make sure anything that can receive focus has an AccessKit node.
    self.accesskit_node_builder(w.id, |builder| {
        res.fill_accesskit_node_common(builder);
    });
}
```

`accesskit_node_builder` inserts `Default::default()` for a new id (`context.rs:659`), and `accesskit::Node`'s default role is `Role::Unknown`. `fill_accesskit_node_common` sets disabled state, bounds, and the `Focus`/`Click` actions (`response.rs:990-1006`) — **but never a role or a label**.

Consequence, and it is the whole point of D-37: a custom-painted control (`ui/primitives.rs:127` `allocate_exact_size(…, Sense::click())`, `ui/top_bar.rs:222` `.interact(Sense::click())`, `ui/sidebar.rs:177`, `ui/sidebar.rs:208`, `ui/executor_option.rs:132`) **appears in the tree with `Role::Unknown` and no label**. It is not missing — it is anonymous. The assertion "every interactive node has a non-`Unknown` role and a non-empty label" is therefore precise, and it is exactly the set of defects the phase must fix.

`Sense::click()` includes `FOCUSABLE` (`sense.rs:20-22`, `:52-56`), so every clickable widget is also Tab-reachable. A widget built with `Sense::hover()` is neither.

### 1.4 Obtaining and walking the tree from a headless pass

```rust
// egui-0.37.0/src/context.rs:950-952
pub fn run_ui(&self, new_input: RawInput, mut run_ui: impl FnMut(&mut Ui)) -> FullOutput {
    self.run_pass(new_input, |ctx| ctx.root_ui(|ui| run_ui(ui)))
}
```

Note the callback gets `&mut Ui`, **not** `&Context` (the gallery's `|ctx|` parameter name at `ui/gallery.rs:736` is shadowing a `&mut Ui`). `run_ui` may call the closure twice if `request_discard` fired — `max_passes` defaults to 2 (`memory/mod.rs:345`).

The tree walk:

```rust
let output = ctx.run_ui(input, |ui| screen(ui));
let update = output.platform_output.accesskit_update
    .expect("enable_accesskit() must be called before the first frame");

for (node_id, node) in &update.nodes {
    let role = node.role();                      // accesskit/src/lib.rs:1858
    let label = node.label();                   // Option<&str>, macro-generated; `:2104`
    let is_control = egui::accessibility::is_input(role);   // lib.rs:394, accessibility.rs:11
    let clickable = node.supports_action(egui::accesskit::Action::Click); // lib.rs:1867
}
```

`egui::accessibility::is_input(role)` is public (`lib.rs:394` → `accessibility.rs:11`) and returns `true` for exactly the name-reached roles — `Button`, `CheckBox`, `ComboBox`, `Link`, `Tab`, `TextInput`, `Splitter`, `Switch`, and 30 others — and `false` for `Label`, `Pane`, `GenericContainer`, `Unknown`. Use it instead of hand-listing roles; the match is exhaustive so a new `Role` cannot silently escape the check.

**Only widgets that are visible this pass appear.** `accesskit_node_builder` returns `None` when `!is_accesskit_visible(...)` (`context.rs:655`), which walks the widget's ancestry for `visible` (`:4957-4966`). Widgets culled by a `ScrollArea` are never added, so "all interactive nodes have labels" over a scroll area only covers the mounted rows. Say so in the test's doc comment, or the assertion's coverage is overstated.

### 1.5 Asserting keyboard reachability and activation

Two mechanisms, both verified in the vendored source:

1. **Tab traversal** is handled in `Memory::begin_pass` by reading `Key::Tab` events: `crate::Key::Tab if !modifiers.any() => Some(FocusDirection::Next)`, `Shift+Tab` → `Previous` (`memory/mod.rs:595-596`). Focus moves in `interested_in_focus` during widget registration (`:659-705`) and in `end_pass` for cardinal directions (`:636-641`). It is **multi-frame**: a widget that gains focus via `give_to_next` takes effect at the *next* widget it is offered to, and `id_next_frame` is a one-frame delay for `Previous`. The harness must run several frames per Tab press.
2. **Activation**: a focused, click-sensing widget turns `Space`/`Enter` into a synthetic click —
   ```rust
   // egui-0.37.0/src/context.rs:1758-1764
   if enabled && sense.senses_click() && memory.has_focus(id)
       && (input.key_pressed(Key::Space) || input.key_pressed(Key::Enter))
   {
       // Space/enter works like a primary click for e.g. selected buttons
       res.flags.set(Flags::FAKE_PRIMARY_CLICKED, true);
   }
   ```
   so `response.clicked()` is `true` on the frame the key is pressed — no pointer event needed.

Feed keys through `RawInput.events`:

```rust
let press_tab = egui::Event::Key {
    key: egui::Key::Tab,
    physical_key: None,
    pressed: true,
    repeat: false,
    modifiers: egui::Modifiers::NONE,
};
```

A `TextEdit` whose `EventFilter::tab` is set consumes Tab before traversal (`memory/mod.rs:577-582` `if !event_filter.matches(event)`; `event_filter.rs:53`), so a form fixture with focused text input will trap Tab. That is correct behaviour, not a harness bug, but a traversal test that starts inside a text field will fail for the wrong reason.

### 1.6 Esc and the topmost modal (D-27)

`egui::Modal` already implements exactly D-27:

```rust
// egui-0.37.0/src/containers/modal.rs:151-163
pub fn should_close(&self) -> bool {
    let escape_clicked = || ctx.input_mut(|i| i.consume_key(crate::Modifiers::NONE, crate::Key::Escape));
    let ui_close_called = self.response.should_close();
    self.backdrop_response.clicked()
        || ui_close_called
        || (self.is_top_modal && !self.any_popup_open && escape_clicked())
}
```

It also registers the modal layer (`modal.rs:85`, `mem.set_modal_layer(area.layer())`) so `is_top_modal` is real. The current hand-rolled Esc branch (`app.rs:451-460`) uses `key_pressed` (not `consume_key`) and closes *any* dialog regardless of stacking — it is the bug D-27 exists to remove. Note `should_close()` also returns `true` on a backdrop click; if D-27 is read strictly ("Esc dismisses … and nothing else"), the plan must decide whether backdrop-click-to-close is acceptable (it is existing behaviour today and the design's dialogs have no scrim-click contract). `any_popup_open` means an open `ComboBox` swallows Esc before the modal — desirable.

## 2. Headless frame capture

### 2.1 What `FullOutput` carries here

```rust
// egui-0.37.0/src/data/output.rs:13-40
pub struct FullOutput {
    pub platform_output: PlatformOutput,
    pub textures_delta: epaint::textures::TexturesDelta,
    pub shapes: Vec<epaint::ClippedShape>,
    pub pixels_per_point: f32,
    pub viewport_output: OrderedViewportIdMap<ViewportOutput>,
}
```

- `shapes` is **pre-tessellation**. `Context::tessellate` exists but the harness must not call it: tessellation destroys the galley reference and turns text into meshes.
- `textures_delta` **panics on drop** if not applied. The documented escape is `FullOutput::drop_without_applying_deltas()` (`output.rs:74-76`), which is just `self.textures_delta.clear()`. The gallery already does the latter (`ui/gallery.rs:741`).
- `RawInput` has **no** `theme` field in 0.37 (`data/input/raw_input.rs:18-92`). Theme comes from `ctx.set_theme`, i.e. `theme::apply(&ctx, choice, font_size, accent)` (`theme.rs:833-848`), which installs visuals for both themes.
- Screen size is `RawInput.screen_rect`; DPI is `viewports[ROOT].native_pixels_per_point` (`data/input/viewport_info.rs:43`).

### 2.2 Extracting distinct text

```rust
// epaint-0.37.0/src/shapes/shape.rs:27-78
pub enum Shape {
    Noop, Vec(Vec<Self>),
    Circle(CircleShape), Ellipse(EllipseShape),
    LineSegment { .. }, Path(PathShape), Band(BandShape), Rect(RectShape),
    Text(TextShape),
    Mesh(Arc<Mesh>), QuadraticBezier(..), CubicBezier(..), Callback(PaintCallback),
}
// epaint-0.37.0/src/shapes/text_shape.rs:12-19
pub struct TextShape { pub pos: Pos2, pub galley: Arc<Galley>, … }
// epaint-0.37.0/src/text/text_layout_types.rs:747-750
pub struct Galley { pub job: Arc<LayoutJob>, … }
// …/text_layout_types.rs:49-51
pub struct LayoutJob { pub text: String, … }
```

So the walk is: for each `ClippedShape { shape, .. }`, recurse through `Shape::Vec`, and on `Shape::Text(t)` push `t.galley.job.text.clone()`. Collect into a `BTreeSet<String>` → "sorted list of visible strings" (D-35) with deduplication for free.

Two limits to document in the harness:
- text inside `Shape::Callback` (the custom-painted terminal cells) and `Shape::Mesh` is unreachable — the terminal renders via VT100 into painted glyphs, so a terminal-only screen would look empty. Fixtures in this phase must therefore not rely on the terminal for their minimum text count.
- a galley is `Arc`-shared and may be cached across frames; `job.text` is still the full source string, so dedup is correct, but "galley count" is a count of *text shapes emitted this pass*, not a count of unique strings. Name the field accordingly (`text_shapes`, not `texts`) and assert against `texts.len()`.

### 2.3 Widget count

There is no public "widget rects" accessor. The cheapest accurate count is the accesskit node count in the same frame (`update.nodes.len()`), which is already required for FOUND-09. It counts every focusable widget plus anything declaring `widget_info` — close enough for "widget count", and it makes one pass serve both assertions. Do **not** count `nodes` as widgets when accesskit is off; that path must be an error, not a zero.

### 2.4 The helper shape `ui/test_harness.rs` should expose

`bins/client` declares only `[[bin]]` (`bins/client/Cargo.toml`), so integration tests cannot reach the crate; `#[cfg(test)] pub(crate) mod test_harness;` inside `ui/mod.rs` is the only route, and `ui/fixtures.rs` goes beside it. Declare both where the module list already is (`ui/mod.rs:22-35`).

```rust
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Headless frame capture for screen tests (D-35, D-36).

/// What one rendered frame actually drew.
pub struct Capture {
    /// Number of `ClippedShape`s emitted, `Shape::Vec` counted once.
    pub shapes: usize,
    /// Number of `Shape::Text` shapes.
    pub text_shapes: usize,
    /// AccessKit nodes, i.e. focusable widgets plus declared labels.
    pub widgets: usize,
    /// Every galley text this pass painted, sorted and de-duplicated.
    pub texts: Vec<String>,
    /// The pass's accesskit tree, for role/label and focus assertions.
    pub tree: Option<egui::accesskit::TreeUpdate>,
}

/// Renders `screen` through real egui passes at `size` in `theme`.
pub fn render(screen: Screen, fixture: &Fixture, size: egui::Vec2, theme: ThemeChoice) -> Capture;

/// Renders an arbitrary closure; the empty-closure case is the harness's own must-fail test.
pub fn render_with(size: egui::Vec2, theme: ThemeChoice, ui: impl FnMut(&mut egui::Ui)) -> Capture;

impl Capture {
    /// Fails on zero shapes, on fewer than `min_texts` distinct strings, and on
    /// any missing signature string.
    pub fn assert_drew(&self, case: &str, min_texts: usize, signatures: &[&str]);

    /// Every `is_input` node has a non-`Unknown` role and a non-empty label.
    pub fn assert_controls_are_labelled(&self, case: &str);

    /// Drives Tab until `label` is focused, then Enter, and reports whether the
    /// widget's own action fired.
    pub fn activate_by_keyboard(&self, ctx: &egui::Context, label: &str) -> bool;
}
```

`render` must do, in order: `Context::default()`; `ctx.set_fonts(theme::font_definitions())`; `ctx.enable_accesskit()`; `ctx.options_mut(|o| o.warn_on_id_clash = false)`; `theme::apply(&ctx, …)`; then **at least three** passes (ids/sizes, then focus/tree settle), clearing `textures_delta` on every pass and returning the capture from the last. The three-pass minimum is not superstition: `Memory::begin_pass` handles Tab before widgets register, `interested_in_focus` runs during registration, and `id_next_frame` is explicitly a one-frame delay (`memory/mod.rs:678-680`).

### 2.5 Failure modes that make "drew something" vacuous

1. **`CentralPanel` paints a background rect unconditionally.** `shapes > 0` is true for an empty screen behind a panel, so the "zero shapes fails" half of D-35 can never fire in the real shell. The minimum-text half is the load-bearing one; keep both, but never rely on the shape count alone.
2. **The shared top bar satisfies any modest text minimum.** Wordmark, crumbs, palette hint, status bar and panel tab strips contribute a dozen strings on every screen. A per-screen `min_texts` must exceed the shell's floor, or the assertion passes for a Settings route that renders nothing. Budget it explicitly: measure the shell's count at each of the four sizes and set each screen's minimum above it.
3. **The id-clash debug painter emits text.** `check_for_id_clash` paints `"🔥 Double use of widget ID …"` through `debug_painter` (`context.rs:1449-1504`), and those strings land in `shapes` like any other text. An id-clash bug can therefore *raise* the text count and make a broken screen pass. `warn_on_id_clash` defaults to `cfg!(debug_assertions)` = true in tests (`memory/mod.rs:347`), so the harness must switch it off.
4. **Forgetting `ctx.enable_accesskit()`** → `tree: None`, `widgets: 0`, and every `if let Some(tree)` assertion is skipped. `assert_controls_are_labelled` must `.expect("accesskit tree")` rather than return early.
5. **`Context::default()` without `set_fonts`** → every named family (`theme.rs`'s per-weight `FontFamily::Name`) is missing, text lays out as replacement glyphs and the "signature string" assertion fails for the wrong reason. The gallery test documents exactly this (`ui/gallery.rs:721-724`).
6. **Asserting on a fixture's strings without pinning the layout class.** Two of FOUND-10's sizes (900×900 and 390×844) sit on or below a breakpoint; a signature string that lives in a panel the class hides (the sidebar at Phone) fails at one size and nothing says why. Assert per-size, naming the class in the failure message.

## 3. Routing and screen lifecycle

### 3.1 The shape today

| Piece | Location |
|-------|----------|
| Frame entry | `impl eframe::App for ClientApp { fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) }` (`app.rs:648-649`) |
| Authenticated shell | `ClientApp::main_ui(&mut self, ui: &mut Ui)` (`ui_main.rs:22`), panels at `:27-105` |
| "Which body" decision | `ClientApp::central` (`ui_main.rs:504-512`): session view / project overview / welcome |
| Session view | `ClientApp::session_view(&mut self, ui: &mut Ui)` (`ui_session.rs:85`) |
| Settings (a Window) | `ClientApp::settings_ui(&mut self, ctx: &egui::Context)` (`ui_settings.rs:165`) |
| Dialog state | `pub enum Dialog { None, CreateProject, NewSession, Settings, ConfirmUndo, Gallery, Executors }` (`state.rs:146-162`) |
| Dialog dispatch | `match self.dialog { … Dialog::Settings => self.settings_ui(ctx), … }` (`ui_main.rs:894-903`) |
| Settings opener | `self.dialog = Dialog::Settings;` (`ui_settings.rs:19`) |
| Breadcrumb back-action | `TopBarAction::Crumb(usize)` (`ui/top_bar.rs:41`), last crumb is the current page (`:65-66`) |

D-26 removes `Dialog::Settings` (`state.rs:155`) and its dispatch arm (`ui_main.rs:898`); `open_settings` (`ui_settings.rs:18-28`) becomes "set `self.screen = Screen::Settings` and refresh the same data". Nothing else in `Dialog` moves.

### 3.2 The router

```rust
/// The five destinations of the client (D-26).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Screen { #[default] Projects, Session, Settings, AgentChat, FirstRun }

/// Which panels the width allows (D-28, D-29).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutClass { Desktop, Compact, Phone }

impl LayoutClass {
    /// `< 600` → Phone, `< 900` → Compact, otherwise Desktop.
    #[must_use]
    pub fn from_width(width: f32) -> Self { … }
}

/// Route selection plus the state that must outlive a route change.
pub struct Router {
    screen: Screen,
    /// Screen to return to when the current one has no crumb to fall back on.
    previous: Screen,
}
```

`Screen` must derive `Hash` and `Debug` for `AsIdSalt` (`id_salt.rs:7-9`: `impl<T: Hash + Debug> AsIdSalt for T`).

Why `Screen` belongs in `crate::router` and not `ui/`: `ui::test_harness` needs it, and `ui/` is documented as holding components that "never reach into application state" (`ui/mod.rs:1-15`). A route enum is application state. `ui/` may still `use crate::router::Screen` in `cfg(test)` code without violating that.

### 3.3 Panels versus routes

The shell's structure maps onto D-29/D-31 almost directly, because `Panel` is already the primitive in use:

```rust
// egui-0.37.0/src/containers/panel.rs:454-459
pub fn show_collapsible<R>(
    self, ui: &mut Ui, is_expanded: &mut bool,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<InnerResponse<R>>
```

`show_collapsible` leaves "a grab handle at its fixed edge so the user can drag it back open" (`panel.rs:462-466`) — which is precisely D-31's promise that nothing is unreachable at 800 px, and it removes the need for a second overlay implementation in this phase. The `is_expanded` flag can be the existing `right_open` field (`app.rs:123`), so no new state appears.

Mapping:
- **Desktop** (`>= 900`): today's `main_ui` unchanged.
- **Compact** (`600..900`): `Panel::right("smutje-right").show_collapsible(ui, &mut self.right_open, …)`; sidebar and bottom panel unchanged; route body in the `CentralPanel`.
- **Phone** (`< 600`): sidebar not mounted; `Panel::bottom` becomes the tab bar + status (`ui_main.rs:44-55` already does this under `narrow`); the context panel becomes an `Area`/`Modal` sheet.

`Panel::top("smutje-top")` and the explicit panel id strings stay stable across routes by design — that is what lets the breadcrumb persist. But it is also why route *content* must be salted (§3.4).

### 3.4 Id salting — the pitfall the notes warned about

`Ui::next_auto_id` is `Id::unique(self.next_auto_id_salt)` (`ui.rs:924-926`), and `next_auto_id_salt` starts as `unique_id.with("auto").value()` and increments per widget (`ui.rs:146`, `:43`). Auto ids are therefore a function of **the parent Ui's identity and the widget's ordinal position** — nothing about which screen is drawing. `ScrollArea`, `CollapsingHeader`, `TextEdit` and `Window` all persist state in `Memory` keyed by id (`memory/mod.rs:26-40` documents exactly this).

So: Settings at widget-position 3 and Session at widget-position 3 both create `ScrollArea` with the same id, and navigating Settings → Session → Settings restores the *other* screen's scroll offset. D-24's "state is restored" then becomes "wrong state is restored".

Fix, one line, at the route boundary:

```rust
// inside the CentralPanel body, per route
ui.push_id(self.screen, |ui| match self.screen { … });
```

`push_id(&mut self, id_salt: impl AsIdSalt, …)` is at `ui.rs:2289-2295`; `UiBuilder::id_salt` documents the same rule (`ui_builder.rs:52-61`). Salt once at the route root — salting every component would break `Tabs`' and `CollapsingHeader`'s cross-frame state.

Also note `Panel::*` nesting is supported: `settings_ui` already puts `egui::Panel::left("settings-categories")` inside a `Window`'s content Ui (`ui_settings.rs:198-210`), so a compact Settings route can keep the same category nav as a `Panel`.

### 3.5 Keeping the session alive

D-24 is satisfied structurally, not by machinery: `crate::reducer::SessionState` lives on `ClientApp` (`app.rs:82`), the live socket on `app.rs:84`, and `poll_all` runs before any route draws (`app.rs:676`). As long as no route takes ownership, swaps out `self.session`, or returns early before `poll_all`, the stream keeps flowing behind Settings. The one thing the plan must forbid explicitly: calling `close_session` (`app.rs:306`) or `session_cache` eviction from a route transition.

The composer draft survives for the same reason (`app.rs:89` `composer: String`), and the composer field's `TextEdit` id will be shared with any other route that puts a `TextEdit` at the same position — another reason for §3.4.

### 3.6 Harness reachability

`ClientApp::new` needs `&CreationContext` (`app.rs:133`), whose native `window` field is `pub(crate)` (`eframe-0.37.0/src/epi.rs:88`), so it is unconstructible in a unit test. Options:

- **(recommended)** Route bodies take `&mut self` but read only from a small, constructible bundle: `self.session`, `self.persisted`, `self.settings_data`, `self.projects`, plus `&mut RouteState`. Fixtures build the bundle; `ClientApp` builds it by reference. The shell (`top bar`, `status bar`, panel skeleton) is factored to take the same bundle.
- (fallback) A `#[cfg(test)] impl ClientApp { fn for_test() -> Self }` that fills every field by hand. It works, but it duplicates the constructor's field list and rots on the next field.

Either way the rule is: **the harness must call the same function the app calls.** A harness that re-implements the shell proves nothing about the shell.

## 4. Diff module

### 4.1 What exists, and where

| Site | What it does | Consumed by |
|------|--------------|-------------|
| `components.rs:277-305` `DiffLine { old, new, sign, text, kind }` + `DiffKind { File, Hunk, Add, Del, Context, Note }` | The parser's output today | `ui/tool_card.rs:136` |
| `components.rs:309-389` `parse_unified` | One pass, prefix-dispatch | `ui/tool_card.rs:136` (`count_changes`) |
| `components.rs:442-496` `render_diff(ui, patch, compact, colors)` | Parses, optionally compacts, paints a `LayoutJob` in a `Frame` | `ui/tool_card.rs:111`, `ui_context.rs:632`, `ui_session.rs`, `ui_settings.rs` (5 calls total) |
| `components.rs:409-440` `compact_context` | Collapses >6-line context runs into a `Note` | `render_diff` only |
| `ui/tool_card.rs:133-144` `count_changes(patch)` | `+N` / `−N` from the parsed rows | Tool card header |
| `editor_util.rs:117-121` `hunks_for(current, disk)` → `Vec<Hunk>` | `diffy::diff_hunks` (text diff, char ranges) | `ui_editor.rs:2006` `live_diff_hunks_ui` |
| `ui_editor.rs:1998-2061` `live_diff_hunks_ui` | Prints `hunk.header` + first 6 lines of `hunk.new` | Editor hunk view |
| `ui_editor.rs:1302-1360` gutter paint | Line numbers from the buffer, not from a diff | Editor code area |
| `ui_context.rs:600-641` `sync_file_ui` | `render_diff` over `SyncFileDiff.patch`, `binary` badge | Session diff tab |
| `crates/editor/src/diff.rs:12-22` `Hunk { old: Range<usize>, new: String, header: String }` | `diffy` wrapper for *applying* | `apply_accepted_hunks` |

`SyncFileDiff` already carries `patch: String` and `binary: bool` (`crates/protocol/src/sync.rs:70-83`), so the session diff tab needs no model change.

### 4.2 The row model (D-32)

```rust
/// One row of a unified diff, ready to paint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffRow {
    pub kind: DiffKind,            // Context | Add | Del | Hunk | File
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    pub text: String,
}
```

Differences from `DiffLine` that matter:

- `sign` disappears — the kind *is* the sign, and every painter derives its glyph from the kind. `count_changes` then matches on `kind` (same result, one fewer field to keep consistent).
- `Note` disappears as a kind. `\ No newline at end of file` is not a diff line; it annotates the previous row. Either attach a `no_newline: bool` to the row (cleanest for a future editor) or render it as a `Context` row with muted text. D-32's list is closed at five kinds, so the plan must pick one and record it.
- `text` keeps the content **without** the leading sign, as today.

`show(ui, &rows, colors)` replaces `render_diff`. Keep `render_diff`'s `MAX_DIFF_LINES` truncation behaviour and its `Frame` (fill `bg_raised`, 1 px `border`, radius 3, `space::P8` margin) or the four call sites change appearance.

`compact` moves to `pub fn compact(rows: Vec<DiffRow>) -> Vec<DiffRow>`; `bool` stays at the call site so `Persisted.compact_diffs` (`state.rs:54`) keeps working.

### 4.3 Editor: one parse, two presentations (D-33)

The editor has two distinct needs and they must not be conflated:

- **Applying** needs char ranges: `diffy::Hunk::old: Range<usize>`. That is `crates/editor/src/diff.rs` and stays.
- **Painting** needs rows. Feed those from `ui/diff::parse(&diffy::create_patch(current, disk).to_string())` — `Patch: Display` (`diffy-0.4.2/src/patch/mod.rs:123`) makes the text free, and the existing `diff_hunks` already builds that patch internally (`crates/editor/src/diff.rs:29`).

The invariant that keeps them honest: `diffy`'s hunk count and order equal the count and order of `DiffKind::Hunk` rows, because both come from the same `Patch`. Assert it in a unit test (`diffy::create_patch(a, b).hunks().len() == rows.iter().filter(|r| r.kind == DiffKind::Hunk).count()`) — that test is what makes "the hunk toolbar's counts come from the same rows" true rather than aspirational.

Today `live_diff_hunks_ui` prints `hunk.new.lines().take(6)` (`ui_editor.rs:2049`); after the change it prints the rows of that hunk from the parsed vector, windowed to the same 6 lines, so the visual output is unchanged while the source of truth moves.

### 4.4 Unified-diff parsing pitfalls (the ones that bite)

1. **`--- ` / `+++ ` ambiguity inside a hunk.** A hunk body line whose content is `-- foo` renders as `--- foo`, and one whose content is `++ foo` renders as `+++ foo`. `parse_unified` checks `raw.starts_with("--- ")` *before* `strip_prefix('-')` (`components.rs:327-345`), so such a line is misclassified as a file header and its line counters stop advancing. The parser must be stateful: between hunks, header prefixes are headers; inside a hunk, the first character alone decides.
2. **Line counters must reset per file.** `old`/`new` are initialised once outside the loop (`components.rs:311-312`) and only reset by `@@`. A multi-file patch therefore numbers file 2's first hunk from file 1's tail if a `@@` is missing or malformed.
3. **`\ No newline at end of file`** annotates the preceding line and has no line numbers. Treat it as metadata (see §4.2), never as a `Context` row that advances counters.
4. **One-line and empty hunks.** GNU: "If a hunk contains just one line, only its start line number appears" and "An empty hunk is considered to start at the line that follows the hunk" (`[CITED: gnu.org/software/diffutils/manual/html_node/Detailed-Unified.html]`). `range_start` already splits on `,` and takes the first field (`components.rs:399-407`), which covers `@@ -1 +1 @@`; `start,count` and `start` both parse.
5. **CRLF.** `str::lines()` splits on `\n` and `\r\n` and strips the terminator, but a lone `\r` stays in the line (`[CITED: doc.rust-lang.org/std/primitive.str.html#method.lines]`). Keeping `lines()` is correct for CRLF patches; switching to `split('\n')` would silently append `\r` to every `text`.
6. **Binary files.** git emits `Binary files a/x and b/x differ` (or a `GIT binary patch` block) with no `+`/`-` lines at all. A row-based parser sees one unrecognised line; the session diff tab already has `binary: bool` for the badge, so the parser should emit a single `File` row and stop, not pretend the file has hunks.
7. **Extended git headers.** `diff --git`, `index`, `new file mode`, `deleted file mode`, `similarity index`, `rename from/to`, `old mode`, `new mode` (`[CITED: git-scm.com/docs/git-diff]`). `parse_unified` knows four of them (`components.rs:327-330`); the rest fall through to the final `else` and become `Context` rows with no numbers — visible as stray grey lines. Recognise a prefix list, or a "starts with a known keyword" table.
8. **`/dev/null`.** A file creation's `--- /dev/null` and a deletion's `+++ /dev/null` are headers whose content is not a path. Keep the raw text; do not try to derive a path from it.

## 5. `components.rs` retirement

### 5.1 Call-site surface (measured this session)

`grep -rn "components::" bins/client/src` → 10 files + `mod components;` in `main.rs:8` = the "11 files" CONTEXT.md names:

| File | References |
|------|-----------|
| `ui_settings.rs` | 59 |
| `ui_context.rs` | 40 |
| `ui_main.rs` | 30 |
| `ui_session.rs` | 25 |
| `ui_editor.rs` | 21 |
| `ui_login.rs` | 17 |
| `ui_terminal.rs` | 9 |
| `ui_executor.rs` | 6 |
| `ui/tool_card.rs` | 4 |
| `app.rs` | 2 |

Per helper (call counts, and the `ui/` equivalent that already exists):

| `components::` helper | Uses | `ui/` equivalent | Notes |
|---|---|---|---|
| `hint` | 65 | `ui/primitives.rs` has no direct match | **Move** to `primitives::hint`, same signature |
| `section` | 45 | `primitives::section_label` (`primitives.rs:169`) | Same job; check whether the visual matches (the `ui/` one is the design's section label) |
| `primary_button` | 16 | none | **Move** to `primitives` returning `egui::Button<'static>` |
| `chip` | 13 | `primitives::chip` (`primitives.rs:186`) | Identical signature — delete the old one |
| `error_banner` | 12 | none | **Move** |
| `secondary_button` | 11 | none | **Move** |
| `danger_button` | 9 | none | **Move** |
| `emblem` | 6 | `primitives::Avatar` | Not the same thing — `emblem` embeds the brand PNG; keep it, move it |
| `dot` | 6 | `primitives::StatusDot` (`primitives.rs:46`) | `StatusTone` is the design's vocabulary; migrate call sites |
| `render_diff` | 5 | `ui/diff::show` (new) | §4 |
| `notice_banner` | 4 | none | **Move** |
| `format_tokens` | 3 | none | **Move** |
| `shorten` | 3 | `ui/tool_line.rs` has truncation helpers | Different semantics (`shorten` appends `…` at N chars); **move**, do not merge |
| `status_chip` | 2 | `primitives::pill` | Different: session status word+colour. Move as-is |
| `session_status_style` | 2 | none | **Move** next to `status_chip` |
| `brand_strip`, `role_label`, `platform_name`, `clickable_row`, `keycap`, `format_cost`, `format_bytes`, `first_line` | 1 each | `primitives::keycap` (`:216`) for `keycap` | Mostly **move**; `keycap` is a duplicate — delete the old |
| `parse_unified`, `DiffLine`, `DiffKind`, `compact_context` | internal | `ui/diff` | §4 |
| `DiffLine`, `compact_context` | 0 external | — | Only the module itself uses them |

### 5.2 Migration order (smallest safe sequence)

1. **Land `ui/diff.rs` first**, with `parse`/`show`/`counts`, and move the four `render_diff` call sites (`ui/tool_card.rs:111`, `ui_context.rs:632`, plus the two in `ui_session.rs`/`ui_settings.rs`). Delete `parse_unified`, `DiffLine`, `DiffKind`, `compact_context`, `render_diff`, `mono_font`, `format_text` from `components.rs`. This is the plan's largest single edit and it must not be mixed with the helper moves.
2. **Add the exact duplicates to their new homes and delete the old**: `chip` (→ `primitives::chip`), `keycap` (→ `primitives::keycap`), `section` (→ `primitives::section_label` where the visual matches).
3. **Move the pure helpers** (`format_tokens`, `format_cost`, `format_bytes`, `shorten`, `first_line`, `role_label`, `platform_name`, `session_status_style`) to a `ui::text` module (or beside their consumers). Pure functions, trivial to test, no UI risk.
4. **Move the widget helpers** (`hint`, `primary_button`, `secondary_button`, `danger_button`, `error_banner`, `notice_banner`, `status_chip`, `dot`, `emblem`) to `ui/primitives.rs` or a `ui/legacy.rs`-free `primitives` split, updating their 65/16/11/9/12/4/2/6/6 call sites.
5. **Delete `components.rs`** and `mod components;` from `main.rs:8`.
6. **Add the scan last**, so it is green on the first run.

`shorten` deserves a note: `components.rs:258-268` counts **characters** (`assert_eq!(shorten("abcdef", 3), "ab…")`), which is what the existing tests pin (`components.rs` `shortening_counts_characters`). A `ui/` move must keep byte-vs-char semantics or the test changes meaning.

### 5.3 The `components::` scan

Reuse `crate::ui::discipline::rs_files_under` (`ui/mod.rs:56-70`) and the needle-fragment convention that module documents (`ui/mod.rs:46-52`: "the needle is built with `concat!` from fragments, never written whole").

```rust
fn components_needle() -> String { concat!("components", "::").to_owned() }

#[test]
fn no_components_module_references() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    // ui/mod.rs itself must not carry the whole needle.
    let mut offenders = Vec::new();
    for file in rs_files_under(&dir) { /* line scan, collect path:line */ }
    assert!(offenders.is_empty(), "…\n{}", offenders.join("\n"));
}
```

Root it at `src/` (not `src/ui/`) — the point of FOUND-11 is that *no* screen keeps the second vocabulary, and 8 of the 10 call sites live outside `ui/`. Allowlist: none, once `components.rs` is gone. If step 4 has to land in a later plan, the allowlist is an explicit `const ALLOWED: &[&str]` of file names with a comment saying which plan removes each entry.

## 6. Verification commands

Every Cargo command goes through `mbx` (`AGENTS.md:12`); `target/` is a symlink into mbx's cache and plain `cargo` can have it evicted mid-build.

Per task:

```bash
mbx fmt --all
mbx clippy --workspace --all-targets -- -D warnings
```

Per plan / phase gate:

```bash
mbx test --workspace
mbx build -p smutje-client --target wasm32-unknown-unknown
mbx build -p smutje-protocol --target wasm32-unknown-unknown
mbx deny check
```

Notes:
- `mbx test -p smutje-client` is the tight loop for the harness work; Phase 1 recorded 106 passing tests there, so a large delta after this phase is expected and should be reported per plan.
- The wasm32 client build is not optional for this phase: `router.rs`, `ui/diff.rs` and the layout class all compile into the wasm binary, and `test_harness`/`fixtures` must be invisible to it (`#[cfg(test)]`).
- There is a **pre-existing** wasm-only dead-code warning for `Api::patch_json` (`bins/client/src/api.rs:702`, recorded in Phase 1's deferred items). It is out of scope; do not "fix" it as part of this phase, but do not let a new warning join it — `-D warnings` is on clippy, not on `build`.
- `mbx deny check` matters because Phase 2 adds no dependency; if a plan reaches for `egui_kittest`, deny must run before it is committed.

## 7. Pitfalls / landmines

1. **AccessKit silently off.** Symptom: `accesskit_update` is `None`, `assert_controls_are_labelled` passes with zero nodes checked, and the gallery's icon-only button ships anonymous. Guard: `.expect("accesskit tree")`, never `if let Some`.
2. **`Role::Unknown` reads as "has a role".** Symptom: a `Sense::click()`-only widget has a node, so a naive "does it appear in the tree" test passes; only a `!= Role::Unknown` check catches it. This is the exact defect in `primitives.rs:127`, `top_bar.rs:222`, `sidebar.rs:177`, `sidebar.rs:208`, `executor_option.rs:132`.
3. **`Role::Label` stores its text in `value`, not `label`** (`response.rs:1020-1026`). Symptom: a labelled `ui.label` looks unlabelled. Exclude non-input roles from the label assertion, or check `value()` as well.
4. **Single-frame keyboard assertions.** Symptom: a Tab test passes or fails depending on frame count, because `begin_pass` reads the key, `interested_in_focus` moves focus during registration, and `Previous` is a one-frame delayed `id_next_frame` (`memory/mod.rs:678-680`). Guard: three passes minimum, and assert on the *tree's* `focus` field (`context.rs:3186-3193`) as well as on the widget's own state.
5. **Tab trapped by a focused `TextEdit`.** Symptom: traversal stops after one press on a form fixture; `event_filter.matches(event)` swallows Tab (`memory/mod.rs:577-582`, `event_filter.rs:53`). Guard: start the traversal from a non-text widget, or `surrender_focus` first.
6. **Shared auto-ids across screens.** Symptom: scroll/`CollapsingHeader`/`TextEdit` state bleeds between routes; "state restored on return" restores the wrong screen's state. Guard: `ui.push_id(self.screen, …)` at the route root (§3.4).
7. **Layout class from the wrong width.** Symptom: the class flips at a different pixel than the test expects, because `ui.available_width()` inside a `CentralPanel` is already inset by the mounted panels. Guard: derive from `ctx.viewport_rect().width()` — the same source as `theme::is_phone_width` (`theme.rs:439-441`) — and pass that width to `LayoutClass::from_width`.
8. **Breakpoint off-by-one.** D-28 is `< 600` and `< 900`, so 600 is Compact and 900 is **Desktop**. FOUND-10's 900×900 case is therefore the Desktop side of the boundary; a test asserting Compact at 900 fails by design. Test 599/600 and 899/900 as pairs.
9. **`TexturesDelta` drop panic.** Symptom: the test panics on scope exit with "still unapplied deltas" after otherwise-correct code. Guard: `output.drop_without_applying_deltas()` or `output.textures_delta.clear()` per pass (`output.rs:74-76`, and the gallery's `ui/gallery.rs:741`).
10. **Id-clash debug text inflates the text count.** Symptom: a screen with a duplicate id *gains* strings and passes its minimum. Guard: `ctx.options_mut(|o| o.warn_on_id_clash = false)` (`memory/mod.rs:307`, default `cfg!(debug_assertions)` at `:347`).
11. **Missing fonts.** Symptom: every signature-string assertion fails with replacement glyphs, or the minimum-text count collapses. Guard: `ctx.set_fonts(theme::font_definitions())` before the first pass (the gallery documents exactly this at `ui/gallery.rs:721-724`).
12. **Panel-inside-`Window` surprise.** `settings_ui` currently nests `egui::Panel::left` inside a `Window` (`ui_settings.rs:198-210`). That works in 0.37 but is not what a route should do; when Settings becomes a screen, the category nav must be a panel of the *shell*, not of a window. Symptom if missed: the nav disappears when the window wrapper is deleted.
13. **`Dialog::Settings` half-removed.** Symptom: `Dialog::Settings` stays in the enum, `open_settings` still sets it, `main_ui` still dispatches it, and the palette's Settings action navigates to nothing (or to two places). D-26 deletes the variant, its dispatch arm (`ui_main.rs:898`) and the assignment (`ui_settings.rs:19`) in one change.
14. **The gallery stops being reachable.** It is opened from `Dialog::Gallery` (`state.rs:159`) and dispatched at `ui_main.rs:900`. Retiring `components.rs` and adding routes must not strand it — FOUND-09's whole test surface is the gallery.
15. **Harness and app diverge.** Symptom: the frame test renders a shell function the app no longer calls, so every screen passes while the shipped client draws nothing. Guard: one call path (§3.6), plus the harness's own must-fail test (`render_with` an empty closure → `assert_drew` must panic). That test is success criterion 3 made executable.
16. **`components::` scan counts itself.** The needle must be split with `concat!` (the convention at `ui/mod.rs:46-52`) or the scan module's own source makes every tree fail.
17. **The 720→900 move is user-visible.** D-31 keeps the context panel reachable as an overlay between 720 and 900; a manual pass at 700–900 px is part of acceptance, not optional polish, and it is recorded in `docs/decisions.md` per the roadmap note.

## 8. Open questions for the planner

1. **`\ No newline at end of file`** — attached flag on the preceding `DiffRow`, or a `Context` row? D-32's five-kind list does not include `Note`. Pick one and record it in `docs/decisions.md`; the editor's apply path does not care, the painters do.
2. **Where `LayoutClass` lives** — `theme.rs` beside `is_phone_width` (one source of truth for "narrow") or `router.rs` beside `Screen` (one source of truth for "route"). Recommendation: `router.rs`, with `theme::is_phone_width` delegating to `LayoutClass::from_width(ctx.viewport_rect().width()).is_phone()` so the 600 breakpoint has exactly one literal.
3. **Whether `Screen` is persisted** — D-24 asks only for in-session restoration. Persisting it adds a `Persisted` field that needs `#[serde(default)]` for old blobs (`state.rs:881-901` shows the legacy-blob test that would then need a case). Recommendation: do not persist in Phase 2.
4. **Whether `egui::Modal` replaces the `Window`s now** — D-27 names four modals (create project, new session, confirm undo, permission prompt) and `should_close` gives the semantics for free, but migrating all four is more than routing. Recommendation: adopt `Modal` for the four, because the alternative is re-implementing topmost-Esc by hand, and the current code gets it wrong (`app.rs:451-460`).
5. **The palette on Esc** — D-27's list does not include it, and `Modal::should_close` deliberately ignores Esc while a popup is open (`any_popup_open`). Recommendation: keep the palette's own Esc handling (it is an overlay, not a destination, and closing it navigates nowhere).

## Sources

### Primary (HIGH — read from the vendored crate source this session)
- `~/.cargo/registry/src/index.crates.io-*/egui-0.37.0/src/context.rs` — `is_accesskit_enabled` (451, 561-570, 4234-4240), node builder (651-700), Space/Enter activation (1758-1764), `options_mut` (1404), tree emission (3181-3205), id-clash painter (1432-1504), `is_accesskit_visible` (4957-4966)
- `…/egui-0.37.0/src/data/output.rs` — `FullOutput` (13-40), `PlatformOutput.accesskit_update` (185), `WidgetInfo` (572-601, 700-712), `drop_without_applying_deltas` (74-76)
- `…/egui-0.37.0/src/response.rs` — `widget_info` (951-977), `fill_accesskit_node_common` (990-1006), `fill_accesskit_node_from_widget_info` (1008-1026)
- `…/egui-0.37.0/src/accessibility.rs` — `is_input` (11-196); `src/lib.rs:394` (`pub mod accessibility`), `:446` (`pub use epaint`), `:659` (`WidgetType` alias)
- `…/egui-0.37.0/src/memory/mod.rs` — Tab/arrow focus (577-706), `warn_on_id_clash` (307, 347)
- `…/egui-0.37.0/src/ui.rs` — `next_auto_id` (924-926), `push_id` (2289-2295), salt seed (146)
- `…/egui-0.37.0/src/containers/panel.rs` — `Panel::left/right/top/bottom` (252-277), `show_collapsible` (454-466); `src/containers/modal.rs` — `should_close` (151-163), `set_modal_layer` (85)
- `…/epaint-0.37.0/src/shapes/shape.rs` (27-78), `shapes/text_shape.rs` (12-19), `text/text_layout_types.rs` (49-51, 747-750)
- `…/eframe-0.37.0/src/epi.rs` — `App::ui` (185), `CreationContext` private `window` (88)
- `…/diffy-0.4.2/src/patch/mod.rs` — `Patch: Display` (123), `hunks` (52)

### Primary (in-repo, read this session)
- `bins/client/src/app.rs:648-649` (`App::ui`), `:82`, `:84`, `:89`, `:123`, `:306`, `:431-465` (shortcuts/Esc), `:833-848` (theme apply)
- `bins/client/src/ui_main.rs:22-105`, `:504-512`, `:894-903`
- `bins/client/src/ui_session.rs:85`, `:106`
- `bins/client/src/ui_settings.rs:18-28`, `:165-283`, `:166-170`
- `bins/client/src/state.rs:54`, `:146-162`, `:881-901`
- `bins/client/src/theme.rs:439-441`, `:614`, `:833-848`
- `bins/client/src/components.rs:258-268`, `:277-305`, `:309-389`, `:399-407`, `:409-440`, `:442-506`
- `bins/client/src/ui/tool_card.rs:111`, `:133-144`; `ui/gallery.rs:719-743`; `ui/mod.rs:46-52`, `:56-70`; `ui/tabs.rs:36-57`; `ui/top_bar.rs:41`, `:210-222`; `ui/primitives.rs:126-128`, `:196-215`; `ui/sidebar.rs:96`, `:177`, `:208`; `ui/executor_option.rs:132`
- `bins/client/src/ui_editor.rs:1302-1360`, `:1998-2061`; `bins/client/src/editor_util.rs:117-121`; `crates/editor/src/diff.rs:12-38`; `crates/protocol/src/sync.rs:70-83`; `bins/client/src/reducer.rs:74-101`

### Secondary (MEDIUM)
- `[CITED: gnu.org/software/diffutils/manual/html_node/Detailed-Unified.html]` — hunk header grammar, one-line and empty hunks
- `[CITED: doc.rust-lang.org/std/primitive.str.html#method.lines]` — `lines()` splits `\n` and `\r\n`, keeps a lone `\r`
- `[CITED: git-scm.com/docs/git-diff]` — extended headers, `--unified` defaults
- Context7 `egui` docs — `enable_accesskit`, `widget_info`, `WidgetInfo::labeled`, `Response::labelled_by` (confirms the source reading; same version line)

### Tertiary (LOW / not adopted)
- `egui_kittest` 0.37.0 (crates.io + `kittest` 0.5) — evaluated as an alternative to the bespoke harness; legitimacy `OK`, not added

## Metadata

**Confidence breakdown:**
- AccessKit API and keyboard semantics: **HIGH** — every claim read from `egui-0.37.0` source with line numbers
- Headless capture and shape/galley reachability: **HIGH** — `epaint-0.37.0` source plus the working gallery test in-tree
- Routing/id-salting: **HIGH** for the mechanism, **MEDIUM** for the recommendation (`push_id` placement is a design choice)
- Diff parsing edge cases: **MEDIUM** — grammar from primary docs, not yet exercised by fixtures; the plan should land the parser with table-driven tests over each of §4.4's seven cases
- `components.rs` migration surface: **HIGH** — measured by grep, per-helper counts included

**Research date:** 2026-11-17
**Valid until:** ~2027-01-16 for the egui API facts (pinned 0.37, so they cannot drift); shorter for the diff fixtures, which must be verified against the server's actual output in Phase 3.

## Validation Architecture

### Test infrastructure

| Property | Value |
|----------|-------|
| Framework | `#[test]` modules inside the bin crate — plain `libtest`, no harness crate |
| Why in-crate | `bins/client` declares only `[[bin]]` (`bins/client/Cargo.toml`); there is no lib target, so `tests/*.rs` integration files cannot `use` the client at all. `#[cfg(test)] mod` is the only reachable form, which is why the roadmap fixes `ui/test_harness.rs` as `#[cfg(test)] pub(crate) mod` |
| Config file | none — no `pytest.ini`/`jest.config` equivalent; the module tree is the suite |
| Quick run | `mbx test -p smutje-client` — 106 tests at Phase 1 close; expect ~150–170 after this phase. Warm build ~20–40 s; cold ~3–5 min (fonts, glow, egui) |
| Full suite | `mbx test --workspace` — includes the server suites that spin a Postgres test container; ~4–8 min on this machine |
| Never | plain `cargo` — `target/` is a symlink into mbx's cache and a plain run can have it gc'd mid-build (`AGENTS.md:12`) |

Frame-harness cost estimate: 5 routes × 4 sizes × 2 themes = 40 renders × 3 passes = 120 egui passes. At 5–30 ms per pass on a full shell that is 1–4 s added to the quick run — acceptable, and the reason the harness must not also tessellate.

### Sampling rate

- **Per task commit:** `mbx fmt --all && mbx clippy --workspace --all-targets -- -D warnings && mbx test -p smutje-client`
- **Per wave merge:** `mbx test --workspace`
- **Before `/gsd-verify-work`:** full suite + `mbx build -p smutje-client --target wasm32-unknown-unknown` + `mbx build -p smutje-protocol --target wasm32-unknown-unknown` + `mbx deny check`
- **Max feedback latency:** ≤ 2 min for the per-task gate (warm). Anything slower than that stops being run per task, so a plan task whose only check needs `--workspace` must say so and justify it.

### Per-requirement validation map

| Req | What proves it | Type | Concrete command / assertion |
|-----|----------------|------|------------------------------|
| FOUND-01 | Five routes exist, replace the whole frame, and return with state intact; `Dialog::Settings` is gone | frame-harness + unit + source-scan | `render(Screen::Settings, …)` draws no top-level `Window` (assert `capture.tree` contains no node whose role is `Window`/`Dialog`); a unit test walks `Projects → Settings → Session → Settings` on a `Router` and asserts `previous`/`screen` round-trip; the `components::`-style scan asserts `Dialog::Settings` appears nowhere |
| FOUND-02 | `from_width` is a pure 3-way split at exactly 600/900 and the shell mounts different panels per class | unit + frame-harness | `assert_eq!(LayoutClass::from_width(599.0), Compact)` / `600.0 → Compact` / `899.0 → Compact` / `900.0 → Desktop`; harness at 390/900/1440 asserts the sidebar node is absent at Phone, the context strip present at Compact, the full context panel at Desktop |
| FOUND-08 | One module parses and paints; the other four sites import it | unit + source-scan | Table-driven `ui/diff.rs` tests over §4.4's seven cases (header ambiguity, counter reset, `\ No newline`, one-line hunk, CRLF, binary, extended headers); scan asserts `parse_unified`/`render_diff` exist only in `ui/diff.rs` and `diffy` is reached only from `crates/editor` + `ui_editor`'s apply path |
| FOUND-09 | Every `is_input` node has a non-`Unknown` role and a non-empty label; the icon-only button and the selected tab are Tab-reachable and Enter-activatable | frame-harness | `capture.assert_controls_are_labelled("gallery")` over the gallery at 1440×900 dark; then `activate_by_keyboard` finds `"New project"` (the `+` at `ui/sidebar.rs:96`) and the active tab, presses Enter, and asserts the component's own action fired — with `.expect("accesskit tree")`, never `if let Some` |
| FOUND-10 | Every route renders at the four sizes in both themes and clears a per-screen text floor | frame-harness | 40 `assert_drew(case, min_texts, signatures)` calls; each names the fixture (`D-36`), the size, the class and the theme in its failure message |
| FOUND-11 | No `components::` reference survives; the migrated helpers still draw | source-scan + frame-harness | `no_components_module_references()` over `src/` with a `concat!`-split needle and an empty allowlist; the gallery frame test is the behavioural backstop, since it draws every helper that moved |

### Wave 0 needs

Nothing existing covers this phase — the whole verification surface is new. Before the first task can verify anything:

- [ ] `bins/client/src/ui/test_harness.rs` — `Capture`, `render`, `render_with`, `assert_drew`, `assert_controls_are_labelled`, `activate_by_keyboard` (§2.4), declared `#[cfg(test)] pub(crate) mod test_harness;` in `ui/mod.rs`
- [ ] `bins/client/src/ui/fixtures.rs` — the `Fixture` type and the named states of D-36 (`empty`, `mid_stream`, `permission_pending`, `settings`, …), built from plain data (`reducer::SessionState` is `Default`, `reducer.rs:74-101`)
- [ ] `bins/client/src/router.rs` — `Screen` and `LayoutClass` must exist before any test can name a route or a class
- [ ] The harness's own must-fail test — `render_with` an empty closure and assert `assert_drew` panics. This is success criterion 3 made executable, and it is the guard against a harness that cannot fail
- [ ] One measurement pass: count the shell's distinct texts at each of the four sizes, so every screen's `min_texts` sits above the shared-chrome floor (§2.5, trap 2)

### Manual-only verifications

- **The 700–900 px reflow (D-31).** A headless pass proves the context panel's collapse flag and node presence, not whether the overlay reads well over the main column. Steps: `mbx run -p smutje-client`, open a session, resize through 900 → 860 → 800 → 760 → 700 → 690, and confirm nothing is unreachable, the drag handle reopens the panel, and no panel content is clipped.
- **The gallery's visual weight.** The frame test proves every component draws and is labelled; it cannot judge whether a card's padding or a tab's underline reads correctly. Steps: open the gallery from the command palette at 1440×900 in both themes and compare against `docs/ui-design.md` §3.
- Both are end-of-phase items (`human_verify_mode: end-of-phase`), recorded in the phase summary, not per-task gates.

### Nyquist check

Two stretches can land without a *behavioural* automated verify, and both have a named closer:

1. **The `components.rs` helper moves (§5.2 steps 2–4).** A helper moved to `primitives` with a wrong colour or margin still compiles and every existing unit test still passes — the compiler proves the rename, not the rendering. Closer: the gallery frame test renders every migrated helper at 1440×900 in both themes, so a helper that draws nothing or panics fails there; and the final scan proves no call site was missed. The residual gap — "draws, but looks different" — is the manual gallery pass above, which is why that item is not optional.
2. **The `Screen` → panel mapping at Compact (D-29/D-31).** A task can mount `show_collapsible` and pass the class unit test while the collapsed strip is empty. Closer: FOUND-10's per-size harness runs 900×900 and 1280×720, and each Compact case asserts a signature string that lives inside the collapsed tab strip — a strip that fails to mount loses that string and the case fails.

Every other task in the phase lands against a test that names the requirement (the map above), so no three consecutive planned tasks are unverified.

## RESEARCH COMPLETE
