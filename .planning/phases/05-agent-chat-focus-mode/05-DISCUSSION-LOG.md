# Phase 5: Agent chat focus mode - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-11-20
**Phase:** 05-agent-chat-focus-mode
**Areas discussed:** Entry and header, Density, Sidebar truth, Thinking auto-collapse, Phone layout, Collapsed-row behaviour

---

## Entry and header

| Option | Description | Selected |
|--------|-------------|----------|
| Session-header control + palette row | Both the design's "reachable from the session view" and its own route; breadcrumb back | ✓ |
| Palette row and route only | No new chrome on the session screen; undiscoverable without the palette | |
| Decide while planning | — | |

**User's choice:** session-header control + palette row.
**Notes:** D-25's breadcrumb is the only exit; Esc must not navigate (D-27), so it must not close focus mode. Header Share is omitted because no sharing endpoint exists — a disabled control would be the failure this milestone bans.

---

## Density

| Option | Description | Selected |
|--------|-------------|----------|
| Spacing and column width only | Same rows, tighter gutters, 880 px column | |
| Also collapse tool rows to one line | Tool rows and shell blocks become summaries until clicked | ✓ |
| Decide while planning | — | |

**User's choice:** also collapse tool rows.
**Notes:** Raised the follow-up about what a collapsed row shows and which kinds collapse.

### Follow-up — collapsed row behaviour

| Option | Description | Selected |
|--------|-------------|----------|
| One line that expands in place | Verb + target + outcome; clicking expands the existing full card; open state per row in memory | ✓ |
| One line that opens a popover | Full card as an overlay | |
| One line, not expandable | Details only in the session screen | |

### Follow-up — collapse scope

| Option | Description | Selected |
|--------|-------------|----------|
| Tools and shell output only | Prose, thinking headers, task cards and file diffs keep their shape | ✓ |
| Everything except prose | Task cards and diffs also become one line | |
| Decide while planning | — | |

---

## Sidebar truth

| Option | Description | Selected |
|--------|-------------|----------|
| All five; blind ones say "not reported" | Three real sections, two honest absences, no status dots on the blind ones | ✓ |
| Only the three answerable sections | Thinner sidebar, sections return later | |
| All five, each blind one names why | More honest, spends column width on apology | |

**User's choice:** all five, blind ones say "not reported".
**Notes:** Context needs `ModelInfo.context_window` *and* a `Usage` event; missing either half means `not reported`, never a derived percentage. LSP/MCP and participants have no backend at all, so no dot is painted.

---

## Thinking auto-collapse

| Option | Description | Selected |
|--------|-------------|----------|
| In-memory per block | Keyed by part id; survives scroll and session switch, resets on relaunch | ✓ |
| Persisted per block | Survives reload; grows the blob and replay can orphan keys | |
| Always auto-collapse | Drops CHAT-03's "stays open when the user opened it" | |

**User's choice:** in-memory per block.
**Notes:** A block the user never touched follows the automatic rule every frame — no one-shot latch a re-render can miss.

---

## Phone layout

| Option | Description | Selected |
|--------|-------------|----------|
| Sidebar stacks below; header compresses | The design's "wraps below"; both reachable by scrolling | ✓ |
| Sidebar behind a header toggle | Adds a second navigation vocabulary next to the breadcrumb | |
| Omit the sidebar on phone | Would not satisfy CHAT-05 at phone width | |

**User's choice:** sidebar stacks below.
**Notes:** Header keeps logo, truncated title and `context · cost`; Share is already absent by the earlier decision.

## Agent's Discretion

Density threading mechanism; exact gutter values and collapsed-row copy; the session-header control's form (icon + accessible name vs labelled) as long as it meets the 44 px floor; whether the palette entry reuses the existing `AgentChat` action.

## Deferred Ideas

- Share session — no endpoint; omitted rather than disabled.
- Presence / "In this session" — CHAT-06, needs a channel.
- LSP/MCP status dots — needs a server status endpoint.
- Persisted thinking open-state — rejected in favour of memory; revisit only on user reports.
