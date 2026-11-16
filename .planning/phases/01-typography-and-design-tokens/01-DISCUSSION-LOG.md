# Phase 1: Typography and design tokens - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-11-16
**Phase:** 1-Typography and design tokens
**Areas discussed:** Accent scope, Browser glyph gap, Spacing migration, Italic reasoning, Contrast matrix shape, The two orphan colours, Body-size scaling

---

## Accent scope

| Option | Description | Selected |
|--------|-------------|----------|
| Runtime swatches, both themes | `Colors::with_accent` recolours accent/tint/tint-text/on; contrast loop over three swatches × both themes; gallery swatch row | ✓ |
| Fixed per theme | One accent per theme; SETTINGS-06 amended to "theme and body size" | |
| API now, control in Phase 6 | Ship the API, no persisted choice until Phase 6 | |

**User's choice:** Runtime swatches, both themes
**Notes:** The user's stated reason was that half-state is worse than either full choice; SETTINGS-06 stays unamended as a consequence.

| Option | Description | Selected |
|--------|-------------|----------|
| Explicit dark/light pair per swatch | Hand-tuned pair per swatch recorded in §2.1; `with_accent` picks the column | ✓ |
| Derive the light value | Darken the chosen hex programmatically until 4.5:1 | |
| Same hex, 3:1 floor | One hex both themes, weaker floor | |

**User's choice:** Explicit dark/light pair per swatch
**Notes:** Predictability over derivation; the table becomes the documented contract.

| Option | Description | Selected |
|--------|-------------|----------|
| Explicit tint, ruled `accent_on` | 18 explicit tint values; `accent_on` chosen by a contrast rule | ✓ |
| Derive tint from the hex | Blend the accent into the ground at a fixed ratio | |
| All four explicit | 24 values, maximum control | |

**User's choice:** Explicit tint, ruled `accent_on`

---

## Browser glyph gap

| Option | Description | Selected |
|--------|-------------|----------|
| Probe decides, subset armed | Bundle the subset CJK face only if the probe fails; amend FOUND-04 with the measured size | ✓ |
| Ban stands, document the boxes | Keep FOUND-04 literal; record the browser gap | |
| Bundle CJK pre-emptively | Spend the download on the hypothesis | |

**User's choice:** Probe decides, subset armed

| Option | Description | Selected |
|--------|-------------|----------|
| Runtime probe + recorded browser pass | Shared fixture constant, console line, gallery header, acceptance quotes a real browser | ✓ |
| wasm-bindgen-test script | Headless Chrome behind a skip guard | |
| Native test + eyeball | Native unit test only | |

**User's choice:** Runtime probe + recorded browser pass

| Option | Description | Selected |
|--------|-------------|----------|
| Console + on-canvas message | Panic text in a visible `<pre>` over the canvas, replacing the boot splash | ✓ |
| Console only | `console_error_panic_hook` and nothing visible | |
| Console + generic message | Fixed message, no panic text | |

**User's choice:** Console + on-canvas message

---

## Spacing migration

| Option | Description | Selected |
|--------|-------------|----------|
| Add rungs + migrate `ui/` and gallery | Thirteen rungs, ~20 modules and the gallery migrated now; screen files wait | ✓ |
| Add rungs only | No call-site changes | |
| Gallery only | Only the design surface migrates | |

**User's choice:** Add rungs + migrate `ui/` and gallery

| Option | Description | Selected |
|--------|-------------|----------|
| Numeric `P{rung}` only | `P2…P48`; semantic names deleted, call sites migrated | ✓ |
| Semantic names extended | Keep XXS…XL, invent seven semantic names | |
| Numeric + kept aliases | Numeric canonical, semantic aliases kept | |

**User's choice:** Numeric `P{rung}` only

| Option | Description | Selected |
|--------|-------------|----------|
| Close the §2.3 table now | `radius::LARGE`, `radius::SHEET`, `size::PHONE_BUTTON` as constants | ✓ |
| Radius only | Phone button height belongs to the button component | |
| Spacing only | Literal FOUND-06 | |

**User's choice:** Close the §2.3 table now

---

## Italic reasoning

| Option | Description | Selected |
|--------|-------------|----------|
| Bundle the NL Italic face | Fourth family, one italic entry point | ✓ |
| Drop italic, keep colour | Reasoning is `text_faint` inside the collapse affordance | |
| Full italic family | Regular/Bold italic pairs | |

**User's choice:** Bundle the NL Italic face

| Option | Description | Selected |
|--------|-------------|----------|
| Keep `text_faint` | §2.1 assigns dimmed reasoning to `text_faint`; §3's hex recorded as superseded | ✓ |
| Add a reasoning token | New `text_reasoning` with a derived light value | |
| Use `text_muted` | Reasoning a step brighter | |

**User's choice:** Keep `text_faint`

---

## Contrast matrix shape

| Option | Description | Selected |
|--------|-------------|----------|
| Per-token grounds table + completeness assert | Declared grounds per token; every text-capable field must appear | ✓ |
| Extend the flat pair list | Today's shape, extended | |
| Full Cartesian product | Every token × every ground, with an exemptions allowlist | |

**User's choice:** Per-token grounds table + completeness assert

| Option | Description | Selected |
|--------|-------------|----------|
| 4.5:1 everywhere | One floor, no size branching | ✓ |
| WCAG split (4.5 / 3.0) | Large text at 3:1 | |
| 4.5 text + 3.0 non-text now | Pull A11Y-06's non-text check forward | |

**User's choice:** 4.5:1 everywhere

| Option | Description | Selected |
|--------|-------------|----------|
| Include `Syntax` | All eight colours against code grounds and `current_line` | ✓ |
| UI text only | Syntax waits for the editor phase | |
| Syntax, meaning-carrying only | keyword/string/comment/line number | |

**User's choice:** Include `Syntax`

---

## The two orphan colours

| Option | Description | Selected |
|--------|-------------|----------|
| Use `Syntax::keyword` | The card's violet is the design's keyword violet; no new token | ✓ |
| New `task_marker` token | Hand-picked dark and light values | |
| Use `accent` | Loses the violet cue | |

**User's choice:** Use `Syntax::keyword`

| Option | Description | Selected |
|--------|-------------|----------|
| Use `accent_tint` | Selected-state convention shared with ExecutorOption | ✓ |
| New `toggle_active` token | Keeps the warmed tint | |
| `bg_raised` + accent border | Neutral, weaker emphasis | |

**User's choice:** Use `accent_tint`

| Option | Description | Selected |
|--------|-------------|----------|
| Source-scan test with allowlist | Fails on `Color32::from_rgb` outside theme/VT100/on-fill | ✓ |
| Review and manual grep | No test machinery | |
| Module privacy only | Relies on the compiler, which cannot stop a foreign type | |

**User's choice:** Source-scan test with allowlist

---

## Body-size scaling

| Option | Description | Selected |
|--------|-------------|----------|
| Proportional ramp | All nine sizes are ratios of one base | ✓ |
| Body and code only | Chrome labels fixed | |
| S/M/L presets | Three complete integer ramps | |

**User's choice:** Proportional ramp

| Option | Description | Selected |
|--------|-------------|----------|
| Roles from a closed table | Call sites write `theme::text(Weight, Role)` | ✓ |
| Raw numbers, scale TextStyles only | Literal FOUND-03 wording | |
| Raw numbers × scale helper | Every site multiplies | |

**User's choice:** Roles from a closed table

| Option | Description | Selected |
|--------|-------------|----------|
| Base 11–16 px, phone +1 | Ladder-valued preference, phone offset, chrome clamp | ✓ |
| Multiplier 0.9–1.3 | Continuously variable | |
| Base 11–16 px, no phone offset | Phone shares the desktop ramp | |

**User's choice:** Base 11–16 px, phone +1

| Option | Description | Selected |
|--------|-------------|----------|
| Ratios that scale with the ramp | Prose 1.6, editor 1.85, terminal/diff 1.7 | ✓ |
| Fixed px heights | §2.2 px values unchanged while glyphs grow | |
| Framework defaults | No explicit line height | |

**User's choice:** Ratios that scale with the ramp

---

## Agent's Discretion

- Light hexes for the two non-default swatches and their tint partners (must clear 4.5:1).
- Swatch display names and gallery order.
- Module split for the italic family and the name of its entry point.
- `Role` variant names and `Weight` passing convention.
- Line-height mechanics (`TextFormat` helper vs per-role `FontId`).
- Whether `space` keeps its `margin*` helpers unchanged.
- The source-scan test's crate-root lookup and allowlist representation.

## Deferred Ideas

None. Non-text UI contrast is left to A11Y-06; screen-file layout numbers stay with their own phases.
