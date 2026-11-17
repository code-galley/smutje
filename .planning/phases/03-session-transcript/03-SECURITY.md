---
phase: "03"
slug: "session-transcript"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-11-18"
---

# Phase 3 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| server/agent → transcript | Turn text, reasoning, tool calls and results arrive as protocol parts and are painted | untrusted display text |
| unified patch / tool output → tool card | A tool result can carry arbitrary text, including a patch or a table | untrusted text |
| markdown text → painter | Agent prose is parsed and laid out; a hostile message can be long, deeply fenced or malformed | untrusted structured text |
| `SessionState` → `chat_stream::items` | The derived model decides ordering, pairing and orphan placement | internal state |
| item key → egui id space | Per-item `push_id` and the transcript's session salt keep two views apart | id space |
| fixture → frame test | A fixture that paints nothing makes every later assertion vacuous | test data |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-03-01 | Tampering | `chat_stream::items` / `paint_item` | medium | mitigate | One pure mapping; the painter matches `StreamItem` exhaustively with no wildcard, so a new kind cannot be silently dropped | closed |
| T-03-02 | Spoofing | tool-call/result correlation | high | mitigate | Pairing is by `call_id` in a single index pass. A **reused** id is the residual: the first result attaches and the second is dropped (WR-07, carried and visible in `03-REVIEW-DISPOSITION.md`); the ids the agent emits are unique per call | closed |
| T-03-03 | Tampering | egui id state per item | medium | mitigate | `ui.push_id(item.key())` per item and `("transcript", session_id)` for the area | closed |
| T-03-04 | Repudiation | frame test vacuity | high | mitigate | The harness's must-fail cases plus mutation-checked geometry assertions (reversed item order fails) | closed |
| T-03-05 | Tampering | `parse` / `parse_inline` | medium | mitigate | `parse` is total, slices only at `char_indices`, allocates no span strings, and never recurses past one inline level | closed |
| T-03-06 | Denial of service | `fence_job` / `show_cached` | high | mitigate | Line and char caps applied **before** layout on both the fence path and `Block::Pre` (the table-row path) — the second was a review finding, now closed | closed |
| T-03-07 | Tampering | markdown job cache | high | mitigate | Key covers item, length, content hash, width, type scale and theme; 512-entry bound. Both missing dimensions (`text_hash`, `scale`) were review findings, now closed with a pinning test | closed |
| T-03-08 | Repudiation | rendered-vs-raw assertion | high | mitigate | `the_agent_prose_in_mid_stream_is_rendered_not_echoed` asserts `Plan:` painted and `**` absent from a Session frame | closed |
| T-03-09 | Repudiation | fixture vacuity | medium | mitigate | Fixtures are named and seeded through `seed_projects`; each new fixture has a guard test that fails if it carries no distinguishing string | closed |
| T-03-10 | Tampering | compaction placement | high | mitigate | The anchor is stamped by the next `MessageCreated` and ordered by index; covered live, on replay, and with nothing after | closed |
| T-03-11 | Spoofing | orphan fixture | high | mitigate | A result with no call becomes `OrphanResult` at its arrival index; an index assertion (not mere presence) proves placement | closed |
| T-03-12 | Tampering | compaction presentation | high | mitigate | The marker paints between its neighbours; geometry asserted, not just existence | closed |
| T-03-13 | Spoofing | orphan presentation | high | mitigate | The orphan card paints where it arrived, above the following items | closed |
| T-03-14 | Tampering | compaction summary / orphan output | medium | mitigate | Both render only fields the model derived; no field is invented for display | closed |
| T-03-15 | Repudiation | geometry assertions | high | mitigate | y-order assertions (user < marker < agent) make a surviving banner or a misplaced orphan a failure | closed |
| T-03-16 | Spoofing | header facts | high | mitigate | `turn N · jj <change>` comes from counted `SyncCheckpoint` events only | closed |
| T-03-17 | Repudiation | activity claim | high | mitigate | The honest streaming predicate plus an absence test: no activity word when idle, nothing printed without a checkpoint | closed |
| T-03-18 | Repudiation | fixture vacuity | medium | mitigate | The checkpointed fixture is separate from the idle one, so the header tests cannot both pass on the same frame | closed |
| T-03-19 | Repudiation | `TodoItem::from_status` | medium | mitigate | A tested status mapping; an empty panel is an honest absence, not a placeholder | closed |
| T-03-20 | Repudiation | tab reachability | high | mitigate | `ContextTab::Todo` added to all three exhaustive matches **and** the non-exhaustive strip array | closed |
| T-03-21 | Tampering | todo text | low | mitigate | Todo content is painted as text through the shared primitives; no markup interpretation | closed |
| T-03-22 | Tampering | transcript scroll identity | high | mitigate | Session salt plus per-item `push_id`; two sessions keep different offsets | closed |
| T-03-23 | Denial of service | jump gesture | medium | mitigate | The jump requests `scroll_to_rect(…, Align::BOTTOM)` rather than assigning an offset; the flag is consumed in the frame it is read | closed |
| T-03-24 | Repudiation | wheel-driven tests | high | mitigate | The helper sends pointer move + `TouchPhase::Start` so the delta lands; the sign convention is documented, and the no-yank test compares an offset delta within 1 pt | closed |
| T-03-25 | Spoofing | composer hints | medium | mitigate | The `esc` hint and the `!` advertisement are gone; the test asserts their absence via a split needle | closed |
| T-03-26 | Repudiation | gate integrity | high | mitigate | The phase gate runs fmt, clippy `-D warnings`, the workspace suite and both wasm builds | closed |
| T-03-SC | Tampering | `mbx`/cargo installs | high | mitigate | No dependency added; markdown is hand-rolled rather than `pulldown-cmark` | closed |

*Status: open · closed · open — below high threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

No accepted risks.

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-11-18 | 26 | 26 | 0 | gsd orchestrator (L1 artifact audit, asvs_level 1) |

**Findings raised by the phase's own code review and closed before verification** (not in the plan-time register; recorded so the register is not read as "nothing was found"):

- **CR-01** — the markdown cache key omitted the type scale, so moving the body-size slider kept every cached message painting at the old size. Fixed: `scale` joined the key.
- **CR-02** — the key identified text by length only, so a message *replaced* at equal byte length served the old job indefinitely. Fixed: `text_hash` (FNV-1a) joined the key, with one pinning test for both dimensions.
- **WR (T-03-06)** — the fence caps ran only on `fence_job`; `Block::Pre`, where every table row lands, laid out unbounded lines. Fixed in the same change.

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-11-18
