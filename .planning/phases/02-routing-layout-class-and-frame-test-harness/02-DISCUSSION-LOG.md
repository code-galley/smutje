# Phase 2: Routing, layout class and frame-test harness - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-11-17
**Phase:** 02-Routing, layout class and frame-test harness
**Areas discussed:** Screen replacement and back semantics, What each layout class drops, Diff model shape and consumers, Harness and AccessKit assertions

---

## Screen replacement and back semantics

### What should the session do when a full-screen destination replaces it mid-turn?

| Option | Description | Selected |
|--------|-------------|----------|
| Keep streaming, restore everything | Session keeps consuming the event stream; scroll, draft, panel sizes and in-flight turn restored on return | ✓ |
| Pause painting, keep state | State preserved, session stops painting; events queue until return | |
| Block leaving a running turn | Settings/Agent chat refuse to open while a turn runs | |

**User's choice:** Keep streaming, restore everything
**Notes:** Matches the project's core value — "nothing lost in the handoff".

### How does a user leave a full-screen destination?

| Option | Description | Selected |
|--------|-------------|----------|
| Breadcrumb is the back | Top-bar breadcrumb only; current screen is the last crumb | ✓ |
| Breadcrumb plus explicit Back button | Adds a second navigation vocabulary | |
| Esc only | Keyboard-first, invisible to mouse-only users | |

**User's choice:** Breadcrumb is the back
**Notes:** Keeps the deviation already recorded in `docs/decisions.md`.

### What should Screen::Settings show until Phase 6?

| Option | Description | Selected |
|--------|-------------|----------|
| Route renders the existing content now | Screen::Settings renders today's settings content out of the dialog; the dialog is deleted now | ✓ |
| Honest placeholder; dialog stays until Phase 6 | Two Settings entry points for four phases | |
| Defer the Settings route | Contradicts the roadmap's "all five routes land here" | |

**User's choice:** Route renders the existing content now
**Notes:** Supersedes the roadmap note that says the dialog is deleted in Phase 6.

### What should Esc do on a full-screen destination?

| Option | Description | Selected |
|--------|-------------|----------|
| Esc closes modals only | Dismisses the topmost modal; never navigates | ✓ |
| Modal first, then leave the screen | Two meanings for one key | |
| Esc always leaves the screen | Risks losing a half-typed form | |

**User's choice:** Esc closes modals only

---

## What each layout class drops

### At Compact (width < 900), what collapses?

| Option | Description | Selected |
|--------|-------------|----------|
| Drop the context panel, then the sidebar | Context panel collapses at 900; sidebar hides and bottom panel becomes a sheet at 600 | ✓ |
| Icon rail and drawers | Sidebar icon-only at 900, both panels behind the top bar | |
| Single column at both breakpoints | Simplest rule, loses two-column session earlier than the design wants | |

**User's choice:** Drop the context panel, then the sidebar

### Does the layout class change density?

| Option | Description | Selected |
|--------|-------------|----------|
| Panels only; density later | Class decides mounted panels; type scale and gutters stay Phase 1 values | ✓ |
| Add a density step at Compact | Second global geometry input every frame test must multiply | |
| Density only at Phone | Still a second geometry axis | |

**User's choice:** Panels only; density later

### Where does the layout class come from?

| Option | Description | Selected |
|--------|-------------|----------|
| Pure width derivation | `from_width` each frame; no cache, no persistence; 599/600 and 899/900 directly assertable | ✓ |
| Cached on resize | State field that can disagree with the viewport after DPI/zoom change | |
| Derive and persist | Two sources of truth | |

**User's choice:** Pure width derivation

### What happens to the context panel between 720 and 900 px?

| Option | Description | Selected |
|--------|-------------|----------|
| Collapsed but openable as an overlay | 720 boundary becomes inline-vs-overlay, not present-vs-gone | ✓ |
| Not mounted below 900 | A user at 800 px loses Diff and Todo entirely | |
| Keep a 720 sub-step | Reintroduces the third threshold the roadmap removes | |

**User's choice:** Collapsed but openable as an overlay

---

## Diff model shape and consumers

### Where does the one diff module live, and who parses?

| Option | Description | Selected |
|--------|-------------|----------|
| parse + paint in ui/diff.rs | One module owns both, as FOUND-08 states | ✓ |
| Parse in state, paint in ui | Editor buffer changes need the parse from a second place | |
| Neutral diff module + ui painter | Splits the two halves FOUND-08 names together | |

**User's choice:** parse + paint in ui/diff.rs

### What does the parsed diff look like?

| Option | Description | Selected |
|--------|-------------|----------|
| Flat unified rows | `DiffRow { kind, old_no, new_no, text }`; one parse pass | ✓ |
| Blocks of paired changes | Richer pairing, second shape to keep in sync | |
| Raw lines, classify at paint | Every consumer re-derives numbers and kinds | |

**User's choice:** Flat unified rows

### How does the editor's hunk view consume the shared model?

| Option | Description | Selected |
|--------|-------------|----------|
| Side-by-side from shared rows | old_no drives the left gutter, new_no the right; toolbar counts from the same rows | ✓ |
| Unified everywhere | Loses the two-gutter view §4.3 shows | |
| Editor keeps its own parse | Duplicates what FOUND-08 unifies | |

**User's choice:** Side-by-side from shared rows

### How far does components.rs retirement go?

| Option | Description | Selected |
|--------|-------------|----------|
| Retire it fully, scan for regressions | Helpers replaced or moved; call sites migrated; scan fails on new references | ✓ |
| Retire the screen-facing helpers only | Two vocabularies survive longer | |
| Freeze it, no migration | Does not satisfy FOUND-11's "retired" | |

**User's choice:** Retire it fully, scan for regressions

---

## Harness and AccessKit assertions

### What makes a frame test fail when a screen draws nothing?

| Option | Description | Selected |
|--------|-------------|----------|
| Capture counts plus visible text | Shape count, galley count, widget count, visible strings; zero shapes or too few galleys fails | ✓ |
| Shape count non-zero only | A blank panel with a border passes | |
| Golden image hash | Needs a rasteriser and screenshot diffing the project ruled out | |

**User's choice:** Capture counts plus visible text

### Where do the representative states come from?

| Option | Description | Selected |
|--------|-------------|----------|
| Shared fixture set | One fixtures module beside the harness; every screen test names its fixture | ✓ |
| Per-test state | Four different ideas of "mid-stream" by Phase 4 | |
| Reuse the gallery's fixtures | Couples every screen test to the gallery's file | |

**User's choice:** Shared fixture set

### How are AccessKit roles and labels verified?

| Option | Description | Selected |
|--------|-------------|----------|
| Assert the tree from the harness | Roles/labels set in constructors, asserted from the frame's accesskit tree | ✓ |
| Constructor-only, count assertion | A missing label on one new widget passes | |
| Golden accesskit snapshot | Brittle on incidental wording | |

**User's choice:** Assert the tree from the harness

### How much of FOUND-09 lands here versus Phase 9?

| Option | Description | Selected |
|--------|-------------|----------|
| Roles + two keyboard cases | Every component labelled; icon-only button and selected tab keyboard-operable; full sweep in Phase 9 | ✓ |
| Full keyboard sweep now | Does Phase 9's job early and delays the screens | |
| Labels only | Leaves criterion 4's second half unproven | |

**User's choice:** Roles + two keyboard cases

---

## Agent's Discretion

- Harness module path (`ui/test_harness.rs` is fixed by the roadmap) and the capture struct's field names.
- `Screen` / `LayoutClass` variant names, and where `LayoutClass` lives.
- The tab-strip shape and whether the overlay is an `Area`, a `Window` or a panel.
- Fixture function names and how much state each seeds.
- Where the `components::` scan is rooted and how its allowlist is expressed.

## Deferred Ideas

- Compact density and tighter gutters — Phase 5.
- Full keyboard-only sweep, focus order and live regions — Phase 9.
- Panel sizes persisting per device class — Phase 4.
- The real Settings form — Phase 6, inside the route this phase creates.
