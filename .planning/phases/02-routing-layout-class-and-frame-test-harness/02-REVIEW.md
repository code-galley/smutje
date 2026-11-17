---
phase: 02-routing-layout-class-and-frame-test-harness
reviewed: 2026-11-17T17:15:26Z
depth: standard
files_reviewed: 31
files_reviewed_list:
  - bins/client/src/app.rs
  - bins/client/src/editor_util.rs
  - bins/client/src/main.rs
  - bins/client/src/router.rs
  - bins/client/src/state.rs
  - bins/client/src/theme.rs
  - bins/client/src/ui/composer.rs
  - bins/client/src/ui/diff.rs
  - bins/client/src/ui/executor_option.rs
  - bins/client/src/ui/fixtures.rs
  - bins/client/src/ui/gallery.rs
  - bins/client/src/ui/mod.rs
  - bins/client/src/ui/primitives.rs
  - bins/client/src/ui/screen_tests.rs
  - bins/client/src/ui/sidebar.rs
  - bins/client/src/ui/tabs.rs
  - bins/client/src/ui/test_harness.rs
  - bins/client/src/ui/text.rs
  - bins/client/src/ui/tool_card.rs
  - bins/client/src/ui/top_bar.rs
  - bins/client/src/ui_context.rs
  - bins/client/src/ui_editor.rs
  - bins/client/src/ui_executor.rs
  - bins/client/src/ui_login.rs
  - bins/client/src/ui_main.rs
  - bins/client/src/ui_session.rs
  - bins/client/src/ui_settings.rs
  - bins/client/src/ui_terminal.rs
  - crates/editor/src/diff.rs
  - crates/editor/src/lib.rs
  - docs/decisions.md
findings:
  critical: 2
  warning: 8
  info: 5
  total: 15
status: issues_found
---

# Phase 2: Code Review Report

**Reviewed:** 2026-11-17T17:15:26Z
**Depth:** standard
**Files Reviewed:** 31
**Status:** issues_found

## Summary

Reviewed `git diff 3d014a3..HEAD` for the 31 listed files at standard depth, plus the parts
of the pre-existing code the phase's new seams now call (`ui_editor::editor_shortcuts`,
`ui_context::context_panel`, the egui 0.37 sources the harness relies on). The shipped
suite was run (`mbx test -p smutje-client -p smutje-editor`): 162 + 54 tests pass.

**What the phase asked to be judged, and the verdict:**

- **Can the harness pass vacuously?** Mostly no. `the_harness_fails_an_empty_screen`,
  `the_harness_fails_a_missing_signature`, `the_harness_fails_below_its_text_minimum`,
  `an_anonymous_control_fails_the_label_assertion` and `an_unreachable_control_never_gains_focus`
  are `#[should_panic]`/negative cases that execute and pass, so every positive assertion they
  guard has a demonstrated failure mode. One residual hole: `assert_controls_are_labelled`
  passes when *no* interactive node exists, and the vacuity guard lives in one caller only
  (WR-05).
- **Does the AccessKit predicate exclude egui's scroll bar and catch an unlabelled client
  control?** Yes, verified against egui 0.37 source: `accessibility::is_input` (src/accessibility.rs:47-192)
  omits `Role::ScrollBar` and `Role::Unknown`; the scroll bar declares `Role::ScrollBar`
  (`containers/scroll_area.rs:1473`) so it is skipped by both arms, while a focusable widget
  with no `widget_info` gets a `Default` node (`context.rs:651-675`) whose role is `Unknown`,
  which the second arm catches. Sound.
- **Does `parse_with_remainder` report what it claims?** Yes. The cap check runs after the
  `lines.next()` that consumed `raw`, and `Some(1 + lines.count())` includes that line, so the
  count is exactly `input lines − represented rows`; the `MAX_DIFF_LINES + 7 → Some(7)` and
  `exactly MAX → None` cases in its test are arithmetically correct. The doc's "one input line
  always produces at most one row" is true of every branch. The *consumers* mishandle the
  truncation, which is WR-04.
- **Do `LayoutClass` and panel mounting agree at 599/600 and 899/900?** Yes for the class
  boundaries (`<600` Phone, `<900` Compact, else Desktop) and the mounts in `main_ui`, and the
  shell re-derives from `ctx.viewport_rect()` (the window), matching `theme::is_phone_width`.
  The disagreement is elsewhere: the *destination* is not mounted at Phone unless the mobile
  tab happens to be Chat (CR-02).
- **Can the router drop a running session?** No. `Router` is a single `Screen`, `go` writes
  only that field, and nothing on the crumb path or palette path calls `close_session`. The
  session survives navigation; `top_bar`'s Projects branch touches only `left_open` and
  `mobile_tab`.

Two blockers are real, reachable, and introduced by this phase: the global Escape consume
breaks every editor-level Escape affordance, and phone-width navigation to a screen renders
nothing.

## Critical Issues

### CR-01: The global Escape consume kills vim mode and every editor Escape popup

**File:** `bins/client/src/app.rs:479` (regression; consumers at `bins/client/src/ui_editor.rs:779`, `:853`, `:1526`, `:1652`, `:1722`)

**Issue:** D-27 changed the handler from `input.key_pressed(Key::Escape)` to
`input.consume_key(Modifiers::NONE, Key::Escape)` and it consumes **unconditionally** — the
`if escape { … }` block only decides what to do *after* the event has been removed:

```rust
let escape = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
```

`InputState::count_and_consume_key` (`egui-0.37.0/src/input_state/mod.rs:712-732`) *removes*
the matching `Event::Key` from `input.events`. `ClientApp::handle_shortcuts` runs before the
UI is drawn (`app.rs:727-732`: `poll_all`, `handle_shortcuts`, `apply_theme`, `persist_if_dirty`,
`frame_ui`), so by the time `frame_ui` reaches `editor_panel` → `editor_shortcuts`
(`ui_editor.rs:1045`) there is no Escape event left. Every one of these is dead whenever the
client is authed (i.e. always, once signed in):

- `ui_editor.rs:853` — vim `Insert` → `Normal`. **Escape no longer leaves insert mode**; the
  editor's vim mode is unusable with the documented key.
- `ui_editor.rs:779` — completion popup dismissal.
- `ui_editor.rs:1526` — finder close.
- `ui_editor.rs:1652` — code-locations popup close.
- `ui_editor.rs:1722` — hover popup dismissal (it now stays open forever, because the `esc`
  branch that was supposed to skip `self.editor.hover = Some(popup)` never fires).

None of these is a modal or a navigation, so D-27's "Escape has one job" rationale does not
cover them; the decision recorded in `docs/decisions.md` ("no focused widget underneath also
reacts to the same press") is exactly the effect that broke them. No test covers the
interaction: the three new Escape tests call `frame_ui` with `right_tab == ContextTab::Files`,
where no editor is mounted.

**Fix:** Consume only when the press has a modal to dismiss, so the event survives for widget
consumers otherwise:

```rust
// D-27: consume only when there is something to dismiss, so a widget's own
// Escape (vim insert→normal, finder, popups) still sees the press.
let dismissable = self.palette.open || self.dialog != Dialog::None;
let escape = dismissable
    && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
```

If the "never reach a widget" property must hold while a dialog is open, keep the consume
behind `dismissable` as above (nothing behind a dialog is reachable anyway). Add a regression
test that presses Escape with the editor mounted and asserts the vim mode moved
(`harness.press(Key::Escape, |ui| { app.handle_shortcuts(ui.ctx()); app.frame_ui(ui) })`).

### CR-02: At phone width a routed destination is only drawn when the mobile tab is Chat

**File:** `bins/client/src/ui_main.rs:60-68` (with `bins/client/src/ui_settings.rs:31-40`, `bins/client/src/ui_main.rs:1470-1472`)

**Issue:** The Phone branch draws the router's body only in the `Chat` arm:

```rust
.show(ui, |ui| match self.mobile_tab {
    MobileTab::Sessions => self.sidebar(ui),
    MobileTab::Chat => self.central(ui),     // <- the only place the route paints
    MobileTab::Files => self.files_panel(ui),
    ...
});
return;
```

Nothing that navigates ties the destination to `mobile_tab`:

- `open_settings` (`ui_settings.rs:31-40`) only does `self.router.go(Screen::Settings)`.
- `run_palette` (`ui_main.rs:1470-1472`) does `router.go(Screen::AgentChat | FirstRun)` /
  `open_settings()` without touching `mobile_tab`; the palette's *panel* actions
  do set it (`:1445`, `:1451`, `:1456`, `:1464`), which shows the asymmetry is accidental.

So on a phone: tap the mobile `Files` (or Terminal/Diff/Sync/Sessions) tab, then tap `SET` in
the top bar — `top_bar_buttons` keeps `SET` at Phone precisely so settings stays reachable
(`ui_main.rs:272-278`) — and nothing happens. The breadcrumb immediately renders
`smutje / … / Settings` (`crumb_labels` at `ui_main.rs:219-224`) while the body still shows
the file tree: the frame and the route disagree. The same applies to Agent chat and First run
from the palette, and to a crumb that targets `Screen::Session` while a panel tab is active.

This is a regression, not a gap: before this phase Settings was `Dialog::Settings` drawn by
`dialogs_ui` over whatever tab was selected, so the phone behaviour worked. The 40-case matrix
cannot see it because every fixture leaves `mobile_tab` at its `Chat` default
(`app.rs:240`), so `settings Settings 390×844 Phone Dark` passes.

**Fix:** Make navigation a single seam that also selects the body, e.g.

```rust
/// The only way a destination changes (D-24, D-29).
fn navigate(&mut self, screen: Screen) {
    // A screen destination owns the body at every width; at Phone the tab bar
    // chooses among panels, and the Chat arm is the one that draws it.
    if screen != Screen::Projects {
        self.mobile_tab = MobileTab::Chat;
    }
    self.router.go(screen);
}
```

and call it from `open_settings`, `run_palette`, the crumb handler and the sidebar arms.
Add a Phone case to `the_settings_route_is_reachable_from_the_top_bar` that first sets
`app.mobile_tab = MobileTab::Files` and asserts the rendered frame contains `SETTINGS`.

## Warnings

### WR-01: `crumb_target`'s arithmetic disagrees with how the crumb list is built

**File:** `bins/client/src/router.rs:143` (with `bins/client/src/ui_main.rs:194-198`, `:218-236`)

**Issue:** `crumb_target` decides "the crumb before the last one is the session" from
`index + 2 == crumb_count`, but the crumb *list* is built from `selected_project_meta()` and
`selected_session_meta()` (lookups in `self.projects` / `self.sessions`), while `has_session`
is passed as `self.selected_session.is_some()`. The two can disagree whenever a session is
selected but not yet in the loaded list — the exact state at startup with a persisted session
(`app.rs:167-169` sets `selected_session` and `pending_restore_session` before
`load_sessions` returns) and whenever `load_sessions` fails offline.

Concretely, with `selected_session == Some(..)` and `sessions` empty, on Settings the labels
are `["smutje", "Settings"]` (2 crumbs) and `crumb_target(0, 2, true)` hits
`0 + 2 == 2` → `Some(Screen::Session)`. Clicking the root crumb — the one crumb that can only
mean "go home" — navigates to the session route instead of Projects, and
`top_bar::TopBarAction::Crumb` then also skips the `mobile_tab = Sessions` fix-up
(`ui_main.rs:199-204`). The router test only covers the four self-consistent paths, so it
cannot catch this.

**Fix:** Pass what the labels actually contain instead of inferring it:

```rust
pub fn crumb_target(
    &self,
    index: usize,
    layers: CrumbLayers,   // { has_project: bool, has_session_crumb: bool }
) -> Option<Screen>
```

or simply have `crumb_labels` return `Vec<(String, Option<Screen>)>` so each crumb carries its
own target and the arithmetic disappears.

### WR-02: The composer's `widget_info` downgrades the multiline text input's role

**File:** `bins/client/src/ui/composer.rs:115-117`

**Issue:** `egui::TextEdit` already fills its own node and *refines* the role from the generic
`Role::TextInput` to `Role::MultilineTextInput` (`egui-0.37.0/src/widgets/text_edit/builder.rs:1088-1125`).
The new call runs after `ui.add` and `fill_accesskit_node_from_widget_info` does an
unconditional `builder.set_role(info.role)` (`response.rs:1013-1017`), so the composer is
announced as a **single-line** text input. It also replaces the widget's own
`current_text_value`/`hint_text` metadata.

Second effect: `Response::widget_info` emits an `OutputEvent` instead of updating the node
when the response is clicked/changed (`response.rs:945-985`). On every keystroke
`response.changed()` is true, so this call pushes a second `OutputEvent::ValueChanged` for the
composer into `platform_output.events` on top of the one `TextEdit` already emitted.

**Fix:** Do not call `widget_info` on a `TextEdit`. Give it a label the way egui expects —
name it from a visible label with `labelled_by`, or set the node directly:

```rust
ui.ctx().accesskit_node_builder(response.id, |node| {
    node.set_label("Message");
});
```

leaving the role as `MultilineTextInput`.

### WR-03: `primitives::clickable_row` is still an unnamed interactive node

**File:** `bins/client/src/ui/primitives.rs:425-455` (used at `bins/client/src/ui_context.rs:443`)

**Issue:** `clickable_row` allocates `Sense::click()` and never calls `widget_info`, so egui
creates a `Role::Unknown`, unlabelled node — precisely the defect
`an_anonymous_control_fails_the_label_assertion` is built to catch. The phase's coverage claim
("Every custom-painted interactive control carries an AccessKit role and a non-empty accessible
name", `02-06-SUMMARY.md` D1) does not hold for it, because the gate only renders the gallery
and the gallery does not draw the jj log / file tree. `REQUIREMENTS.md`'s FOUND-09 is
"Interactive components expose AccessKit roles and labels", not "gallery components", so the
requirement is not fully met; `docs/decisions.md` defers it to Phase 9 (A11Y-03), which is a
reasonable owner but makes D1's wording overstate what was verified.

**Fix:** Take the label the row already has (the file name in `file_tree_entries`, the change
description in the jj log) and pass it in:

```rust
response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
```

and extend `the_gallery_draws_every_component_in_both_themes` with a `clickable_row` sample so
the tall-capture gate covers it.

### WR-04: The `MAX_DIFF_LINES` cap silently truncates counts and the editor's hunk cards

**File:** `bins/client/src/ui/tool_card.rs:130-134` (and `bins/client/src/ui_editor.rs:2007-2021`)

**Issue:** Before this phase `render_diff` capped only the *painted* rows (`components.rs:453`
`.take(MAX_DIFF_LINES)`) while `count_changes` counted every parsed line. Now
`count_changes` is `diff::counts(&diff::parse(patch))`, and `parse` stops at 3000 rows, so the
tool card's `+N / −M` header under-reports any patch longer than 3000 lines — and the body
paints `… N more diff lines` right below it, so the header is visibly wrong rather than merely
incomplete.

The same cap hits the editor hunk view: `hunks` comes from `diffy` (uncapped) but
`hunk_ranges` comes from the capped `parse`. Past the cap `ranges.get(index)` is `None`, so
later hunks render as an empty card with `+0 −0`, no preview — and their Accept/Reject buttons
still apply the real hunk. The in-code comment ("A missing range degrades to a header-only
card") documents the *degradation* but not that the cap is now a normal way to reach it, and
the `hunk_rows_match_the_editor_hunks` test only uses 8- and 11-line documents.

**Fix:** Count from an uncapped pass (or from the hunk headers' counts), and stop the editor
from pairing a capped row list with an uncapped hunk list:

```rust
// Counts describe the patch, not the visible window: either count with the cap
// disabled, or report the truncation next to the number ("3000+ / 12").
pub fn count_changes(patch: &str) -> (u32, u32) {
    let (rows, truncated) = crate::ui::diff::parse_with_remainder(patch);
    debug_assert!(truncated.is_none(), "counts must not be cut by the display cap");
    crate::ui::diff::counts(&rows)
}
```

For the editor, either parse without a cap (the hunk view is bounded by the file) or bail out
with a visible note when `ranges.len() != hunks.len()`.

### WR-05: `assert_controls_are_labelled` passes when the frame has no interactive nodes

**File:** `bins/client/src/ui/test_harness.rs:306-336`; unguarded caller at `bins/client/src/ui/gallery.rs:923`

**Issue:** The assertion only requires `!tree.nodes.is_empty()`. A capture of purely
non-interactive labels yields an empty offender list and passes. The vacuity guard
(`interactive_node_count(..) > 0`) exists only in `every_gallery_control_is_labelled`
(`test_harness.rs:489-495`); the phase-closing content sweep
`the_gallery_draws_every_component_in_both_themes` calls the gate without it. If a refactor
moved the gallery's controls behind a `CollapsingHeader` that defaults closed, the label gate
would keep reporting success while checking nothing.

**Fix:** Move the guard inside the assertion so no caller can forget it:

```rust
let checked = tree.nodes.iter().filter(|(_, n)| {
    egui::accessibility::is_input(n.role()) || n.role() == egui::Role::Unknown
}).count();
assert!(checked > 0, "{case}: no interactive nodes were visible, so the label assertion would check nothing");
```

and delete the duplicated helper in the test module.

### WR-06: The "one width breakpoint" scan is narrower than the invariant it names

**File:** `bins/client/src/ui/mod.rs:424-448` (proof of the gap: `bins/client/src/ui_main.rs:720`)

**Issue:** `the_shell_has_one_width_breakpoint` greps `ui_main.rs` for exactly two needles,
`available_width() < 72…` and `viewport_rect().width() <…`, then claims the shell "has exactly
one width breakpoint". The same file contains
`let narrow = ui.available_width() < 560.0;` (`project_overview`) which reflows the session
cards — the scan passes on a tree that contradicts its own docstring. Any *new* reintroduced
breakpoint (e.g. `available_width() < 700.0`) also passes. `docs/decisions.md` does carve out
the content-local breakpoints (560, 640, 540/520) deliberately, so the code is defensible; the
*guard and its claim* are not, and the next maintainer will trust the name.

**Fix:** Either rename/rescope the test ("the retired 720 px panel breakpoint does not
return") or make it exhaustive against a documented allowlist:

```rust
// Every width comparison in ui_main.rs must be the class derivation or one of the
// content-local breakpoints recorded in docs/decisions.md.
const CONTENT_BREAKPOINTS: [&str; 4] = ["< 560.0", "< 640.0", "< 540.0", "< 520.0"];
```

### WR-07: The Settings category nav is now inside the scroll area

**File:** `bins/client/src/ui_settings.rs:192-251`

**Issue:** The old code scrolled only the category body:
`ScrollArea::vertical().id_salt("settings-content").show(ui, |ui| match category { … })`, with
the nav `Panel::left` outside it. `settings_route` wraps *everything* — nav panel, search box
and category body — in one `ScrollArea::vertical()` (`:192`), so the nav is content of the
scroll region: it scrolls off-screen and is clipped as soon as the Account/Providers form is
taller than the viewport, at exactly the widths where settings is a full screen. The nav is
also sized from the *content* Ui' height rather than the viewport, so the "panel" no longer
partitions the screen.

**Fix:** Restore the nesting the window had:

```rust
if narrow { /* combo box */ } else { egui::Panel::left("settings-categories")… }
ScrollArea::vertical().id_salt("settings-content").show(ui, |ui| match category { … });
```

### WR-08: A stale `#[allow(dead_code)]` hides two dead router items

**File:** `bins/client/src/main.rs:14-18` (dead items: `bins/client/src/router.rs:88`, `:107`)

**Issue:** The allow's comment says its consumers "arrive in the rest of the wave", but they
have arrived — `ui_main`, `app`, `theme`, `ui_login` and the tests all use the module. What it
now suppresses is real dead code:

- `Router::new()` — production goes through `Router::default()`; only `router.rs`'s own tests
  call `new()`.
- `LayoutClass::is_compact_or_narrower()` — called only by the same tests; `main_ui` hand-rolls
  the identical predicate as `layout != LayoutClass::Desktop` (`ui_main.rs:35`).

Removing the allow would fail `mbx clippy … -D warnings`, which is the desired signal. The
same stale-suppression pattern appears on `ui/fixtures.rs:12` and `ui/test_harness.rs:17`,
where every item is now used.

**Fix:** Delete `#[allow(dead_code)]` from `mod router`, use the accessor
(`let compact = layout.is_compact_or_narrower();`), and drop `Router::new` (or use it in
`from_persisted`: `router: Router::new()`).

## Info

### IN-01: Avatars are announced as buttons but do nothing

**File:** `bins/client/src/ui/primitives.rs:138-141`

**Issue:** `Avatar::show` allocates `Sense::click()` and now declares
`WidgetInfo::labeled(Role::Button, true, …)`. No caller acts on the response — `presence_stack`
uses it only for `.on_hover_text(…)` (`ui/top_bar.rs:204-207`). A screen reader now offers a
button that cannot be activated; the honest role for a badge is no role at all. Phase-introduced
(the role was added to satisfy the new gate rather than to remove the phantom interaction).

**Fix:** Use `egui::Sense::hover()` for the avatar; the hover text keeps working and no node is
created.

### IN-02: The FOUND-10 matrix never renders a Compact frame

**File:** `bins/client/src/ui/screen_tests.rs:16-18`, `bins/client/src/ui/test_harness.rs:208-215`

**Issue:** All four FOUND-10 sizes are Desktop or Phone (900 px is the desktop side of the
line), so the 40-case matrix has no coverage at all between 600 and 899 px. The phase
compensates with targeted cases (`ui_main.rs:1876-1888`, `:1831`, `:1960`), so this is not a
hole in coverage overall — but the headline deliverable of FOUND-10 cannot see a Compact-only
regression, and the module docstring has to explain that.

**Fix:** Add `(800.0, 900.0, "compact", "Compact")` to `Harness::sizes()` and keep the
`floor + 2` rule; the measured table in `screen_tests.rs` records counts rather than asserting
them, so it costs one row per case.

### IN-03: `shell_floor - 1` can panic with an overflow instead of a diagnostic

**File:** `bins/client/src/ui/screen_tests.rs:263`

**Issue:** `shell_floor` is `texts.len()`; if the AgentChat route ever painted zero texts,
`shell_floor - 1` panics with "attempt to subtract with overflow" rather than naming the case.
Cheap fix, and it keeps the failure readable.

**Fix:**

```rust
(fixtures::empty(), "No session is open.", shell_floor.saturating_sub(1).max(1)),
```

### IN-04: `text::shorten` does not honour `max == 0` (pre-dates the diff)

**File:** `bins/client/src/ui/text.rs:52-60`

**Issue:** `shorten("abcdef", 0)` returns `"abcdef"` because of the `|| max == 0` early return,
contradicting "at most `max` characters". The body was moved verbatim from `components.rs`
(`git show 3d014a3:bins/client/src/components.rs`), so this is copied, not introduced here.
No current call site passes 0, so it is latent.

**Fix:** Drop the `|| max == 0` clause and let `take(max.saturating_sub(1))` produce `"…"`, or
document the sentinel ("`0` means unlimited") on the function.

### IN-05: `live_diff_hunks_ui` keeps an unused `path` parameter

**File:** `bins/client/src/ui_editor.rs:1997-2000`, `:2071`

**Issue:** `path` is accepted and then discarded with `let _ = path;`. Every caller passes a
real path (`ui_context.rs:603`), so the signature invites a future reader to believe the path
affects the card identity; it does not (the per-hunk ids are positional).

**Fix:** Remove the parameter, or use it as the id salt for the accept/reject buttons so two
files' hunk cards cannot share widget state:

```rust
ui.push_id(path, |ui| { … });
```

---

_Reviewed: 2026-11-17T17:15:26Z_
_Reviewer: the agent (gsd-code-reviewer)_
_Depth: standard_
