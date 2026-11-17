---
phase: 01-typography-and-design-tokens
reviewed: 2026-11-17T09:45:03Z
depth: standard
files_reviewed: 37
files_reviewed_list:
  - bins/client/Cargo.toml
  - bins/client/src/app.rs
  - bins/client/src/components.rs
  - bins/client/src/main.rs
  - bins/client/src/state.rs
  - bins/client/src/theme.rs
  - bins/client/src/theme/fonts.rs
  - bins/client/src/ui/composer.rs
  - bins/client/src/ui/executor_option.rs
  - bins/client/src/ui/gallery.rs
  - bins/client/src/ui/jj_log_item.rs
  - bins/client/src/ui/message.rs
  - bins/client/src/ui/mod.rs
  - bins/client/src/ui/mode_toggle.rs
  - bins/client/src/ui/permission_prompt.rs
  - bins/client/src/ui/primitives.rs
  - bins/client/src/ui/progress_steps.rs
  - bins/client/src/ui/shell_block.rs
  - bins/client/src/ui/sidebar.rs
  - bins/client/src/ui/status_bar.rs
  - bins/client/src/ui/tabs.rs
  - bins/client/src/ui/task_card.rs
  - bins/client/src/ui/thinking_block.rs
  - bins/client/src/ui/todo_list.rs
  - bins/client/src/ui/tool_card.rs
  - bins/client/src/ui/tool_line.rs
  - bins/client/src/ui/top_bar.rs
  - bins/client/src/ui_context.rs
  - bins/client/src/ui_editor.rs
  - bins/client/src/ui_executor.rs
  - bins/client/src/ui_login.rs
  - bins/client/src/ui_main.rs
  - bins/client/src/ui_session.rs
  - bins/client/src/ui_settings.rs
  - bins/client/src/ui_terminal.rs
  - docs/decisions.md
  - docs/ui-design.md
findings:
  critical: 1
  warning: 8
  info: 11
  total: 20
  necessity: 2
status: issues_found
---

# Phase 01: Code Review Report

**Reviewed:** 2026-11-17T09:45:03Z
**Depth:** standard
**Files Reviewed:** 37
**Status:** issues_found

## Summary

All 37 files in scope were read in full and reviewed against `docs/ui-design.md` (the visual
contract, per `AGENTS.md`), `docs/decisions.md` (the decision log for this phase), and the
egui 0.37 sources vendored in the local cargo registry where behaviour was in question
(`InputState::consume_key`, `Modifiers::matches_logically`, `Color32::gamma_multiply`,
`IdTypeMap::insert_temp`, `Spinner`). No `<structural_findings>` or
`<external_reviewer_evidence>` block was supplied, so this report contains narrative findings
only.

The token work itself is careful: the palette tables are exhaustive and pinned, the contrast
matrix is two-way complete, the spacing scale is closed and boundary-matched, and the wasm
panic path uses `set_text_content` (no markup injection). The problems are that the *new*
contract is not applied everywhere it claims to govern, and that the widget set was built
alongside the old one instead of replacing it.

The single **Critical** finding is in the composer's key handling: `consume_key(Modifiers::NONE,
Key::Enter)` is unscoped, and egui's `matches_logically` treats `Shift` as an *optional* extra,
so this one call swallows Enter for every widget drawn later in the frame — it makes
Shift+Enter send (the hint promises a newline), stops the command palette's Enter from ever
running its action while a session is open, and sends the draft when Enter is pressed in any
dialog field. The behaviour predates this phase's diff but lives in a reviewed file and is
reachable from the shipped UI.

Two further structural observations, recorded here rather than as findings: 11 of the 13 `ui/`
components (`Composer`, `ToolCard`, `ToolLine`, `TodoList`, `PermissionPrompt`, `ThinkingBlock`,
`TaskCard`, `ShellBlock`, `JjLogItem`, `ModeToggle`, `Tabs`) have exactly one consumer — the
gallery — so the gallery layout test is their only coverage; and `docs/decisions.md`
("This phase migrated the shapes, not the screens") explicitly defers the screen files, which
is why the remaining `.strong()` call sites outside `ui/` are not reported as defects.

## Narrative Findings (AI reviewer)

Findings below come from direct reading of the reviewed files and the egui 0.37 sources; no
structural pre-pass and no external reviewer evidence was supplied for this phase, so there is
no `## Structural Findings (fallow)` section.

## Critical Issues

### CR-01: Composer's unscoped `consume_key(NONE, Enter)` steals Enter from every later widget and makes Shift+Enter send

**File:** `bins/client/src/ui_session.rs:388-400` (consume), `bins/client/src/ui_session.rs:425-428` (send);
reached before `bins/client/src/app.rs:678-684` draws dialogs and palette

**Issue:** The composer consumes a bare Enter from the *global* input state at the top of
`composer_ui`:

```rust
let plain_enter = !ime_active
    && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
```

`InputState::count_and_consume_key` (egui 0.37, `src/input_state/mod.rs:712-732`) removes every
matching `Event::Key` from `input.events`, and `Modifiers::matches_logically` deliberately
ignores an *extra* `Shift`/`Alt` (`src/data/input/modifiers.rs:216-226`). Three consequences,
all provable from the code:

1. **Shift+Enter sends instead of inserting a newline.** `(NONE | SHIFT).matches_logically(NONE)`
   is true, so Shift+Enter matches `plain_enter`, the event is deleted before the `TextEdit` at
   line 402 can see it, and `send_requested` is set. The UI advertises the opposite at
   `ui_session.rs:418` and `:421` ("Enter sends · Shift+Enter newline"). The trailing-newline
   cleanup at `391-396` can therefore never run for an Enter keypress.
2. **The command palette's Enter is dead while a session is open.** `session_view` is drawn from
   the central panel (`ui_main.rs:96-102`), i.e. before `dialogs_ui` and `palette_ui`
   (`app.rs:679-681`). `palette_ui` reads Enter at `ui_main.rs:1109-1110` and runs the row at
   `1189-1194`; it always sees `false`, so Enter never runs the selected action. This happens
   even with an empty composer, because `consume_key` runs before the emptiness check.
3. **Enter in a modal sends the draft.** `dialogs_ui` runs after `main_ui`, so pressing Enter in
   the New project / New session / Settings / provider-key fields cannot reach the dialog's
   `TextEdit`, and if the composer is non-empty (`self.composer.trim().is_empty()` is false,
   line 397) the message is posted — running the agent and spending tokens the user did not
   authorise.

The phase's own diff only renamed spacing constants in this function, so this is pre-existing
rather than introduced here; it is reported because it is in scope, reachable, and the highest
impact defect in the reviewed set.

**Fix:** Only treat Enter as "send" when the composer itself owns focus, and never while a
modal, the palette or the file finder is up. Give the `TextEdit` a stable id so focus is
knowable before it is drawn, and reject `Shift` explicitly (egui's modifier matching ignores an
extra Shift, which is what makes Shift+Enter send today):

```rust
let composer_id = egui::Id::unique("smutje-composer");
let focused = ui.memory(|memory| memory.has_focus(composer_id));
let modifiers = ui.input(|input| input.modifiers);
let plain_enter = focused
    && self.dialog == Dialog::None
    && !self.palette.open
    && !self.editor.finder_open
    && !ime_active
    && !modifiers.shift
    && !modifiers.alt
    && !modifiers.ctrl
    && !modifiers.command
    && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));

// …later, when the field is added:
TextEdit::multiline(&mut self.composer)
    .id(composer_id)
    .desired_rows(3)
    // …
```

and drop the `ends_with('\n')` cleanup, which the TextEdit then handles itself.

## Warnings

### WR-01: The selected accent swatch is never applied to egui's `Visuals`, so half the UI stays Rust

**File:** `bins/client/src/theme.rs:833-848`, `bins/client/src/theme.rs:887-902`

**Issue:** `apply` now takes `accent: AccentSwatch` and publishes it for `colors()`, but the
native widget styling is still built from the *base* palettes:

```rust
style_visuals(&mut dark_visuals, &dark(), true);
ctx.set_visuals_of(Theme::Dark, dark_visuals);
```

`style_visuals` copies `colors.selection.bg_fill`, `colors.selection.stroke`,
`colors.text_cursor.stroke`, `widgets.hovered.*` and `widgets.active.*` — all of which read
`colors.accent`/`accent_tint`/`accent_on`. Choosing Ember or Clay therefore recolours every
component that paints from `theme::colors(ctx)` (all of `ui/` and every screen) while egui's own
selection highlight, text caret, hover fill and pressed-button fill remain Rust. The gallery
already renders the swatch row (`gallery.rs:112-117`) and `Persisted::accent` round-trips
(`state.rs:909-922`), so the mismatch is reachable today (and becomes user-facing in Phase 6).
No test covers `Visuals` at all.

**Fix:**
```rust
let dark_palette = dark().with_accent(accent, true);
let light_palette = light().with_accent(accent, false);
let mut dark_visuals = Visuals::dark();
style_visuals(&mut dark_visuals, &dark_palette, true);
ctx.set_visuals_of(Theme::Dark, dark_visuals);
let mut light_visuals = Visuals::light();
style_visuals(&mut light_visuals, &light_palette, false);
ctx.set_visuals_of(Theme::Light, light_visuals);
```
and add a test that `selection.bg_fill`/`text_cursor.stroke` differ between Rust and Clay.

### WR-02: `has_pending()` omits five in-flight promises, so the executor switcher can sit on "No executors reported yet."

**File:** `bins/client/src/app.rs:523-569`; `bins/client/src/ui_executor.rs:104-119`; `bins/client/src/task.rs:26-35`

**Issue:** Repainting is demand-driven: nothing in `task::spawn` wakes the `Context` when a
future completes, so the only thing that makes the app observe a finished promise (besides
input) is `ctx.request_repaint_after(120ms)` behind `has_pending()`. That predicate lists
`health`, `me`, `projects`, `sessions`, `messages`, `send`, both create forms, all nine editor
slots, the three terminal slots, file/sync slots, `providers/models/devices`, the three login
slots, `permission_pending` and the live socket — but not
`settings_data.revoke_pending`, `settings_data.credential_pending`,
`settings_data.delete_pending`, `executors.pending` or `executors.move_pending`.

The first three and `move_pending` are masked because every caller draws `ui.spinner()`, and
egui's `Spinner` calls `ui.request_repaint()` (`egui-0.37.0/src/widgets/spinner.rs:36`). The
executor **list** is not masked: `open_executor_switcher` sets `executors.pending`, the dialog
draws in the same frame with `items` still empty, shows only the hint at `ui_executor.rs:104-106`,
and draws its spinner only for `busy` (move) at `:152-154`. With nothing else pending the app
then sleeps on the last frame, so the dialog shows "No executors reported yet." and a disabled
Move button until the user moves the mouse or presses a key.

**Fix:** extend the predicate with the missing slots:
```rust
|| !self.settings_data.revoke_pending.is_empty()
|| !self.settings_data.credential_pending.is_empty()
|| !self.settings_data.delete_pending.is_empty()
|| self.executors.pending.is_some()
|| self.executors.move_pending.is_some()
```
and draw a spinner beside the "No executors reported yet." hint while `executors.pending.is_some()`.

### WR-03: Diffs, the editor and the terminal all use a line height the design contract does not allow

**File:** `bins/client/src/components.rs:506-516`; `bins/client/src/ui_editor.rs:1243`, `:1890`;
`bins/client/src/ui_terminal.rs:432-437`; contract at `docs/ui-design.md:96`

**Issue:** `docs/ui-design.md:96`, rewritten in this phase, states: "Line heights are ratios of
each role's own size… Terminal output and diffs use the `code` role at 1.7. The editor's 24 px
line is the one fixed line box: it is 24/13 ≈ 1.85 of the base." The code disagrees in all three
places:

| Surface | Code | Ratio |
|---|---|---|
| Diff body (`components.rs:507`) | `(font_id.size * 1.35).round()` | 1.35 |
| Editor rows (`ui_editor.rs:1243`, `:1890`) | `(font_id.size * 1.35).round()` | 1.35 (16.2 px at 12 px) |
| Terminal (`ui_terminal.rs:437`) | `(font_size * 1.25).round()` | 1.25 |

`Role::Code`'s 1.7 ratio is applied only where a call site asks for `Role::Code` through
`Text::rich` — the `$`/command/verdict in `shell_block.rs:58-68,91`, the verb in
`tool_line.rs:54-59`, and the gallery ladder — because `theme::apply` maps
`TextStyle::Monospace` with `.font_id()` only (`theme.rs:863-866`), discarding the line height,
and every `TextEdit`, `LayoutJob` and the terminal use that style or a bare `FontId`. So the one
ratio the phase declares for code text never reaches the code surfaces.
`docs/ui-design.md:79` also says the terminal "stays outside this ramp", which reads against
line 96; the contract needs one answer.
`Text::with_line_ratio` exists for exactly this and has no call site (see IN-08).

**Fix:** make the code surfaces ask the scale for the role instead of re-deriving a ratio:
```rust
let code = theme::type_scale(ui.ctx()).text(theme::Weight::Regular, theme::Role::Code);
let font_id = code.font_id();                 // 12 px
let row_height = code.line_height();         // 1.7 × size, from the role table
```
for `render_diff`/`layout_editor`, and use the editor's documented fixed 24 px row
(`Text::with_line_ratio(24.0 / font_id.size)`) rather than 1.35. For the terminal, either set
the row to `code.line_height()` or amend `docs/ui-design.md` to say the terminal keeps its own
1.25 cell and delete the line-96 sentence about it.

### WR-04: Two parallel widget sets ship with the same names and different typography

**File:** `bins/client/src/components.rs:19-28` vs `bins/client/src/ui/primitives.rs:169-178`;
duplicated `chip` at `components.rs:70-78` vs `primitives.rs:186-195`; `keycap` at
`components.rs:211-220` vs `primitives.rs:216-225`

**Issue:** `docs/ui-design.md` §3 opens with "Build these once in a `ui` module of
`bins/client` and reuse everywhere." This phase added that module, and then left a second
implementation of the same primitives in place. The copies have already diverged:

* `components::section` renders `RichText::small().strong().color(colors.text_muted)` —
  `TextStyle::Small` resolves to **Regular 11 px** (`theme.rs:869-872`) and `.strong()` is only
  a *colour* change to `visuals.strong_text_color()` (egui 0.37 `widget_text.rs:504-505`), so the
  label ends up Regular-weight at full-strength ink.
* `primitives::section_label` renders **Medium 11 px** with `text_muted` plus the 1 px tracking
  from the role — the shape §2.2 actually specifies.

The result is that "PROJECTS"/"SESSIONS" (sidebar → `primitives`) and "Files"/"Diff"/"Jujutsu"
(context panel → `components`) are the same design element drawn at different weights and inks,
side by side. Chips and keycaps differ in radius (3 vs `radius::CHIP` 4).

**Fix:** delete the four duplicated helpers from `components.rs` and have the screens call
`ui::primitives::section_label` / `chip` / `keycap` / `StatusDot`; keep `components.rs` for the
diff renderer and the banners until the screens are rewritten. That closes the divergence
without touching layout.

### WR-05: The body-size preference does not scale four headline sizes

**File:** `bins/client/src/ui_session.rs:110-119` (`size(17.0)`); `bins/client/src/ui_main.rs:522-528`
and `:688-696` (`size(22.0)`); `bins/client/src/ui_login.rs:353-359` (`size(30.0)`)

**Issue:** The settings slider promises "The size scales the whole ramp: labels, code, body,
titles" (`ui_settings.rs:810-815`) and `docs/ui-design.md:83` states "Call sites name a role from
this closed table, never a size… Nothing else sizes text." Four call sites override the ramp with
a literal: the session title stays 17 px, the welcome heading and project heading stay 22 px, and
the login wordmark stays 30 px regardless of `Persisted::font_size`. Raising the preference to
16 px visibly leaves those three screens' headings behind. `docs/decisions.md:1040-1052` scopes
the screen migration out but only accounts for `.small()`/`.monospace()`/`.heading()`, which do
resolve through the style map — it does not cover these literal sizes, so the doc's rule and the
decision log both read as satisfied when they are not.

**Fix:** replace the four with roles (`Role::DialogTitle` for the session title,
`Role::PageTitle` for the two headings, `Role::Hero` for the login wordmark) via
`theme::type_scale(ui.ctx()).text(weight, role).rich(...)`; or, if the screens really are deferred,
add a sentence to `docs/decisions.md` naming these four call sites and to
`docs/ui-design.md:83` saying the rule is enforced for `ui/` only.

### WR-06: The chrome budget test stops one point below the highest base the app can reach

**File:** `bins/client/src/theme.rs:1589-1600`; the reachable base is produced at `theme.rs:836`

**Issue:** `apply` computes `base = font_size.clamp(11.0, 16.0) + if is_phone_width(ctx) { 1.0 }`,
so at the maximum preference on a phone the base is **17**. `role_sizes_fit_the_chrome` asserts
the wordmark and hero fit the 48 px top bar only at `TypeScale::new(16.0)`, and
`a_role_never_resolves_below_nine_points` (`:1501-1515`) asserts `hero <= 30.0` only at base 16.
At base 17 the hero resolves to `round(17 * 24/13) = 31` and its line height to
`round(31 * 1.6) = 50 > size::TOP_BAR (48)`. `Role::Hero` has no product call site yet, so
nothing clips today, but both tests exist precisely to stop a future hero from clipping and
both pass vacuously at the real maximum. `phone_width_flips_at_600` has the same shape of gap
(see IN-04).

**Fix:** drive the budget assertions from every (preference, phone) combination the app can
produce:
```rust
for font_size in [11.0, 13.0, 16.0] {
    for phone in [false, true] {
        let base = font_size + if phone { 1.0 } else { 0.0 };
        let scale = TypeScale::new(base);
        for role in [Role::Wordmark, Role::Hero] {
            assert!(scale.text(Weight::Bold, role).line_height() <= size::TOP_BAR, "{role:?} at {base}");
        }
    }
}
```
If 31/50 is acceptable for a phone hero, then `size::TOP_BAR` or the hero ratio must change;
today the test only hides the question.

### WR-07: The terminal WebSocket token travels in the query string

**File:** `bins/client/src/ui_terminal.rs:624-651` (the `append_pair("token", token)` at `:645`)

**Issue:** `terminal_socket_url` appends the bearer token as `?token=…`. Query strings are
routinely recorded by reverse proxies, access logs and error reporters, so the credential ends
up in places the app's own redaction helpers (`ui_terminal.rs:600-606`, `ui_main.rs:334-343`)
cannot reach. It also puts the token in the browser's WebSocket URL, where any injected script
or extension can read it. This is pre-existing (the phase only touched the panel's font/spacing
constants), but it is a credential-handling defect in a reviewed file.

**Fix:** mint a short-lived, single-use ticket over the authenticated HTTP client and pass that
instead:
```rust
let ticket = api.create_terminal_ticket(project, terminal).await?; // 30 s TTL, server-side
url.query_pairs_mut().append_pair("ticket", &ticket);
```
If the transport must carry the credential, send it in the WebSocket handshake
(`Sec-WebSocket-Protocol` or an `Authorization` header on native) and not in the URL.

### WR-08: `ThinkingBlock` cannot be used twice in one conversation — its collapsing id is a constant

**File:** `bins/client/src/ui/thinking_block.rs:48-56`

**Issue:** `CollapsingHeader::new(...).id_salt("thinking")` derives its persistent id from
`ui.id().with(salt)`. Every `ThinkingBlock` drawn into the same parent `Ui` therefore shares the
id, so all reasoning blocks in one conversation would open and close together, and their
persisted open state would clobber each other. A chat with more than one reasoning part is the
normal case; the component is reachable only through the gallery today (one instance), which is
why this does not show. `ui_session.rs:643` shows the correct shape
(`.id_salt(("reasoning", id.to_string()))`) for the same widget.

**Fix:** give the component the per-item key it needs:
```rust
pub fn id(mut self, id: impl std::hash::Hash) -> Self { self.id = Some(id); self }
// show():
let salt = self.id.clone().unwrap_or_else(|| self.text.into());
egui::CollapsingHeader::new(...).id_salt(("thinking", salt))
```
(or at minimum salt with the message/part id at the call site).

## Info

### IN-01: `line_of` and `line_of_char` are the same function

**File:** `bins/client/src/ui_editor.rs:1813-1818` and `:1975-1979`

**Issue:** Two identical implementations of "count newlines before `char_offset`" live 160 lines
apart; `editor_body` calls one and the current-line band calls the other. A fix to one (e.g.
counting `\r\n`) would leave the gutter and the band disagreeing. **Fix:** delete one and call
the survivor from both sites.

### IN-02: `unreachable_promise`'s doc comment says the opposite of what happens

**File:** `bins/client/src/app.rs:703-713`

**Issue:** The comment says "Returns a promise that will never be observed", but the promise is
`Promise::from_ready`, and `poll_session` (`ui_session.rs:64-81`) takes it on the very next frame
and shows "Permission answer failed: async runtime unavailable". The behaviour is right; the
comment will mislead the next reader into thinking the slot leaks. **Fix:** say the promise is
ready immediately with a synthetic error so the existing toast path reports the failure.

### IN-03: `presence_never_collides_with_the_agent` only checks the default accent

**File:** `bins/client/src/theme.rs:1454-1461`

**Issue:** The test asserts the six presence colours differ from `dark().accent`, i.e. Rust. The
claim it backs up ("Presence colours must be distinguishable from the agent's accent") now has
three accents × two themes; Ember's `#F08A4B` and Clay's `#D96A38` are not checked. **Fix:**
iterate `AccentSwatch::ALL` (and both palettes) as the contrast tests already do.

### IN-04: The phone-step test skips the boundary it names

**File:** `bins/client/src/theme.rs:1635-1659`

**Issue:** `phone_width_flips_at_600` tests 599 and 601 only. `is_phone_width` uses `<`, so 600
belongs to desktop; a `<=` regression would still pass both cases. **Fix:** add `(600.0, false)`
to the table and keep the name honest.

### IN-05: `every_spacing_rung_is_used` is satisfied by the gallery's own rows

**File:** `bins/client/src/ui/mod.rs:321-364`; the rows it counts at `ui/gallery.rs:144-190`

**Issue:** The test greps `src/ui/` for each `space::Pxx` needle, and `gallery.rs` contains one
`space::Pxx` literal per rung. So the assertion cannot distinguish "used by a screen" from
"only drawn by the spacing demo", although its failure message says "every §2.3 spacing rung
must have a call site under src/ui/". As shipped, 7 of the 13 rungs (P6, P10, P14, P20, P32,
P40, P48) appear only in `gallery.rs:147-159` and in the scale-table test
(`theme.rs:1417-1431`); no product screen or component uses them. **Fix:** either scan only non-gallery files and delete the
rungs that have no user until the phase that needs them, or rename the test/comment to state
that the gallery sample *is* the intended call site.

### IN-06: Two `dead_code` reasons are stale

**File:** `bins/client/src/theme.rs:622-628` (`Role`) and `:796` (`TypeScale::italic`)

**Issue:** `Role`'s allow says "the gallery ladder constructs every role next task" — the
ladder exists (`gallery.rs:225-241`, `Role::ALL`), so the reason is out of date and the lint
allow is unnecessary. `TypeScale::italic`'s says "first consumer is ThinkingBlock in plan
01-02" — `ThinkingBlock` exists and calls it (`thinking_block.rs:59-63`). **Fix:** drop both
allows (and keep the gallery ladder as the real coverage).

### IN-07: Closing a tab leaves its in-flight requests and agent-edit bookkeeping behind

**File:** `bins/client/src/ui_editor.rs:987-998`

**Issue:** `close_tab` removes `tabs`, `pending_edits`, `disk_pending`, `reload_pending` and the
highlighter, but not `pending_read`, `pending_diagnostics`, `pending_hover`,
`pending_locations`, `seen_patches` or `close_confirm`. A read that was in flight when the tab
closed resolves later, `poll_editor` calls `open_document`, and the tab the user closed
reappears (with `focus = true` if no pending edits). The maps also grow for paths that are no
longer open. **Fix:** clear every per-path entry in `close_tab`, and have `open_document`
check a `closed` set or the current tab set before resurrecting.

### IN-08: Necessity — `Text::with_line_ratio` has zero call sites

**File:** `bins/client/src/theme.rs:740-748`

**Category:** necessity

**Issue:** Generality without instantiation. The method exists only for "Phase 8's editor", and
the editor that is in the tree today does not use it: `ui_editor.rs:1243` and `:1890` compute
`size * 1.35` inline. `grep -rn with_line_ratio bins/client/src` returns only the definition and
its `#[allow(dead_code)]`. The API is therefore unexercised and cannot be shown to do what its
doc comment says; when the editor is migrated it will still need the ratio decision from WR-03.
**Fix:** either use it in `layout_editor`/`editor_body` now (making WR-03's editor half true), or
leave it out and add it with its first caller.

### IN-09: Necessity — three §2.3 constants exist only to be drawn by the gallery

**File:** `bins/client/src/theme.rs:79-83` and `:97-98`; their only users are
`ui/gallery.rs:616-709`

**Category:** necessity

**Issue:** Generality without instantiation / phantom requirement. `radius::LARGE`,
`radius::SHEET` and `size::PHONE_BUTTON` have no product call site; the three gallery samples
exist specifically so the `dead_code` lint does not fire, and
`every_spacing_rung_is_used`'s sibling assertion in `the_spacing_scale_is_the_design_table`
pins their values. The constants are therefore "used" only by the demo that was written to use
them, which is why the decision entry at `docs/decisions.md:1033-1038` can say "no rung ships
unused" truthfully but not meaningfully. This is a scope judgment (the decision deliberately
pre-loads numbers for later phases), not a defect; it is recorded so the next phase knows the
call sites are synthetic. **Fix:** none required now — but when the first real consumer lands,
either delete the gallery samples or keep them as the deliberate exception and say so in the
doc.

### IN-10: The wasm boot path still fails silently on a missing DOM node

**File:** `bins/client/src/main.rs:126-160`

**Issue:** This phase added a panic hook so a wasm failure paints a readable `<pre>` — good. But
`main` itself returns without a word in three places before any frame runs:

```rust
let Some(window) = web_sys::window() else { return; };
let Some(document) = window.document() else { return; };
let Some(element) = document.get_element_by_id("smutje-canvas") else { return; };
let Ok(canvas) = element.dyn_into::<web_sys::HtmlCanvasElement>() else { return; };
```

None of these is a panic, so the new hook cannot fire; the user gets the boot splash or a blank
page with no explanation, which is the exact symptom the hook was added to remove (the decision
entry at `docs/decisions.md` argues the splash hides messages behind the canvas). A renamed
`index.html` id or a CSP that blocks the script produces a silent white page.
**Fix:** route these failures through the same reporting path, e.g.
`fn boot_failure(message: &str)` that writes a `<pre id="smutje-boot-error">` via
`set_text_content` and removes `#boot`, and call it from each early return (and from the
`WebRunner::start` error, which is currently discarded with `let _ =`).

### IN-11: The colour scan's "every colour is a token" claim does not see CSS hex strings

**File:** `bins/client/src/main.rs:113-118`; the scan at `bins/client/src/ui/mod.rs:208-319`

**Issue:** `colour_literals_live_only_in_theme` states that "every colour the client paints is a
token from `theme::Colors` / `theme::Syntax`… Anything else fails this scan". Its needles are
`Color32::from_rgb(`, `Color32::WHITE` and the alpha/gray constructors, so a colour written as a
CSS hex string is invisible to it. The wasm panic page this phase added does exactly that:

```rust
"position:fixed;…;background:#0b0e10;color:#f08a80;…"
```

`#f08a80` is the dark palette's `danger` (`theme.rs:486`) and `#0b0e10` is in neither palette
(nearest is `bg_terminal` `#0E1628`), so the page will silently drift from the theme it mirrors.
The panic page legitimately cannot read `Colors` (no context), so the fix is to record the
coupling rather than route it through the context.
**Fix:** either move the two values into `theme` as `const` strings beside the palette tokens
they mirror and interpolate them into the style attribute, or note in `docs/decisions.md` that
the panic page carries a frozen copy of the dark palette, and add a hex-literal needle to the
scan so that copy is at least counted.

---

_Reviewed: 2026-11-17T09:45:03Z_
_Reviewer: the agent (gsd-code-reviewer)_
_Depth: standard_
