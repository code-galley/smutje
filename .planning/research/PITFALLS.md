# Pitfalls Research — Rebuilding the Smutje egui UI to a Design Handoff

**Domain:** egui/eframe 0.37 client, brownfield rebuild of five screens onto an existing component library
**Researched:** 2026-11-16
**Confidence:** HIGH for egui/epaint behaviour (verified against the vendored 0.37.0 sources in `~/.cargo/registry`), HIGH for repo facts (verified against `bins/client/src`), MEDIUM for wasm/AT behaviour that depends on the platform adapter

**Scope note.** This file assumes the milestone rebuilds `docs/ui-design.md` §4.1, §4.2, §4.5, §4.6, §4.3 and runs §8 step 7 (light theme + accessibility). It argues for one extra foundation phase before the screens, because five of the pitfalls below cannot be fixed cheaply once five screens are written on top of them.

---

## Critical Pitfalls

### Pitfall 1: `.strong()` is a colour, not a bold face — the whole type scale silently flattens

**What goes wrong:**
`RichText::strong()` in egui 0.37 sets `strong = true`, and the only thing that flag does is resolve the text colour to `visuals.strong_text_color()` (verified: `egui-0.37.0/src/widget_text.rs:504`). There is no bold font face, no weight axis, no synthetic emboldening. The repository already calls `.strong()` 37 times (`grep -rn '\.strong()' bins/client/src | wc -l`), including the wordmark (`ui/top_bar.rs:144`), every section label (`components::section`, `primitives::section_label`), and most table headers. §2.2 asks for JetBrains Mono at weights **400, 500 and 700**. After the rebuild every one of those elements renders at a single weight that only differs in brightness — so the screen is "wrong" in a way no panicking frame test, no layout assertion, and no AccessKit query can detect. It is the single most likely reason a rebuilt screen reads as flat next to the mockup.

**Why it happens:**
egui's public API has no weight concept: `FontId` is `(family, size)`, `TextStyle` is `(family, size)`, and `RichText::strong()` *looks* like bold. Nothing in the API warns you. The design doc's "weights 400, 500, 700" reads like a CSS instruction, so it gets translated to `.strong()`.

**How to avoid:**
Pick one of two mechanisms in the foundation phase and put it behind helpers so no screen ever types a weight directly:
1. **Separate families per weight** (simple, wasm-safe, no variable-font dependency): register `FontFamily::Name("jb-mono".into())`, `"jb-mono-medium"`, `"jb-mono-bold"` from three static faces; expose `theme::weight::REGULAR/MEDIUM/BOLD -> FontFamily` and a `theme::text(weight, size)` constructor. Cost: ~3 × 250 KB in the bundle.
2. **Variable font + `VariationCoords`** (one file, one family): `TextFormat { coords: VariationCoords::new([(b"wght", 700.0)]), .. }` — supported in 0.37 (`epaint/src/text/text_layout_types.rs:418`). Caveat verified in the same crate: row height ignores variation coords (`// TODO(valadaptive): use font variation coords when calculating row height`, `fonts.rs:392`), so a bold instance can clip inside a fixed-height row; measure with the bold instance or add row slack.

Either way: replace the `.strong()` convention with the weight helper in the *foundation* phase, not per screen, and add a screenshot/snapshot eyeball pass for the wordmark and section labels specifically.

**Warning signs:**
- A grep of `bins/client/src` still shows `.strong()` in `ui/*.rs` after the font work.
- The wordmark "smutje" and the 700-weight mockup look identical by eye at 16 px.
- Somebody says "egui doesn't really do bold, so we're skipping 500/700".

**Phase to address:**
Foundation phase (fonts/typography), verified on the first rebuilt screen.

---

### Pitfall 2: Headless frame tests that assert "it did not panic" — the current harness cannot see a wrong screen

**What goes wrong:**
The only screen-level test today is `ui::gallery::tests::lay_out` (`bins/client/src/ui/gallery.rs:404`), which runs two `ctx.run_ui` frames at a fixed size, **clears `textures_delta`**, and asserts nothing at all. Its doc comment says it catches "a panic, a duplicate id, or a negative size". It cannot catch: a screen drawn with zero height, a panel that consumed the wrong sibling, text clipped out of view, a column that overflows at 1440, a control below the 44 px touch target, or a widget with no accessible name. `ui_main.rs`, `ui_session.rs`, `ui_settings.rs`, `ui_editor.rs`, `ui_login.rs`, `ui_context.rs` and `ui_terminal.rs` have **no test module at all** (`grep -rn '#\[cfg(test)\]' bins/client/src` shows only components, reducer, theme, api helpers). So the milestone's own acceptance line — "each rebuilt screen ships a headless egui frame test" — can be satisfied by five copies of a test that would pass on an empty `Ui`.

**Why it happens:**
Rolling a harness by hand is five lines and feels sufficient; `egui_kittest` is not in the dependency tree yet. Dropping `textures_delta` also quietly removes the only signal that text was laid out.

**How to avoid:**
Adopt `egui_kittest = "0.37"` (0.37.0 exists on crates.io and tracks egui; features `wgpu` + `snapshot`) as the screen harness, and define a shared `screen_test` module with one helper that takes a fixture state, a `ThemeChoice` and a size. The Harness API you need is verified: `Harness::builder().with_size(..)`, `set_size`, `run`, `run_ok`, `run_steps`, `step`, `key_press`, `key_combination`, `get_by_label`/`get_by_role_and_label`, `mask`, `snapshot`, and — importantly — `check_accessibility`, which **runs automatically after `run` and before every snapshot** and panics if any visible input widget has no accessible name (disable-able via `HarnessBuilder::with_accessibility_check(false)`; don't). Assert *properties*, not pixels:
- **Presence:** every string the mockup promises is in the AccessKit tree (`harness.get_by_label(...)`) — this is also the accessibility check (Pitfall 8).
- **Geometry:** each named region's `Rect` is inside the window rect and inside its parent; no two sibling hit-rects overlap; every interactive rect is ≥ `size::TOUCH_TARGET` at phone width.
- **Order:** the top bar is above the content, the composer is above the status bar — the mockups' defining property (`Panel` order, Pitfall 9).
- **Non-emptiness and placement:** a known node's `rect()` is non-empty and inside the screen, and the last visible tool card's bottom edge is above the composer's top edge. A zero-height panel makes the node disappear, so this catches what the current test cannot.
- **Both themes × two widths × at least two representative states** (empty session, streaming mid-turn, permission pending) — the gallery does themes and phone width but only for components.

Keep the default accessibility check on for every screen test: it is the cheapest 80 % of Pitfall 8, for free, on day one. But note exactly what it does **not** cover: it only sees widgets that allocate an interactive response. Content painted without a `Response` (diff rows, sidebar session rows, terminal cells) is not an "input widget" and passes the check while being invisible to a screen reader — those need explicit label nodes, enforced by `get_by_label` queries on the mockup's strings.

Use `harness.snapshot("session-dark-1440")` **locally**, reviewed by eye, and commit the images next to the test. `PROJECT.md` forbids CI screenshot diffing, so do not wire snapshot comparison into CI: run them with `UPDATE_SNAPSHOTS=true`, look at the diff, commit. That keeps the project constraint and still gives a human-reviewable artifact per screen (which is what "manual pass" actually needs).

**Warning signs:**
- A new `tests` module that only calls `lay_out(...)` and returns.
- Nobody has ever looked at a rendered frame of the new screen; "it compiles and the test passes".
- Screen tests that instantiate a widget directly instead of the screen (the widget is already covered by the gallery).

**Phase to address:**
Foundation phase (harness + one screen proven end to end), then every screen phase.

---

### Pitfall 3: Screens are not testable in isolation, so the frame test quietly becomes a widget test

**What goes wrong:**
Every screen is an `impl ClientApp` method (`ui_main.rs`, `ui_session.rs`, `ui_settings.rs`, `ui_editor.rs`, `ui_terminal.rs`, `ui_context.rs`). `ClientApp::new` needs an `eframe::CreationContext`, calls `task::init()` (starts a tokio runtime), `egui_extras::install_image_loaders`, `theme::install_fonts`, `load_login_providers()` and `check_health()` — real network calls (`app.rs:131-215`). There is no detached constructor and no view-model: the screens read `self.session`, `self.files`, `self.sync`, `self.settings_data`, `self.dialog` and mutate the same struct while painting. The practical outcome of "write a frame test for Settings" under that shape is either (a) a test that hand-rolls a fake `ClientApp` via unsafe/default and drifts, or (b) a test of `SettingsForm::show` alone, which is exactly the coverage the gallery already has. The screen's *composition* — the thing this milestone is rebuilding — stays untested, and the milestone's acceptance line is met on paper only.

**Why it happens:**
Immediate-mode UI makes it tempting to read application state directly in the paint function; nothing forces a seam. The existing code grew that way over seven phases.

**How to avoid:**
Introduce the seam in the foundation phase, one screen at a time, in the direction the screens are already written:
- Add `ClientApp::detached()` (test-only or `#[cfg(test)]`-gated) that fills defaults and skips `task::init`, health and login-provider calls — then screen tests drive the real `main_ui`/`session_ui` with fixture state.
- Where a screen is still too coupled, extract a per-screen `view(...)` that takes `&UiState` (immutable) and returns `ScreenAction` (an enum the shell applies). Start with the two screens that will be rebuilt first (Session and Agent chat), because they are the ones that need many states.
- Keep network-touching code out of paint: `self.load_*` calls from inside `right_tab` switching (`ui_context.rs:61-79`) are a live example of a screen that fetches during paint; fine at runtime, hostile to a test that renders four states.

**Warning signs:**
- Test files that build widget structs, not screens.
- `#[cfg(test)]` code that reaches for `unsafe`, `Default::default()` on `CreationContext`, or a TCP listener.
- A screen test that has to `std::thread::sleep` before asserting.

**Phase to address:**
Foundation phase (constructor/view seam), used by every screen phase.

---

### Pitfall 4: Layout drift — double spacing, breakpoint soup, and `available_width()` measured at the wrong nesting level

**What goes wrong:**
Three independent mechanisms push the rebuilt screens off the mockups:
1. **Double spacing.** The mockups are CSS pixel values (`padding: 16px 12px`, `gap: 8px`). egui adds `style.spacing.item_spacing` (8×4 in `theme::apply`) *between* every widget in addition to the `Frame::inner_margin` you set, and a `Frame` inside a `Frame` adds both. A faithful port of §9.1 reproduces the inner margins but ends up 4–8 px looser in every stack, which compounds down a 900 px screen into a composer that sits off the bottom.
2. **Breakpoint soup.** Today: 720 (`ui_main.rs:25`), 560 (dialogs, `ui_main.rs:567`), 540 (`ui_session.rs:106`), 520 (`ui_session.rs:362`), 640 (`ui_settings.rs:170`), 620 (`ui_login.rs:331`). The design asks for two: ~900 collapse panels into overlays, ~600 phone layout (§7). Six thresholds means the shell can be in "desktop" mode while the session header is in "narrow" mode, and the intermediate widths were never drawn in the mockups — so they get invented per screen and never reviewed.
3. **`available_width()` is nesting-dependent.** Inside a `Panel::left` of 232 px, a `CentralPanel` with `inner_margin(12)`, or a `Frame` with `margin(8)`, the available width drops by 16–40 px before the comparison runs. A screen that flips at "540" flips at a different *window* width depending on whether the left panel and terminal are open. That is exactly the "layout drifts when I toggle a panel" bug.
4. **Spacing scale is a subset.** `theme::space` has 6 rungs (2,4,8,12,16,24); §2.3 lists 13 (2,4,6,8,10,12,14,16,20,24,32,40,48). Everything at 6, 10, 14, 20, 32, 40, 48 has no name, so it becomes a literal, and literals do not survive review edits.

**Why it happens:**
Immediate-mode layout is content-driven, so the "same" spacing declaration produces different results depending on nesting and on the content's intrinsic size. Nobody writes a test for "is the composer flush with the status bar".

**How to avoid:**
- Compute **one** `LayoutClass { Desktop, Compact, Phone }` in `main_ui` from `ctx.screen_rect().width()` (not `available_width`), store it on `App`/pass it down, and forbid new width comparisons in screen code. Target the design's own thresholds (900/600) and document the change in `docs/decisions.md` because it moves today's 720 boundary.
- Extend `theme::space` to the full §2.3 rung set (or add the missing names as `const`s) so no screen needs a literal.
- For chrome that must match the mockup exactly (top bar 48, status bar 30, sidebar 232, context panel 340, terminal 168/230), paint with `Frame` + explicit `Rect`/`ui.allocate_exact_size`, never with "whatever the content happens to be" plus spacing. Note today's terminal default is 280 (`ui_main.rs:85`) against the design's 168 (session) / 230 (editor).
- Add a spacing rule to review: after painting, walk `ui.min_rect()` upward for any `add_space` value not in `theme::space`.

**Warning signs:**
- A screen diff where every element is 4 px lower than the mockup.
- Two different screens disagree about what "narrow" means at 700 px.
- New numeric literals in `ui_*.rs` (`add_space(6.0)`, `add_space(10.0)`).
- The composer overlaps or leaves a gap when the bottom terminal is toggled.

**Phase to address:**
Foundation phase (LayoutClass + scale), enforced in every screen phase; the terminal height correction in the Session phase.

---

### Pitfall 5: Two component vocabularies — `components.rs` and `ui/` — guarantee a mixed screen

**What goes wrong:**
`bins/client/src/components.rs` (552 lines) exports its own `section`, `hint`, `chip`, `dot`, `keycap`, `primary_button`, `secondary_button`, `danger_button`, `status_chip`, `clickable_row`, `error_banner`, `notice_banner`, `render_diff`, `parse_unified`. `bins/client/src/ui/primitives.rs` exports `section_label`, `chip`, `keycap`, `pill`, `card`, `accent_card`, `status dot`, `avatar`, `tag_chip`, `diff_counts`. The screens import `components::` (nine files), the new components import `primitives::` (via `ui/tool_card.rs:111` etc.). Rebuilding a screen "on the shared components" therefore does **not** remove the old vocabulary: the shell (`ui_main.rs:10`) still pulls `components::` for banners and buttons, so the rebuilt Session view will contain a `primitives::section_label` and a `components::section` in the same column with different letter-spacing and different muted colours, and two different "chip" shapes. The project's own key decision — "Reuse the §3 component library rather than adding widgets" — is violated by construction, not by intent.

**Why it happens:**
`components.rs` predates the design system and is 552 lines of things the screens still need (diff parsing, banners, formatting). Nobody deleted the overlapping half, so both are imported.

**How to avoid:**
In the foundation phase, before touching any screen:
- Move the genuinely shared helpers out of `components.rs` into `ui/` modules: `render_diff`/`parse_unified` → `ui/diff.rs`, `error_banner`/`notice_banner` → `ui/banner.rs`, `format_tokens`/`format_cost`/`shorten` → `ui/format.rs`.
- Re-implement `section`, `hint`, `chip`, `keycap`, `dot`, `primary_button`, `secondary_button`, `danger_button` as thin wrappers over `ui::primitives` (or delete them and fix the call sites — nine files, mechanical).
- Add a test that fails if any file outside `ui/` defines a widget-styled helper, or simply delete `components.rs` and let the compiler enumerate the call sites. The compiler is the test here.
- Then a screen phase can assume "everything visible comes from `ui/`".

**Warning signs:**
- A rebuilt screen imports both `components` and `ui::`.
- The same visual element looks slightly different on two screens (chip padding, section label tracking).
- `components.rs` still exists after the first screen lands.

**Phase to address:**
Foundation phase; Session phase verifies it (a screen with zero `components::` imports beyond `format`/`diff`).

---

### Pitfall 6: Token sprawl and light-theme breakage — colours that were never tokens, and an accent that cannot stay `const`

**What goes wrong:**
`Colors` has one field per §2.1 token, and `theme.rs` asserts 4.5:1 for every text token in both themes. But §2.1 also *mentions* colours inline that never became tokens, and three of them are already hardcoded in component files:
- `ui/task_card.rs:13` — `TASK_MARKER = #C792EA` (§3: "◆ Task in #C792EA").
- `ui/mode_toggle.rs:9` — `ACTIVE_GROUND = #2A1C17` (§3: "active segment accent text on #2A1C17").
- `ui/thinking_block.rs` uses `colors.text_faint` (`#8E98AE`) where §3 specifies "italic, `#9AA4BA`" — a different value, and the text is not italic either (`thinking_block.rs:47,56`).

The same prose-not-table problem covers §2.1's `presence cursor #3FB59A`, the `success.button` bg/fg pair (`#1F4D38`/`#C9F2DA`), `danger.border` (`#5A3A3A`), `accent.tint.text`, and the syntax palette's current-line colour — each needs a field before a screen paints it.

On Galley Day, `#C792EA` on white is about 2.4:1 and `#2A1C17` is a near-black block in the middle of a cream panel. The light-theme phase (§8 step 7) will therefore discover a set of components that were never theme-aware, *after* five screens depend on them. Separately, §2.1 says "Accent is user-configurable; offer swatches `#E06A34`, `#F08A4B`, `#C9562A`" — but `theme::dark()`/`light()` are `const fn` and `is_dark()` identifies a palette by comparing `bg_app` (`theme.rs:281`). Making accent runtime-chosen either breaks the `const` palettes or forks every `accent`/`accent_tint`/`accent_on`/`on_fill` derivation, and the contrast test matrix (`theme.rs:514`) only covers the two fixed palettes.

**Why it happens:**
The design doc's prose interleaves tokens and one-off values; only the table became a struct. And "accent is configurable" was read as a later nice-to-have, so the palette stayed `const`.

**How to avoid:**
- Add every colour named in §2.1–§2.3 to `Colors` (`task_marker`, `mode_active_ground`, `thinking`, `presence_cursor` pair, `success_button_bg`/`_fg`, `danger_border`, `diff_current_line`) with a dark and a light value, and extend the contrast test to each pair.
- Make the accent a runtime parameter *now* or delete the requirement *now*: either `Colors::with_accent(accent)` (palette becomes non-`const`, `is_dark` uses an explicit flag instead of the `bg_app` comparison) plus a contrast test that loops the three swatches, or record in `docs/decisions.md` that accent stays fixed for this milestone. Half-state is the worst outcome.
- Enforce mechanically: `grep -rn 'Color32::from_rgb' bins/client/src --include=*.rs | grep -v theme.rs` must return only the terminal's vt100 colour mapping and `primitives::on_fill`. Turn that into a test so it stays true.
- Keep `presence()` index-derived; the editor phase will paint cursors from it and a second source of truth there is unrecoverable.

**Warning signs:**
- A component file contains a hex literal.
- Light theme renders a purple task marker that vanishes on cream.
- Someone edits `theme::dark()` to accept an accent argument and three call sites stop compiling.

**Phase to address:**
Foundation phase (tokens + contrast matrix); Light-theme/accessibility phase verifies all five screens.

---

### Pitfall 7: Font fallback diverges between desktop and web — CJK and emoji render on one and show `□` on the other

**What goes wrong:**
`theme::install_fonts` (`theme.rs:405`) starts from `FontDefinitions::default()` and puts "Hack" first in both families; nothing else is bundled. In egui 0.37, **eframe's default features include `system_fonts`** (verified in the eframe 0.37 manifest: `default = [..., "system_fonts", ...]`), and `egui_system_font_provider` is already in `Cargo.lock`. So on desktop, Japanese/Arabic/Devanagari text falls back to an OS font and looks fine. On wasm there is no system provider and no `fontique` — the same message renders as `◻` boxes in the browser. Chat content is user- and model-generated, so this is not hypothetical: a German umlaut is fine, a CJK filename or an emoji in a model reply is not. epaint also cannot rasterise colour/bitmap emoji, so even the monochrome fallback route tops out at outline emoji. On top of that, shaping/bidi: epaint 0.37 uses `harfrust` (verified: `epaint-0.37.0/Cargo.toml` depends on it), so ligatures/Indic/Arabic *forms* now shape when a font covers the script — but bidirectional layout is still missing, so a mixed Hebrew/Arabic line is laid out in logical order and the caret misbehaves. The current progress notes already admit "advanced text shaping remains open; the client uses egui's default renderer", and the design's §2.2 fallback chain ("Nerd Font symbols, then system emoji and CJK") was written assuming a system to ask.

**Why it happens:**
Desktop testing hides it, `has_glyphs` is not checked anywhere, and bundling CJK looks expensive so it gets deferred.

**How to avoid:**
- Bundle the chain explicitly and identically on both targets: JetBrains Mono (400/500/700 or one variable face) → a Nerd Font symbols face (terminal prompts and the tree use box-drawing and Nerd glyphs) → a **subset** CJK face (e.g. a 2–4 k-glyph common-use subset, not full Noto CJK) → egui's built-in emoji. All `include_bytes!`, so wasm and native load the same bytes.
- Add a font test that runs in CI on both `cfg`s: `ctx.fonts_mut(|f| f.has_glyphs(&FontId::monospace(13.0), "smutje → ✓ 日本語 🚀 ɔ̃"))`. `has_glyphs` takes `&mut self`, so it must go through `Context::fonts_mut`, not `Context::fonts` (verified: `epaint/src/text/fonts.rs:247`, `egui/src/context.rs:1358,1379`). Note its documented caveat: it consults the installed faces only, not glyph rasterizers, which is exactly the native/wasm difference we care about. It fails loudly the day a screen starts showing boxes.
- Put one CJK string and one emoji into the Session and Agent-chat frame-test fixtures so the gallery/screenshots show them.
- Record the bidi gap in `docs/decisions.md` and keep RTL text out of the `TextEdit` path for this milestone; do not promise RTL.
- Watch binary size: three static weights plus a CJK subset is a few MB; decide in the foundation phase and note it, because the wasm download is a user-visible cost.

**Warning signs:**
- `theme::install_fonts` still only inserts "Hack".
- A browser screenshot with `◻` where the desktop shows `日本語`.
- Ligatures appear on one target only (a sign the bundled face differs).

**Phase to address:**
Foundation phase (fonts), verified in every screen phase via the fixture strings.

---

### Pitfall 8: AccessKit coverage is at zero today, and retrofitting it later changes every component signature

**What goes wrong:**
`grep -rn 'accesskit\|WidgetInfo\|WidgetType' bins/client/src` returns **nothing**. So today: every custom-painted row (sidebar session rows, presence avatars, diff lines, the executor pill, jj log nodes, progress steps, the terminal surface) has no node in the AccessKit tree; `Tabs` and `ModeToggle` are built from `egui::Button`, which registers `Role::Button` with no `selected` state, so a screen reader cannot say which tab or mode is active; icon-only buttons exist with only `on_hover_text` (`ui_session.rs:132` "⟳", `:139` "↻", and the "×" in `ui_context.rs:56`); and nothing announces streamed output. §7 requires "every custom widget has an AccessKit role and label" and §1 requires keyboard-only operation. The compounding problem: `show(self, ui, colors)` on almost every component **returns nothing** (`Tabs::show -> Option<usize>`, `StatusDot::show -> ()`, `ToolCard` etc.). Adding `widget_info` needs a `Response`, so each component's signature changes — and doing that after five screens consume those signatures is a five-screen refactor. Two further traps: `Sense::CLICK` (the **const**) is *not* focusable while `Sense::click()` (the **fn**) is (verified `egui/src/sense.rs:52-72`), so a custom widget built with the wrong one is mouse-only; and egui's `WidgetInfo` has no live-region property (`egui/src/data/output.rs:572`), so "announcements for streamed output" has no first-class API today.

**Why it happens:**
AccessKit is invisible in normal development (eframe enables it, but nobody inspects the tree), and immediate-mode painting makes it easy to draw without allocating an interactive rect.

**How to avoid:**
- Foundation phase: make `widget_info` part of the component contract. Either every interactive component returns its `Response` (or a small struct of them), or `show` takes `&mut Ui` and registers info internally. Do it now, once.
- Use `Sense::click()` for anything clickable and assert keyboard activation in a test: `harness.get_by_label("Send").focus(); harness.key_press(egui::Key::Enter);` (`key_press` is a verified `Harness` method). egui maps focused Space/Enter to `clicked()` via `FAKE_PRIMARY_CLICKED` (verified `egui/src/context.rs:1758-1766`), and AccessKit `Action::Click` maps to the same flag, so kittest drives it either way.
- `WidgetInfo::selected(Role::Tab, enabled, active, label)` for `Tabs` (helper exists: `output.rs:704`), `Role::TabPanel` for the panel, `Role::RadioButton`/`selected` for `ModeToggle`.
- Every icon-only button gets a `WidgetInfo::labeled(Role::Button, enabled, "Reconnect")`; keep the hover text too.
- Painted-only content (§9 diffs, terminal) needs at least one node with the text and `Role::Label`/`Role::Document` per block, otherwise the primary content of the app is invisible to AT.
- For streaming: do **not** announce per token (that is an AT anti-pattern and there is no API). Announce at turn boundaries — a `Role::Status` node whose label becomes "Smutje finished · 3 tools, 1 file changed" — then verify on a real screen reader. `Role::Status` exists in `accesskit` 0.25.2 (`Role::Status`, alongside `Tab`/`TabPanel`) and `accesskit::Live { Off, Polite, Assertive }` is a property, but egui's `WidgetInfo` exposes no way to set it, so whether the node is treated as a live region is adapter-dependent and must be checked by ear. egui's README states AccessKit implements the native APIs on Windows and macOS; a Linux dev box (AT-SPI) cannot verify this, so the announcement acceptance has to run on macOS or Windows, or be scoped to "a status node exists and is labelled" in CI plus a documented manual check.
- Add the guard: `egui_kittest` already supplies it. `Harness::check_accessibility` runs after `run` and before every snapshot and panics on any visible input widget without an accessible name; `Harness::unnamed_widgets` returns the offenders. Do **not** call `HarnessBuilder::with_accessibility_check(false)`. But know its boundary — it only inspects *input* widgets, so the painted rows above still need explicit label nodes and a `get_by_label("crates/sync/src/push.rs")`-style query per screen.

**Warning signs:**
- kittest can only find standard egui widgets (`Button`, `TextEdit`), not your components.
- Tab traversal skips visual buttons.
- The accessibility phase starts with "we need to add Response to 19 components".

**Phase to address:**
Foundation phase (signatures + Tab/Mode semantics); every screen phase asserts labels; the accessibility phase (§8 step 7) adds the announcement policy and the VoiceOver pass.

---

### Pitfall 9: Streaming-chat interaction regressions — auto-scroll, single-slot focus flags, and shared ids

**What goes wrong:**
The chat is the product, and it is where immediate-mode state bites:
- `ui_session.rs:208` opens `ScrollArea::vertical().id_salt("chat-scroll").stick_to_bottom(true)` **unconditionally**. While a turn streams, every token pulls the viewport to the bottom, so a user cannot scroll back to read the previous tool card. This is the most-reported bug class in every streaming-chat UI and the current code has it today; a rebuild that keeps the pattern ships it again.
- `focus_composer` is a single `bool` on `App` (`app.rs:89`) set from five places (`ui_session.rs:43`, `app.rs:390`, `ui_editor.rs:755`, `ui_terminal.rs:303`, `ui_main.rs:1296`) and consumed by whichever composer paints first (`ui_session.rs:411`). Adding a second composer (focus-mode Agent chat, §4.2) makes it a coin flip which one takes focus.
- `send_requested` plus a global `consume_key(COMMAND|CTRL + Enter)` (`app.rs:447-453`) means Cmd+Enter sends when *any* composer holds text — including while the user is typing in the editor with a stale composer draft below. Two composers on one screen is a double-send.
- Fixed panel/scroll ids (`"smutje-top"`, `"smutje-composer"`, `"chat-scroll"`, `"smutje-left"`, `"smutje-right"`) are global strings, not per-screen. The moment Session and Agent-chat focus mode are both mounted (side-by-side, or the focus mode rendered *inside* the session view as §4.2 suggests it is reachable from), `Panel::bottom("smutje-composer")` appears twice: one of them gets zero height or they fight over the same `Memory` entry, and `"chat-scroll"` shares a scroll offset between two conversations.
- `Panel` precedence: a `CentralPanel`/`ScrollArea` drawn before a `Panel::bottom` leaves the panel zero height. Today's order is correct (`ui_session.rs:200` before `:208`) and it is exactly the kind of thing a rebuild inverts silently.

**Why it happens:**
Immediate-mode code has no "component instance"; ids replace object identity. Auto-scroll is a one-liner with no "unless the user scrolled" clause.

**How to avoid:**
- **Auto-scroll only when the user is already at the bottom** and no pointer is down: read `ScrollArea`'s `State` (`offset` vs `content_size`), set `stick_to_bottom(true)` only then, and offer a "jump to latest" affordance when scrolled up. Assert it in a kittest: scroll up, stream a delta, assert the offset is unchanged.
- Replace the single-slot focus flag with a `FocusRequest { target: FocusTarget, token: u64 }` applied by the composer that owns the target; consume by token. Same for send: the composer returns `ComposerAction { send, pick_model, pick_agent }` (the type already exists, `ui/composer.rs:12`) and the shell acts on the action of the composer that has focus.
- Give every panel and scroll area an id derived from the screen: `id_salt(("chat-scroll", self.screen_id()))`, `Panel::bottom(("smutje-composer", screen_id))`. One helper returning the screen's `Id`; the compiler cannot enforce this, so a code-review checklist item plus a kittest that mounts both screens and asserts no duplicate-id warning.
- Keep the rule "panels first, central content last" in a comment at the top of each screen function and in the screen test (assert composer bottom ≤ status bar top).
- Reduced motion: §6 says no pulsing dot; gate any animation on `ctx.style().animation_time == 0.0` / an explicit preference, and do not `request_repaint()` at 60 Hz for a pulse (see Performance).

**Warning signs:**
- The transcript jumps to the bottom while you are reading.
- Typing in the editor sends a queued chat message.
- An "egui: duplicate id" warning in the console, or two panels rendering over each other.
- Two requests for focus in one frame (the flag is a single `bool`).

**Phase to address:**
Session/Agent-chat phase (it owns both screens); the id/focus refactor is best done at the start of that phase.

---

### Pitfall 10: The Editor's design (presence carets, wavy underlines, hunk toolbar, gutter) is not expressible with column arithmetic on a `TextEdit`

**What goes wrong:**
§4.3 asks for: presence carets with name flags positioned at a participant's cursor, LSP wavy underlines with hover cards, an agent-hunk background band with a 3 px inset bar, a floating hunk toolbar, and a gutter whose line numbers match logical lines. The current editor keeps a `String` mirror and applies minimal replacements to the rope (`docs/progress.md`, Phase 7 gaps), so line numbers are logical and *already* drift from wrapped visual lines, and there is no horizontal scroll. Four specific traps follow:
- **Caret x is not `col × char_width`.** With harfrust shaping in 0.37, ligatures and combining marks collapse several chars into one glyph; epaint emits zero-width "continuation" glyphs so that `glyphs.len() == char_count` (`epaint-0.37.0/src/text/text_layout.rs:226,286,391` — verified in the vendored source). Any pixel math from character counts puts the caret flag in the wrong place on the first `->`, and CJK/full-width text doubles the error.
- **`TextEdit` hides its layout** unless you use `TextEdit::show(ui) -> TextEditOutput`, which exposes `galley`, `galley_pos` and `text_clip_rect`. `ui.add(TextEdit::…)` gives you a `Response` and nothing to align to. Presence carets, squiggles and hunk bands all need `galley_pos + galley.pos_from_cursor(cursor)` (or per-row rects) — and they must be painted *after* the widget, clipped to `text_clip_rect`, or they will draw over the gutter and scroll bars.
- **`TextEdit` has no virtualisation.** It lays out the entire text every frame; a syntax-highlighting `layouter` that builds a `LayoutJob` per line turns scrolling a 5 000-line file into a per-frame allocation storm. The current highlighter is per-line, so a cache keyed on `(content revision, wrap width, visible row range)` is mandatory once presence/squiggles are added.
- **Wavy underline has no primitive.** `TextFormat` has `underline: Stroke` and `strikethrough: Stroke` (verified) — both straight. A squiggle must be a painted `Shape::line`/zigzag per diagnostic range, converted from byte offsets to x-ranges through the galley.

**Why it happens:**
The mockup is HTML/DOM where a caret is absolutely positioned and an underline is CSS. The egui equivalent requires the layout output, which is only reachable through an API that looks like an implementation detail.

**How to avoid:**
- Build one `editor::overlay` helper that takes `TextEditOutput` and paints carets/selection/squiggles/hunk bands from galley geometry; all four features use it. Never compute an x from a column index; never use `col × char_width`.
- Decide and document "no horizontal scroll + wrap on" or "no wrap + horizontal scroll": the gutter and hunk band both need one of them, and today's "logical line numbers with visual wrapping" cannot satisfy either.
- Cache `LayoutJob`s per line keyed on a buffer revision counter that `crates/editor` already has (undo/redo change reporting); invalidate on width change.
- If `TextEdit` cannot give a stable `TextEditOutput` per frame (focus quirks, IME), fall back to a read-only painted viewer for the diff/hunk view and keep `TextEdit` for the active tab only.
- Treat "presence carets" as a stretch goal with an explicit acceptance: one caret, correct position after a ligature and after a CJK line, in a frame test with a fixture galley.

**Warning signs:**
- Carets land left of the true position on any line containing `->`, `=>`, `!=`.
- The gutter drifts from the code as soon as a line wraps.
- Scroll stutters or the CPU pegs with a large file open.

**Phase to address:**
Editor/terminal phase. Also flag it in the roadmap as the highest-uncertainty phase (see Research flags).

---

### Pitfall 11: Settings' Form/JSON dual write mangles `opencode.json`, leaks masks, or writes the wrong scope

**What goes wrong:**
§4.5 wants a Form/JSON toggle, a scope control ("User · all devices | Project | This device"), "writes to opencode.json" as a visible fact, and inline schema errors. Three failure modes are almost guaranteed if the design is taken literally:
1. **Comment and ordering loss.** `crates/config` parses with `json5` (`crates/config/src/loader.rs:216`) and the obvious round-trip is `parse → mutate model → serialize`, which deletes every comment, reorders keys, and reformats the user's hand-maintained config. JSONC is a *text* format here; the user will notice.
2. **Writing the mask back.** Provider API keys are currently handled by never echoing them (`ui_settings.rs:679` only sends `nonempty(&form.api_key)`). A form that pre-fills the field with the stored value (or with `{env:OPENAI_API_KEY}`) and saves whatever is in the box will either store the literal mask or overwrite a working key with a placeholder. There is also the `{env:…}` indirection: saving it as a *value* instead of as a reference is a silent credential loss.
3. **Scope mixing.** The scope control is a segmented control, so it is a two-line change to write a project value into the user file or vice versa; and "This device" has no file at all (it belongs in `Persisted`), so the three targets are three different stores, not one form with a dropdown.
4. **Half-applied state.** The JSON view is edited freely; a parse error must not clear the form, and a valid edit must not clobber unrelated keys the form does not model.

**Why it happens:**
"A toggle between two views of the same data" sounds like one struct with two renderers. In practice the JSON is the source of truth for keys the form does not know about, and the form is the source of truth for validation.

**How to avoid:**
- Keep the file's **text** as the source of truth: apply form edits as targeted text patches (or a JSON5 edit that preserves trivia) and keep the original bytes for anything untouched. If that is too much for one phase, restrict the JSON view to read-only-with-diff for this milestone and say so in `docs/decisions.md`.
- Model secrets as a three-state field: `Absent | Unchanged | New(String)` — never a pre-filled `String`. Display `key stored encrypted` / `from env X` as status text only.
- Make scope a typed enum whose variants each carry a different sink (`UserFile`, `ProjectFile`, `DeviceStore`), and render the target path next to the control. Test each variant's write path with a temp dir.
- Validate with the same schema the server/loader uses (one function, shared), and show errors inline keyed by JSON pointer so the message lands on the offending field.
- Frame test with a fixture that the JSON view contains a comment and an unknown key; assert both survive a form edit.

**Warning signs:**
- A test fixture file loses its `// why` comment after a round-trip.
- The key field shows dots or `{env:…}` after reload.
- "Save to Project" changes the user config.

**Phase to address:**
Settings/First-run phase.

---

### Pitfall 12: Wasm and native diverge in ways that only show up on the deployed web build

**What goes wrong:**
Beyond fonts (Pitfall 7), the two targets differ in five places that this milestone will touch:
- **Viewport.** Native opens at 1280×820 with `min_inner_size(420, 540)` (`main.rs:70-78`). The wasm canvas is whatever the page gives it — commonly narrower than 420 and often shorter than 540, i.e. narrower than any width the tests or the design's responsive thresholds contemplate. A phone-width test at 390 does not cover a 320 px canvas with the browser's own chrome.
- **Persistence.** Desktop writes through `eframe::Storage`; web writes localStorage. A new `Persisted` field or a new panel-layout blob behaves differently when storage is unavailable (private mode/quota) — `app.rs:139` swallows the error and falls back to defaults, so a user loses their token silently and lands on the login screen.
- **Theme resolution.** `ThemeChoice::System` resolves from the OS on native and from `prefers-color-scheme` on web. §2.2/§2 says the default is dark; if `System` is the effective default anywhere (or the OS reports light in a headless test), the "default dark" promise breaks and a screenshot review compares the wrong palette.
- **Input model.** `egui-winit` gives you real key events and IME; the browser synthesises them, and `eframe` fakes an on-screen keyboard for mobile web (documented eframe limitation). Cmd/Ctrl shortcuts must be `Modifiers::COMMAND` (already used) and any `consume_key(CTRL, …)` should be checked on the web.
- **Panics/blanks.** A panic in wasm leaves a blank canvas; a frame test never sees it. The web build has no `console_error_panic_hook` in `main.rs` — a debug-quality issue that will cost an afternoon the first time a screen panics in the browser.

**Why it happens:**
Everything is developed on desktop; `trunk build` proves it *compiles*, and `scripts/web-e2e.sh` proves the server serves it — neither renders a screen.

**How to avoid:**
- Make the frame tests parameterised over a size list that includes **1280×720 (web-ish), 390×844 (phone), 1440×900 (mockup)** and treat the smallest as the real constraint.
- Set the default theme explicitly (`ThemeChoice::Dark`) and never let `System` be the default in tests; the test helper takes a `ThemeChoice` parameter, it does not read `Persisted`.
- Add `console_error_panic_hook` to the wasm bootstrap and a `web_sys` `matchMedia` guard so `System` is a deliberate choice.
- Keep the canvas-size contract in one place: a CSS `min-width`/`min-height` in the web shell documented next to the native `min_inner_size`, so both agree that 360 is the floor.
- Include the web build in the manual pass for every screen (the project already accepts a manual pass; make it "desktop **and** browser" in the phase acceptance line), and check one narrow browser window per phase.

**Warning signs:**
- A screen reviewed only at 1440 in the desktop client.
- A `System` theme in `Persisted` after a fresh install.
- The first wasm panic produces a blank page and no console message.

**Phase to address:**
Foundation phase (panic hook, size matrix, theme default); every screen phase's manual pass.

---

### Pitfall 13: The first-run wizard gets bolted onto the login screen and re-appears (or never appears)

**What goes wrong:**
§4.6 is five steps: sign in → provider → sandbox → project → make it yours. Today `login_ui` is a single screen drawn when `!is_authed()` (`app.rs:648`), and `login_ui.rs` is 566 lines of one form. The wizard needs a *stage* that outlives login, so it is tempting to hang steps 2–5 off the login state — after which any auth hiccup (token expiry, `me` not loaded on startup, an offline server) either skips the wizard or replays it. The inverse is worse: completing the wizard is a fact that must persist, and if the "done" flag lives anywhere but `Persisted` (which has container-level `#[serde(default)]`, `state.rs:25` — new fields are safe *only* while that attribute stays), a restart drops the user back into step 1 with a configured account, or never shows the wizard to a genuinely new user. Also: the wizard is a *routing* problem (five screens with the same shell), not a modal — building it as an `egui::Window` gives a draggable, resizable card with its own title bar, which is not the mockup.

**Why it happens:**
"Onboarding is part of login" is the path of least resistance when login already owns the unauthenticated branch.

**How to avoid:**
- Add an explicit route: `enum Route { Login, Onboarding(OnboardingStep), Main }`, derived once per frame from `(is_authed, first_run_complete, …)`. The wizard is a `CentralPanel` with its own compact top bar, exactly like a `Window`-free §9.6.
- Persist `onboarding_complete: bool` and `onboarding_step: u8` (both `#[serde(default)]` via the container), and add a **frozen blob test**: parse a checked-in JSON string from the previous release and assert every field survived. That test is what makes future field additions safe.
- Allow skipping and re-entering (command palette entry or Settings → "Run setup again"), because a wizard with no escape hatch is a support burden.
- Steps 2–5 do real work (provider test, sandbox runtime probe, first project). Each must be resumable and must not block on the previous one's network call without a timeout; reuse the existing `Promise` + `poll_*` pattern, not a blocking call in paint.
- `ProgressSteps` already exists (`ui/progress_steps.rs`) — use it for the step chips rather than the mockup's custom chips, so the wizard does not fork the component.

**Warning signs:**
- A new user with a configured provider sees step 1 again after a restart.
- `login.rs` grows five `if step == n` branches.
- The wizard is an `egui::Window`.

**Phase to address:**
Settings/First-run phase, with the route enum and the frozen-blob test written first.

---

## Technical Debt Patterns

| Shortcut | Immediate Benefit | Long-term Cost | When Acceptable |
|----------|-------------------|----------------|-----------------|
| Keep `components.rs` and add `ui/` alongside | Zero migration work now | Two visual vocabularies in one screen forever; light theme fixed twice | Never — delete or delegate in the foundation phase |
| Ship screens with `lay_out`-style panic-only tests | The acceptance line is technically met | The milestone's main promise (visual regressions caught cheaply) is void; review is by eye alone | Never for a *screen*; fine for a single widget |
| Compute caret/column positions as `index × char_width` | One-line positioning | Wrong on any ligature, CJK or wrapped line; presence features look broken | Never |
| `.strong()` instead of a weight family | No font files needed | Whole type scale flat vs the mockup; unfixable without touching 37 call sites | Only until the foundation phase |
| Hardcode a hex value "just for the task marker" | Avoids a `Colors` field | Light theme contrast failure found in step 7, after five screens | Never |
| Read `ui.available_width()` for breakpoints | No plumbing | Layout flips at different window widths per nesting; panel toggles shift it | Never after the foundation phase |
| `stick_to_bottom(true)` always on | Chat "just works" when watching | Cannot read history during a long turn — the top complaint for streaming UIs | Never |
| Snapshot tests in CI despite the constraint | Looks rigorous | Cross-platform font/pixel flake; violates a recorded project decision | Snapshots locally + manual review; no CI diff |
| Full Noto CJK bundled | No boxes anywhere | Tens of MB in the wasm bundle | Only if subsetting is impossible |

## Integration Gotchas

| Integration | Common Mistake | Correct Approach |
|-------------|----------------|------------------|
| `egui_kittest` snapshots | Turning on pixel diffing in CI on a headless box | `wgpu` + `snapshot` locally, `UPDATE_SNAPSHOTS=true`, commit images, review by eye (project constraint) |
| `egui_kittest` Harness | `harness.run()` in a loop while the screen requests repaint (streaming, pulse) | `harness.run()` to settle, then `step()` a fixed number of frames for animated states |
| eframe `system_fonts` | Assuming fallback works because the desktop build does | Bundle the fallback chain; assert `has_glyphs` in both `cfg`s |
| eframe `Storage` | New persisted field without the container `#[serde(default)]` | Keep `#[serde(default)]` on `Persisted`; add a frozen-blob parse test |
| AccessKit | Expecting painted rows to exist in the tree | Every interactive rect needs a `Response` + `widget_info`; every content block needs a label node |
| `TextEdit` | `ui.add(TextEdit::…)` and then trying to align to glyphs | `TextEdit::show(ui)` and use `TextEditOutput.galley`/`galley_pos`/`text_clip_rect` |
| `Panel` | Drawing `CentralPanel`/`ScrollArea` before `Panel::bottom` | Panels first, central content last — always |
| `Sense` | `Sense::CLICK` for a clickable custom widget | `Sense::click()` (the fn) — the const is not focusable |
| `ScrollArea` ids | Global `id_salt("chat-scroll")` across two chat screens | `id_salt((screen, "chat-scroll"))` |
| `mbx` | Plain `cargo` after adding `egui_kittest`/`wgpu` | Every Cargo command through `mbx`; `mbx deny check` after adding `wgpu`/`image` dev-deps |

## Performance Traps

| Trap | Symptoms | Prevention | When It Breaks |
|------|----------|------------|----------------|
| Per-frame `LayoutJob` for the whole editor | Scroll stutter, high CPU on one tab | Cache per line keyed on `(revision, wrap width, visible rows)` | ~2 000 lines |
| Repainting a pulse/animation unconditionally | Laptop fan during an idle session | Animate only while streaming; honour reduced motion; `request_repaint_after` | Any idle session |
| Laying out the whole transcript including collapsed tool cards | Frame time grows over a long session | `ScrollArea::show_rows`/`show_viewport` for the transcript; keep collapsed bodies unlaid-out | ~200 messages |
| Rebuilding a `Theme`/`Visuals` per frame | Constant small allocation + font reinstall | `apply_theme(force)` already guards with `applied_theme`; do not bypass it | Any frame |
| `install_fonts` after `set_fonts` on theme change | Atlas rebuild, visible flash | Install once at startup; theme changes only touch `Visuals`/styles | First theme switch |
| Snapshot tests with `wgpu` in the default test run | Slow CI, GPU-less failures | Put snapshots behind a feature or `#[ignore]`; keep semantic assertions in the default run | Every `mbx test` |

## Security Mistakes

| Mistake | Risk | Prevention |
|---------|------|------------|
| New Settings form pre-fills and re-saves the API-key field | Key overwritten with a mask or a `{env:…}` literal | Three-state secret field (`Absent/Unchanged/New`); never bind a stored secret into a `String` |
| Writing `opencode.json` from a parsed model | Comments and `{env:…}` indirections destroyed; credentials inlined | Text-preserving edits; show the target path; never expand env references |
| Persisting panel layout/tokens into `Persisted` without the container default | Silent reset to defaults, user logged out unexpectedly | Keep `#[serde(default)]`; frozen-blob test |
| Debug-logging widget labels or provider ids | Labels can contain paths/secrets in a settings form | Nothing new here, but the form rework must keep using the redaction helpers |

## UX Pitfalls

| Pitfall | User Impact | Better Approach |
|---------|-------------|-----------------|
| Auto-scroll during streaming | Cannot read a previous tool result | Stick to bottom only when already at bottom; "jump to latest" |
| Permission prompt answered but stays clickable | Double answers, racing responses, confusion about "first answer wins" | Disable + collapse after answering, show who answered (design §6) |
| Custom widgets mouse-only (wrong `Sense`) | Keyboard-only users cannot operate the app (§1 promise) | `Sense::click()` + kittest Enter/Space test |
| Tabs/mode toggle with no `selected` state | Screen reader reads "Providers and models, button" with no active state | `WidgetInfo::selected(Role::Tab, …)` |
| Icon-only buttons with hover-only labels | "⟳" is unlabeled to AT and to touch | `WidgetInfo::labeled` + tooltip |
| Breakpoints that flip mid-session as panels toggle | Layout jumps when opening the terminal | One `LayoutClass` from `screen_rect` per frame |
| Wizard with no skip / no re-entry | New user trapped on step 2 with a broken provider | Skip + palette entry to re-run setup |
| Reduced motion ignored | Pulsing dot on an idle session | Gate on the preference; test with animation off |

## "Looks Done But Isn't" Checklist

- [ ] **Weights:** the wordmark and section labels are visibly heavier than body text — check at 100 % zoom on both themes (`.strong()` alone renders flat).
- [ ] **Fallback:** a CJK string and an emoji render in the **browser** build, not just desktop (`has_glyphs` test + one web screenshot).
- [ ] **Screen tests:** each rebuilt screen has a test that would fail if the screen rendered an empty `Ui` — assert a label, a rect and an order, not just "no panic".
- [ ] **Both widths:** each screen test runs at the mockup width **and** 390 px; the phone layout is not just the desktop one squeezed.
- [ ] **Both themes:** each screen test iterates `theme::dark()` and `theme::light()`; a hardcoded hex fails the light pass.
- [ ] **Accessibility:** every interactive custom widget is reachable by Tab and activatable with Enter/Space; kittest can find each mockup label by name.
- [ ] **Keyboard:** the primary flows (compose → send, answer a permission, switch tabs, open the palette) work without a mouse; Cmd/Ctrl mapping correct on web.
- [ ] **Scroll ownership:** scrolling up during a simulated stream does not move the viewport.
- [ ] **Panel ids:** mounting Session and Agent chat in the same frame produces no duplicate-id warning and no zero-height panel.
- [ ] **First run:** a fresh install reaches step 1 and a configured install reaches the session view; a restart after step 3 resumes at step 3.
- [ ] **Settings round-trip:** a fixture `opencode.json` with a comment and an unknown key survives a form edit; the key field never shows a stored secret.
- [ ] **Editor geometry:** a presence caret is correct on a line containing `->` and on a CJK line; gutter numbers match logical lines with wrapping on or off (whichever is chosen, documented).
- [ ] **No `components::` in screens:** each rebuilt screen's imports show only `ui::` (plus `format`/`diff` helpers).

## Recovery Strategies

| Pitfall | Recovery Cost | Recovery Steps |
|---------|---------------|----------------|
| `.strong()` flattening discovered late | MEDIUM | Add weight families + `theme::text(weight, size)`; sed the 37 call sites; re-eyeball each screen |
| Panic-only screen tests | MEDIUM | Add kittest + the shared screen-test helper before more screens; the earlier "tests" get rewritten, not extended |
| `components.rs`/`ui/` duplication | MEDIUM | Delete `components.rs`, let the compiler enumerate call sites, port each to `ui/`; one screen at a time |
| Hardcoded colours found in the light pass | LOW–MEDIUM | Add the missing `Colors` fields, replace literals; the contrast test matrix catches the rest |
| CJK boxes found only on web | MEDIUM | Bundle a subset face; the risk is bundle size, not code |
| AccessKit retrofit after five screens | HIGH | Change every component's `show` signature at once, then re-verify each screen's kittest queries |
| Auto-scroll/id collisions | LOW | Add state-aware stick-to-bottom; salt ids by screen |
| Editor caret misalignment | MEDIUM–HIGH | Rebuild the overlay from `TextEditOutput.galley`; if `TextEdit` proves insufficient, restrict presence to a painted read-only view |
| Settings file mangled | MEDIUM | Keep a backup of the original bytes on first edit; offer "revert to file"; move the JSON view to read-only for the milestone |

## Pitfall-to-Phase Mapping

Recommended ordering (design §8 steps 2, 3, 4, 7 plus one foundation phase):

| Pitfall | Prevention Phase | Verification |
|---------|------------------|--------------|
| 1 weights / `.strong()` | **Foundation** (fonts + type scale) | Wordmark at 700 visible; no `.strong()` in `ui/`; both themes |
| 2 panic-only frame tests | **Foundation** (kittest harness) | A screen test fails when the screen is replaced with an empty `Ui` |
| 3 untestable screens | **Foundation** (detached app / view seam) | Screen tests drive real screen functions, no network, no sleeps |
| 4 layout drift | **Foundation** (LayoutClass, spacing rungs) + each screen | One width comparison in the codebase; screen test asserts panel order and no double margins |
| 5 two vocabularies | **Foundation** (delete/delegate `components.rs`) | Rebuilt screens import only `ui::` |
| 6 token sprawl / light theme | **Foundation** (missing tokens + contrast matrix); **Accessibility+light** verifies | No hex outside `theme.rs`; contrast test covers every pair |
| 7 font fallback | **Foundation** (bundle chain) | `has_glyphs` on Latin/Greek/Cyrillic/CJK/emoji in native **and** wasm |
| 8 AccessKit coverage | **Foundation** (component signatures, Tab/Mode semantics); **Accessibility+light** adds announcements | kittest finds every mockup label; Enter activates focusable components; VoiceOver pass |
| 9 streaming interactions | **Session/Agent chat** | Scroll-up-during-stream test; no duplicate ids with both screens mounted; composer focus token |
| 10 editor geometry | **Editor/terminal** | Caret correct after a ligature and on a CJK line; gutter matches rows |
| 11 Settings dual write | **Settings/First run** | Fixture with comment + unknown key survives; secret never pre-filled |
| 12 wasm/native divergence | **Foundation** (sizes, panic hook, theme default) + manual pass per screen | Web build reviewed at 1280 and 360 wide, both themes |
| 13 first-run routing | **Settings/First run** | Fresh install → step 1; restart mid-wizard resumes; frozen-blob parse test |

**Research flags for the roadmap**

- **Foundation phase (new, recommended):** low visual risk, high leverage. Everything it fixes is cheap now and expensive after five screens. It should not be merged into the Session phase.
- **Session + Agent chat:** medium risk. The state is well-tested in `reducer.rs` but the composition is not; the interaction pitfalls (9) live here.
- **Settings + First run:** medium risk. Not visual — the risk is data (Pitfall 11) and routing (13). Plan a fixture file and a temp-dir write test.
- **Editor/terminal:** **highest risk**, deepest research needed before planning. §4.3 assumes control over text layout that `TextEdit` only partly exposes (Pitfall 10). Run a spike on one feature (a presence caret on a ligature line) before committing the phase's scope; be prepared to narrow "presence carets + wavy underlines" to a subset.
- **Accessibility + light theme:** low risk *if* the foundation phase did the signatures and tokens; high risk if deferred (Pitfall 8's retrofit cost is the single worst recovery in this file).

## Sources

- egui 0.37.0 sources vendored at `~/.cargo/registry/src/*/egui-0.37.0`: `src/widget_text.rs:504` (`.strong()` is colour only), `src/sense.rs:52-72` (`Sense::CLICK` not focusable, `Sense::click()` is), `src/context.rs:1758-1766` (focused Space/Enter → `FAKE_PRIMARY_CLICKED`), `src/data/output.rs:572-601, 694, 704` (`WidgetInfo` fields; no live-region property).
- epaint 0.37.0: `Cargo.toml` (depends on `harfrust`), `src/text/text_layout_types.rs:418` (`VariationCoords`, `wght`), `src/text/text_layout_types.rs:497-515` (`line_height`, `underline`, `strikethrough`), `src/text/fonts.rs:392` (row height ignores variation coords — TODO), `src/text/fonts.rs:722` (`has_glyphs`).
- eframe 0.37.0 manifest: default features include `accesskit`, `system_fonts`, `web_screen_reader`, `wgpu`.
- egui docs, `docs/accessibility.md` (0.37): custom widgets need `response.widget_info(|| WidgetInfo::labeled(Role::…, enabled, label))`; `labelled_by` for inputs.
- `egui_system_font_provider` README (0.37): default fonts cover Latin/Greek/Cyrillic; other scripts draw `◻`; system emoji fonts skipped because epaint cannot render bitmap/colour glyphs; eframe installs it on native by default.
- eframe README, "Limitations when running egui on the web": web accessibility is an opt-in experimental screen reader; no browser font/colour integration; fake on-screen keyboard.
- egui issue #3378 / PR #5784 (cosmic-text and parley attempts) and PR #8031 (harfrust shaping), plus the community note "Shaping: harfrust since 0.35 … Bidi: missing" — basis for the ligature-works / bidi-missing split.
- `egui_kittest` 0.37.0 (crates.io + docs.rs API page): `Harness`, `HarnessBuilder::with_size`, `set_size`, `run`, `run_ok`, `run_steps`, `step`, `key_press`, `key_combination`, `get_by_label`, `get_by_role_and_label`, `mask`, `snapshot` (`wgpu`+`snapshot` features, `kittest.toml` thresholds, `UPDATE_SNAPSHOTS`), and `check_accessibility` — which runs automatically after `run` and before every snapshot and panics when a visible input widget has no accessible name (disable via `HarnessBuilder::with_accessibility_check`); `unnamed_widgets` lists the offenders.
- `accesskit` 0.25.2 (pinned in `Cargo.lock`): `Role::{Status, Tab, TabPanel}` exist; `Live { Off, Polite, Assertive }` is a node property, with no setter reachable from `egui::WidgetInfo`.
- Repository evidence: `bins/client/src/{ui,theme,app,state,components}.rs`, `bins/client/src/ui_*.rs`, `docs/ui-design.md` §2–§4, §7–§9, `docs/progress.md` (Phase 6/7 gaps, design-system deviations), `.planning/PROJECT.md` (constraints: no CI screenshot diffing, no regressions in both themes and at phone width).
- No post-mortems or issue threads specific to Smutje exist yet; the recovery costs above are estimates from the shape of the code, not measured.

---
*Pitfalls research for: rebuilding the Smutje egui client to `docs/ui-design.md`*
*Researched: 2026-11-16*
