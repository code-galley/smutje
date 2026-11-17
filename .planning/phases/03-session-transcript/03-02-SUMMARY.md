---
phase: 03-session-transcript
plan: 02
subsystem: ui
tags: [rust, egui, markdown, syntax-highlighting, layout-cache]

requires:
  - phase: 03-session-transcript
    provides: "plan 03-01's chat_stream::ItemKey and the transcript painter's prose arms"
  - phase: 02-routing-layout-class-and-frame-test-harness
    provides: "the frame harness (Capture/Harness), theme tokens and type scale, smutje_editor::highlight_line"

provides:
  - "ui::markdown::parse: a total line scanner for the documented subset, defaulting to Pre"
  - "ui::markdown::show_text / show_cached: one Label/LayoutJob per block, painted from a bounded job cache"
  - "ui::markdown::fence_job: syntax-coloured fenced code using the info string's language"
  - "theme::syntax_color: the crate's single HighlightKind -> Color32 table"
affects: [plan-04-in-transcript-proof, phase-05-compact-focus-mode]

actuals:
  tokens: 14282
  tasks: 3
  commits: 4

tech-stack:
  added: []
  patterns:
    - "Total parser whose default arm is the fallback: an unsupported block becomes Pre, never disappears"
    - "One painter, one Label/LayoutJob per block; inline spans never create widgets"
    - "Cache the shaped LayoutJob, re-derive the borrowing parse each frame"
    - "One palette table for syntax colours, in theme, read by both the editor and markdown"

key-files:
  created:
    - bins/client/src/ui/markdown.rs
  modified:
    - bins/client/src/theme.rs
    - bins/client/src/ui/mod.rs
    - bins/client/src/ui_editor.rs
    - bins/client/src/ui_session.rs

key-decisions:
  - "Markdown is hand-rolled (D-42): no crate, no Cargo.toml change, parse is total with Pre as the default arm"
  - "The HighlightKind -> Color32 table moved to theme::syntax_color; ui_editor's private copy is deleted, not shadowed"
  - "Inline nesting is one level: Strong, Emphasis and Link text are scanned with rich=false, so the parser never recurses past one inline level"
  - "Only the layout jobs are cached, keyed by (ItemKey, text length, rounded width, dark); the parse is re-derived because Block borrows the state"
  - "The cache is bounded at 512 entries and its hits/misses are #[cfg(test)] so a non-test build carries no dead counter"
  - "Tool-role output stays preformatted and keeps truncate_text; only user and assistant prose go through markdown"
  - "A fence is capped at 2 000 lines and 4 000 characters per line before layout"

requirements-completed: [SESSION-03]

coverage:
  - id: D1
    description: "One HighlightKind -> Color32 table lives in theme, and ui_editor paints from it"
    requirement: "SESSION-03"
    verification:
      - kind: unit
        ref: "bins/client/src/theme.rs#syntax_color_separates_two_kinds_in_both_themes"
        status: pass
      - kind: other
        ref: "grep: fn highlight_color in ui_editor.rs is 0 and theme::syntax_color is 1"
        status: pass
    human_judgment: false
  - id: D2
    description: "parse maps the documented subset to blocks and every unsupported line to Pre, losing no input line"
    requirement: "SESSION-03"
    verification:
      - kind: unit
        ref: "bins/client/src/ui/markdown.rs#no_input_line_is_lost"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/markdown.rs#a_table_image_html_footnote_rule_and_reference_definition_all_become_pre"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/markdown.rs#inline_code_strong_emphasis_and_links_parse_into_spans"
        status: pass
    human_judgment: false
  - id: D3
    description: "A fenced block paints at least two distinct syntax colours from the theme palette"
    requirement: "SESSION-03"
    verification:
      - kind: unit
        ref: "bins/client/src/ui/markdown.rs#a_fence_paints_at_least_two_colours"
        status: pass
    human_judgment: false
  - id: D4
    description: "A rendered paragraph paints bold without asterisks; an unsupported table row keeps its pipes"
    requirement: "SESSION-03"
    verification:
      - kind: automated_ui
        ref: "bins/client/src/ui/markdown.rs#a_rendered_paragraph_drops_its_markup"
        status: pass
      - kind: automated_ui
        ref: "bins/client/src/ui/markdown.rs#an_unsupported_block_keeps_its_pipes"
        status: pass
    human_judgment: false
  - id: D5
    description: "The job cache is keyed by item, length, width and theme, is consulted, and is bounded"
    requirement: "SESSION-03"
    verification:
      - kind: unit
        ref: "bins/client/src/ui/markdown.rs#the_cache_misses_after_the_text_grows_the_width_changes_or_the_theme_flips"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/markdown.rs#the_cache_is_bounded"
        status: pass
      - kind: automated_ui
        ref: "bins/client/src/ui/markdown.rs#show_text_reads_the_cache_on_the_second_call"
        status: pass
      - kind: automated_ui
        ref: "bins/client/src/ui/markdown.rs#a_grown_text_misses_the_cache"
        status: pass
      - kind: automated_ui
        ref: "bins/client/src/ui/markdown.rs#a_theme_change_misses_the_cache"
        status: pass
    human_judgment: false
  - id: D6
    description: "The transcript's user and assistant prose paints through markdown::show_text"
    requirement: "SESSION-03"
    verification:
      - kind: other
        ref: "grep: bins/client/src/ui_session.rs calls markdown::show_text in both prose arms"
        status: pass
    human_judgment: true
    rationale: "The in-transcript proof is plan 04's the_agent_prose_in_mid_stream_is_rendered_not_echoed; this plan's frame tests call show_text directly, so they prove the renderer, and the call site is proven only by inspection until plan 03's fixture carries markdown."
  - id: D7
    description: "Markdown legibility and blockquote/code ground tints read correctly in both themes"
    requirement: "SESSION-03"
    verification: []
    human_judgment: true
    rationale: "Tokens are contrast-gated, but a blockquote's tint and a code fence's ground need an eye; 03-VALIDATION.md lists this as a manual pass at 1440x900 and 390x844."

duration: 12 min
completed: 2026-11-17
status: complete
plan_head_before: cf5d18c5c618b9a78c9e87f4dccf76bf7365af83
plan_head_after: 18122f55798df74af853089fb1b5bfb00d6fea45
---

# Phase 3 Plan 02: Markdown for the transcript Summary

**A hand-rolled markdown parser whose default arm is preformatted, a single Label/LayoutJob painter with syntax-coloured fences, and a bounded per-item job cache wired into the transcript's prose**

## Performance

- **Duration:** 12 min
- **Started:** 2026-11-17T22:20:00Z (approx.)
- **Completed:** 2026-11-17T22:32:00Z (approx.)
- **Tasks:** 3
- **Files modified:** 5 (1 new module, 4 edited)

## Accomplishments

- `bins/client/src/ui/markdown.rs` parses the documented subset — paragraphs, lists, inline code, fences, links, blockquotes and ATX headings — and makes every other line a `Pre` block, so an unsupported construct degrades to preformatted instead of disappearing.
- The inline scanner only slices at character boundaries, so CJK text and odd inputs cannot split a codepoint; the no-loss property over ten hostile inputs is green.
- `fence_job` maps an info string to `smutje_editor::Language`, carries block-comment state across lines and paints from `theme::syntax_color`; a Rust line with a comment is asserted to produce at least two distinct colours from the `LayoutJob` sections.
- One `Label`/`LayoutJob` per block, cached by `(ItemKey, text.len(), rounded width, dark)`; frame tests prove the cache is read (one miss, at least one hit) and that a grown text or a theme flip misses.
- `ui_editor`'s private `highlight_color` is deleted and its call site repointed at `theme::syntax_color`, so the crate has one code-colour table.
- The transcript's user and assistant prose now paints through `markdown::show_text`; tool output stays preformatted and keeps its truncation cap.

## Task Commits

Each task was committed atomically:

1. **Task 1: One colour table — `theme::syntax_color`, and `ui_editor` reads it** — `f24ffc6` (feat)
2. **Task 2: `markdown::parse`** — `4cbf183` (test, RED) then `4fb5b31` (feat, GREEN)
3. **Task 3: `markdown::show_text` with fence colour, the job cache, and the prose wiring** — `18122f5` (feat)

**Plan metadata:** committed separately (this SUMMARY); `gsd_run` is not installed in this checkout, so it is a plain `git commit` of the SUMMARY only. STATE.md/ROADMAP.md are the orchestrator's writes.

_Note: Task 2 carried `tdd="true"`, so it has the test-first and implementation commits separately._

## Files Created/Modified

- `bins/client/src/ui/markdown.rs` (new) — `ListMarker`, `Span`, `Block`, `parse`, `parse_inline`/`scan_inline`, `fence_job`, `Key`, `Cache`, `show_text`, `show_cached`, `cache_stats`, and 19 tests
- `bins/client/src/theme.rs` — adds `syntax_color` and its two-kind test
- `bins/client/src/ui/mod.rs` — declares `pub mod markdown;` in the alphabetical list
- `bins/client/src/ui_editor.rs` — deletes `highlight_color`, repoints `append_highlighted`, drops the now-unused `HighlightKind`/`Syntax` imports
- `bins/client/src/ui_session.rs` — `paint_item` captures `item.key()` and sends both prose arms through `markdown::show_text`; documents why tool output stays preformatted

## Decisions Made

- The parse is re-derived every frame and only the shaped jobs are cached: `Block<'a>` borrows the session text, so caching the parse would require a second owned block model.
- Strong and link text are scanned with `rich = false`, the same one-level rule the plan states for emphasis; that keeps the parser recursive only through span vectors, never through the text scanner (T-03-06).
- The cache's hit/miss counters and `cache_stats` are `#[cfg(test)]`, matching the plan's note that a `[[bin]]` crate with a private `ui` module would otherwise carry a written-but-never-read field.
- `Cache` derives `Clone` because egui's temp store requires `Clone`; the entries are `HashMap`-backed and cleared at 512.
- Indentation in a list item is painted with `space::P16` per depth level, and the marker uses `Role::Meta` at `text_muted`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `markdown.rs` had no non-test caller during Task 2, so `--all-targets -- -D warnings` failed on `dead_code`**
- **Found during:** Task 2 (`mbx clippy -p smutje-client --all-targets -- -D warnings`)
- **Issue:** The parser and its model are `pub` inside a private `ui` module of a `[[bin]]` crate; until Task 3 wires `show_text` into `ui_session`, the non-test target has no reader, so clippy denied the build.
- **Fix:** Added a module-level `#![allow(dead_code, reason = "wired into the transcript by this plan's painter task")]` in the GREEN commit, then removed it in Task 3 together with the wiring. The final tree carries no allowance.
- **Files modified:** `bins/client/src/ui/markdown.rs`
- **Verification:** `mbx clippy -p smutje-client --all-targets -- -D warnings` passes on the final tree.
- **Committed in:** `4fb5b31` (added) and `18122f5` (removed)

**2. [Rule 3 - Blocking] The plan's no-loss property cannot hold literally for inputs containing inline markup**
- **Found during:** Task 2 (writing `no_input_line_is_lost`)
- **Issue:** `**bold**` parses to `Strong([Text("bold")])`, so the flattened text does not contain the source line `**bold**`; the same is true of the escape case `\*not emphasis\*`. The property as written ("every non-empty input line appears") is unsatisfiable for any inline transformation.
- **Fix:** `flatten` re-serialises markup around spans (so `**bold**` and `中文 **粗体** 行` round-trip), and the needle drops backslashes only — the one character the scanner removes by design. Every other character must survive, and the failure message prints input and output.
- **Files modified:** `bins/client/src/ui/markdown.rs`
- **Verification:** the property fails against the RED stub (`a\r\nb\r\n` lost) and passes against the implementation; the fallback and fence cases keep their source bytes.
- **Committed in:** `4cbf183` (test) / `4fb5b31` (implementation)

---

**Total deviations:** 2 auto-fixed (2 blocking)
**Impact on plan:** Both were required to pass the plan's own gates; neither changes the design, adds a dependency, or leaves an allowance in the final tree.

## Issues Encountered

- `gsd_run`/`gsd-tools` are not installed in this checkout, so the metadata commit is a plain `git commit`. This matches plan 03-01's note.
- The wasm32 build emits the pre-existing `api.rs::patch_json` dead-code warning; it is unrelated to this plan, already logged in `.planning/phases/03-session-transcript/deferred-items.md`, and the build succeeds.
- The in-transcript rendering assertion is deliberately deferred to plan 04: only plan 03 adds markdown-bearing text to the `mid_stream` fixture. This plan's frame tests exercise `show_text` directly.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Plan 03 can extend the `mid_stream` fixture with a markdown-bearing text part; plan 04's `the_agent_prose_in_mid_stream_is_rendered_not_echoed` then proves the call site.
- The cache is per-item and bounded, so Phase 5's focus mode can call `show_text` unchanged.
- `theme::syntax_color` is the one code-colour table for later editor and markdown work.

## Self-Check: PASSED

- `bins/client/src/ui/markdown.rs`, `bins/client/src/ui/mod.rs`, `bins/client/src/theme.rs`, `bins/client/src/ui_editor.rs` and `bins/client/src/ui_session.rs` exist with the claimed changes.
- Commits `f24ffc6`, `4cbf183`, `4fb5b31`, `18122f5` are ancestors of HEAD (4 commits measured from `cf5d18c`).
- `mbx test -p smutje-client` → 196 passed, 0 failed, 1 ignored; `mbx clippy --workspace --all-targets -- -D warnings` → clean; `mbx build -p smutje-client --target wasm32-unknown-unknown` → succeeds (one pre-existing `api.rs` warning).

---
*Phase: 03-session-transcript*
*Completed: 2026-11-17*
