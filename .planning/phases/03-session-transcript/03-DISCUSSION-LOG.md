# Phase 3: Session transcript - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-11-17
**Phase:** 03-Session transcript
**Areas discussed:** The derived stream model

---

## The derived stream model

### Where does the derived stream model live?

| Option | Description | Selected |
|--------|-------------|----------|
| Crate-root `chat_stream.rs`, pure | `pub enum StreamItem` + `pub fn items(&SessionState)`, free of egui types; Phase 5's reuse becomes structural | ✓ |
| Inside `ui/` | Beside the painter; the model starts importing `Colors`/`Role` | |
| A method on `SessionState` | Fewest moving parts; the reducer learns how screens group things | |

**User's choice:** Crate-root `chat_stream.rs`, pure
**Notes:** The roadmap already names `chat_stream::items` as the deliverable.

### Is the streaming text the same stream item as the committed text it becomes?

| Option | Description | Selected |
|--------|-------------|----------|
| Same item, keyed by part id | No reflow or re-key at commit; per-item state survives | ✓ |
| A separate streaming variant | Easier to spot while debugging; identity changes mid-turn | |
| One item per message | Fewest items; a tool call between two prose blocks loses its place | |

**User's choice:** Same item, keyed by part id
**Notes:** Depends on the reducer keeping the part id stable across commit — a research question.

### How do tool calls and their results pair up?

| Option | Description | Selected |
|--------|-------------|----------|
| One item per call, orphan as its own item | The compact row is one item before and after the result; the orphan's place falls out of ordering | ✓ |
| Separate call and result items | Closest to the protocol; every consumer re-pairs them | |
| Group adjacent calls | Compactest; a single slow call cannot resolve independently | |

**User's choice:** One item per call, orphan as its own item

### Which of these are stream items, and which are chrome?

| Option | Description | Selected |
|--------|-------------|----------|
| History is items; open state is chrome | Todo list and permission prompt drawn from `SessionState`; the prompt pinned above the composer | ✓ |
| Everything becomes an item | Complete replay; a pending prompt can scroll out of view | |
| Prompts inline, todos chrome | Two rules instead of one | |

**User's choice:** History is items; open state is chrome
**Notes:** The one thing a user must answer cannot be the thing they have to hunt for.

---

## Agent's Discretion

- `StreamItem` variant names; owned vs borrowed payloads; the compaction marker's payload; one `Prose`/`Thinking` variant with a flag or two variants; the module boundary against the screen's paint helpers.

## Deferred Ideas

- Markdown strategy and fallback — SESSION-03, decided in research/planning.
- `turn N · jj <change>` header sources — SESSION-06.
- Scroll pinning and jump-to-latest — SESSION-07.
- Composer, inline permission answering, panels, drafts — Phase 4.
- Compact focus mode — Phase 5.
