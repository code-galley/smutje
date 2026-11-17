# Phase 2: Routing, layout class and frame-test harness - Context

**Gathered:** 2026-11-17
**Status:** Ready for planning

<domain>
## Phase Boundary

One router that makes Settings, Agent chat, First run, the session and the project list real screens behind a single `Screen` value; a layout class derived from width at exactly two breakpoints (900 and 600) that decides which panels are mounted; one diff module that parses a unified patch once and paints it for the tool card, the session diff tab, the editor's hunk view and the gallery; a headless frame harness that can fail a screen for drawing nothing; AccessKit roles and labels on every interactive component the gallery shows; and the retirement of `components.rs` in favour of `ui/`.

This phase does not build or restyle any screen's content — Session transcript, Session interaction, Agent chat, Settings, First run and Editor/terminal are Phases 3–8. It creates the seams they hang on.

</domain>

<decisions>
## Implementation Decisions

### Routing and screen replacement
- **D-24:** A full-screen destination replaces the whole screen, and the session behind it keeps consuming its event stream. Scroll position, composer draft, panel sizes and any in-flight turn survive the swap and are restored on return. No screen owns session state or tears it down on entry. — **Reversibility:** costly — undoing it means giving every screen its own state and teaching the session to pause, which touches the event reducer and every frame test.
- **D-25:** The top-bar breadcrumb is the only way back from a full-screen destination. No Back button, no second navigation vocabulary; the current screen is the last crumb. This keeps the deviation already recorded in `docs/decisions.md`.
- **D-26:** `Screen` carries all five routes in this phase (`Projects`, `Session`, `Settings`, `AgentChat`, `FirstRun`). `Screen::Settings` renders today's settings content moved out of `Dialog::Settings`, and that dialog variant is deleted **now**, not in Phase 6 — one destination, no duplicate vocabulary. Phase 6 rebuilds the content inside the same route.
- **D-27:** Esc dismisses the topmost modal (create project, new session, confirm undo, permission prompt) and nothing else. It never navigates, so it cannot drop a half-typed form or a running turn.

### Layout class
- **D-28:** `LayoutClass::from_width(w)` is a pure per-frame derivation: `< 600` → Phone, `< 900` → Compact, otherwise Desktop. No cached field, no resize-event plumbing, no persistence; the frame test asserts 599/600 and 899/900 directly.
- **D-29:** Compact collapses the right context panel (Files / Diff / jj log / Todo) to its tab strip; the sidebar and the bottom panel keep their size. Phone additionally hides the sidebar and turns the bottom panel into a sheet. Desktop is unchanged. One drop per breakpoint, in that order.
- **D-30:** The layout class decides **which panels are mounted, not how tight they are**. Type scale, gutters and row heights stay the Phase 1 values at every class. Compact density is a Phase 5 (Agent chat focus mode) concern and must not become a second global geometry input.
- **D-31:** Between 720 and 900 px the context panel is collapsed but still opens as an overlay over the main column. Today's 720 boundary therefore becomes *inline vs overlay*, not *present vs gone* — nothing is unreachable at 800 px. This is the user-visible consequence the roadmap asked to be manually checked.

### One diff model
- **D-32:** `ui/diff.rs` owns both halves: `parse(text) -> Vec<DiffRow>` and `show(ui, &rows, colors)`. `DiffRow { kind: Context | Add | Del | Hunk | File, old_no: Option<u32>, new_no: Option<u32>, text: String }` — flat unified rows, one parse pass. The tool card, the session diff tab, the editor hunk view and the gallery all consume it; nothing else parses a patch.
- **D-33:** The editor keeps its side-by-side layout and derives both gutters from the same rows (`old_no` left, `new_no` right); the hunk toolbar's counts come from the same rows. One parser, two presentations — the editor owns no second parse of its own buffer.
- **D-34:** `components.rs` is retired **in this phase**, not frozen: every helper a screen still uses is replaced by the `ui/` equivalent or moved into `ui/`, its call sites are migrated in the same change, and a source scan fails on a new `components::` reference. FOUND-11's "migrated rather than duplicated".

### Frame harness and accessibility
- **D-35:** The harness returns a capture — shape count, text-galley count, widget count, and the sorted list of visible strings — and a screen test fails on zero shapes **and** on fewer than its declared minimum of distinct galley texts. A panel that paints only a border fails; no rasteriser and no screenshot diffing is involved.
- **D-36:** One shared `fixtures` module beside the harness provides the representative states (`empty`, `mid_stream`, `permission_pending`, `settings`, …). Every screen test names the fixture it renders, so "representative states" means the same thing in every phase that reuses it.
- **D-37:** AccessKit roles and labels are set in the component constructors and asserted from the harness's accesskit tree: every interactive node carries a role and a non-empty label. The two roadmap-named cases — the icon-only button and the selected tab — must also be reachable and activatable from the keyboard. The full keyboard-only sweep and streamed-output live regions remain Phase 9's.

### Agent's Discretion
- The harness module's exact path (`ui/test_harness.rs` is fixed by the roadmap) and the capture struct's field names beyond the four counts.
- `Screen` and `LayoutClass` variant names, and whether `LayoutClass` lives in `theme.rs` or beside the router.
- The tab-strip shape the collapsed context panel becomes, and whether the overlay is an `egui::Area`, a `Window` or a panel.
- Fixture function names and how much of a state each one seeds.
- Where the `components::` scan is rooted and how its allowlist is expressed (the Phase 1 scan module already has `rs_files_under`).

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Design contract
- `docs/ui-design.md` §4 — the five destinations and their screen layouts; §4.1 is the session view this phase makes routable.
- `docs/ui-design.md` §7 — the accessibility contract (AccessKit roles, labels, announcements) this phase begins.
- `docs/ui-design.md` §8 step 2 — the build order this phase implements; steps 3, 4 and 7 follow.
- `docs/ui-design.md` §2.2–§2.4 — the type, colour and spacing tokens every screen consumes.

### Project decisions already recorded
- `docs/decisions.md` — breadcrumb instead of a project picker; panel toggles in the bar; "+" beside PROJECTS; the executor pill. The breadcrumb entry is load-bearing for D-25.
- `.planning/phases/01-typography-and-design-tokens/01-CONTEXT.md` — D-07 (phone step is +1 below 600), D-08 (line-height ratios), D-19 (screens keep their own numbers until their phase), D-20 (radius/sheet/phone-button constants already exist).
- `.planning/REQUIREMENTS.md` — FOUND-01, FOUND-02, FOUND-08, FOUND-09, FOUND-10, FOUND-11 are this phase's contract.
- `.planning/ROADMAP.md` — Phase 2 details and notes, including the `ui/test_harness.rs` location and the `Dialog::Settings` removal note that D-26 supersedes.

### Project rules
- `AGENTS.md` — `mbx` for every Cargo command, SPDX headers, decisions log, no protocol changes.
- `docs/spec.md` — the product contract behind the client's behaviour (read only where the router's semantics need it).

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `bins/client/src/ui/` — the complete §3 component library (tool card, shell block, permission prompt, composer, sidebar, status bar, tabs, primitives) that today only the gallery uses.
- `bins/client/src/theme.rs` — `LayoutClass`'s sibling `is_phone_width`/`PHONE_WIDTH = 600`, `TypeScale`, `Colors`, `space`, `radius::LARGE`, `radius::SHEET`, `size::PHONE_BUTTON`.
- `bins/client/src/ui/gallery.rs` — the only existing frame-test surface; its three layout tests are the pattern the harness generalises.
- `ui::discipline::rs_files_under` (Phase 1) — the source walk the `components::` scan should reuse.

### Established Patterns
- Screens currently live in `ui_main.rs`, `ui_session.rs`, `ui_settings.rs`, `ui_login.rs`, `ui_context.rs`, `ui_editor.rs`, `ui_terminal.rs`, `ui_executor.rs`; Settings is a `Dialog` over a live session (`state.rs:146`).
- Six different width thresholds disagree today (`ui_settings.rs:170` 640, `ui_login.rs:331` 620, several `clamp`-based widths in `ui_main.rs`/`ui_context.rs`).
- Diff logic is currently split across `ui/tool_card.rs`, `ui_editor.rs`, `ui_context.rs`, `editor_util.rs`, `components.rs` and `state.rs`.
- No AccessKit code exists anywhere in the client yet.

### Integration Points
- `bins/client/src/app.rs` owns the frame and `apply_theme`; the router and layout class hang off it.
- `bins/client/src/state.rs` owns `Dialog` (to be narrowed), the session state the router must not tear down, and the persisted blob.
- `components.rs` is imported by 11 screen files — the migration surface for D-34.

</code_context>

<specifics>
## Specific Ideas

- The breakpoints are exactly 900 and 600, and the phone body size is the type preference + 1 (D-07 from Phase 1) — the harness must be able to assert both, at 599/600 and 899/900.
- "A screen that draws nothing must fail" is the harness's reason to exist; a frame test that passes on an empty screen is the specific failure the roadmap calls out.
- The 720→900 move is user-visible and needs a manual pass at 700–900 px, which is why D-31 keeps the panel reachable there.

</specifics>

<deferred>
## Deferred Ideas

- Compact density / tighter gutters — Phase 5 (Agent chat focus mode), not a global layout-class input.
- Full keyboard-only sweep, focus order and live regions for streamed output — Phase 9 (Accessibility and the both-theme sweep).
- Panel sizes persisting per device class across a restart — Phase 4 (Session interaction and shell).
- The real Settings form (providers, devices, appearance) — Phase 6, inside the route D-26 creates.

</deferred>

---

*Phase: 02-Routing, layout class and frame-test harness*
*Context gathered: 2026-11-17*
