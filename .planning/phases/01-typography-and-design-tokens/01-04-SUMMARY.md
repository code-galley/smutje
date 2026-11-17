---
phase: 01-typography-and-design-tokens
plan: 04
subsystem: ui
tags: [egui, theme, contrast, wcag, accessibility, tdd]

# Dependency graph
requires:
  - phase: 01-typography-and-design-tokens
    plan: 03
    provides: AccentSwatch::ALL, Colors::with_accent, the corrected Syntax::line_number hexes, syntax_for, the existing luminance/contrast helpers
provides:
  - "every_text_token_clears_4_5_on_its_declared_grounds — 34 declared rows x (2 themes x 3 swatches)"
  - "every_text_token_and_ground_appears_in_the_contrast_table — two-way completeness, decor read, ROW_COUNT pin"
  - "every_syntax_colour_clears_4_5_on_the_code_grounds — 21 rows x 2 palettes, gutter hexes pinned literally"
  - "classify_colors / classify_syntax: exhaustive destructures with no `..`; a new token is a compile error until classified, a clippy error until arrayed, a red test until measured"
  - "ContrastRow = (&str, &str, Color32, Color32): (token label, ground label, fg, bg)"
  - "ROW_COUNT = 34 and SYNTAX_ROW_COUNT = 21"
affects: [01-08 (documents the contract), 03…09 (every screen's tokens are already on the table; a new fill/ink is a build error until declared), 09 (A11Y-06's non-text sweep reads the completeness list)]

# Actuals (#2632) — same scale as the plan's estimate: chars/4 over the realized diff.
actuals:
  tokens: 5191
  tasks: 2
  commits: 3

tech-stack:
  added: []
  patterns:
    - "the contrast floor is a declared table plus a two-way completeness assertion, not a list somebody remembered to extend"
    - "field classification is compile-time: exhaustive `let Colors { … } = dark();` destructures (no `..`) + clippy `-D warnings` unused_variables + the row-label assertions"
    - "rows carry a ground *label* because two grounds can be the same colour (dark `user_bubble` == `info_bg` == #1D2A45)"
    - "counts are pinned at runtime (ROW_COUNT / SYNTAX_ROW_COUNT with a full pair dump), while arity additions are pinned at compile time by the destructure"

key-files:
  created: []
  modified:
    - bins/client/src/theme.rs

key-decisions:
  - "The D-15 guarantee chain is destructure + clippy + completeness, not a count: a new Colors/Syntax field fails compilation at the exhaustive destructure (verified: adding `scratch_probe` produced E0027 naming the field), an unclassified binding fails `unused_variables` under `-D warnings`, and a classified-but-unmeasured field fails the row-label assertions"
  - "The table is rebuilt per palette inside the (theme x swatch) loops so the measured values are the ones `with_accent` ships, not a copy of one lucky palette"
  - "ROW_COUNT is asserted at runtime with a full (token, ground) dump: a single dropped row is red and the surviving 33 pairs are printed (the gap is visible against the declaration); deleting every row of a ground names the ground exactly ('bg_muted is classified as a ground but no row is drawn on it')"
  - "No syntax value beyond the 01-03 gutter correction needed fixing: all 21 rows x 2 palettes clear 4.5:1 as shipped (tightest: light comment on bg_raised at 4.65, light function/number on bg_raised at 4.85)"
  - "the_gutter_is_the_dimmest_syntax_colour stays — it adds the dimmer-than-comment hierarchy assertion the new matrix does not carry"

patterns-established:
  - "one contrast contract, not two: the retired 15-pair test is gone, not shadowed (`rg text_tokens_meet_contrast_floor` returns nothing)"
  - "mutation probes are part of verification: delete a row, delete a ground's rows, add a row for an undeclared token, add a 29th field — each was run against the green tree and reverted"

requirements-completed: [FOUND-07]

# Coverage metadata (#1602)
coverage:
  - id: D1
    description: "Every text token clears 4.5:1 on every ground it is drawn on, across 34 declared rows x 2 themes x 3 accent swatches (6 palettes)"
    requirement: FOUND-07
    verification:
      - kind: unit
        ref: "bins/client/src/theme.rs#every_text_token_clears_4_5_on_its_declared_grounds"
        status: pass
    human_judgment: false
  - id: D2
    description: "Drift in either direction is a failure: every classified ink/ground has a row, no row escapes the classification, decor is never measured as text, ROW_COUNT = 34 is pinned"
    requirement: FOUND-07
    verification:
      - kind: unit
        ref: "bins/client/src/theme.rs#every_text_token_and_ground_appears_in_the_contrast_table"
        status: pass
      - kind: manual_procedural
        ref: "mutation probes: delete (text_faint, bg_raised) row -> red (row-count assertion dumps the 33 present pairs); delete all bg_muted rows -> red naming bg_muted; add undeclared-token row -> red naming the token; add 29th Colors field -> E0027 compile error naming the field (all reverted)"
        status: pass
    human_judgment: false
  - id: D3
    description: "All eight syntax colours are measured against the three code grounds (bg_terminal, bg_raised, current_line) in both palettes; current_line is declared as a ground; the corrected gutter hexes are pinned literally"
    requirement: FOUND-07
    verification:
      - kind: unit
        ref: "bins/client/src/theme.rs#every_syntax_colour_clears_4_5_on_the_code_grounds"
        status: pass
    human_judgment: false

metrics:
  duration: 8min
  completed: 2026-11-17
status: complete
plan_head_before: 3af06485181868f80e05e892d6e57aaebc03cc04
plan_head_after: 6026709f62bf22e5e8c8c1421cd70eaaf3285a4b
---

# Phase 1 Plan 4: The contrast floor is now a contract over the whole palette

**Every text token and syntax colour clears 4.5:1 on every ground it is actually drawn on — 34 declared `Colors` rows across 2 themes × 3 accent swatches, 21 syntax rows across both palettes — and the exhaustive destructures make adding a token without measuring it a compile error first, a clippy error second, and a red test third.**

## Performance

- **Duration:** 8 min
- **Started:** 2026-11-17T08:48:12Z
- **Completed:** 2026-11-17T08:56:04Z
- **Tasks:** 2 (3 commits: RED test → two GREEN feats)
- **Files modified:** 1 (`bins/client/src/theme.rs`, +372/−36 net across the three commits)

## What the contract now proves

- **Coverage the old test never had.** The retired `text_tokens_meet_contrast_floor` checked 15 hand-listed pairs against two palettes. The shipped palette had three real pairs it never measured: text on `user_bubble` (the user message frame, `ui_session.rs:574`), text on `bg_muted` (the provider-credentials block, `ui_settings.rs:601`), and text + `danger_fg` on `accent_tint` (`primitives::accent_card` at `ui/primitives.rs:239`, the Deny button at `permission_prompt.rs:127`, the selected palette row at `ui_main.rs:1167`). All three are declared rows now, and every one passes as shipped (measured 6.53–14.34 depending on the pair and theme).
- **The classification is field-driven at compile time.** `classify_colors` destructures `let Colors { … } = dark();` with all 28 fields and no `..`, building `text_tokens` (13), `grounds` (12) and `decor` (4) from the bindings; `classify_syntax` does the same for `Syntax`'s 8 fields (7 inks, `current_line` as a ground). Verified by probe: adding a 29th `Colors` field produced `error[E0027]: pattern does not mention field 'scratch_probe'` at the destructure.
- **Completeness is asserted in both directions.** Every classified ink has a row, every classified ground is somebody's row, no row measures decor as text (that read is what keeps `decor` classified rather than `unused_variables`-dead), no row names a colour outside the classification, and `ROW_COUNT = 34` / `SYNTAX_ROW_COUNT = 21` pin the table sizes at runtime with a full pair dump in the failure message.
- **The syntax matrix carries all eight colours** on `bg_terminal`, `bg_raised` and `current_line`, in both palettes, with no swatch parameter (D-04 — the comment above `syntax_rows` records that neither syntax nor presence follows the accent). `dark_syntax().line_number` (`#8591AC`) and `light_syntax().line_number` (`#5A6275`) are asserted literally, so restoring the design's original gutter hex fails in CI, not in a browser.

## Task Commits

1. **Task 1 (RED):** `52eb126` — `test(01-04): add failing contrast-contract tests for declared grounds`
2. **Task 1 (GREEN):** `47ab99a` — `feat(01-04): measure every text token on its declared grounds`
3. **Task 2:** `6026709` — `feat(01-04): extend the contrast contract to the syntax matrix`

**Plan metadata:** the docs commit adding this SUMMARY.

_No REFACTOR commit: the GREEN state already carried the final shape (the RED diff was test-only; the implementation landed once, correctly)._

## TDD Gate Compliance (Task 1)

- **RED — `52eb126`:** the two contract tests were committed before `contrast_rows`, `classify_colors` or `ROW_COUNT` existed. Evidence: `mbx test -p smutje-client every_text_token` exited 101 with five `error[E0425]` diagnostics — `cannot find function contrast_rows` (×2), `cannot find function classify_colors`, `cannot find value ROW_COUNT` (×2) — and `error: could not compile smutje-client (bin "smutje-client" test)`. The named target tests exist and fail solely because the machinery is absent.
  **Semantic assessment:** in a statically typed language the RED state of a not-yet-written helper is a compile failure, and `cargo test`'s output is not one of `gsd_run check tdd-red-evidence`'s supported report formats (TAP / JUnit / swift-testing / unittest / go — and `gsd_run` is not installed in this environment), so no `RED_EVIDENCE_OK` verdict was obtainable and none is claimed. The RED is honest and inspectable: the `52eb126` diff is test code only, and the same tests pass unchanged after `47ab99a`.
- **GREEN — `47ab99a`:** the machinery lands (`ContrastRow`, `ROW_COUNT`, `ColorClasses`, `classify_colors`, `contrast_rows`), the old 15-pair test is retired in the same commit (two contrast tests drift), both new tests pass, and the full client suite is 102/102 with `theme::` at 24/24.
- **REFACTOR:** none needed.

## Verification (all commands green)

- `mbx test -p smutje-client every_text_token` — 2/2.
- `mbx test -p smutje-client every_syntax_colour_clears_4_5_on_the_code_grounds` — 1/1.
- `mbx test -p smutje-client theme::` — 26/26 including the 01-03 swatch tests, the gutter hierarchy test, and the legacy-name test (all untouched and green).
- `mbx test --workspace` — every suite `ok`, zero `FAILED`.
- `mbx fmt --all`, `mbx clippy --workspace --all-targets -- -D warnings` — clean.
- `mbx build -p smutje-client --target wasm32-unknown-unknown` and `mbx build -p smutje-protocol --target wasm32-unknown-unknown` — both build; the only warning is the pre-existing wasm-only dead-code note for `api.rs`'s `patch_json` (out of scope, unchanged).
- Acceptance greps: `rg text_tokens_meet_contrast_floor bins/client/src` → nothing; `rg "^    fn (luminance|contrast)"` → exactly one of each (`contrast_rows` is the table builder, not a second arithmetic helper — T-01-SC holds, no colour crate was added and none was needed).

## Mutation probes run against the green tree (each observed red, then reverted)

| Probe | Result |
|---|---|
| Delete the (`text_faint`, `bg_raised`) row | `every_text_token_and_ground_appears_in_the_contrast_table` FAILED: row-count assertion, 33 != 34, with the full (token, ground) dump printed — the gap stands out against the declaration |
| Delete every `bg_muted` row | FAILED: `bg_muted is classified as a ground but no row is drawn on it` |
| Add a row for an undeclared token (`brambly`) | FAILED: `row names the token brambly, which is not a classified text token` |
| Add a 29th `Colors` field (`scratch_probe`) | `mbx test` fails to compile: `error[E0027]: pattern does not mention field 'scratch_probe'`, pointing at the test destructure with a suggested fix |

## Decisions Made

- **Which mechanism carries D-15's "fails until declared" (the plan ordered this stated):** the *destructure + clippy* chain, not a count. A new field fails compilation at the exhaustive `let Colors { … }` / `let Syntax { … }` destructures (no `..`); adding the binding without classifying it fails `unused_variables` under the plan's own `clippy -D warnings` gate; classifying it without measuring it fails the row-label assertions. The count constants only pin the table against row removal. A later reader must not "simplify" the destructures back to `..`.
- **Four-tuple rows with a named ground,** as the plan directs, because matching on colour values is ambiguous: dark `user_bubble` and `info_bg` are both `#1D2A45`.
- **`accent` appears in both `text_tokens` and `grounds`** (it is drawn as text and used as a filled-button ground): the three arrays are a classification, not a partition.
- **No palette change was needed beyond what 01-03 already shipped.** The plan's contingency ("if any other syntax colour measures below 4.5, fix the value") did not trigger: all 21 syntax rows × 2 palettes pass with shipped values; the tightest are light `comment` on `bg_raised` (4.65) and light `function`/`number` on `bg_raised` (4.85).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical] Single-row deletion surfaces through the pair dump, not a renamed assertion**
- **Found during:** Task 1 acceptance (the mutation probes).
- **Issue:** The acceptance criterion asks that deleting one row (`text_faint`, `bg_raised`) turn the test red "with a message naming that token and ground". A runtime `rows.len() == ROW_COUNT` failure names only the counts; a fixed-size array would fail at compile time naming only the arity. Neither literally names the deleted pair, and the plan's Flagged Assumptions simultaneously require the table to be a red *test* (not a compile error) when rows disappear ("the row-count constant makes 'all rows removed' fail rather than pass").
- **Fix:** the row-count assertion carries the full `(token, ground)` pair dump, so the red output enumerates the surviving 33 pairs and the missing one is identifiable by direct inspection against the declaration 16 lines above. Deleting *every* row of a ground (the other probe) names the ground exactly, and adding an undeclared token names the token exactly — both quoted in the probe table. The criterion's substance (a dropped row cannot drift past the test; the failure tells you what changed) is met without introducing a second, parallel hand-kept list — which is precisely the failure mode D-15 exists to eliminate.
- **Files modified:** none beyond `bins/client/src/theme.rs` (the probe itself was run and reverted; the count assertion's message is part of the GREEN commit).
- **Verification:** the probe table above is the verbatim observed output.
- **Committed in:** `47ab99a`.

---

**Total deviations:** 1 auto-fixed (1 missing-critical/design-fidelity).
**Impact on plan:** No scope creep, no palette change, no new helper. The four probes demonstrate the contract bites in every direction the plan names.

## Issues Encountered

- **The plan's call-site line numbers are one line stale** (`ui_session.rs:573` → the `user_bubble` fill is at `:574`, etc.) — wave 2/3 edits shifted them; the fill/draw claims themselves all verified. No action needed.
- **`gsd_run` is not installed in this environment.** All `gsd_run`-backed verbs (config reads, `windows` ledger, SDK commit envelope) were skipped or degraded to plain git; there were no stubs, skipped tests or unrun verifies to record in a windows ledger, and the final metadata commit uses plain `git commit`.

## Authentication Gates

None.

## Known Stubs

None. The plan adds test machinery and assertions only; no placeholder text, no unwired data source, no `todo!()`/`FIXME` introduced (`rg -n "TODO|FIXME|placeholder|coming soon"` over the diff returns nothing).

## Threat Flags

No new surface. The plan's trust boundary (palette constants → test contract) is the thing being strengthened; no network endpoints, auth paths, file access or schema changes were introduced. T-01-06 (repudiation of the table) is mitigated exactly as registered: two-way completeness plus the row-count constants. T-01-SC holds — no package was installed or added (`Cargo.toml`/`Cargo.lock` untouched; the arithmetic stays in `theme.rs`).

## User Setup Required

None — no external service configuration required.

## Next Phase Readiness

- Phase 2 and Phase 6 token additions hit the contract automatically: a new `Colors`/`Syntax` field is a compile error until destructured-and-classified, and a red test until measured on a declared ground.
- Plan 01-06 (spacing scan) can reuse the same shape; plan 01-08 documents the contrast contract by quoting this SUMMARY's probe table.
- A11Y-06 (Phase 9) owns the decor axis — borders, focus rings, emphasis strokes and the 3 px `user_bar` — which this contract deliberately classifies and never measures as text (D-16).
- `FOUND-07` is declared by plans 01-03, 01-04 and 01-08; per the shared-ID gate it stays Pending in REQUIREMENTS.md until the last declaring plan (01-08) summarizes.

---
*Phase: 01-typography-and-design-tokens*
*Completed: 2026-11-17*

## Self-Check: PASSED

- `.planning/phases/01-typography-and-design-tokens/01-04-SUMMARY.md` and `bins/client/src/theme.rs` exist; the three test fns and both count constants exist at the quoted names.
- Commits `52eb126`, `47ab99a` and `6026709` are ancestors of HEAD, in RED → GREEN order.
- Stub scan over the plan diff (`TODO|FIXME|placeholder|coming soon|todo!`): zero hits.
- `mbx test --workspace`: every suite ok; `theme::` 26/26 after both tasks.
