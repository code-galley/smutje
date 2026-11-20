# Phase 5: Agent chat focus mode - Context

**Gathered:** 2026-11-20
**Status:** Ready for planning

<domain>
## Phase Boundary

The same conversation, recomposed: the session's stream in a centred 880 px column
under a 44 px header, at a compact density, with a sidebar that reports only what
the system can answer. This is a recomposition of Phase 3/4 exports — nothing new
is fetched, parsed or rendered from scratch.

**In scope:** the `Screen::AgentChat` route (today a title-only placeholder), a
session-header entry point, compact density, the five-section sidebar, thinking
auto-collapse, and a frame test over populated and sparse sidebar states at
desktop and phone width.

**Out of scope, explicitly:** a second message walk (CHAT-04), presence or any
participant data (CHAT-06 is backlog and has no channel), LSP/MCP status
endpoints, session sharing, and any change to the session screen's own density
(D-30 keeps compact density local to this view).

</domain>

<decisions>
## Implementation Decisions

### Entry, exit and the 44 px header
- **D-44:** Focus mode is entered from a control in the **session header** *and*
  from the existing palette row (`PaletteActionKind::AgentChat`, already wired at
  `ui_main.rs:1680`). Exit is the breadcrumb only (D-25); Esc still never
  navigates (D-27), and Esc must not close focus mode even though it is a
  full-screen destination.
- **D-45:** The header is 44 px and carries the logo, `# session title`,
  `context% · $cost`, and a Share control **only if a backend exists**. No share
  endpoint exists today, so Share is **omitted** rather than shown disabled — a
  greyed control the backend cannot answer is the failure this milestone bans.
  Same rule for the context figure: when the model does not resolve to a known
  `ModelInfo` (or no `Usage` has arrived), the header says `context not reported`
  instead of inventing a percentage.
- **D-46:** The route remembers nothing across a relaunch: entering the app lands
  on Projects as today (`Screen` is not persisted), and focus mode is a route,
  not a preference.

### One painter, two densities
- **D-47:** `chat_stream::items(&SessionState)` stays the only part→row mapping
  (D-38) and the existing item painter is **parameterised by density**, not
  duplicated. The session screen keeps today's density; focus mode passes a
  compact one. A second walk, a focus-only `StreamItem`, or a copied painter is
  a phase failure, not a shortcut.
- **D-48:** Compact density changes **gutters, row spacing and the centred column
  width (880 px max)**. It does **not** change type scale, roles, colours or the
  composer (D-30: no second global geometry input).
- **D-49:** **Tool cards, tool lines and shell blocks** render as a **one-line
  summary** in focus mode: verb, target and outcome (e.g. `read
  crates/agent/src/run.rs · ok`, `bash · 2 passed`). Clicking the row **expands
  the existing full component in place** — no popover, no drawer. Prose, thinking
  headers, task cards and the file-diff row keep their current shape; collapsing
  them would hide the content this view exists to show at a glance.
- **D-50:** A collapsed row's open state is **per row, in egui memory keyed by
  part id** (the same rule as D-51 below). It survives scrolling and a session
  switch within the process and resets on relaunch; the full component is
  unchanged, so expanding cannot diverge from the session screen.

### Sidebar truth and its absences
- **D-51:** All five design sections ship: **Context**, **Running on**, **LSP and
  MCP**, **Modified files**, **In this session**.
  - *Context* is real when the model resolves: `ModelInfo.context_window` plus
    the `Usage` event (input+output tokens, `cost_usd`). Missing either half
    means `not reported`, never a derived guess.
  - *Running on* is real from `session.executor_device_id` → `Device.name` and the
    sandbox state already shown in the session's bottom panel.
  - *Modified files* is real from the session's checkpoints/live diffs — the same
    source the Diff tab reads.
  - *LSP and MCP* has **no status endpoint** (the server exposes LSP call routes
    but nothing reporting per-server state): every row reads `not reported`, with
    **no status dot** painted, because a dot is a live claim.
  - *In this session* has **no presence channel** (CHAT-06): it reads `not
    reported` rather than listing the current device as if that were the room.
- **D-52:** A section with nothing to report keeps its heading and one plain
  `not reported` line. Sections are not omitted: the design's sidebar is a
  statement about what the system knows, and a missing section reads as "this app
  has no such feature".

### Thinking auto-collapse
- **D-53:** A thinking block **collapses by itself when the answer starts**, and
  **stays open if the user opened it**. The user's choice is kept in egui memory
  keyed by part id (D-39's stable ids); it is not persisted, so a replayed or
  reloaded block starts collapsed again. A block the user never touched follows
  the automatic rule on every frame — no one-shot latch that a later re-render
  can miss.

### Phone
- **D-54:** At 390 px the sidebar **stacks below the conversation** (the design's
  "wraps below on narrow windows"), both reachable by scrolling; it is not hidden
  behind a new toggle and not omitted, because CHAT-05 asks for populated and
  sparse sidebar states at phone width.
- **D-55:** At 390 px the 44 px header keeps the logo, the title (truncated, never
  wrapped) and `context · cost`; Share is already absent by D-45. Nothing in the
  header may overlap the column below it.

### Agent's Discretion
- How the density is threaded (a `Density` argument, a small context/mode enum, or
  a per-call struct) — as long as `chat_stream::items` and the component set are
  shared (D-47).
- Exact gutter/spacing values for compact and the collapsed-row summary text
  format.
- Whether the session-header control is an icon with an accessible name or a
  labelled control, as long as it meets the 44 px floor at phone width.
- Whether the palette entry is the existing `AgentChat` action or a new route
  entry — the existing action already routes to `Screen::AgentChat`.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Design and product contract
- `docs/ui-design.md` §4.2 — the focus-mode layout this phase implements (44 px header, 880 px column, sidebar sections).
- `docs/ui-design.md` §1 — state words and dots; why a missing fact is words, not a grey dot.
- `docs/ui-design.md` §2 — type scale, colour and spacing tokens (no new tokens this phase).
- `docs/spec.md` §Look and Feel — the view is modelled on OpenCode's agent view.
- `.planning/ROADMAP.md` §Phase 5 — goal, five success criteria, and the "no second message walk" warning.
- `.planning/REQUIREMENTS.md` — CHAT-01…CHAT-05 (CHAT-06 is backlog: presence needs a channel).

### The stream and its components (reuse, do not fork)
- `bins/client/src/chat_stream.rs` — `items(&SessionState)`; D-38's deliverable.
- `bins/client/src/ui_session.rs` — `chat_items_ui` (the painter to parameterise) and the permission/composer chrome.
- `bins/client/src/ui/tool_card.rs`, `ui/tool_line.rs`, `ui/shell_block.rs` — the rows D-49 collapses.
- `bins/client/src/ui/thinking_block.rs` — `ThinkingBlock` and its `default_open`; D-53 changes who owns "open".
- `bins/client/src/ui/task_card.rs`, `ui/jj_log_item.rs` — rows that keep their shape.
- `bins/client/src/ui/primitives.rs` — `pill`, `status_chip`, `touch_min_size`, section labels; the sidebar and header vocabulary.

### State and routes
- `bins/client/src/router.rs` — `Screen::AgentChat` already exists (D-26).
- `bins/client/src/reducer.rs` — `SessionState` (usage, `last_model`, permissions, checkpoints).
- `bins/client/src/state.rs` — `SettingsState.models` (`ModelInfo.context_window`) and the persisted blob.
- `crates/protocol/src/provider.rs` — `TokenUsage`, `ModelInfo`.
- `crates/protocol/src/model.rs` — `Session.executor_device_id`, `Device`.

### Precedent to follow, not re-litigate
- `.planning/phases/03-session-transcript/03-CONTEXT.md` — D-38…D-43 (items, stable ids, prompts/todos as chrome).
- `.planning/phases/02-routing-layout-class-and-frame-test-harness/02-CONTEXT.md` — D-25…D-31 (breadcrumb back, Esc, compact density is local).
- `docs/decisions.md` — the 2026-11-20 entries on honest absence and the model/selection split.

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `chat_stream::items` — the whole transcript arrives as `Vec<StreamItem>`; focus mode paints the same list.
- `chat_items_ui` — one painter, already used by the session screen; it takes the item slice, colours and a `last_rect` out-param, so a density argument is additive.
- The whole component set (`ToolCard`, `ToolLine`, `ShellBlock`, `TaskCard`, `ThinkingBlock`, `PermissionPrompt`, `Markdown`) is already egui-native and density-agnostic; nothing rasterised, nothing duplicated.
- `primitives::pill` / `touch_min_size` / `status_chip` — the header controls and sidebar rows inherit the phone floor for free.

### Established Patterns
- Screens are functions on `ClientApp` (`fn session_route`, `fn agent_chat_route`), so focus mode is another route method, not a new app.
- Per-item UI state (scroll anchors, popup ids) lives in egui memory keyed by salted ids; D-50/D-53 follow it.
- Frame tests: `Harness::render` + fixtures + `assert_phone_floor`; the session screen already proves the pattern this phase must mirror.

### Integration Points
- `router.go(Screen::AgentChat)` exists; the palette action is wired. The session header gains the second entry point.
- The composer is a component (`Composer` builder); focus mode's "agent-chat variant" is the same widget with the same action struct, so the submit path and queue do not fork.
- The sidebar reads `SessionState` + `SettingsState.models` + the device list, all already on `ClientApp`.

</code_context>

<specifics>
## Specific Ideas

- The header figure is `context% · $cost` and must read `context not reported` when the model's window or the usage is missing — no invented percentage, no `0%`.
- Collapsed tool rows read like a log line (`read path · ok`, `bash · 2 passed`), not like a card with its chrome removed.
- The sidebar is the design's answer to "what does the system know": a blind section says so in words, with no dot.

</specifics>

<deferred>
## Deferred Ideas

- **Share session** (design §4.2 header) — no sharing endpoint exists; omitted this phase rather than shown disabled (D-45). Backlog with the sharing feature.
- **Presence / "In this session"** — CHAT-06 needs a presence channel; the section ships as `not reported` until then.
- **LSP/MCP status dots** — needs a server status endpoint; `not reported` until it exists.
- **Per-block persisted thinking state** — rejected in favour of egui memory (D-53); revisit only if users report the reset as a loss.

</deferred>

---

*Phase: 05-agent-chat-focus-mode*
*Context gathered: 2026-11-20*
