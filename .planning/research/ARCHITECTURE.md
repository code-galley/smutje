<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# Architecture Research — egui client structure, routing, and build order

**Domain:** Large single-codebase egui/eframe client (native + wasm32), reducer-driven, component library already built
**Researched:** 2026-11-16
**Confidence:** HIGH for the repo facts and the recommended structure; MEDIUM for the phase granularity (it is a judgement call, not a measured optimum)

Scope: `docs/ui-design.md` §8 steps 2, 3, 4 and 7 — Session view, Agent chat, Settings, First run, editor/terminal polish, accessibility, fonts, headless frame tests. No new backend capability.

---

## Standard Architecture

### System Overview

The client is already layered correctly; the gap is that only the bottom layer is finished. Screens still draw from the legacy helper module and dispatch inline, so the middle layer (view models) does not exist yet.

```
┌───────────────────────────────────────────────────────────────────────────────┐
│ 1. TRANSPORT                                                                │
│   api.rs (reqwest + poll-promise)      live.rs (ewebsock, resume cursor)      │
│   task.rs (spawn / take_ready)         platform.rs (URL, login code)          │
└───────────────────────────┬───────────────────────────────────────────────────┘
                            │ EventPayload / REST DTOs
┌───────────────────────────▼───────────────────────────────────────────────────┐
│ 2. REDUCTION (pure — no egui, no I/O)                                       │
│   reducer.rs::SessionState::apply()   state.rs (app-level view state)         │
│   ClientApp in app.rs owns promises, sockets, selection, persisted blob      │
└───────────────────────────┬───────────────────────────────────────────────────┘
                            │ &SessionState, &str labels, &mut field buffers
┌───────────────────────────▼───────────────────────────────────────────────────┐
│ 3. VIEW MODELS  ← this layer is missing today, and is what makes §8 testable  │
│   SessionView / ChatView / SettingsView / OnboardingView / EditorView         │
│   show(ui, &Colors) -> *Action        (same contract as the widget set)       │
└───────────────────────────┬───────────────────────────────────────────────────┘
                            │ structs + enums from ui/
┌───────────────────────────▼───────────────────────────────────────────────────┐
│ 4. COMPONENT LIBRARY (done)   bins/client/src/ui/*.rs                         │
│   TopBar StatusBar Sidebar ModeToggle Message ToolLine ToolCard ShellBlock    │
│   TaskCard ThinkingBlock TodoList PermissionPrompt Composer Tabs JjLogItem    │
│   ExecutorOption ProgressSteps primitives (+ diff, segmented, field: MISSING) │
└───────────────────────────────────────────────────────────────────────────────┘
```

Routing sits beside layer 3 and is currently implicit:

```
state::Dialog { Settings, Gallery, Executors, CreateProject, NewSession, ConfirmUndo }
ui_main::central()  -> session_view | project_overview | welcome_ui
ui_main::mobile_tabs() -> MobileTab (layout tabs, not routes)
```

There is no `Screen` type. Settings is a `Window` over the session; Agent chat focus mode and First run do not exist. §4.2 explicitly says Agent chat is "reachable … as its own route" and §4.5 draws Settings as a full screen with its own top bar, so the route type is a prerequisite, not a nice-to-have.

### Component Responsibilities

| Component | Responsibility | File |
|---|---|---|
| `ClientApp` | Owns all mutable state, promises, sockets, selection; builds view models; dispatches actions | `bins/client/src/app.rs` |
| `SessionState` | Folds `EventPayload` into render-ready session state; pure | `bins/client/src/reducer.rs` |
| `Live` | One WS per session, hello negotiation, backoff, replay cursor, token redaction | `bins/client/src/live.rs` |
| `Api` | Every REST call the screens may use | `bins/client/src/api.rs` |
| App view state | `Dialog`, `ContextTab`, `MobileTab`, `SettingsCategory`, `EditorState`, `TerminalState`, `PaletteState`, `ExecutorsState` | `bins/client/src/state.rs` |
| Screen modules | Draw one screen; today `impl ClientApp` with inline dispatch | `ui_main.rs`, `ui_session.rs`, `ui_settings.rs`, `ui_login.rs`, `ui_editor.rs`, `ui_terminal.rs`, `ui_context.rs`, `ui_executor.rs` |
| Widget set | Data struct + `show`; never reads `ClientApp` | `bins/client/src/ui/*.rs` |
| Gallery | Renders every widget from fixtures; the reference for "testable by construction" | `bins/client/src/ui/gallery.rs` |
| Legacy helpers | `section`, `hint`, `chip`, `primary_button`, `parse_unified`, `render_diff`, status/label maps | `bins/client/src/components.rs` |
| Theme/tokens | `Colors`, `space`, `size`, `radius`, `install_fonts`, `apply` | `bins/client/src/theme.rs` |

**Confirmed usage gap:** only `ui_main.rs` (`top_bar`, `status_bar`, `sidebar`), `ui_executor.rs` (`executor_option`, `progress_steps`, `primitives`) and `ui/gallery.rs` import `crate::ui`. Every other screen draws from `components.rs`. That is the milestone's actual work.

---

## Recommended Project Structure

```
bins/client/src/
├── app.rs                  # unchanged: state owner + frame loop
├── reducer.rs              # unchanged: pure event folding
├── live.rs                 # unchanged: WS
├── api.rs                  # unchanged: REST
├── state.rs                # + Screen, OnboardingState; SettingsCategory grows
├── components.rs           # legacy helpers; diff code MOVES OUT (see Pattern 5)
├── ui/
│   ├── mod.rs              # + chat_stream, diff, segmented, field, step_chips,
│   │                       #   hover_card, presence, nav_list
│   ├── diff.rs             # NEW: parse_unified / render_rows / HunkRows (moved)
│   ├── chat_stream.rs      # NEW: Part -> component mapping, two densities
│   ├── segmented.rs        # NEW: generic segmented control (ModeToggle is domain-specific)
│   ├── field.rs            # NEW: label + help + inline error + input
│   ├── nav_list.rs         # NEW: 260 px category nav (Settings)
│   ├── step_chips.rs       # NEW: horizontal 1..5 chips (First run)
│   ├── presence.rs         # NEW: painted caret + name flag (editor only)
│   ├── hover_card.rs       # NEW: diagnostic hover card with actions
│   ├── test_harness.rs     # NEW: #[cfg(test)] shared egui/kittest harness
│   └── … existing 19 modules
├── ui_main.rs              # shell + router (grows a Screen match, sheds dialogs)
├── ui_session.rs           # SessionView + SessionAction
├── ui_chat.rs              # NEW: ChatView (focus mode)
├── ui_onboarding.rs        # NEW: OnboardingView (five steps)
├── ui_settings.rs          # SettingsView (dialog -> screen)
├── ui_login.rs             # stays the pre-auth screen (step 1 of onboarding reuses it)
├── ui_editor.rs            # split at ~2k lines: mod.rs / render.rs / lsp.rs / hunks.rs
├── ui_terminal.rs
├── ui_context.rs
└── ui_executor.rs
```

### Structure Rationale

- **`ui/` is the only reusable layer.** `ui/mod.rs` states the rule ("None of them reach into application state") and the gallery depends on it. Anything a second screen needs must land in `ui/`, never in `components.rs` — `ui/tool_card.rs:111` currently calls `components::render_diff`, which is a component depending on legacy code.
- **One screen per file, promoted to a folder when it passes ~900 lines.** `ui_editor.rs` (2087) and `ui_main.rs` (1430) already exceed that. `ui_session.rs` will once it carries a context panel and a frame test. `ui_session/mod.rs` + `chat.rs` + `context.rs` keeps the "one screen per file" convention while staying navigable.
- **View models live beside their screen, not in `state.rs`.** `state.rs` holds *persistent* view state (tabs, forms, persisted choices); a `SessionView` is rebuilt every frame from it and must not be stored.
- **New files are additive.** Every phase below adds modules and shrinks the legacy helper surface; nothing is renamed in bulk, so `mbx test --workspace` stays green between phases.

---

## Architectural Patterns

### Pattern 1: Screen as a route enum, dialogs only for true modals

**What:** Replace implicit `central()` branching plus `Dialog::Settings` with an explicit `Screen`.
**When to use:** Now — §4.2 (own route), §4.5 (own screen), §4.6 (own screen) all require it.
**Trade-offs:** One more enum to keep in sync; in exchange, the top bar variant, keyboard shortcuts and frame tests all get a single switch to hang from.

```rust
// state.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Session,          // §4.1 (+ project overview / welcome when nothing is open)
    Chat,             // §4.2 focus mode
    Settings,         // §4.5
    Onboarding,       // §4.6
    Editor,           // §4.3 (reached from a file, "Back to chat")
}

// ui_main.rs
fn route(&mut self, ui: &mut Ui, colors: &Colors, narrow: bool) {
    match self.screen {
        Screen::Session => self.session_screen(ui, colors, narrow),
        Screen::Chat => self.chat_screen(ui, colors, narrow),
        Screen::Settings => self.settings_screen(ui, colors, narrow),
        Screen::Onboarding => self.onboarding_screen(ui, colors, narrow),
        Screen::Editor => self.editor_screen(ui, colors, narrow),
    }
}
```

Rules that keep this from drifting:

- `Dialog` keeps only modal work: `CreateProject`, `NewSession`, `ConfirmUndo`, `Gallery`, `Executors`. `Dialog::Settings` is deleted in the Settings phase.
- The top bar takes a variant, not a new component: `TopBar::breadcrumbs(...)`, `TopBar::settings(search)`, `TopBar::editor(file, following)`, `TopBar::chat(title, context_pct, cost)`. `TopBar` already takes `crumbs`, `participants`, `buttons`, `share`; a variant is a constructor that fills those, so §3 is not forked.
- `Screen` is persisted (session/editor restore already is) but never drives data loading; `select_session` stays the single entry point for opening an event stream.
- Escape returns `Chat`/`Settings`/`Onboarding` to `Session`, matching the existing Escape handling in `handle_shortcuts`.

### Pattern 2: View model + action enum per screen (the testability keystone)

**What:** Each screen becomes a struct that borrows what it draws and returns what the user did. `ClientApp` keeps the thin adapter that builds it and dispatches the result.

```rust
// ui_session.rs
pub struct SessionView<'a> {
    pub title: &'a str,
    pub agent: &'a str,
    pub model: &'a str,
    pub state: &'a SessionState,
    pub link: LinkState,
    pub composer: &'a mut String,
    pub narrow: bool,
}

pub enum SessionAction {
    None,
    Send,
    Reconnect,
    ReloadHistory,
    AnswerPermission { request_id: String, decision: PermissionDecision },
    OpenFile(String),
    SelectTab(ContextTab),
}

impl SessionView<'_> {
    pub fn show(&mut self, ui: &mut Ui, colors: &Colors) -> SessionAction { /* … */ }
}

// app.rs / ui_session.rs adapter
pub fn session_screen(&mut self, ui: &mut Ui, colors: &Colors, narrow: bool) {
    let mut view = SessionView { /* borrow fields */ };
    match view.show(ui, colors) {
        SessionAction::Send => self.send_current_message(),
        SessionAction::Reconnect => { /* … */ }
        SessionAction::AnswerPermission { request_id, decision } => { /* … */ }
        SessionAction::None => {}
    }
}
```

**When to use:** Every rebuilt screen, in the phase that rebuilds it. Do not convert all screens in one pass.
**Trade-offs:** A borrow-checker tax when a screen needs two `&mut` fields at once (`composer` and `settings_data`) — solve it by passing the buffers as separate parameters, or by handing the view one small `&mut` struct. The payoff is that a frame test needs no `ClientApp`, no tokio runtime, no reqwest client, and no network: fixtures only. That is exactly how `ui/gallery.rs` already works.

### Pattern 3: One chat stream, two densities

**What:** A single module maps protocol parts to components; Session (roomy) and Agent chat (compact) pass a density flag instead of forking rendering.

```rust
// ui/chat_stream.rs
pub enum Density { Roomy, Compact }

pub enum StreamItem<'a> {
    User { author: Option<&'a str>, origin: Option<&'a str>, time: DateTime<Utc>, text: &'a str },
    AgentHeader { agent: &'a str, model: &'a str, time: DateTime<Utc> },
    Thinking { text: &'a str, seconds: Option<f32> },
    ToolLine { verb: &'a str, target: &'a str, detail: Option<&'a str>, failed: bool },
    ToolCard { tag: &'a str, path: &'a str, patch: Option<&'a str>, added: u32, removed: u32, footer: Option<&'a str> },
    Shell { command: &'a str, output: &'a str, meta: &'a str, ok: bool },
    Task { title: &'a str, agent: &'a str, tools: u32, summary: &'a str },
    TodoList(&'a [TodoView]),
    Permission(&'a PermissionPrompt),
    Compaction { summary: &'a str, removed: u32 },
    Live { text: &'a str },
}
```

The existing `ui_session::chat_ui` already builds a `HashMap<call_id, ToolResultView>` and then walks messages; that walk becomes `chat_stream::items(&SessionState)` — a pure, unit-testable function returning `Vec<StreamItem>`. Tests then assert *what is on screen* per state (tool result paired with its call, orphan tool message handled, compaction marker placed, todo list rebuilt) without drawing anything. This is the highest-value extraction in the milestone: it is the logic that currently has the least test coverage relative to how much it does.

### Pattern 4: Honest capability layer — never invent a green dot

**What:** Screens that display state the backend does not expose take an `Option`/enum meaning "not reported", and render it as such.

Verified gaps (no endpoint, no event):

| Screen element | Design says | Reality in repo | Handling |
|---|---|---|---|
| Presence stack, "IN THIS SESSION", carets | peers, "Ana", "3 connected" | no membership/presence event in `crates/protocol`; `ui_main::participants` is viewer + agent | render viewer + agent; extra slots only from fixtures until sharing ships |
| Status bar "rust-analyzer ok" | LSP status | only per-file `POST /projects/{id}/lsp/diagnostics` (`api.rs:416`) | derive from editor diagnostics for open files; say "lsp idle" when unknown |
| §4.2 "LSP AND MCP" panel | per-server status dots | no status endpoint; MCP tool calls are namespaced strings | list servers seen in tool calls (`mcp__*`) with "seen in this session", or omit the section and log the deviation |
| §4.2 CONTEXT bar "84k of 200k" | used / max | `TokenUsage` has no max; `ModelInfo.context_window` does (`crates/protocol/src/provider.rs:24`) | load models for the session (`Api::models`, already in `SettingsState`) and compute pct; show tokens only when the model is unknown |
| §4.2 "RUNNING ON … podman · net off" | runtime facts | `ExecutorInfo.runtime: Vec<String>` (`executor.rs:126`) | render the strings; no parsing guarantees |
| §4.6 sandbox step | "sandbox runtime check" | no sandbox endpoint | use `ExecutorInfo.runtime` for the server device, or an explicit "the server reports this on the first session" step |
| §4.5 categories: Agents/permissions, MCP/LSP, Sandbox, Plugins, Notifications/budgets | editable | no config read/write endpoint (only generic file read/write) | ship Account, Providers, Executor, Appearance, Connection; render the rest read-only with "server-managed (opencode.json)" |

This is not pessimism — it is the milestone's own constraint ("a screen may only use events and endpoints that already exist"). Each item above is a decision to record in `docs/decisions.md` in the phase that hits it, not a blocker.

### Pattern 5: `ui/diff.rs` owns diff parsing and rendering

Diff text is currently parsed and painted in `components::parse_unified` / `render_diff` (`components.rs:309,442`), consumed by `ui/tool_card.rs:111`, `ui_settings.rs:899`, `ui_context.rs:551,632`, `ui_session.rs:690`. Three consumers in the phases ahead need the *same row model*: the chat ToolCard, the editor hunk overlay (`ui_editor.rs:1998` `live_diff_hunks_ui`, `editor_util::hunks_for`), and the phone diff review (§4.8, later). §6 also says accept/reject "act on the same hunk state".

Move it once, early:

- `ui/diff::rows(patch, compact) -> Vec<DiffRow>` (pure, unit-tested — the existing tests in `components.rs` move with it)
- `ui/diff::show(ui, &[DiffRow], colors, SignColumn)` for the card form
- keep `components::{parse_unified, render_diff}` as thin re-exports for one phase, then delete.

### Pattern 6: Headless frame tests as unit tests with a shared harness

**What:** `bins/client` declares only `[[bin]]` (no `[lib]`), so `bins/client/tests/*.rs` cannot import `ClientApp` or any screen. Therefore every screen frame test is a `#[cfg(test)] mod tests` inside the screen file — exactly why `ui/gallery.rs:404` works. The shared helper must therefore be a `#[cfg(test)] pub(crate) mod test_harness;` in `ui/mod.rs`, not a `tests/` file.

**Tooling verdict:** use `egui_kittest = "0.37"` (published 2026-10-15, same version as `egui 0.37` in the workspace) with default features only — **not** `snapshot`/`wgpu`, because the milestone forbids CI screenshot diffing and wgpu in the client test path is a large, driver-dependent dependency.

```rust
// ui/test_harness.rs
pub struct ScreenFixture { pub size: egui::Vec2, pub colors: Colors }

impl ScreenFixture {
    pub fn new(width: f32, height: f32, choice: ThemeChoice) -> Self { /* colors from theme */ }

    /// Runs `draw` through two frames in a kittest harness at this size.
    pub fn run(&self, draw: impl FnMut(&mut egui::Ui)) -> egui_kittest::Harness<'_> {
        let mut harness = egui_kittest::Harness::builder()
            .with_size(self.size)
            .build(|ctx| {
                egui::CentralPanel::default().show(ctx, |ui| draw(ui));
            });
        harness.run();
        harness
    }
}

#[test]
fn the_session_view_lays_out_at_phone_width() {
    for choice in [ThemeChoice::Dark, ThemeChoice::Light] {
        let mut view = fixture_session();          // SessionView over a fixture SessionState
        ScreenFixture::new(390.0, 844.0, choice).run(|ui| { view.show(ui, &colors); });
    }
}
```

Assertions worth making (in value order):

1. It draws at all — no panic, no duplicate-id warning, no negative size at 1440×900, 900×900, 600×844, 390×844.
2. It says the right thing — `harness.get_by_label("Allow once")`, `get_by_label("Message Smutje")`. These queries are AccessKit queries, so writing them *is* the accessibility check. This is the single best reason to adopt kittest: it collapses "frame test" and "a11y pass" into one artefact.
3. State-dependent presence — a fixture with an answered prompt must not render "Allow once"; a fixture with a running turn must render the live status line.
4. Roles on custom-painted widgets — `harness.get_by_role(egui::Role::Button, …)` for painted chips and caret overlays.

Keep the gallery's existing raw two-frame helper (no extra dependency, pure layout smoke); migrate it to kittest only if it starts asserting behaviour.

Frame tests must run over `ThemeChoice::Dark` and `ThemeChoice::Light` (§8 step 7). `ThemeChoice::System` resolves to one of the two, so it adds nothing.

### Pattern 7: Streaming accessibility is a live region, not a new API

**What:** egui 0.37 has no `announce()`; it exposes `Context::accesskit_node_builder` and re-exports `accesskit`/`Role` (`egui-0.37.0/src/context.rs:4203`, `src/lib.rs:443`). AccessKit carries `Node::set_live(Live::Polite)`.

```rust
fn live_status(ui: &mut Ui, text: &str, colors: &Colors) -> Response {
    let mut response = ui.label(RichText::new(text).small().color(colors.text_muted));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(egui::Role::Label);
        node.set_live(egui::accesskit::Live::Polite);
        node.set_label(text);
    });
    response.mark_changed();          // ValueChanged output event -> screen reader
    response
}
```

Use this once per screen, on the single "what is happening now" line (`ui/message.rs::live_status` exists and is the natural home). Announcing every token would be worse than silence.

---

## Data Flow

### Event stream → reducer → view → component → action

```
Server WS frame
    ↓ live.rs::parse_server_frame
RawEvent { id, payload: Value }
    ↓ Live::handle_text: advance last_event_id, then
SessionState::apply_payload_json      ← unknown events keep the cursor and change nothing
    ↓ reducer.rs::apply -> EventPayload arms
SessionState { messages, permissions, usage, todos, live_diffs, executor, handoff, checkpoint }
    ↓ ClientApp builds the screen view model (borrows state + owned labels)
SessionView / ChatView / SettingsView / OnboardingView / EditorView
    ↓ ui/chat_stream.rs::items(&SessionState)  (pure)
Vec<StreamItem>  →  ui::tool_card / tool_line / shell_block / task_card / thinking_block / todo_list …
    ↓ show(ui, colors)
*Action  →  ClientApp dispatch  →  api.rs (Promise) / task.rs::spawn / Live::reconnect
```

Three invariants to preserve (each is already documented and load-bearing):

1. **The reducer never learns about egui or I/O.** `SessionState` is unit-tested without a window (`reducer.rs` module docs). Every new screen state goes in `state.rs`, never in the reducer.
2. **The view model never holds a `Promise`.** Promises belong to `ClientApp`; a view receives plain `Option<&T>` and an `Option<&str>` busy label.
3. **Actions are the only exit.** A view does not call `api.rs`; it returns an enum. This is what makes the frame test a pure draw.

### Loading flow per screen (what to call, when)

| Screen | Loads on entry | Events consumed live |
|---|---|---|
| Session | `messages`, `tree/root`, `sync/status` (already); models for the context meter | all `EventPayload` variants |
| Chat | nothing extra — reuses the open session's `SessionState`; `models` for the CONTEXT bar | same stream |
| Settings | `devices`, `providers`, `models` (already in `open_settings`) | none |
| Onboarding | `login_providers`, `executors` (for sandbox facts), `projects` | none |
| Editor | `read_file`, `diagnostics`, `terminals` (already) | `FileDiff` for hunks |

Do not add polling. `has_pending()` (`app.rs:510`) already drives repaint cadence; a screen that needs a value must express it as a promise slot so the existing 120 ms repaint logic covers it.

---

## Suggested Build Order

Dependency graph (→ means "must land first"):

```
A. Enablers ────────────────────────────────────────────────┐
   A1 JetBrains Mono + fallback chain                       │
   A2 state::Screen + ui_main router + TopBar variants      │
   A3 ui/diff.rs extraction                                 │
   A4 ui/test_harness.rs + egui_kittest dev-dep             │
      │                                                     │
      ├──► B. Session view (§4.1) ──► C. Agent chat (§4.2) ─┤
      │      B1 ui/chat_stream.rs        C1 route + header  │
      │      B2 SessionView/actions      C2 right sidebar   │
      │      B3 context panel tabs       C3 compact stream  │
      │      B4 frame test              C4 frame test       │
      │                                                     │
      ├──► D. Settings (§4.5) ──────► E. First run (§4.6)   │
      │      D1 segmented/field/nav     E1 OnboardingView    │
      │      D2 categories on endpoints E2 reuses D's form   │
      │      D3 Form/JSON toggle        E3 step chips        │
      │      D4 frame test              E4 frame test        │
      │                                                     │
      └──► F. Editor/terminal polish (§4.3) + a11y (§7) ◄────┘
             F1 ui/presence.rs, F2 hunk toolbar, F3 hover_card,
             F4 terminal tabs, F5 a11y sweep + live region
```

### Phase A — Enablers (one phase, four small deliverables)

| Item | Why it must be first |
|---|---|
| A1 Bundle JetBrains Mono (400/500/700) + Nerd Font symbols + emoji/CJK fallback in `theme::install_fonts` | `install_fonts` (`theme.rs:405`) currently only reorders egui's bundled `Hack`. Every screen's text metrics change when the real font lands, so landing it after the screens means re-checking every frame test and every manual pass. |
| A2 `state::Screen` + `ui_main::route` + `TopBar` variants | Settings, Chat focus and First run cannot be screens without it. Doing it first means each screen phase is purely visual. |
| A3 `ui/diff.rs` (move `parse_unified`/`render_diff`, keep re-exports) | ToolCard, editor hunks, context panel and (later) phone review all need one row model. Moving it in the Session phase forces that phase to touch four files unnecessarily. |
| A4 `ui/test_harness.rs` + `egui_kittest = "0.37"` dev-dependency | Every screen phase ships a frame test; the harness is what makes that cheap. Also fixes the "no lib target" constraint before anyone writes a `tests/` file that cannot import anything. |

Acceptance: gallery test still green in both themes at 1440 and 390; a `Screen` round-trip unit test; one kittest smoke test proving the harness sees a label.

### Phase B — Session view (§4.1)

Order inside the phase: `chat_stream::items` → `SessionView` shell (panels + header + composer) → context panel (Tabs + JjLogItem + changed files) → bottom panel (Terminal/Problems/Debug tabs) → frame test.

Dependencies created for later phases:
- `chat_stream` is the only renderer; Phase C consumes it with `Density::Compact` and adds nothing to the message walk.
- `ui/tabs.rs` gains the "text tab with count" variant used by Problems and Modified Files.
- `ToolCard` body switches to `ui/diff`, which is the same row renderer Phase F's hunk overlay uses.

Pitfall specific to this phase: the current header shows "N events · streaming" debug vocabulary. Replace it with `turn N · jj <change>` from `state.last_checkpoint` (`SyncCheckpointResponse.change.change_id`) — the data is already in `SessionState`.

### Phase C — Agent chat (§4.2)

Why after B and not before: C is a *recomposition* of B's stream. Building C first would put the compact renderer in place and then force B to re-derive it. Concretely, C adds only:

- route `Screen::Chat` + 44 px header + centered 880 px column;
- the right sidebar (CONTEXT / RUNNING ON / LSP AND MCP / MODIFIED FILES / IN THIS SESSION) — five small structs, all fed from `SessionState` plus `settings_data.models` and `executors.items`;
- auto-collapse of `ThinkingBlock` when agent text starts (state: derive from the last message's parts; no new field);
- `Composer::prompt_style(true)` — the variant already exists (`ui/composer.rs`, used by the gallery).

Do **not** build a second message walker here. If C needs a component B does not use, it belongs in `ui/`, not in `ui_chat.rs`.

### Phase D — Settings (§4.5)

Why before First run: §4.6 step 2 is the Settings provider form inside a wizard. Build the form once as `ui::field` + a `ProviderForm` view model in `ui_settings.rs`, and export the form model so `ui_onboarding.rs` reuses it verbatim.

Structural change: delete `Dialog::Settings`; route to `Screen::Settings`; `open_settings()` keeps its name (palette + top bar call it) but sets `screen`.

New primitives (add to gallery in the same phase, or `clippy -D warnings` will flag dead code until a screen uses them): `segmented`, `field`, `nav_list`.

Form/JSON honesty: the API can round-trip providers/credentials, models, devices, theme/font size (local). It cannot round-trip agents/permissions, sandbox, plugins, budgets. Two defensible options — pick one in `docs/decisions.md`:
1. **Scoped JSON view** (recommended): the toggle shows the JSON for the category that is editable (providers), validated with `serde_json` and inline line/column errors. Everything else renders "server-managed".
2. **opencode.json via the file API** (`api.read_file`/`write_file` exist): a real config editor with parse errors, but it needs a project selected, bypasses per-device scope, and cannot give schema errors better than serde's. Only take this if the user wants config editing in this milestone; it is a bigger phase.

Phase F does not depend on D, so D and F could swap; D first is better because First run (E) then follows immediately and the milestone's most user-visible onboarding gap closes.

### Phase E — First run (§4.6)

Depends on D's `ProviderForm` and `ThemeChoice` picker. New state: `state::OnboardingState { step, server, handle, provider_tested, theme_chosen, .. }` and `Screen::Onboarding`.

Entry rule: after auth, if `projects.is_empty()` and `persisted.onboarding_done == false`, route to Onboarding. Keep a skip ("I'll do this later") that sets the flag — otherwise a user with server-side projects on another device is trapped.

Step 3 (sandbox) is the only step with no endpoint: render `ExecutorInfo.runtime` facts for the server executor plus an explicit "the server reports the sandbox when a session starts" line. Do not fake a green check.

### Phase F — Editor and terminal polish (§4.3) + accessibility (§7)

Why last: it consumes `ui/diff` (A3), `ui/tabs` (B), and the composer injection path (`ui_session`'s `self.composer`), and nothing downstream consumes it. §8 also puts editor in Phase 7 (shipped), so this is polish, not a dependency of anything.

Scope check against what exists:

| §4.3 element | Status |
|---|---|
| File tree with `M`/`A` badges, "Find file" | exists in `ui_context.rs`; needs token/badge polish |
| Editor tabs with presence dots | tabs exist; dots need `ui/presence` and only self/agent data |
| Syntax colours, current-line highlight | exists (`editor_util`, `theme::Syntax`) |
| Agent hunk lines + floating "agent change 1 of 2 · Accept · Reject" | row painting exists (`components::render_diff`), hunk UI exists (`ui_editor.rs:1998`); needs the toolbar to float and share `ui/diff` rows |
| LSP wavy underline + hover card with actions | underline/hover popup exist (`HoverPopup` in `state.rs`); the *card* and its "Ask Smutje" action do not |
| Presence carets + name flags | absent — render-only for self/agent (`ui/presence.rs`) |
| Terminal tabs ("sandbox 1", "sandbox 2 · Ana") | tabs exist ad hoc in `ui_terminal.rs:334`; move to `ui/tabs` and add the presence suffix when a second participant exists |
| "Send output to Smutje" | exists (`ui_terminal.rs:353`) |
| Debug console tab | deferred — Phase 8 |

Accessibility across the milestone, not just here: add roles/labels **in the phase that builds the widget**, and make kittest label queries the regression test. Phase F then does the audit: every custom-painted hit target (top-bar buttons `SET`/`LEFT`/`RIGHT`/`TERM`, executor pill, sidebar rows, jj nodes, presence carets, hunk buttons) has a `Role` + label, plus the live-region line from Pattern 7.

---

## Scaling Considerations

Here "scale" means viewport and data volume, which is what actually breaks an immediate-mode UI.

| Concern | 1440×900 desktop | 900–720 px | 390×844 phone |
|---|---|---|---|
| Layout | Sidebar 232 + context 340 + terminal 168, all resizable (`ui_main.rs:66-103`) | side panels collapse to `MobileTab` overlays (implemented) | single tab, `TOUCH_TARGET` minimums |
| Chat column | full width | full width | full width, bubbles |
| Agent chat | 880 px centered column + 280–320 sidebar | column full width, sidebar wraps below | sidebar below the stream, collapsible sections |
| Settings | 260 nav + 860 content | nav becomes a ComboBox (already the pattern in `ui_settings.rs:200`) | single column, "Save to" wraps |
| Onboarding | 1040 two-column card | stacks | stacks, 44 px buttons |
| Data | scroll areas with `stick_to_bottom` (exists) | same | same |

Real bottlenecks, in order: (1) **message list length** — `chat_ui` walks every message every frame; if a 500-message history gets slow, virtualise with `ScrollArea::show_rows` on a precomputed `Vec<StreamItem>`, which is only possible *because* Pattern 3 extracts the item list; (2) **diff rendering** — `MAX_DIFF_LINES = 3000` in `components.rs` already caps it, keep that cap in `ui/diff`; (3) **reducer clones** — `select_session` caches `SessionState` per session (exists), do not add per-frame clones of `messages`.

Do not add caching, memoisation, or `Arc` sharing in this milestone. There is no evidence of a frame-time problem, and premature caching in immediate mode produces staleness bugs that cost more than the frames.

---

## Anti-Patterns

### Anti-Pattern 1: A screen method that both draws and dispatches

**What people do:** keep extending `impl ClientApp` — `fn session_view(&mut self, ui)` that reads state, draws, and calls `self.send_current_message()` inline (today's shape, `ui_session.rs:85`).
**Why it's wrong:** the screen can only be exercised by constructing `ClientApp`, which needs `task::init`, an `Api` with a reqwest client, and a `Live` socket. `bins/client` has no lib target, so the test would also have to live in the same file and would still need all of that. The milestone requires a frame test per rebuilt screen.
**Do this instead:** Pattern 2 — `View::show -> Action`, adapter dispatches. Draw path = fixtures only.

### Anti-Pattern 2: A second chat renderer for focus mode

**What people do:** copy `chat_ui`/`message_ui`/`part_ui` into `ui_chat.rs` and tweak spacing.
**Why it's wrong:** `chat_ui` already handles orphan tool results, call/result pairing, compaction markers, todo rebuilds. Two copies means every future protocol part is implemented twice and diverges silently (`→ Read` in one screen, nothing in the other).
**Do this instead:** Pattern 3, one `chat_stream::items` + `Density`.

### Anti-Pattern 3: A component that imports `components.rs` or `ClientApp`

**What people do:** `ui/tool_card.rs:111` calls `components::render_diff` today; the next step is passing `&ClientApp` so a card can fetch a file.
**Why it's wrong:** it breaks the rule in `ui/mod.rs`, makes the gallery unable to draw the card from fixtures, and puts I/O in the draw path.
**Do this instead:** components take data and return an action (`ToolCard::action("Open in editor")` → caller maps it). Shared painting helpers move *into* `ui/` (`ui/diff.rs`), never out to `components.rs`.

### Anti-Pattern 4: Fabricating backend state to match the mockup

**What people do:** hard-code "rust-analyzer ok", "3 connected", "sandbox · network off", or a green check on the onboarding sandbox step.
**Why it's wrong:** the milestone forbids new backend capability, and a lying status bar is worse than an absent one — it destroys trust in every other indicator, including the ones that are real.
**Do this instead:** Pattern 4. `Option`, "not reported", or the section omitted, with a `docs/decisions.md` entry naming the missing capability.

### Anti-Pattern 5: Screenshot-diff tests

**What people do:** enable `egui_kittest`'s `snapshot` + `wgpu` features and commit PNGs.
**Why it's wrong:** the milestone explicitly says "No CI screenshot diffing"; font rasterisation and GPU differences make the images platform-dependent, and a failing diff tells you *that* pixels moved, never *why*.
**Do this instead:** behavioural assertions through AccessKit queries + layout smoke at four sizes and two themes.

### Anti-Pattern 6: Routing by mutating `Dialog`

**What people do:** add `Dialog::FirstRun`, `Dialog::ChatFocus`, and draw them as `Window`s over the session.
**Why it's wrong:** a `Window` cannot own the top bar, cannot be the target of "Back to chat", and stacks over a session that keeps streaming behind it — §4.5/§4.6 are screens, not modals.
**Do this instead:** `Screen` for routes, `Dialog` for modals only.

---

## Integration Points

### Internal boundaries

| Boundary | Communication | Notes |
|---|---|---|
| `live.rs` → `reducer.rs` | `EventPayload` (typed) or JSON (tolerant) | unknown events must keep advancing `last_event_id` (`live.rs:273-288`) |
| `reducer.rs` → view models | `&SessionState` | no cloning of `messages` per frame |
| view models → `ui/*` | borrowed `&str` + small owned labels | components borrow; owning labels in the view avoids lifetime fights (see `StatusFacts` precedent, `ui_main.rs:260`) |
| view models → `ClientApp` | `*Action` enum | the only mutation path |
| `ClientApp` → `api.rs` | `task::spawn` → `poll_promise::Promise` → `task::take_ready` | never block the frame; add every new promise to `has_pending()` |
| `ui/*` ↔ `ui/*` | direct struct composition (`ToolCard` inside `chat_stream`) | one direction only; no component calls a screen |

### External services / endpoints each screen may use

| Screen | Endpoints/events used | Verified in |
|---|---|---|
| Session | `GET/POST sessions/{id}/messages`, `POST permissions/{rid}`, WS `/events/ws`, `GET tree`, `sync/status` | `api.rs:224-295,297,459`, `live.rs:345` |
| Chat | same session stream + `GET models` | `api.rs:632` |
| Settings | `GET devices`, `POST devices/{id}/revoke`, `GET providers`, provider credential upsert/delete, `GET models`, `me` | `api.rs:202-213,513,632,197` |
| Onboarding | `GET auth/login/providers`, OIDC/AT Proto start + exchange, `POST projects`, `GET executors` | `api.rs:129-186,219,519` |
| Editor/terminal | `read_file`, `write_file`, `lsp/*`, `terminals` CRUD + terminal WS | `api.rs:311-453` |

---

## Sources

Repo evidence (HIGH):
- `bins/client/src/{app,reducer,live,state,theme,components}.rs`, `bins/client/src/ui/*.rs`, `bins/client/src/ui_*.rs` (read 2026-11-16)
- `bins/client/Cargo.toml` — `[[bin]]` only, `egui/eframe 0.37`, no lib target
- `crates/protocol/src/{model,provider,executor,event}.rs` — `Session` has no context limit, `ModelInfo.context_window` does, `ExecutorInfo.runtime` exists, no presence type
- `docs/ui-design.md` §2–§9, `docs/state.md`, `docs/decisions.md`, `.planning/codebase/{ARCHITECTURE,TESTING}.md`, `.planning/PROJECT.md`

External (HIGH):
- egui 0.37.0 source, local registry: panel ordering rules and `CentralPanel` last (`containers/panel.rs`), `Context::accesskit_node_builder`, `Context::enable_accesskit`, `pub use accesskit`/`pub use accesskit::Role` (`lib.rs:443-444`), `Response::mark_changed`/`widget_info`/`labelled_by`
- `egui_kittest` 0.37.0 (published 2026-10-15, version-matched to egui 0.37): `Harness::builder().with_size(..).build(|ctx| ..)`, `Harness::run/step`, `Queryable::get_by_label`, AccessKit node assertions, optional `snapshot`+`wgpu` features (explicitly not adopted)
- Context7 `/websites/rs_egui_kittest_0_33_1`, `/websites/crates_io_crates_egui_kittest`, `/websites/rs_egui`

MEDIUM:
- Exact phase granularity in the build order (a judgement about reviewable units, not a measured dependency cost)
- The Settings Form/JSON compromise (option 1 recommended) — needs a decision entry once the user confirms scope

---

*Architecture research for: Smutje egui client, §8 steps 2/3/4/7*
*Researched: 2026-11-16*
