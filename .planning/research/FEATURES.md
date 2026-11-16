# Feature Research

**Domain:** Coding-agent chat clients — session view, agent chat, settings, first-run onboarding, editor/terminal polish
**Researched:** 2026-11-16
**Confidence:** HIGH (competitor capability claims read from official docs today; Smutje constraints read from the repo)
**Product:** Smutje — self-hosted all-Rust coding-agent harness; this milestone rebuilds `docs/ui-design.md` §4.1, §4.2, §4.5, §4.6, §4.3

---

## Verdict

The chat transcript is table stakes and must be at parity; the *agent* is where parity is impossible and pointless. OpenCode, Zed, Cursor and Claude Code all converge on the same five transcript primitives — streaming text, compact tool rows, inline diffs with hunk review, inline permission prompts, and a composer that can queue work while the agent runs. Anything missing from that set reads as a broken client, no matter how good the backend is.

Smutje cannot out-Cursor Cursor on agent capability (browser control, image generation, cloud orchestration), and should not try. Its defensible surface is **session continuity across devices**: the same conversation and working copy moving between desktop, browser and phone, with permissions answerable by whoever is present and turn history kept in jj. That is the only axis where all four competitors are structurally weak (they are single-user desktop clients with optional cloud execution).

The concrete consequence for this milestone: **the design handoff asks for a handful of things the current protocol cannot express** (interrupt, mid-session model switch, presence, LSP/MCP status, settings writes, share). Ship the ~30 client-only features that make the stream feel finished; for the rest, degrade honestly — a disabled control with a reason beats a button that does nothing. A small additive protocol batch is worth arguing for only where the feature *is* the core value (interrupt, model switch, presence).

---

## Scope Legend

Every feature below carries a scope marker. This is the single most important column for requirements definition.

| Marker | Meaning | This milestone? |
|--------|---------|-----------------|
| **CLIENT** | Buildable with endpoints and events that already exist (`crates/protocol` + `bins/server/src/app.rs` routes + `EventPayload`) | Yes |
| **PROTOCOL** | Needs a small additive protocol/server change (new field, new route, new event) — no new subsystem | Only if the roadmap budgets an additive batch |
| **SERVER** | Needs new backend capability (config API, presence channel, forge, budgets, CRDT) — out of scope by `PROJECT.md` | No — cut or degrade |

Complexity is effort for one competent Rust/egui engineer: **LOW** < ½ day, **MEDIUM** ½–2 days, **HIGH** > 2 days (including tests and frame coverage).

---

## Table Stakes

### A. Chat stream (Session §4.1 and Agent chat §4.2)

| ID | Feature | Why Expected | Complexity | Scope | Notes |
|----|---------|--------------|------------|-------|-------|
| TS-1 | Assistant text streams token-by-token, in place | Every competitor streams; `PartDelta` exists | MEDIUM | CLIENT | Real work is scroll: stick-to-bottom only while the user is at the bottom, otherwise show a "jump to latest" affordance. egui relayouts on every frame; anchor on message id, not scroll offset |
| TS-2 | Markdown prose (paragraphs, lists, inline code, fenced code with syntax colours, links) | Agent output is markdown in all four products; today the client renders plain text | HIGH | CLIENT | No markdown crate in `bins/client` today. Pick one (pulldown-cmark + custom egui renderer, or egui_commonmark) and must keep wasm32 green. Restrict to a documented subset (see AF-12) |
| TS-3 | Compact tool rows (`→ Read path`, `→ Grep "x" · 4 matches`) that update in place | OpenCode's signature; `ui/tool_line.rs` exists unused | MEDIUM | CLIENT | Needs a per-call view model joining `ToolCall` → `ToolResult` by `call_id`; the reducer already has both parts. Tool verbs get `info` colour, details muted |
| TS-4 | Expandable tool card with header chip, path, `+N/−N`, diff body, optional "Open in editor" | Users review edits in the transcript, not in a separate app | MEDIUM | CLIENT | `ui/tool_card.rs` exists; `Part::FileDiff` and `edit` metadata carry counts. 36 px line-number column, 16 px sign column |
| TS-5 | Shell output block: `$` command, muted meta, output lines, `ok`/error distinction | Terminals and test runs are most of what an agent does | MEDIUM | CLIENT | `meta` in metadata is `exit_code`, `timed_out`, `truncated` — **no duration**. Measure wall-clock between call and result client-side and mark it approximate, or omit the `4.1s` |
| TS-6 | Subagent task card (title, `subagent · general · N tools`, indented summary) | Claude and Zed both surface delegated work | LOW | CLIENT | `task` tool exists in `crates/tools`; subagent steps are not streamed, so the card is summary-only. Do not fake a nested transcript |
| TS-7 | Thinking block, collapsed, auto-collapses when the answer starts | Reasoning models; OpenCode `/thinking`, Claude `Alt+T` | LOW | CLIENT | `ui/thinking_block.rs` exists. Respect a "show reasoning" preference |
| TS-8 | Todo checklist from `todowrite` | Claude (`Ctrl+T`), OpenCode, Cursor all show the plan | LOW | CLIENT | `SessionState::rebuild_todos` already derives it from tool parts |
| TS-9 | Inline permission prompt with four decisions, then a resolved state showing **who answered** | The moment the agent blocks is the moment the product is judged | MEDIUM | CLIENT | `PermissionAsked`/`PermissionResolved { decided_by }` exist; `PermissionDecision` has six variants (once/session/always × allow/deny) so four buttons map cleanly. After resolution, disable and show "answered by phone · Jonas" |
| TS-10 | Compaction marker inserted in the stream | Zed shows "Context Compacted", Claude shows a summarised marker | LOW | CLIENT | `SessionCompacted` events already accumulate as `CompactionMarker`s |
| TS-11 | Context usage (`84k of 200k`, `42%`) and cost (`$0.21`) | All four surface token/cost; users steer by it | LOW | CLIENT | `Usage` events + `ModelInfo::context_window` + `ModelInfo::cost`; per-session sum already in `SessionState::usage`. Focus-mode header and status bar read the same source |
| TS-12 | Copy message / copy code block / copy whole response | Zed ("Copy as Markdown"), Claude, Cursor all have it | LOW | CLIENT | Plain-text copy first. On wasm, clipboard needs a user gesture — use the egui clipboard path already available, do not invent one |
| TS-13 | Failed tool calls and provider errors are visible and specific | Silent failures destroy trust faster than bad answers | LOW | CLIENT | Style from `ToolResult.is_error`; show the provider error text from the turn. **Retry is SERVER** (no replay route) — offer "copy error", not "retry" |
| TS-14 | Long sessions stay usable (no O(n) widget rebuild per frame) | 500-message sessions are normal after a week | MEDIUM | CLIENT | Cap loaded messages (`messages?limit=`), collapse consecutive tool rows, and cache laid-out message heights. This is the most likely source of a "the client is slow" complaint |
| TS-15 | Author/meta lines (`Jonas · from phone · 14:02`; `build · model · 14:02`) | Multi-device provenance is the product's story | LOW | CLIENT | `Author { display_name, device_id }` exists. "from phone" requires mapping `device_id` → your device list (`GET /devices`); other users' device names are not exposed, so degrade to the display name |

### B. Composer and turn control

| ID | Feature | Why Expected | Complexity | Scope | Notes |
|----|---------|--------------|------------|-------|-------|
| TS-16 | Multiline composer, Enter sends, Shift+Enter newline, disabled while offline | Exists today; all four products match this | LOW | CLIENT | `ui/composer.rs` exists; keep the existing behaviour and move it onto the component |
| TS-17 | `@` file mentions with fuzzy popup and keyboard navigation | OpenCode, Zed, Cursor, Claude all treat `@` as the primary context gesture | HIGH | CLIENT | Source is `GET /projects/{id}/tree` + `read_file`. Needs a filtered popup, arrow/enter/escape handling, and an insertion that survives undo. Highest-effort client-only feature in this milestone |
| TS-18 | `/` slash commands with the same popup | Table stakes in all four | MEDIUM | CLIENT | Only if a command list is obtainable client-side. There is **no commands endpoint** — commands live in config. Ship `/` for client-local actions (new session, settings, compact?) and state the limitation, or mark PROTOCOL |
| TS-19 | Queued message shown above the composer with its author | Zed and Cursor both make queueing explicit; Smutje's multi-controller story makes it essential | MEDIUM | CLIENT | Derive: session is mid-turn and a user message arrives after the running assistant message → "Queued from Ana". **Take back / edit is SERVER** (no delete route). Show, don't promise editing |
| TS-20 | Model and agent/mode selectors visible in the composer | Design requirement; users switch models constantly | LOW | CLIENT | Displaying is trivial. **Switching mid-session is PROTOCOL**: `agent`/`model` are set only in `CreateSessionRequest`, and there is no `PATCH /sessions/{id}`. Show the current values, make them read-only or a "new session with…" affordance |
| TS-21 | `!` shell shortcut (agent-chat placeholder advertises it) | OpenCode and Claude both have `!` | MEDIUM | PROTOCOL | No controller-facing shell tool route; terminals exist but are not the agent's shell semantics. Do not advertise `!` in the placeholder until it works |
| TS-22 | Stop / interrupt the running turn (`esc` hint, stop button) | Universal: Claude `Esc`, Cursor stop, Zed stop, OpenCode interrupt | MEDIUM | PROTOCOL | **No cancel route and no cancelled status exist.** Either add a small additive route/event, or remove `esc interrupt` from the hint. A hint that does nothing is worse than no hint |
| TS-23 | Draft survives navigation and restart | Claude stashes prompts (`Ctrl+S`), Cursor keeps the queue | LOW | CLIENT | eframe persistence already in place; key by session id |
| TS-24 | Composer keyboard hints (`tab switch agent · ctrl+p commands`) | Desktop power users read these once and learn the model | LOW | CLIENT | Hide hints below ~900 px width |

### C. Session shell and navigation

| ID | Feature | Why Expected | Complexity | Scope | Notes |
|----|---------|--------------|------------|-------|-------|
| TS-25 | Project + session sidebar with status sub-lines ("running on desktop", "waiting for you", "done · yesterday") | OpenCode `/sessions`, Zed threads sidebar, Cursor conversation list | LOW | CLIENT | Derive from `Session.status` + `executor_device_id` + `updated_at`. Note there is no `Running` status — `Active` + executor is the honest "running" signal |
| TS-26 | New session, switch session, breadcrumb (`org / project / session`) | Basic navigation, already present in old layout | LOW | CLIENT | `TopBar` component exists; wire it to real state |
| TS-27 | Status bar: executor pill, agent + model, tokens + cost, jj sync state, connection state | Spec requirement; the executor pill is the entry point to handoff | LOW | CLIENT | `sync_status` gives `head`/`changes`/`conflicts`. LSP aggregate and "3 connected" have **no data source** (see TS-30, DT-2) |
| TS-28 | Context panel tabs: Files, Diff, jj log, Todo (340 px, resizable, collapsible) | Design §4.1; competitors split these across panes | MEDIUM | CLIENT | `tree`, `sync/diff`, `sync_status`, reducer todos cover all four. Persist width per device class |
| TS-29 | "Changed in this session" list with per-file counts | Users want the blast radius before reviewing | LOW | CLIENT | `live_diffs` map already keyed by path; reconcile with `sync/diff` at turn end |
| TS-30 | jj log entries (working copy / earlier / bookmark markers, change id, turn no.) + "Undo turn" | Design §4.1; the jj-native equivalent of checkpoints | MEDIUM | CLIENT (last turn) / SERVER (arbitrary) | `SyncStatus.changes` + `head` render the log. `POST /sync/undo` undoes the **last** operation only — show "Undo last turn" on the head item only, never per-row |
| TS-31 | Bottom panel tabs: `Terminal · sandbox`, `Problems N`, `Debug`, plus meta line | Design §4.1; terminal already exists | MEDIUM | CLIENT | Problems can aggregate editor diagnostics; `Debug` is a stub (Phase 8) — hide it rather than ship a dead tab |
| TS-32 | Resizable, collapsible panels with saved layout per device class | Spec requirement, and every IDE-like client does it | MEDIUM | CLIENT | egui `SidePanel::resizable` + eframe persistence; key by device class, not window size |
| TS-33 | Reconnect without a visible jump (replay missed events) | Spec + design §6; `live.rs` already resumes by event id | MEDIUM | CLIENT | Keep the reducer's `last_event_id` replay path; show a subtle "reconnecting" state, never a full reload |

### D. Settings (§4.5)

| ID | Feature | Why Expected | Complexity | Scope | Notes |
|----|---------|--------------|------------|-------|-------|
| TS-34 | Left category nav (260 px) + content (max 860 px) | Zed, Claude `/config`, OpenCode config docs all organise by category | MEDIUM | CLIENT | Rebuild `ui_settings.rs` as a screen, not a `Window`. Categories whose backend is missing get an honest empty state |
| TS-35 | Settings search field across categories | Spec requirement; Zed and Claude both have searchable settings | MEDIUM | CLIENT | Static index of (category, label, keywords) → jump + highlight. No fuzzy index over JSON |
| TS-36 | Provider list with status dot + word, expandable custom-provider form, "+ Add provider" | OpenCode `/connect` + `/models`; design §4.5 | MEDIUM | CLIENT | `GET /providers` returns `configured`, `models`, `error`; `PUT /providers/{id}/credentials` stores key + base URL. Renders exactly the design's rows |
| TS-37 | "Key source" label (`key stored encrypted` / `from env OPENAI_API_KEY`) | Users need to know where a credential comes from | LOW | PROTOCOL | `ProviderSummary` has no source field. Add one optional string, or show "configured" only |
| TS-38 | Test connection button | Users distrust a saved key until it works | LOW | CLIENT | Re-fetch `GET /providers` and surface the per-provider `error`; the endpoint already lists models and reports failures. Label it "Check" if it is only a re-list |
| TS-39 | Default model / small model selects | Design §4.5; every competitor has them | LOW | SERVER | These are config values (`opencode.json`), and there is no config read/write API. Show the current effective default from session/model list, or defer |
| TS-40 | Explicit Save / Cancel with dirty state, validation, and a toast | Form that saves on keystroke hides mistakes | LOW | CLIENT | Required for credential edits especially; never write on every keystroke |
| TS-41 | Account and devices list with revoke | Spec; `GET /devices` + `DELETE /devices/{id}` exist | LOW | CLIENT | Already implemented in the old dialog — port, don't rebuild |
| TS-42 | Appearance: theme (dark/light/system), accent swatch, body size | Spec; `theme.rs` has both palettes and a 4.5:1 contrast test | LOW | CLIENT | Three accent swatches from §2.1; keep the contrast test mandatory for any new accent |
| TS-43 | Form/JSON toggle with two-way sync and inline schema errors | Design §4.5; would be genuinely better than Zed's split UI | HIGH | SERVER | **Largest false promise in the milestone.** No config endpoint, no JSON schema, no validator in `crates/config`. Needs `GET/PUT /api/v1/config?scope=` + a schema + error-to-line mapping. Cut it or make it its own milestone |
| TS-44 | Scope control (User · all devices / Project / This device, "writes to opencode.json") | Spec §Settings; Claude Code's four-scope model proves the need | HIGH | SERVER | Same dependency as TS-43. The client cannot know which file a value came from without a config API that reports provenance |
| TS-45 | Agents and permissions rule editor (allow/ask/deny) | OpenCode's ordered rules are the mental model users bring | HIGH | SERVER | Config-level. Read-only summary of effective rules is the honest interim |
| TS-46 | MCP / LSP config and status | Design §4.5 and §4.2 sidebar | MEDIUM–HIGH | SERVER | No endpoint lists MCP servers or LSP state. Per-edit diagnostics arrive inside tool-result metadata, which is enough for a footer, not for a status panel |
| TS-47 | Sandbox settings | Design §4.5 category | HIGH | SERVER | Config-level; also executor-specific, so the UI needs to say *which* executor's sandbox it edits |
| TS-48 | Keybindings editor, Notifications and budgets | Design §4.5 categories | HIGH | SERVER | Keybindings are OpenCode-compatible config; budgets and notifications do not exist as subsystems. Empty states with "not yet" beat dead forms |

### E. First run (§4.6)

| ID | Feature | Why Expected | Complexity | Scope | Notes |
|----|---------|--------------|------------|-------|-------|
| TS-49 | Five-step wizard shell: step chips, progress, back/next, resumable after restart | Zed and Cursor both gate first use behind a short guided path | MEDIUM | CLIENT | `ProgressSteps` component exists. Persist the reached step in eframe storage keyed by server URL |
| TS-50 | Step 1 — server URL + `/healthz` probe + AT Protocol handle + OIDC buttons from `GET /auth/providers` | Design §4.6; endpoints exist and the login screen already does this | MEDIUM | CLIENT | Reuse `ui_login.rs` logic; add the two-column card. Keep the per-device revocable token note — it is a trust argument |
| TS-51 | Step 2 — provider connect (paste key, base URL, check) or "I'll do this later" | OpenCode `/connect` is the first thing a new user meets | MEDIUM | CLIENT | `PUT /credentials` + `GET /providers`. Environment-variable keys cannot be set from a client → offer the env name as guidance only |
| TS-52 | Step 3 — project (new, or import Git URL) | A session needs a project; Cursor and Zed both open a folder first | LOW | CLIENT | `POST /projects` and Git import exist |
| TS-53 | Step 4 — sandbox check | Design §4.6; self-hosted users need "it will actually run" proof | LOW | CLIENT | **Achievable with existing endpoints if ordered after the project:** `POST /projects/{id}/terminals` spawns `sandbox.interactive_command()`, so creating a terminal and seeing a prompt *is* the runtime check. Report Podman/Docker vs fallback from the terminal banner |
| TS-54 | Step 5 — "make it yours": theme, accent, (notifications) | Design §4.6 | LOW | CLIENT | Theme + accent only. A notifications toggle with no notification system is an anti-feature (AF-6) |
| TS-55 | Error recovery: wrong server, failed health probe, failed provider check, skip, "I already have an account" | Onboarding failures are where self-hosted products lose people | MEDIUM | CLIENT | Every step needs a visible escape. Health probe failure must distinguish DNS, TLS, wrong path and 401 |
| TS-56 | First-run detection + re-run from settings | Needed so the wizard is testable and repeatable | LOW | CLIENT | Persisted flag + "Run setup again" in Account |
| TS-57 | Finish lands in a usable session, not an empty shell | The promise is "first session cooking" | LOW | CLIENT | Create a session titled from the project and focus the composer |

### F. Editor and terminal polish (§4.3)

| ID | Feature | Why Expected | Complexity | Scope | Notes |
|----|---------|--------------|------------|-------|-------|
| TS-58 | Floating hunk toolbar: "agent change 1 of 2 · Accept · Reject" | Zed and Cursor both review hunks before keeping them | MEDIUM | CLIENT | Hunk accept/reject exists in the editor; the toolbar is layout + a shared hunk cursor. Must share state with TS-4's card buttons |
| TS-59 | Agent hunk highlighting (green background + 3 px inset bar) and current-line highlight | Visual contract of §4.3 | LOW | CLIENT | Paint rects behind monospace rows, per §7 |
| TS-60 | LSP diagnostic underline + hover card with source and actions | Design §4.3; hover endpoint exists | MEDIUM | CLIENT | "Remove import" is an edit; "Ask Smutje" prefills the composer. Keep actions honest — no action that cannot run |
| TS-61 | File tree with "Find file", expand markers, `M`/`A` badges | Design §4.3; `M` comes from `SyncChangeStatus` | MEDIUM | CLIENT | Badge from `sync/diff`; reuse the existing fuzzy finder |
| TS-62 | Terminal tabs: `sandbox 1`, `+`, close, rename | Zed and Cursor both tab terminals | MEDIUM | CLIENT | `TerminalState` already lists/creates/deletes with per-tab screens. `· Ana` requires terminal ownership, which `TerminalInfo` lacks — omit the name |
| TS-63 | "Send output to Smutje" | Claude/Cursor let you attach terminal context; one click is better | LOW | CLIENT | Read the client-side `TerminalScreen` rows and append to the composer with a provenance marker. No new endpoint |
| TS-64 | "Back to chat" and editor breadcrumb to the file | Design §4.3 | LOW | CLIENT | Navigation only |
| TS-65 | Presence carets + name flags + "Following Ana" pill | Design §4.3; genuine multi-user feel | HIGH | SERVER | **No presence channel exists** (no participants type, no CRDT). Show the agent's own hunk/caret only; do not invent collaborators (AF-9) |
| TS-66 | Status bar editor variant (`Ln 15, Col 15`, language, vim mode, warnings, "3 editing · CRDT live") | Design §4.3 | LOW | CLIENT (minus CRDT) | Cursor/language/vim mode exist; warnings from diagnostics; drop the CRDT claim until sharing ships |

---

## Differentiators

Differentiators are ranked by "can we actually ship it in this milestone". The first five are client-only and map directly to the Core Value (same session, any device).

| ID | Feature | Value Proposition | Complexity | Scope | Notes |
|----|---------|-------------------|------------|-------|-------|
| DT-1 | Permission prompts answered by any controller, with attribution ("answered by phone · Jonas") | No competitor has multi-controller sessions. It turns "the agent is blocked" into a shared, observable moment | MEDIUM | CLIENT | `PermissionResolved.decided_by` already exists. This is the cheapest visible proof of the product thesis |
| DT-2 | Executor truth in the UI: pill, "running on desktop", inline handoff progress | Users can see *where* work happens and move it — unique against four single-machine clients | MEDIUM | CLIENT | `ExecutorStatusChanged`, `HandoffProgress`, `SyncCheckpoint` events feed it. Render the handoff card in the stream, then as a corner toast, per §4.4 |
| DT-3 | "Queued from Ana" above the composer | Turns concurrent input from a second device into a feature instead of a race | MEDIUM | CLIENT | Depends on TS-19 derivation; no server work |
| DT-4 | jj turn history in the context panel with change ids and undo | Checkpoints in Claude/Cursor are local and non-portable; jj history is real, shared and inspectable | MEDIUM | CLIENT (last turn) | Only the head is undoable today. The *log* alone is already differentiated; resist per-row undo |
| DT-5 | Focus-mode sidebar: CONTEXT bar, RUNNING ON, LSP AND MCP, MODIFIED FILES, IN THIS SESSION | Answers "what is the agent doing, where, with what budget" in one glance | MEDIUM | CLIENT (partial) | Context, executor and modified files are real. LSP/MCP dots and participants are not — ship three true sections rather than five with two guesses |
| DT-6 | Live activity line naming the exact file/command ("Writing docs/decisions.md…") | Converts a spinner into a reason to keep watching | LOW | CLIENT | Derive from the newest in-flight tool part; respect reduced motion (no pulsing) |
| DT-7 | One hunk state shared by chat card, editor toolbar and (later) phone | Review consistency across surfaces; competitors do it inside one window only | MEDIUM | CLIENT | Define a single `HunkStore` keyed by path+change; both TS-4 and TS-58 read it |
| DT-8 | Terminal buffer → agent context in one click | Faster than copy-paste, and it keeps the provenance ("from terminal sandbox 1") in the prompt | LOW | CLIENT | TS-63 |
| DT-9 | Keyboard-first GUI with a real command palette and AccessKit labels | The terminal-native audience of OpenCode gets GUI affordances without losing the keyboard | MEDIUM | CLIENT | Palette exists; the milestone's accessibility pass is what turns this into a selling point |
| DT-10 | Settings Form/JSON dual view with scope provenance | Would be better than Zed (UI + file), OpenCode (file only) and Claude (four files, no dual view) | HIGH | SERVER | Real differentiator, wrong milestone. Prerequisite: config API + schema. Document as the flagship of the settings milestone |
| DT-11 | First-run wizard that proves server, provider, project and sandbox before the first prompt | Self-hosted setups fail in boring ways; proving them up front is a trust feature no cloud client needs to build | MEDIUM | CLIENT (with TS-53 ordering) | The reordering (project before sandbox) is what makes it buildable today |
| DT-12 | Sessions, not threads: the listed unit carries an executor, status and device provenance | Cursor's threads and Zed's threads are local; Smutje's sessions are addressable objects another device can join | LOW | CLIENT | Mostly a framing/labelling choice in the sidebar, but it is the story users repeat |

---

## Anti-Features

Deliberately not building these. Each has a request story, a real cost, and a cheaper honest alternative.

| ID | Anti-Feature | Why Requested | Why Problematic | Alternative |
|----|--------------|---------------|-----------------|-------------|
| AF-1 | Conversation rewind / branch / restore-checkpoint (Claude `/rewind`, Cursor checkpoints, OpenCode `/undo`+`/redo`) | Users want to retry a turn without losing the thread | Needs message deletion/branching, storage semantics and a "which controller rewinds?" rule; breaks the invariant that every device sees the same log | "Undo last turn" via jj (TS-30) + start a new session. Both are honest and already possible |
| AF-2 | Editing a sent message and resubmitting (Zed) | Feels like a cheap correction | Same deletion/branching problem, plus it silently invalidates other controllers' view | Start a new session seeded by the last N messages (server work, later); today, send a correction |
| AF-3 | Public share links / hosted session pages (OpenCode `share`) | Easy "look at this" gesture | Transcripts contain code, paths and sometimes secrets; public URLs are a security surface the self-hosted promise cannot absorb cheaply | Invite a participant via a device token (already possible); export to Markdown later |
| AF-4 | Auto-generated titles, prompt suggestions, "you should know" side agents | Feels intelligent and modern | Extra model calls on someone else's bill, races in multi-controller sessions, and it is invisible cost in a self-hosted product | Title from the first user message; rename when a session-update route exists |
| AF-5 | Local conversation search index (Cursor `Cmd+K`) | Power users search history | A second index to keep consistent with server state; no persistence layer client-side | Filter in the session sidebar; server-side search is a later milestone |
| AF-6 | Notifications and budgets settings pages | Design lists the category | Dead toggles with no subsystem behind them train users to distrust settings | Read-only cost/token meter (TS-11); add the category when budgets and notifications ship |
| AF-7 | Keybinding remap editor | Power users want their own keys | A conflict engine, a UI, persistence and a wasm story for an audience that already edits config | Ship documented defaults + palette discoverability + OpenCode-compatible keybind config later |
| AF-8 | Plugin management UI | OpenCode has plugins | `crates/plugins` is a stub; a plugin screen with nothing to install is a promise you cannot keep | Omit; keep the category hidden until the plugin host exists |
| AF-9 | Mock or hardcoded presence (fake collaborators, fake "3 connected", fake follow mode) | The mockups show them | Lying about who is watching is the worst possible failure mode for a collaboration product; also poisons acceptance testing | Show only what is true: you and the agent. Real presence is a protocol feature (TS-65) |
| AF-10 | CRDT / live co-editing badges in the editor status bar | Design §4.3 shows "3 editing · CRDT live" | Sharing/CRDT is a later milestone; a status that never changes is noise | Omit the segment; keep `Ln/Col`, language, vim mode, warnings |
| AF-11 | "Create pull request" in the context panel | Design §4.1 | `crates/forge` is a stub; a dead primary button in the main screen is a credibility cost | Omit the button; keep per-file counts and the jj log |
| AF-12 | Rich markdown (tables, mermaid, KaTeX, raw HTML) | Agent output occasionally contains it | Rendering engines, security (HTML), and layout cost for a small share of messages | Documented subset: paragraphs, lists, inline code, fenced code, links, blockquotes. Render unknown blocks as preformatted text |
| AF-13 | Theme editor / arbitrary colour pickers / font import UI | "Make it yours" invites it | Contrast failures, unbounded layout work, and OpenCode theme JSON already covers customisation | Two themes + three accent swatches + size scale (TS-42); load OpenCode theme files later |
| AF-14 | Animations beyond reduced-motion contract (sliding sheets, pulsing dots, spring transitions) | Polish | Accessibility requirement (§6) forbids pulsing; animation in a 60 fps immediate-mode UI costs frames | Static emphasis colour and a text state ("working…"); respect the reduced-motion setting |
| AF-15 | Split panes / multi-cursor / project-wide search in the editor | IDE parity instinct | Not required by any active requirement; the milestone is polish on an existing editor | Single editor + tabs + find; revisit with the editor milestone |
| AF-16 | Voice input, image attachments, model effort/variant controls | Competitors have them | Each needs provider capability flags, protocol fields and storage; images also need wasm upload paths | Defer; the composer stays text + mentions + terminal output |
| AF-17 | Multi-thread orchestration UI (Zed threads sidebar, Cursor Projects) | "Run many agents" is the trend | A second navigation model on top of sessions, with its own state and server semantics | Sessions already are threads; make the sidebar excellent instead |
| AF-18 | Live-apply settings (no Save button) | Feels modern | Half-written JSON credentials, racing writes from multiple devices, and no undo | Explicit Save with validation and a toast (TS-40) |
| AF-19 | Infinite-scroll / paginated history | Feels scalable | Adds cursor management and visible jumps without a user need in this milestone | Load a bounded window with `limit`, plus performance work (TS-14) |
| AF-20 | Fake `!` shell hint, fake `esc interrupt`, fake model dropdown | Fidelity to the mockups | The mockups assume capabilities that do not exist; shipping the affordance without the function is a bug users will report | Either implement via a small additive batch or change the copy. Copy changes are free |

---

## Feature Dependencies

```
Markdown renderer (TS-2)
    └──required by──> prose quality in TS-1/TS-4, "copy as markdown" fidelity (TS-12)

Per-call view model (ToolCall ↔ ToolResult by call_id)
    ├──required by──> TS-3 ToolLine, TS-4 ToolCard, TS-6 TaskCard, TS-7 ThinkingBlock
    └──required by──> TS-5 ShellBlock meta, TS-13 error styling, DT-6 live activity

Shared HunkStore (path + change index)
    ├──required by──> TS-4 card actions
    └──required by──> TS-58 editor hunk toolbar  (design §6: "same hunk state")

Session model (reducer)
    ├──required by──> TS-9 permissions, TS-10 compaction, TS-11 usage, TS-19 queue, TS-28 context panel
    └──already provides──> todos (TS-8), live diffs (TS-29), executor/handoff (DT-2)

TS-27 status bar ──needs──> ModelInfo.context_window (exists) + SyncStatus (exists)
TS-30 jj log ──needs──> SyncStatus.changes; per-row undo ──blocked by──> last-op-only undo API
TS-43/TS-44 Form/JSON + scope ──needs──> config read/write + schema endpoint (SERVER)
TS-39 default model ──needs──> config write (SERVER)
TS-37 key source ──needs──> ProviderSummary field (PROTOCOL)
TS-20 model switch ──needs──> session update route (PROTOCOL)
TS-22 interrupt ──needs──> cancel route/event (PROTOCOL)
TS-21 `!` shell ──needs──> controller shell path (PROTOCOL)
TS-65 presence ──needs──> presence channel (SERVER) ──conflicts──> AF-9
TS-53 sandbox check ──requires first──> TS-52 project created (ordering constraint)
TS-49 wizard shell ──requires──> TS-50 auth, then TS-51/52/53/54 in order
DT-11 first-run promise ──requires──> TS-53 ordering + TS-55 recovery paths

AF-1 rewind ──conflicts──> DT-4 jj turn history (two contradictory undo models)
AF-4 auto titles ──conflicts──> AF-18 explicit save discipline (hidden writes)
AF-9 fake presence ──conflicts──> DT-5 honest focus sidebar
```

### Dependency notes

- **TS-2 blocks the perceived quality of everything else.** A perfect tool card next to plain-text prose still looks unfinished. Do the markdown renderer early (it is also the riskiest new dependency for wasm).
- **The per-call view model is the single highest-leverage refactor.** Four table-stakes components and one differentiator read from it; building them against raw `Part`s would fork the logic four ways.
- **TS-43/44 is a milestone, not a screen.** No config route, no schema, no validator. Treat the settings screen as "form over existing endpoints" and schedule Form/JSON as its own body of work with server changes.
- **TS-53 is the finding that rescues the wizard.** Sandbox verification looked like server work until the terminal route turned out to spawn the sandbox command — but only for an existing project, so the design's step order (Provider → Sandbox → Project) must become Provider → Project → Sandbox.
- **TS-22 and TS-20 are small protocol asks with outsized UX effect.** `esc interrupt` and the model selector are the two places where the design promises something the client cannot do; either budget the additive batch or change the copy.

---

## MVP Definition

"Launch" here means *this milestone, client-only*, per `PROJECT.md` §Out of Scope ("a screen may only use events and endpoints that already exist").

### Launch with (v1 — this milestone)

- [ ] TS-1, TS-3, TS-4, TS-5, TS-7, TS-8, TS-9, TS-10, TS-11, TS-13 — the transcript on the existing components
- [ ] TS-2 markdown renderer with a documented subset
- [ ] TS-14 long-session performance budget (asserted by a frame test)
- [ ] TS-16, TS-17, TS-19, TS-20 (read-only), TS-23, TS-24 — composer
- [ ] TS-25, TS-26, TS-27, TS-28, TS-29, TS-30 (head-only undo), TS-31 (no Debug tab), TS-32, TS-33 — session shell
- [ ] DT-1, DT-2, DT-3, DT-4, DT-5 (three true sections), DT-6, DT-7, DT-12 — differentiators that cost nothing extra
- [ ] TS-34, TS-35, TS-36, TS-38, TS-40, TS-41, TS-42 — settings that map to existing endpoints
- [ ] TS-49, TS-50, TS-51, TS-52, TS-53, TS-54, TS-55, TS-56, TS-57 — first run, in the corrected order
- [ ] TS-58, TS-59, TS-60, TS-61, TS-62, TS-63, TS-64, TS-66 (minus CRDT) — editor/terminal polish
- [ ] Accessibility pass folded into every screen (AccessKit roles/labels, streamed-output announcements)

### Add after validation (v1.x — needs a small additive protocol batch)

- [ ] TS-22 interrupt/stop (route + cancelled state) — the design's `esc interrupt`
- [ ] TS-20 mid-session model/agent switch (`PATCH /sessions/{id}`)
- [ ] TS-37 provider key-source field
- [ ] TS-21 `!` shell shortcut (controller shell path)
- [ ] TS-19 queue take-back/edit (message delete/regenerate)
- [ ] Presence + participants list (TS-65, DT-5's last two sections) — only with a real presence channel
- [ ] Session rename (no update route today)

### Future consideration (v2+)

- [ ] TS-43/44 Form/JSON + scope provenance (the settings milestone)
- [ ] TS-45/46/47/48 config editors, with a config API
- [ ] AF-3 share links (if ever), AF-1 rewind (probably never — jj wins), AF-5 search, AF-7 keybindings, AF-8 plugins
- [ ] AF-16 images/voice/effort controls, AF-17 multi-thread orchestration
- [ ] Forge PR creation (AF-11) once `crates/forge` is real

---

## Feature Prioritization Matrix

| Feature | User Value | Implementation Cost | Priority |
|---------|------------|---------------------|----------|
| TS-3/TS-4/TS-5 tool rows and cards | HIGH | MEDIUM | P1 |
| TS-9 permission prompt + who answered | HIGH | MEDIUM | P1 |
| TS-2 markdown rendering | HIGH | HIGH | P1 |
| TS-1 streaming + scroll anchoring | HIGH | MEDIUM | P1 |
| TS-17 `@` file mentions | HIGH | HIGH | P1 |
| TS-25/26 sidebar + navigation | HIGH | LOW | P1 |
| TS-28/29/30 context panel + jj log | HIGH | MEDIUM | P1 |
| TS-27 status bar | MEDIUM | LOW | P1 |
| TS-34/36/38/40/41/42 settings (existing surfaces) | HIGH | MEDIUM | P1 |
| TS-49–TS-57 first run | HIGH | MEDIUM | P1 |
| TS-58/60/61/62/63 editor + terminal polish | MEDIUM | MEDIUM | P1 |
| TS-14 long-session performance | HIGH | MEDIUM | P1 |
| Accessibility labels + announcements | HIGH | MEDIUM | P1 |
| DT-1/DT-2/DT-3/DT-4/DT-6 | HIGH | LOW–MEDIUM | P1 |
| TS-22 interrupt | HIGH | LOW (protocol) | P2 |
| TS-20 model switch | HIGH | LOW (protocol) | P2 |
| TS-19 queue line | MEDIUM | MEDIUM | P2 |
| TS-37 key source | MEDIUM | LOW (protocol) | P2 |
| TS-35 settings search | MEDIUM | MEDIUM | P2 |
| TS-43/44 Form/JSON + scope | HIGH (long term) | HIGH (server) | P3 |
| TS-65 presence carets | MEDIUM | HIGH (server) | P3 |
| TS-45–TS-48 config categories | MEDIUM | HIGH (server) | P3 |

---

## Competitor Feature Analysis

| Capability | OpenCode | Zed Agent Panel | Cursor Agent | Claude Code | Smutje this milestone |
|---|---|---|---|---|---|
| Streaming transcript | TUI + desktop/web | Yes, with tool indicators | Yes | Yes, terminal | Yes (TS-1) |
| Compact tool rows + expandable cards | Signature style | Tool indicators | Tool rows | Collapsed by default, `Ctrl+O` expands | Yes (TS-3/4/5) |
| Inline diff review + hunk accept/reject | Diffs in transcript; review via VCS | Yes, per-hunk + multi-buffer review | Yes, keep/reject | `/rewind` for restore, diff in editor | Yes, shared hunk state (DT-7) |
| Inline permission prompt w/ scope choices | allow once / always / reject | Allow/deny/confirm per tool permission | Auto-run policy + prompts | Modes + per-tool prompts, comment on answers | Yes, plus attribution (DT-1) |
| Queue work while running | Not a documented controller feature | Yes + "Steer" | Yes + send-now/steer | Yes + send-now + take-back | Display only (TS-19) |
| Interrupt the turn | Yes | Yes | Yes | `Esc` | **Needs protocol** (TS-22) |
| Checkpoint / rewind | `/undo`, `/redo` (git) | No rewind; worktrees for isolation | Yes, checkpoints | Yes, `/rewind` (code/conversation/summarize) | jj log + head undo (DT-4) |
| Context meter + auto-compaction | `/compact`, token display | Yes, threshold + banner | Yes | `/compact`, auto | Yes (TS-10/11) |
| Model switching | `/models`, variants | Selector + favourites, per thread | Selector | `/model`, `Alt+P` | Needs protocol (TS-20) |
| Session/thread resume | `/sessions`, `/continue` | Thread history + archive | Conversation search | `--continue`, `/resume` | Session list (TS-25) |
| Multi-device same session | No (server mode exists, not handoff) | No (collab editing, not session handoff) | Web/mobile access to cloud agents | No | **Core differentiator** (DT-1/2/12) |
| Settings scopes | JSON files, project/global | UI + JSON file | UI + rules files | 4 scopes + managed, `/config`, `/status` | Form only; scopes need server (TS-44) |
| Onboarding | `/connect` then `/models` | Quick-start path chooser | Guided account + rules | Login + first-turn tips | 5-step wizard w/ real checks (DT-11) |
| Terminal integration | TUI is the terminal | Terminal threads in panel | Yes + browser tool | `!` shell mode, background bash | Tabs + send-to-agent (TS-62/63) |
| Collaboration presence | No | Multiplayer editing (not presence-in-chat) | No | Cross-session messaging only | Not in this milestone (TS-65) |
| Accessibility | Terminal-native | Native | Native-ish | Screen-reader mode | Explicit AccessKit contract (DT-9) |

---

## Suggested Phase Grouping (for roadmap)

1. **Transcript core** — view model + markdown + ToolLine/Card/Shell/Task/Thinking/Todo on the existing event stream. Unblocks every other screen and is where the risk lives.
2. **Chat control** — composer (@files, queue line, read-only model), permission attribution, stop-gap copy changes for `!`/`esc`.
3. **Session shell** — sidebar, status bar, context panel with jj log, bottom panel, layout persistence.
4. **Agent chat focus mode** — centered column + the three true sidebar sections + live activity line.
5. **Settings (existing surfaces)** — categories, search, providers, account/devices, appearance, explicit save.
6. **First run** — wizard with the corrected step order (server → auth → provider → project → sandbox → theme).
7. **Editor/terminal polish** — hunk toolbar, hover cards, file badges, terminal tabs, send-to-agent.
8. **Accessibility + frame tests** — folded through 1–7 for labels, consolidated at the end for announcements and both-theme/phone-width coverage.

Phase 1 must land first; phases 2–4 depend on its view model, and phase 7's hunk toolbar depends on the shared `HunkStore` introduced with the ToolCard.

---

## Sources

| Source | Used for | Confidence |
|--------|----------|------------|
| `docs/ui-design.md` §1–§4.6, §6, §7, §9.1–9.6, Appendix A (repo, read today) | Required feature set, copy, layouts | HIGH |
| `.planning/PROJECT.md`, `docs/spec.md`, `docs/state.md`, `docs/decisions.md` (repo) | Scope constraint, what already exists | HIGH |
| `crates/protocol` (event/api/model/provider/sync), `bins/server/src/app.rs` routes, `bins/client/src/*` (repo, read today) | CLIENT/PROTOCOL/SERVER classification and complexity | HIGH |
| OpenCode docs — TUI, providers, permissions (opencode.ai, read 2026-11-16) | Transcript conventions, `/`/`@`/`!`, command set, provider connect, permission choices | HIGH |
| Zed docs — Agent Panel, AI Quick Start (zed.dev, read 2026-11-16) | Queue/steer, thread management, hunk review, context mentions, compaction, notifications | HIGH |
| Cursor docs — Agent overview (cursor.com, read 2026-11-16) | Checkpoints, queue/steer, side chats, conversation search, `/goal` | HIGH |
| Claude Code docs — Interactive mode, Checkpointing, Settings (code.claude.com, read 2026-11-16) | Interrupt, queue/take-back, rewind menu, four settings scopes, `/config`, permission modes | HIGH |
| Feature-weighting judgements (no primary user research this milestone) | Why a feature is table stakes vs differentiator | MEDIUM |

**Gaps to close later:** no user interviews or usage data — the table-stakes/differentiator split is inferred from competitor convergence and the product's core value. MCP/LSP status endpoints, config API shape, presence protocol and interrupt semantics all need their own design research if the roadmap promotes them.
