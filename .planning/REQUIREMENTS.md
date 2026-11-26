# Requirements: Smutje — UI Contract Milestone

**Defined:** 2026-11-16
**Core Value:** Pick up the same session on any device and keep working — same conversation, same working copy, nothing lost in the handoff.

Scope: `docs/ui-design.md` §8 steps 2, 3, 4 and 7, delivered as nine phases (typography/tokens, routing/harness, Session transcript, Session interaction, Agent chat, Settings, First run, Editor/terminal, accessibility). No protocol or backend change: every screen composes existing events and endpoints, and anything the backend cannot answer renders as an honest absence.

## v1 Requirements

### Foundation (enablers, no visible feature)

- [x] **FOUND-01**: Client navigates through a `Screen` state value and one router; Settings, Agent chat and First run are screens, not windows or dialogs
- [x] **FOUND-02**: A layout class (Desktop / Compact / Phone) is derived from width at two breakpoints and drives panel layout
- [x] **FOUND-03**: The theme exposes 400/500/700 as real font families behind `theme::text(weight, size)`; no `RichText::strong()` remains in `bins/client/src/ui`
- [x] **FOUND-04**: JetBrains Mono NL is bundled in three weights with a documented fallback chain; no Nerd Font or CJK face is bundled
- [x] **FOUND-05**: Every client colour comes from `theme::Colors`; `Color32::from_rgb` appears only in `theme.rs` and the VT100 renderer
- [x] **FOUND-06**: The spacing scale carries all thirteen §2.3 rungs and the rebuilt screens use them
- [x] **FOUND-07**: The contrast test covers every text token against every ground it is drawn on, in both themes
- [x] **FOUND-08**: Unified-diff parsing and painting live in one module consumed by the tool card, the session diff tab, the editor hunk view and the gallery
- [x] **FOUND-09**: Interactive components expose AccessKit roles and labels; icon-only buttons carry a label
- [x] **FOUND-10**: A headless harness renders a screen from fixtures at 1440×900, 1280×720, 900×900 and 390×844 in both themes
- [x] **FOUND-11**: The legacy `components.rs` helpers used by screens are retired in favour of `ui/`, with call sites migrated rather than duplicated
- [x] **FOUND-12**: The wasm build installs a panic hook and proves glyph coverage for the bundled faces

### Session view (§4.1)

- [x] **SESSION-01**: User sees live streaming text, tool rows and cards, shell blocks, thinking blocks, todo list and permission prompts, driven by the event stream
- [x] **SESSION-02**: Tool calls pair with their results in one derived stream model, including orphan results and compaction placement
- [x] **SESSION-03**: Agent prose renders as markdown for the documented subset
- [x] **SESSION-04**: User can answer a permission prompt inline, and the answered state survives history reload
- [x] **SESSION-05**: Composer supports `@` file mentions, `/` commands for client-local actions, and queues a message while the agent runs with the author shown
- [x] **SESSION-06**: The chat header reports real state (`turn N · jj <change>` from the last checkpoint) and never invents activity
- [x] **SESSION-07**: The stream sticks to the bottom only when already at the bottom, with a jump-to-latest affordance
- [x] **SESSION-08**: Context panel (Files / Diff / jj log / Todo) and bottom panel (Terminal / Problems) are resizable, collapsible and persisted per device class
- [x] **SESSION-09**: The session screen has a frame test over empty, mid-stream and permission-pending states in both themes and at phone width
- [x] **SESSION-11**: User can change the model of an existing session from the session screen; it applies to the next turn, never to a turn already running, and persists on the session

### Agent chat focus mode (§4.2)

- [x] **CHAT-01**: Focus mode renders the same stream in a compact density, centred at 880 px under a 44 px header
- [x] **CHAT-02**: The sidebar shows context usage, running-on facts and modified files; sections without backend truth say "not reported" instead of guessing
- [x] **CHAT-03**: Thinking blocks collapse automatically when the reply starts
- [x] **CHAT-04**: Focus mode shares one renderer with the session view — there is no second stream implementation
- [x] **CHAT-05**: Focus mode has a frame test covering both sidebar populated and sidebar sparse

### Settings (§4.5)

- [ ] **SETTINGS-01**: Settings is a screen with a category nav and a content column
- [x] **SETTINGS-02**: User can list, add, edit, remove and connection-test providers, including a custom provider id and base URL
- [x] **SETTINGS-03**: API keys are write-only — never echoed back — with absent / unchanged / new states and explicit save and cancel
- [ ] **SETTINGS-04**: User can choose the default and small model from the models the server reports
- [ ] **SETTINGS-05**: User can list devices and revoke one
- [ ] **SETTINGS-06**: Appearance offers theme, accent and body size, with the contrast test still passing
- [ ] **SETTINGS-07**: Settings search finds a category and label across the settings surface
- [ ] **SETTINGS-08**: Settings has a frame test covering the provider list, the expanded provider form and the appearance category

### First run (§4.6)

- [ ] **ONBOARD-01**: A five-step wizard — sign in, provider, project, sandbox, make it yours — in that order, with the project step before the sandbox step
- [ ] **ONBOARD-02**: The server URL step reports distinct DNS, TLS, wrong-path and 401 failures against `/healthz`
- [ ] **ONBOARD-03**: The provider step reuses the Settings provider form and tests the connection before continuing
- [ ] **ONBOARD-04**: The sandbox step reports only what the executor actually reports and offers the terminal probe; it never shows a fabricated success
- [ ] **ONBOARD-05**: Completion is persisted, and setup can be re-entered later from Account
- [ ] **ONBOARD-06**: Each wizard step has a frame test

### Editor and terminal (§4.3)

- [ ] **EDITOR-01**: A floating hunk toolbar shows "agent change N of M" with accept and reject over the current change
- [ ] **EDITOR-02**: Presence carets for the user and the agent are positioned from galley geometry, correct after a ligature and on a CJK line
- [ ] **EDITOR-03**: A diagnostic hover card shows message, source and honest actions
- [ ] **EDITOR-04**: The file tree shows modified/added badges and a find-file input
- [ ] **EDITOR-05**: Terminals are tabbed per terminal, and "send output to the agent" records where the output came from
- [ ] **EDITOR-06**: One presence caret over a ligature line and a CJK line is spiked before the phase's scope is fixed; if it cannot be painted reliably, the phase narrows to a read-only painted viewer and the narrowing is recorded
- [ ] **EDITOR-07**: A frame test covers the overlay geometry (caret after a ligature, caret on a CJK line)

### Accessibility and light theme (§7, §8 step 7)

- [ ] **A11Y-01**: Each screen exposes one throttled live line announcing what is happening, updated at turn boundaries
- [ ] **A11Y-02**: Permission prompts are alert dialogs inside a modal with a live region
- [ ] **A11Y-03**: Every custom-painted hit target has a role and an accessible label (top-bar toggles, executor pill, sidebar rows, jj nodes, presence carets, hunk buttons, terminal cells, diff rows)
- [ ] **A11Y-04**: Keyboard-only flows work end to end: compose and send, answer a permission, switch tabs, open the palette
- [ ] **A11Y-05**: Reduced motion is respected — animation time zero, no pulsing, no 60 Hz repaint
- [ ] **A11Y-06**: All five screens pass the both-themes, phone-width sweep, and the contrast matrix covers every new token pairing
- [ ] **A11Y-07**: A manual screen-reader pass is documented (macOS and Windows adapters; the web build stays on `web_screen_reader`)

## v2 Requirements

Deferred; tracked so they are not re-invented or faked.

### Settings and config

- **SETTINGS-09**: Form/JSON toggle with schema validation, inline errors and scope provenance — needs a config API and a schema
- **SETTINGS-10**: Provider "key source" column ("stored encrypted" vs "from env") — needs `ProviderSummary` to carry the source

### Session and chat

- **SESSION-10**: `esc` interrupts the running turn — needs a cancel route and a cancelled status
- **SESSION-11 (agent half)**: Mid-session **agent** switch — `agent` is still create-only; the model half shipped in `04-15` through the same route
- **CHAT-06**: Presence panel and carets for other participants — needs a presence channel

### Editor

- **EDITOR-08**: CRDT co-editing of open buffers — its own milestone

### Mobile

- **PHONE-01**: Phone chat (§4.7)
- **PHONE-02**: Phone diff review (§4.8)
- **PHONE-03**: Phone executor switcher (§4.9)

## Out of Scope

| Feature | Reason |
|---------|--------|
| Any new protocol or server capability | This is a client milestone; a screen that cannot be built from existing events renders an honest absence instead |
| Settings Form/JSON toggle and scope control | No config endpoint, schema or validator exists; research recommended a narrow provider-JSON slice, the user deferred all JSON editing to its own milestone |
| Presence carets and multiplayer cursors beyond self + agent | No presence channel exists; only self and agent are derivable |
| Phone screens (§4.7–§4.9) | Need the Phase 10 mobile target first |
| Executor switcher fidelity pass (§4.4) | Phase 9 shipped it functionally; scrim/dialog polish deferred |
| Spec Phase 8 (debugger), Phase 10 (mobile) | Separate milestones |
| Forge integration, backups, cost limits, notifications, plugin host, sharing, release packaging | Later milestones |
| Fabricated UI state (green sandbox dot, "listening" presence, disabled budget toggles) | A lying control is worse than an absent one |

## Traceability

The research's seven phases were split into nine at roadmap time (granularity `fine`): the foundation into tokens (1) and routing/harness (2), and Session into transcript (3) and interaction (4). Both splits are the research's own pre-authorised escape hatches; see `.planning/ROADMAP.md` → "Structural deviations from the research".

| Requirement | Phase | Status |
|-------------|-------|--------|
| FOUND-01 | Phase 2 — Routing, layout class and frame-test harness | Complete |
| FOUND-02 | Phase 2 — Routing, layout class and frame-test harness | Complete |
| FOUND-03 | Phase 1 — Typography and design tokens | Complete |
| FOUND-04 | Phase 1 — Typography and design tokens | Complete |
| FOUND-05 | Phase 1 — Typography and design tokens | Complete |
| FOUND-06 | Phase 1 — Typography and design tokens | Complete |
| FOUND-07 | Phase 1 — Typography and design tokens | Complete |
| FOUND-08 | Phase 2 — Routing, layout class and frame-test harness | Complete |
| FOUND-09 | Phase 2 — Routing, layout class and frame-test harness | Complete |
| FOUND-10 | Phase 2 — Routing, layout class and frame-test harness | Complete |
| FOUND-11 | Phase 2 — Routing, layout class and frame-test harness | Complete |
| FOUND-12 | Phase 1 — Typography and design tokens | Complete |
| SESSION-01 | Phase 3 — Session transcript | Complete |
| SESSION-02 | Phase 3 — Session transcript | Complete |
| SESSION-03 | Phase 3 — Session transcript | Complete |
| SESSION-04 | Phase 4 — Session interaction and shell | Complete |
| SESSION-05 | Phase 4 — Session interaction and shell | Complete |
| SESSION-06 | Phase 3 — Session transcript | Complete |
| SESSION-07 | Phase 3 — Session transcript | Complete |
| SESSION-08 | Phase 4 — Session interaction and shell | Complete |
| SESSION-09 | Phase 4 — Session interaction and shell | Complete |
| SESSION-11 | Phase 4 — Session interaction and shell (inserted 04-15) | Complete |
| CHAT-01 | Phase 5 — Agent chat focus mode | Complete |
| CHAT-02 | Phase 5 — Agent chat focus mode | Complete |
| CHAT-03 | Phase 5 — Agent chat focus mode | Complete |
| CHAT-04 | Phase 5 — Agent chat focus mode | Complete |
| CHAT-05 | Phase 5 — Agent chat focus mode | Complete |
| SETTINGS-01 | Phase 6 — Settings | Pending |
| SETTINGS-02 | Phase 6 — Settings | Complete |
| SETTINGS-03 | Phase 6 — Settings | Complete |
| SETTINGS-04 | Phase 6 — Settings | Pending |
| SETTINGS-05 | Phase 6 — Settings | Pending |
| SETTINGS-06 | Phase 6 — Settings | Pending |
| SETTINGS-07 | Phase 6 — Settings | Pending |
| SETTINGS-08 | Phase 6 — Settings | Pending |
| ONBOARD-01 | Phase 7 — First run | Pending |
| ONBOARD-02 | Phase 7 — First run | Pending |
| ONBOARD-03 | Phase 7 — First run | Pending |
| ONBOARD-04 | Phase 7 — First run | Pending |
| ONBOARD-05 | Phase 7 — First run | Pending |
| ONBOARD-06 | Phase 7 — First run | Pending |
| EDITOR-01 | Phase 8 — Editor and terminal | Pending |
| EDITOR-02 | Phase 8 — Editor and terminal | Pending |
| EDITOR-03 | Phase 8 — Editor and terminal | Pending |
| EDITOR-04 | Phase 8 — Editor and terminal | Pending |
| EDITOR-05 | Phase 8 — Editor and terminal | Pending |
| EDITOR-06 | Phase 8 — Editor and terminal | Pending |
| EDITOR-07 | Phase 8 — Editor and terminal | Pending |
| A11Y-01 | Phase 9 — Accessibility and the both-theme sweep | Pending |
| A11Y-02 | Phase 9 — Accessibility and the both-theme sweep | Pending |
| A11Y-03 | Phase 9 — Accessibility and the both-theme sweep | Pending |
| A11Y-04 | Phase 9 — Accessibility and the both-theme sweep | Pending |
| A11Y-05 | Phase 9 — Accessibility and the both-theme sweep | Pending |
| A11Y-06 | Phase 9 — Accessibility and the both-theme sweep | Pending |
| A11Y-07 | Phase 9 — Accessibility and the both-theme sweep | Pending |

**Coverage:**
- v1 requirements: 54 total
- Mapped to phases: 54
- Unmapped: 0
- Phases: 9 (foundation ×2, screens ×6, consolidation ×1)

---
*Requirements defined: 2026-11-16*
*Last updated: 2026-11-16 after research synthesis*
