---
phase: 01-typography-and-design-tokens
plan: 08
subsystem: ui
tags: [egui, gallery, frame-test, wasm, font-cost, documentation, design-tokens, skeleton]

# Dependency graph
requires:
  - phase: 01-typography-and-design-tokens
    plan: 03
    provides: "the measured three-swatch accent table and the corrected syntax gutters this plan copies into docs/ui-design.md"
  - phase: 01-typography-and-design-tokens
    plan: 01
    provides: "Role/Weight/TypeScale and the four bundled faces whose cost this plan measures"
  - phase: 01-typography-and-design-tokens
    plan: 07
    provides: "the glyph probe, the panic <pre> and the covered-glyph swap these entries record"
provides:
  - "ui/gallery.rs::the_gallery_lays_out_at_every_target_width — 1440x900 and 390x844 in both themes"
  - "the measured wasm cost of the four NL faces, with its baseline beside it (docs/decisions.md)"
  - "docs/ui-design.md §2.1 accent table, §2.2 font/shaping/role table, §2.3 closed set, §2.4 light syntax, §3 corrections"
  - "twelve 2026-11-16 decision entries plus the measured-cost entry"
  - "SKELETON.md refreshed: 109 tests, theme/fonts.rs, the measured release size"
affects: [02 (inherits the skeleton's recorded build/test/deploy path), 03…09 (read the corrected design doc), ship/verify (manual browser evidence still owed)]

# Actuals (#2632) — the same scale as the plan's estimate: chars/4 over the realized diff.
actuals:
  tokens: 7951
  tasks: 3
  commits: 3

tech-stack:
  added: []            # no crate, no asset: this plan is a test, a measurement and documents
  patterns:
    - "name a gallery case at the boundary: catch the panic and re-raise it with width and theme, so one pass over every component reports which case failed"
    - "quote a measured number with its baseline and its source, and keep isolation measurements (per-face compression) labelled as such rather than folded into the build delta"
    - "a decision log entry states the alternative that was rejected and why, not only what shipped"

key-files:
  created: []
  modified:
    - bins/client/src/ui/gallery.rs
    - docs/ui-design.md
    - docs/decisions.md
    - .planning/phases/01-typography-and-design-tokens/SKELETON.md

key-decisions:
  - "The four-case test catches each case's panic and re-raises it as 'gallery did not lay out at light 390x844: <payload>', verified by a temporary fault injection, so a failure names the case instead of the component that happened to panic"
  - "The wasm delta is quoted as the whole phase's client code (887,004 B) with the four faces' 839,464 raw bytes beside it, because the build delta exceeds the fonts by 47,540 B of probe/panic/token code"
  - "The gzip/brotli figures are labelled as isolation measurements of the four faces, not as deltas of the build, so a reader cannot add them to 887,004"
  - "The 2026-11-16 entries are inserted at the end of the 2026-11-16 block rather than after the existing 2026-11-17 entry, so the log stays chronological while the append rule (newest at the bottom) still holds"
  - "SKELETON.md keeps the historical 74 tests and adds the current 109, because the file records the stack this milestone inherited as well as what it changed"

patterns-established:
  - "A documentation-closing plan proves its corrections with grep gates (hexes present, obsolete sentences absent, entry count) rather than with prose assertions"
  - "A measured cost is recorded with the command that produced it, so the next phase can re-measure rather than trust"

requirements-completed: [FOUND-03, FOUND-04, FOUND-05, FOUND-06, FOUND-07, FOUND-12]

coverage:
  - id: D1
    description: "The gallery lays out at the design's two reference widths in both themes — 1440x900 dark/light and 390x844 dark/light — with the two pre-existing cases kept"
    requirement: FOUND-06
    verification:
      - kind: unit
        ref: "bins/client/src/ui/gallery.rs#the_gallery_lays_out_at_every_target_width"
        status: pass
      - kind: unit
        ref: "bins/client/src/ui/gallery.rs#the_gallery_lays_out_in_both_themes + #the_gallery_lays_out_at_phone_width"
        status: pass
    human_judgment: false
  - id: D2
    description: "The four faces' wasm cost is a measured number with its baseline: 16,262,700 B from 15,375,696 B, +887,004 B (+5.77%)"
    requirement: FOUND-04
    verification:
      - kind: integration
        ref: "mbx build -p smutje-client --target wasm32-unknown-unknown --release && stat -c%s target/wasm32-unknown-unknown/release/smutje-client.wasm → 16262700"
        status: pass
      - kind: other
        ref: "rg -n '15,375,696|15375696' docs/decisions.md (non-empty)"
        status: pass
    human_judgment: false
  - id: D3
    description: "docs/ui-design.md describes what shipped: the accent table with its three corrections, the harfrust shaping correction, the shipped fallback chain, the eight-role table, the closed spacing set and the three §3 component corrections"
    requirement: FOUND-07
    verification:
      - kind: other
        ref: "rg -n 'D96A38|A84418|9C4418|8591AC|5A6275' docs/ui-design.md → 5 lines"
        status: pass
      - kind: other
        ref: "rg -n 'cosmic-text or parley' docs/ui-design.md → no lines"
        status: pass
      - kind: other
        ref: "rg -n 'Nerd Font symbols font|system emoji and CJK fonts' docs/ui-design.md → no lines"
        status: pass
    human_judgment: true
    rationale: "The greps prove the named corrections landed and the obsolete sentences are gone; whether the role table, the ratio vocabulary and the §3 prose actually serve a developer building Phase 2 is a reading judgement."
  - id: D4
    description: "docs/decisions.md carries one dated entry per decision the phase made or preserved, including the four ROADMAP-mandated topics"
    requirement: FOUND-03
    verification:
      - kind: other
        ref: "rg -c '^## 2026-11-16' docs/decisions.md → 16 (gate: ≥ 8)"
        status: pass
    human_judgment: true
    rationale: "The count gate proves the entries exist; that each states its reason and its rejected alternative, and that no phase decision is unrecorded, needs a reader."
  - id: D5
    description: "SKELETON.md records the pre-existing stack with the phase's own changes folded in: entry points, mbx commands, wasm target, test harness, deploy path"
    verification:
      - kind: other
        ref: "rg -c '^\\s*#\\[test\\]' bins/client/src -g '*.rs' → 109, matching SKELETON.md's figure"
        status: pass
      - kind: other
        ref: "wc -l .planning/phases/01-typography-and-design-tokens/SKELETON.md → 58 (under a page)"
        status: pass
      - kind: other
        ref: "grep -n 'ServeDir|ServeFile' bins/server/src/app.rs; grep -n 'wasm32-unknown-unknown' .github/workflows/ci.yml, rust-toolchain.toml → every claim re-verified"
        status: pass
    human_judgment: false
  - id: D6
    description: "End-of-phase visual evidence: the gallery screenshotted at 1440x900 and 390x844 in both themes, and the probe line plus the panic <pre> observed in a real browser"
    requirement: FOUND-12
    verification: []
    human_judgment: true
    rationale: "VALIDATION.md lists these as manual-only: no headless Chrome (D-21 rules it out) and trunk is not installed here, so the screenshots and the browser observation are owed to the verifier's end-of-phase human check. The plan's <verification> says so explicitly ('no blocking checkpoint')."

# Metrics
duration: 10min
completed: 2026-11-17
status: complete
plan_head_before: e709a394241b6d7573d0fc2bcece8843b27f5af2
plan_head_after: 4ed7552ca6abbb372d5f124344e251b66fe4d0b1
---

# Phase 1 Plan 8: The proof surface at both widths, a measured font cost, and documents that match the code

**The gallery is now tested at 1440×900 and 390×844 in both themes (a light phone regression can no longer pass), the four JetBrains Mono NL faces are recorded as +887,004 bytes on a 15,375,696-byte wasm baseline, and `docs/ui-design.md`, `docs/decisions.md` and `SKELETON.md` describe the phase that shipped.**

## Performance

- **Duration:** 10 min
- **Started:** 2026-11-17T09:26:26Z
- **Completed:** 2026-11-17T09:36:17Z
- **Tasks:** 3
- **Files modified:** 4

## Accomplishments

- `the_gallery_lays_out_at_every_target_width` runs the four required cases — 1440×900 dark, 1440×900 light, 390×844 dark, 390×844 light — each through the existing two-frame `lay_out`. The old 1280 desktop and dark-phone cases stay, so the new coverage is additive. Each case is wrapped so a panic is re-raised as `gallery did not lay out at light 390×844: <payload>`; the mechanism was proved by temporarily injecting a panic (see Verification).
- The wasm cost of the four faces is measured, not estimated: release `.wasm` **16,262,700 B** against the pre-phase **15,375,696 B** — **+887,004 B (+5.77 %)** — with the research's isolated gzip (410,264) and brotli (342,352) figures quoted beside it and labelled as per-face compressions rather than build deltas.
- `docs/ui-design.md` §2.1 now carries the three-swatch × two-theme × four-field accent table (all 24 values byte-identical to `theme.rs`), with the three corrected cells footnoted; the syntax gutter shows the shipped `#8591AC`; §2.4 gained the light syntax palette.
- §2.2 no longer asks for an external shaping library (epaint 0.37 already shapes with harfrust), no longer offers a Nerd Font or bundled CJK fallback, and carries the eight-role table with each role's size, ratio of 13, line-height ratio and letter spacing, plus the 11–16 base rule and the +1 phone step. §2.3 states the thirteen rungs are the closed `P2`…`P48` set and lists the three added constants; §3 moves TaskCard onto `Syntax::keyword`, ModeToggle onto the selected convention and ThinkingBlock onto italic `text.faint`.
- `docs/decisions.md` gained twelve dated entries (shaping correction; no Nerd Font/NL policy; accent scope with the three corrections; the TypeScale deviation from FOUND-03's literal wording; probe semantics; the uncovered-glyph swap; the panic `<pre>`; the phone-step bridge; the spacing rename and closed table; the scope boundary; and two entries for decisions the phase preserved) plus the measured-cost entry. The four ROADMAP-mandated topics are all present.
- `SKELETON.md` was verified claim by claim against the tree and refreshed where this phase moved it: `theme/fonts.rs` in the module list, `assets/fonts/` named in full, 74 → **109** tests, and the measured release size. It still states that the skeleton pre-exists this milestone.

## Task Commits

Each task was committed atomically:

1. **Task 1: Four gallery cases, including light at phone width** — `66ebfe1` (test)
2. **Task 2: Measure what four faces cost the wasm build** — `86ce333` (docs)
3. **Task 3: Make the documents describe what shipped** — `4ed7552` (docs)

**Plan metadata:** the docs commit that adds this SUMMARY (no STATE/ROADMAP writes — the orchestrator owns those).

## The measured cost, verbatim

```
mbx build -p smutje-client --target wasm32-unknown-unknown --release
stat -c%s target/wasm32-unknown-unknown/release/smutje-client.wasm
→ 16262700
```

| Figure | Bytes |
|---|---|
| before this phase | 15,375,696 |
| after this phase | **16,262,700** |
| delta | **+887,004 (+5.77 %)** |
| four faces, raw | 839,464 |
| four faces, gzip -9 (isolation) | 410,264 |
| four faces, brotli -q11 (isolation) | 342,352 |

The 47,540-byte gap between the build delta and the four faces is this phase's other client code — the type scale, the gallery, the glyph probe and the panic hook.

## Decisions written (docs/decisions.md, 2026-11-16)

1. §2.2's shaping requirement is met by egui (harfrust), not by a new library.
2. No Nerd Font and no CJK face; four NL faces carry every weight, with the full fallback tail repeated per named family.
3. The accent is user-configurable this milestone — three swatches, four fields, persisted, SETTINGS-06 unamended, three palette corrections with measured ratios.
4. The type ramp is a `TypeScale` read once per screen, not `theme::text(weight, size)`.
5. The glyph probe reports **bundled** coverage, and the browser observation decides the visual question.
6. No affordance draws a glyph no bundled face carries (`⟳` → `↻`).
7. A wasm panic paints its own `<pre>` at `z-index: 3`, because `#boot` sits behind the canvas.
8. The phone step rides the applied-theme key until Phase 2 owns `LayoutClass`.
9. Spacing is named by value and the §2.3 table is closed.
10. This phase migrated the shapes, not the screens.
11. Preserved: syntax and presence colours do not follow the accent.
12. Preserved: the terminal's font size stays outside the prose ramp.
13. (Task 2) JetBrains Mono NL faces: what they cost.

## Files Created/Modified

- `bins/client/src/ui/gallery.rs` — the four-case test plus its named-panic helper (50 lines added; no production code changed).
- `docs/ui-design.md` — §2.1 accent table and corrected gutter, §2.2 rewritten (font, shaping, role table), §2.3 closed set and added constants, §2.4 light syntax, §3's three component corrections.
- `docs/decisions.md` — thirteen new dated entries, all with their rejected alternatives and reasons.
- `.planning/phases/01-typography-and-design-tokens/SKELETON.md` — four claim corrections, no new work items.

## Verification

| Command | Result |
|---|---|
| `mbx test -p smutje-client` | **109 passed**, 0 failed |
| `mbx test -p smutje-client ui::gallery` | 3 passed |
| `mbx test -p smutje-client the_gallery_lays_out_at_every_target_width` | 1 passed |
| `mbx fmt --all` | clean |
| `mbx clippy --workspace --all-targets -- -D warnings` | clean |
| `mbx test --workspace` | green (every suite 0 failed) — see Issues for the first run |
| `mbx build -p smutje-client --target wasm32-unknown-unknown` | green; only the pre-existing `api.rs:702` wasm dead-code warning |
| `mbx build -p smutje-client --target wasm32-unknown-unknown --release` | green; 16,262,700 bytes |
| `rg -n "D96A38\|A84418\|9C4418\|8591AC\|5A6275" docs/ui-design.md` | 5 matches |
| `rg -n "cosmic-text or parley" docs/ui-design.md` | no matches |
| `rg -n "Nerd Font symbols font\|system emoji and CJK fonts" docs/ui-design.md` | no matches |
| `rg -c "^## 2026-11-16" docs/decisions.md` | 16 |
| `mbx deny check` | **not run** — `cargo-deny` is not installed here (`mbx deny` → `error: no such command: deny`); no dependency changed in this plan, so nothing new enters the licence graph |

**Panic-naming proof:** a temporary `panic!("scratch fault injection")` inside `lay_out` produced
`gallery did not lay out at dark 1440×900: scratch fault injection` and failed the test; the injection was reverted (file restored from a copy, re-run green).

## Decisions Made

- **Named panic per case, not a bare assertion.** The gallery draws every component in one pass, so an overflow surfaces as whichever widget panicked, with no case name. Catching and re-raising costs six lines and was proved by fault injection rather than assumed.
- **Ordering of the dated entries.** The plan says "append, newest at the bottom" and dates every entry `2026-11-16`; the file already ended with a `2026-11-17` entry from plan 01-04. The new entries were inserted at the end of the `2026-11-16` block (immediately before the `2026-11-17` entry), which keeps the log chronological and still leaves the newest entry last. Appending them after `2026-11-17` would have put an earlier date below a later one.
- **The cost entry is Task 2's, the policy entries are Task 3's**, as the plan assigns; the cost entry therefore sits last in the block, after the policy it pays for.

## Deviations from Plan

None — plan executed exactly as written.

## Issues Encountered

- **`mbx deny check` could not run.** The AGENTS.md gate and the plan's `<verification>` both name it, but `cargo-deny` is absent from this environment. No dependency was added or changed by this plan (`Cargo.toml`/`Cargo.lock` untouched), so the licence graph is unchanged; the check should be run where `cargo-deny` is installed (CI does). Recorded rather than skipped silently.
- **One workspace-suite run failed on an unrelated server test.** The first `mbx test --workspace` reported `an_executor_state_reflects_its_session_load` (`bins/server/tests/executors.rs:659`) as `Offline` instead of `Busy`. That test backs onto a Postgres testcontainer and passes in isolation and in a full re-run (16/16 in `executors.rs`, whole workspace green). It is a load-dependent flake in the server suite, outside this plan's scope — nothing in `bins/server` was touched.
- **No screenshots or browser observation were captured.** `trunk` is not installed here and D-21 rules out a headless browser, so the three manual-only items in `01-VALIDATION.md` remain owed: the gallery at both widths in both themes (screenshots would live in the phase directory as evidence), the probe line quoted from a real browser, and the panic `<pre>` observed by injecting a temporary panic into a wasm build. The recipe for each is in `01-07-SUMMARY.md` and `01-VALIDATION.md`.

## Known Stubs

None. No placeholder text, no `todo!()`, no unwired data source; the plan's only code change is a test.

## Threat Flags

No new surface. T-01-11 (gallery screenshots leaking device name, model and token cost) did not apply — no screenshots were captured, and the committed evidence is text. T-01-SC holds: no package install, and the only build invoked is the pre-existing `mbx` release wasm build.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- Phase 1 is complete at the code and document level: four gallery cases green, the font cost measured and recorded, the design document and decision log describing what shipped, and `SKELETON.md` ready for Phase 2 to read.
- Owed to verification, not to code: the three manual-only browser/gallery checks in `01-VALIDATION.md`; `mbx deny check` on a machine that has `cargo-deny`; and the phase's own `roadmap`/`state`/`REQUIREMENTS.md` writes, which this worktree deliberately left to the orchestrator (FOUND-05, FOUND-06, FOUND-07 and FOUND-12 remain unchecked in `REQUIREMENTS.md`).
- Phase 2 inherits `LayoutClass` as its own decision: the width boolean in the applied-theme key is a bridge, not a classification.

## Self-Check: PASSED

- `bins/client/src/ui/gallery.rs` contains `the_gallery_lays_out_at_every_target_width` and `lay_out_named`; `mbx test -p smutje-client ui::gallery` → 3 passed.
- `docs/ui-design.md` contains `#D96A38`, `#A84418`, `#9C4418`, `#8591AC`, `#5A6275`, the eight-row role table and the accent table; the two obsolete sentences are absent.
- `docs/decisions.md` has 16 entries dated `2026-11-16`, including the measured cost with `15,375,696` and `16,262,700`.
- `.planning/phases/01-typography-and-design-tokens/SKELETON.md` is 58 lines and names the entry points, the `mbx` commands, the wasm target, the harness and the deploy path.
- Commits `66ebfe1`, `86ce333`, `4ed7552` are ancestors of HEAD; `git rev-list --count e709a39..HEAD` → 3.
- `git diff HEAD --stat` showed only the three documents before the Task 3 commit; the tree is clean after it.

---
*Phase: 01-typography-and-design-tokens*
*Completed: 2026-11-17*
