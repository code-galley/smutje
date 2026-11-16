# Phase 1: Typography and design tokens - Context

**Gathered:** 2026-11-16
**Status:** Ready for planning

<domain>
## Phase Boundary

Make every later screen inherit a **real three-weight type scale, a complete colour token set and the full §2.3 spacing scale, in both themes** — so layout work in Phases 3–9 never fights flat text, a hardcoded colour or an ad-hoc gap.

Delivers no visible feature of its own. What it may touch: `bins/client/src/theme.rs` and a new font/type module beside it, the ~20 modules in `bins/client/src/ui/`, the gallery, the wasm entry point (panic hook), and the tests that enforce token discipline. What it must not touch: screen files' layout (`ui_main.rs`, `ui_session.rs`, `ui_settings.rs`, `ui_login.rs`, `ui_context.rs`, `ui_editor.rs`), the legacy `components.rs` vocabulary (Phase 2), and any protocol/server crate.

Requirements: FOUND-03, FOUND-04, FOUND-05, FOUND-06, FOUND-07, FOUND-12.

</domain>

<decisions>
## Implementation Decisions

### Accent
- **D-01:** The accent is **user-configurable this milestone**. `Colors::with_accent(swatch, is_dark)` recolours `accent`, `accent_tint`, `accent_tint_text` and `accent_on`; the contrast test loops the three swatches × both themes; the gallery shows a swatch row so the API is exercised. SETTINGS-06 ("theme, accent and body size") therefore stands unamended. — **Reversibility:** costly — undoing it means amending SETTINGS-06, dropping the persisted accent field, removing the gallery row and reverting the palette to two `const fn`s.
- **D-02:** Each swatch carries an **explicit dark and light hex**, hand-tuned once and recorded in `docs/ui-design.md` §2.1; `with_accent` selects the column from `is_dark`. No algorithmic darkening. The existing `#E06A34`/`#B7410E` pair is the default ("Rust"); the light values for the other two swatches (`#F08A4B`, `#C9562A`) are chosen to clear 4.5:1 and are new content this phase. — **Reversibility:** costly — the table becomes the documented colour contract, so changing a hex later is an edit to `docs/ui-design.md` plus a palette change.
- **D-03:** `accent_tint` and `accent_tint_text` are **explicit per swatch per theme** (18 values total, documented in §2.1). `accent_on` is **derived by rule**: whichever of the theme's `bg_app` / white clears 4.5:1 on that accent, asserted by the contrast loop.
- **D-04:** Syntax colours do **not** follow the accent, and presence colours do not either — the 2026-11-11 decisions stand (syntax is its own palette; the agent is always `accent`, presence is fixed).

### Type scale
- **D-05:** One **body-size preference scales the whole nine-size ramp proportionally** — label 11/13, code 12/13, wordmark 16/13, dialog title 18/13, page title 20/13, hero 24/13. There is no second mechanism and no per-screen size. — **Reversibility:** costly — every frame test's expected metrics and every component's padding assume the ratios.
- **D-06:** Call sites name a **role from a closed table**, not a number: `theme::text(Weight, Role)` with `Role` the §2.2 list (label, meta, code, body, wordmark, dialog title, page title, hero) plus the weight axis (regular 400, medium 500, bold 700). The ramp resolves each role from the current base at paint time. This is FOUND-03's `theme::text(weight, size)` with "size" as a token; the wording deviation is recorded in `docs/decisions.md`. — **Reversibility:** costly — every call site in `ui/` and every later screen writes roles, so reverting to literals re-touches all of them.
- **D-07:** The preference stores a **base body size on the §2.2 ladder, 11–16, default 13** (`Persisted::font_size`, today clamped 10–22 at `app.rs:147` and `app.rs:236`, slider at `ui_settings.rs:803`). `LayoutClass::Phone` adds **+1** on top of the preference, which is where the design's 14 px phone body comes from. The top bar (48) and status bar (30) stay fixed and the ramp is clamped so the wordmark fits.
- **D-08:** Line heights are **ratios of each role's size** — prose ≈ 1.6, editor ≈ 1.85 (24/13), terminal and diff ≈ 1.7 — so §2.2's px figures are the default-base projections and a bold run in a fixed-height row cannot clip. Fixed chrome heights stay fixed. — **Reversibility:** costly — the ratios are baked into row heights across `ui/` and the frame-test geometry assertions.
- **D-09:** `install_fonts` bundles **four** static JetBrains Mono NL faces: Regular (400), Medium (500), Bold (700) and **Italic** (registered as its own family, one italic entry point), each `include_bytes!`d with the OFL text, prepended to both `Proportional` and `Monospace`, with `eframe`'s `default_fonts` / `system_fonts` left on. No Nerd Font, no full CJK face.
- **D-10:** `ThinkingBlock` is **italic `text_faint`**. §3's `#9AA4BA` is not a §2.1 token and is recorded as superseded by §2.1's "dimmed reasoning" assignment; no `text_reasoning` token is invented.
- **D-11:** The **terminal's** `terminal_font_size` is not part of the prose ramp — it sizes a character grid, keeps its own 9–20 range and stays independent.

### Colour discipline
- **D-12:** `FOUND-05` is enforced by a **source-scan test** over `bins/client/src` that fails on `Color32::from_rgb` outside `theme.rs`, the VT100 renderer (`ui_terminal.rs`) and a named allowlist for luma-picked on-fill ink. — **Reversibility:** reversible — a test and an allowlist.
- **D-13:** The task-card violet becomes **`Syntax::keyword`** (`theme::syntax_for(colors).keyword`), the same violet in both themes with a light value that passes 4.5:1. `TASK_MARKER` is deleted; no new `Colors` field.
- **D-14:** The mode toggle's active segment becomes **`accent_tint` ground + 1 px `accent` border + `accent_tint_text` label**, matching `ExecutorOption`'s selected convention. `ACTIVE_GROUND` is deleted; the "warmed" nuance is dropped and recorded.
- **D-15:** The contrast test is a **per-token declared-grounds table plus a completeness assertion** that every text-capable field of `Colors` and `Syntax` appears at least once — a new token or a new ground fails the test until declared. — **Reversibility:** costly — every later token addition depends on this shape.
- **D-16:** The floor is **4.5:1 for every text token on every declared ground, both themes**, with no size-dependent branching. Non-text UI contrast (borders, focus rings, emphasis strokes) is explicitly **not** in this phase; it belongs to A11Y-06.
- **D-17:** The table covers **all eight `Syntax` colours** against `bg_terminal`, `bg_raised` and `current_line`, not just the meaning-carrying ones.

### Spacing
- **D-18:** `theme::space` carries **all thirteen §2.3 rungs**, named **numerically** `P2, P4, P6, P8, P10, P12, P14, P16, P20, P24, P32, P40, P48`. The semantic names `XXS/XS/SM/MD/LG/XL` are **deleted**, and every call site in `ui/` and the gallery is migrated in the same change so the compiler enumerates them. — **Reversibility:** costly — the rename touches ~20 modules and every later screen must use the new names anyway.
- **D-19:** This phase **migrates `ui/` and the gallery** onto the new scale. Screen files keep their own numbers until their phase rewrites them. The gallery is the proof surface (success criterion 5). — **Reversibility:** reversible.
- **D-20:** The §2.3 table is **closed now**: `radius::LARGE` (16), `radius::SHEET` (20) and `size::PHONE_BUTTON` (48) land as constants with no call sites yet, so no later phase reopens `theme.rs` for one number.

### Web glyphs and failure
- **D-21:** Glyph coverage is proved by a **runtime probe**, not a wasm test harness. Once fonts are installed the client probes one **shared fixture constant** (letters, arrows, ticks, CJK, emoji) — the same constant the native test and the frame fixtures use — logs a one-line result to the browser console and shows the same line in the gallery header. Phase acceptance records that line from a real browser at desktop and phone width. No `wasm-bindgen-test`, no headless Chrome. — **Reversibility:** reversible — a probe and a recorded artifact.
- **D-22:** If the probe fails on wasm, the **pre-authorised subset CJK face is armed**: bundle it, measure the wasm size with `mbx`, amend FOUND-04 in the same phase, and record the number in `docs/decisions.md`. If it passes, FOUND-04 stands untouched and no download is spent.
- **D-23:** The wasm **panic hook writes the panic message and location into a visible `<pre>` over the canvas** (replacing the boot splash) as well as the console stack.

### Agent's Discretion
- The exact light hex of the two non-default accent swatches and their `accent_tint`/`accent_tint_text` partners — subject to D-16's loop.
- Swatch display names and their order in the gallery row.
- Where the italic font family lives in the module split (`theme.rs` vs a `theme/fonts.rs`), and the name of the italic entry point.
- The `Role` enum's exact variant names, and whether `theme::text` takes `Weight` by value.
- The mechanics of the line-height ratios (one `TextFormat` helper vs per-role `FontId` + `extra_text_line_spacing`); the constraint is D-08.
- Whether `space` keeps helper functions (`margin`, `margin_xy`, `margin_ltrb`) unchanged — they should, they are not rungs.
- How the source-scan test locates the crate root (`env!("CARGO_MANIFEST_DIR")` is fine) and its allowlist representation.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Visual contract
- `docs/ui-design.md` §2.1 — the dark palette and the three accent swatches; every `Colors` field maps to a row here.
- `docs/ui-design.md` §2.2 — the nine sizes, line heights, and the shaping sentence that this phase records as obsolete.
- `docs/ui-design.md` §2.3 — the thirteen spacing rungs, radii, and fixed chrome sizes this phase must complete.
- `docs/ui-design.md` §2.4 — the light theme's fixed grounds/ink/accent and the 4.5:1 requirement.
- `docs/ui-design.md` §3 — component specs that depend on the tokens (ThinkingBlock italic, TaskCard marker, ModeToggle, ExecutorOption selected state).
- `docs/ui-design.md` §8 — the build order; step 2 is this phase and step 7 is the later sweep.

### Research (locked rationale; do not relitigate)
- `.planning/research/SUMMARY.md` — D1 (foundation split), D4 (glyph/font policy), D5 (named weight families), D6 (NL faces), and Pitfalls 1, 6, 7, 13.
- `.planning/research/STACK.md` — the verified 0.37 font-loading mechanism, `eframe` default features, and the `has_glyphs` signature.
- `.planning/research/PITFALLS.md` — pitfalls 1 (`.strong()` is a colour), 6 (token sprawl and the two orphans), 7 (font fallback divergence), 13 (wasm/native divergence).

### Requirements and planning
- `.planning/REQUIREMENTS.md` — FOUND-03…FOUND-07 and FOUND-12 are this phase's acceptance; the rest of v1 depends on the exports.
- `.planning/ROADMAP.md` §"Phase 1: Typography and design tokens" — goal, success criteria, and the decisions that must be recorded in `docs/decisions.md`.
- `.planning/STATE.md` §"Blockers/Concerns" — the two Phase 1 blockers this discussion resolved (accent scope; web glyph behaviour).

### Project rules
- `AGENTS.md` — every Cargo command via `mbx`; SPDX header on every source file; wasm32 check for the client; AGPL-compatible dependencies only.
- `docs/decisions.md` — the 2026-11-11 "Design tokens" entry (token naming, three theme choices, contrast floor) and the 2026-11-10 rendering/highlighting entry (deterministic highlighter, shaping left open).

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `bins/client/src/theme.rs` — `Colors`, `Syntax`, `space`, `radius`, `size`, `margin*`, `dark()`, `light()`, `syntax_for`, `is_dark`, `colors(ctx)`, `apply`, `style_visuals`, `install_fonts`, and three unit tests including the current contrast floor. This is the phase's main file.
- `bins/client/src/ui/gallery.rs` — the only surface that renders every component from fixtures; the swatch row, the probe line and the migrated spacing all prove themselves here. Its layout test at `gallery.rs:438`/`446` is the existing regression gate.
- `bins/client/src/ui/primitives.rs` — luma-based ink selection (`on_fill`) and the shared card/chip/banner vocabulary; the allowlisted exception for raw colour construction lives here or in `theme.rs`.
- `scripts/web-e2e.sh` — the established "skip with a message when the tool is absent" pattern the browser pass should imitate.

### Established Patterns
- Tokens are `const` module items named exactly as `docs/ui-design.md` spells them, with `.` → `_` in field names. Keep that mapping; it is a documented invariant.
- `theme::dark()`/`light()` are `const fn` and `is_dark()` compares `bg_app`; `with_accent` must not break either (D-01/D-02).
- Every component takes `&Colors` and reads no application state. `task_card.rs` will additionally need `syntax_for(colors)` (D-13).
- `bins/client` declares only `[[bin]]`, so every test — including the source-scan test — must be a `#[cfg(test)]` module inside the crate.
- `eframe` 0.37 defaults (`default_fonts`, `system_fonts`, `accesskit`, `web_screen_reader`) are on today; this phase must not turn any off.

### Integration Points
- `app.rs:134` calls `theme::install_fonts(&cc.egui_ctx)` at startup; `app.rs:239` calls `theme::apply(ctx, persisted.theme, persisted.font_size)` each frame change; `app.rs:147` clamps `font_size` to 10–22 (D-07 changes the range).
- `state.rs:39` `Persisted::font_size` (default 13.0) is the body-size preference; `ui_settings.rs:803` is the slider that Phase 6 will re-range.
- `ui_settings.rs:849` / `ui_terminal.rs:409` own `terminal_font_size` — untouched (D-11).
- 37 `RichText::strong()` call sites across `ui/` must be migrated to real weights (FOUND-03); `ui/task_card.rs:13` and `ui/mode_toggle.rs:9` hold the two orphan colours (D-13/D-14).
- The wasm entry point (`main.rs` / `platform.rs`) is where the panic hook installs (D-23).

</code_context>

<specifics>
## Specific Ideas

- "Half-state is worse than either choice" was the user's stated reason for settling the accent question in this phase rather than deferring it to Phase 6.
- The user wants the browser gap to be **observed, not assumed**: the probe runs in a real browser and its output is quoted in the phase evidence, rather than trusting either research file's claim.
- "No rung ships unused" — the spacing scale is proved by migrating the gallery and `ui/` now, not by adding constants and waiting for screens.
- The token table is treated as a **closed contract**: if §2.3 doesn't name it, it gets added once here rather than per screen; if §2.1 doesn't name a colour, it is not invented (D-10) or is sourced from an existing palette (D-13).

</specifics>

<deferred>
## Deferred Ideas

None — discussion stayed within phase scope. Two adjacent items were deliberately left where they belong: non-text UI contrast (borders, focus rings, emphasis strokes) goes to A11Y-06 in Phase 9, and screen-file layout numbers stay with the phase that rewrites each screen.

</deferred>

---

*Phase: 1-Typography and design tokens*
*Context gathered: 2026-11-16*
