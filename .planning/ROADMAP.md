<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# Roadmap: Smutje

## Overview

Nine phases that finish `docs/ui-design.md` §8 steps 2, 3, 4 and 7 by composing an already-complete component library onto an already-complete event stream. Two phases buy the seams every screen depends on (a type scale that does not flatten, a complete colour set, one router, one diff model, one frame-test harness, an accessibility-carrying component contract); six phases rebuild or build the screens in dependency order (Session transcript, Session interaction, Agent chat, Settings, First run, Editor/terminal); one phase consolidates accessibility, reduced motion and the both-theme sweep. No protocol or server work **except one inserted exception**: `04-15` adds the session-model write path, because the composer's model button already shipped as a control that reported an action nobody handled — an honest absence was not on offer without deleting the button. Every other screen composes events and endpoints that exist today, and anything the backend cannot answer renders as an honest absence rather than a control that lies.

**Milestone:** UI contract — `docs/ui-design.md` §8 steps 2, 3, 4, 7. Brownfield client rebuild; foundation already shipped through spec phase 9.

### Structural deviations from the research

- **Nine phases, not the research's seven** (granularity `fine` asks for 8–12). Two splits, both explicitly pre-authorised by the research rather than invented here:
  - **Foundation A and B** — the research's own escape hatch: "if the foundation phase starts pulling in screen work, split it (fonts+tokens) from (routing+harness)". Phase 1 is what makes text and colour correct in every later screen; Phase 2 is what makes screens routable, testable and accessibility-bearing. Both stay ahead of the first rebuilt screen, so nothing lands on the wrong side of the seam.
  - **Session transcript (Phase 3) and Session interaction (Phase 4)** — the largest requirement group (nine). Phase 3 delivers the derived stream model and the read side; Phase 4 adds the authoring and shell side (composer, permission answering, panels, acceptance test). The composer is still built inside the Session work, as D8 requires; it is not a standalone phase with no screen to test.
- Nothing else is split. Settings, First run, Editor/terminal and Accessibility stay single phases because the research fixes their internal order for good reasons (§4.6 step 2 *is* the Settings provider form; the editor consumes three earlier exports and nothing consumes it; the announcement policy cannot be written before all five screens exist).
- **Numbering caveat:** these phase numbers are GSD-milestone-scoped and start at 1. They are unrelated to the spec phases 1–9 recorded in `docs/progress.md`, which are already shipped. Where both need to be named, the spec phases are written as "spec phase N".
- **Plan budget:** every phase is expected to decompose into roughly 5–10 plans. `TBD` below is deliberate — plan-phase decides the split once it reads the phase.
- **Acceptance pattern, identical in every screen phase:** a headless egui frame test over representative states × both themes × phone width, plus a manual pass on desktop **and** browser.

## Phases

- [x] **Phase 1: Typography and design tokens** - Real 400/500/700 faces, a complete colour set and the thirteen-rung spacing scale, proven in both themes (completed 2026-11-17)
- [x] **Phase 2: Routing, layout class and frame-test harness** - One router, three layout classes, one diff model and a harness that can see a wrong screen (completed 2026-11-17)
- [x] **Phase 3: Session transcript** - The live turn: streaming text, tool rows and cards, markdown, honest header, state-aware scroll (completed 2026-11-18)
- [x] **Phase 4: Session interaction and shell** - Composer, inline permission answers, resizable panels, and the session frame test (completed 2026-11-20)
- [x] **Phase 5: Agent chat focus mode** - The same stream at compact density under a 44 px header, with a sidebar that only says what it knows (completed 2026-11-21)
- [ ] **Phase 6: Settings** - Provider, model, device and appearance forms over the endpoints that exist
- [ ] **Phase 7: First run** - The five-step wizard that proves server, provider, project and sandbox before the first prompt
- [ ] **Phase 8: Editor and terminal** - Presence carets, hunk toolbar, hover cards, terminal tabs, send-output-to-agent — behind a spike
- [ ] **Phase 9: Accessibility and the both-theme sweep** - Live regions, alert dialogs, keyboard-only flows, reduced motion, screen-reader evidence

## Phase Details

### Phase 1: Typography and design tokens
**Goal**: Every later screen inherits a real three-weight type scale, a complete colour token set and the full spacing scale, in both themes — so layout work is never fighting flat text or a hardcoded colour.
**Mode:** mvp
**Depends on**: Nothing (first phase)
**Requirements**: FOUND-03, FOUND-04, FOUND-05, FOUND-06, FOUND-07, FOUND-12
**Success Criteria** (what must be TRUE):
  1. A section label and the wordmark are visibly heavier than body text — three distinct weights, not one weight at three brightnesses — and a bold run inside a fixed-height row does not clip.
  2. Switching theme recolours every surface, including the task-card marker and the mode-toggle ground that are hardcoded today, with nothing left outside `theme::Colors`.
  3. The contrast matrix passes for every text token against every ground it is drawn on, in both themes, including the tokens added this phase.
  4. The bundled faces cover the fixture strings (letters, arrows, ticks, CJK, emoji) on both native and wasm, and a wasm panic leaves a diagnosable canvas instead of a blank one.
  5. The gallery still renders correctly in both themes at 1440 and 390 with the new metrics — no regression from the type and spacing change.
**Plans:** 8/8 plans complete
Plans:
**Wave 1**
- [x] 01-01-PLAN.md — Bundle the four JetBrains Mono NL faces, the weight families and the role ramp, proven end to end in the gallery

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 01-02-PLAN.md — Migrate every `ui/` weight call site onto roles and forbid `strong()` with a source scan

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 01-03-PLAN.md — Three measured accent swatches, the corrected palette, the phone step and the applied-theme key
- [x] 01-05-PLAN.md — Remove the two orphan colours and enforce FOUND-05 with a source scan

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 01-04-PLAN.md — The contrast matrix as a declared-grounds table with a completeness assertion

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 01-06-PLAN.md — The thirteen-rung spacing scale, the closed §2.3 table and the value-preserving rename

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 01-07-PLAN.md — The glyph probe, the wasm panic `<pre>` and the uncovered-glyph swap

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 01-08-PLAN.md — The four-case gallery pass, the measured wasm cost, the docs and `SKELETON.md`
**UI hint**: yes
**Notes**: JetBrains Mono **NL** faces only (no ligatures this milestone; a later swap is an asset change plus an overlay-test re-run). No CJK face and no Nerd Font symbols bundled — the `has_glyphs` test decides whether the browser gap is real, with a subset CJK face pre-authorised as the contingency. Decide the accent question here: either a runtime `Colors::with_accent` with an explicit `is_dark` flag and a three-swatch contrast loop, or "accent fixed this milestone" recorded. Record in `docs/decisions.md`: §2.2 shaping correction (harfrust, no cosmic-text/parley), no Nerd Font, NL faces, accent scope, and the measured font-size cost.

### Phase 2: Routing, layout class and frame-test harness
**Goal**: Every destination is a screen behind one router, width collapses to exactly three layout classes, diffs have one row model, and a headless frame test can fail a screen that draws the wrong thing.
**Mode:** mvp
**Depends on**: Phase 1
**Requirements**: FOUND-01, FOUND-02, FOUND-08, FOUND-09, FOUND-10, FOUND-11
**Success Criteria** (what must be TRUE):
  1. Navigating to Settings, Agent chat or First run replaces the whole screen — no destination floats as a window or dialog over a still-streaming session — and returning restores the previous screen with its state intact.
  2. Resizing the window resolves to exactly one of Desktop / Compact / Phone, and the panels reflow at ~900 and ~600 instead of at today's six different thresholds.
  3. A frame test that renders an empty screen fails, so no screen can pass acceptance by drawing nothing.
  4. Every interactive component in the gallery exposes a role and a label, and its accessibility check stays on: an icon-only button and a selected tab are both discoverable and operable by keyboard.
  5. The tool card, the session diff tab, the editor hunk view and the gallery paint diffs from the same module, and a rebuilt screen imports only `ui::` — no second component vocabulary survives.
**Plans**: 10/10 plans complete
Plans:
**Wave 1**
- [x] 02-01-PLAN.md — The router, the harness and one routed Settings screen, proven by a frame test that can fail a blank frame

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 02-02-PLAN.md — All five routes, the breadcrumb as the only back path, and Esc that dismisses without navigating

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 02-03-PLAN.md — The layout class drives panel mounting at 900/600, with the Compact strip and its overlay

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 02-04-PLAN.md — `ui/diff.rs` as the one parser and painter, five call sites repointed, the gallery drawing from it

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 02-05-PLAN.md — The editor's hunk view reads the same rows, with the hunk-count equality pinned
- [x] 02-06-PLAN.md — AccessKit roles and labels in the constructors, with the icon button and selected tab keyboard-proven

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 02-07-PLAN.md — The 40-case matrix: five screens × four sizes × two themes, with a floor the shell cannot satisfy

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 02-08-PLAN.md — `ui/text.rs` and the three duplicate helpers retired

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 02-09-PLAN.md — `hint`, the button constructors and the banners move to `ui/primitives`

**Wave 9** *(blocked on Wave 8 completion)*
- [x] 02-10-PLAN.md — The last helpers move, `components.rs` is deleted, and the source scan makes it permanent
**UI hint**: yes
**Notes**: `ui/test_harness.rs` must be a `#[cfg(test)] pub(crate) mod` inside the bin crate (`bins/client` declares only `[[bin]]`). The `Screen` enum lands here with all five routes; `Dialog::Settings` is deleted in Phase 6 when the screen it duplicates exists. Record in `docs/decisions.md`: §7 `Panel`/`show_collapsible`/`corner_radius`/`egui::Modal`, and that collapsing six thresholds to 900/600 moves today's 720 boundary (user-visible; manual pass at 700–900 px).

### Phase 3: Session transcript
**Goal**: A user watching a turn sees the conversation as it happens — streamed prose, tools pairing with their results, and a header that reports the real turn instead of inventing activity.
**Mode:** mvp
**Depends on**: Phase 2
**Requirements**: SESSION-01, SESSION-02, SESSION-03, SESSION-06, SESSION-07
**Success Criteria** (what must be TRUE):
  1. While a turn runs, assistant text streams in and each tool call appears as a compact row that resolves into a card or shell block with its result, with no reload.
  2. A session opened mid-turn, after a compaction, or with a tool result whose call is missing still reads in the right order, with the orphan and the compaction marker in their real places.
  3. Agent prose renders as markdown for the documented subset — paragraphs, lists, inline code, fenced code with syntax colour, links, blockquotes — and an unsupported block renders as preformatted text rather than disappearing.
  4. The header reports `turn N · jj <change>` from the last checkpoint and shows no activity when the session is idle.
  5. The transcript follows new output only while the user is already at the bottom, and otherwise offers a jump-to-latest control that does not yank the view.
**Plans**: 8/8 plans complete
Plans:
**Wave 1**
- [x] 03-01-PLAN.md — `chat_stream::items` and the transcript painting those items through the shipped components, proven by a frame test that fails on an empty or misordered list

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 03-02-PLAN.md — The hand-rolled markdown subset with a total preformatted fallback, coloured fences and one syntax-colour table
- [x] 03-03-PLAN.md — The compaction anchor, merge-by-id at commit, and the `compacted`/`orphan_result`/`diff_card` fixtures
- [x] 03-06-PLAN.md — `ContextTab::Todo` and the todo panel, so the list is chrome rather than a scrolling row

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 03-04-PLAN.md — The marker item declared and painted in place (in one task, so every wave compiles), the orphan card, the compaction banner and transcript todo list removed

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 03-05-PLAN.md — `turn N · jj <change>` from the last checkpoint, an honest streaming predicate, and one change-id truncation

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 03-07-PLAN.md — The salted sticky transcript, the at-bottom verdict and a jump-to-latest control, with a wheel the harness can send

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 03-08-PLAN.md — The two composer copy fixes, the phase's eight decision entries, and the full gate
**UI hint**: yes
**Notes**: `chat_stream::items(&SessionState) -> Vec<StreamItem>` is the phase's real deliverable — pure, unit-tested, and the single mapping from protocol parts to components. Focus mode consumes it in Phase 5 and must never fork it. Copy fixes land here: no `esc interrupt` hint, no `!` advertisement.

### Phase 4: Session interaction and shell
**Goal**: The session screen becomes usable rather than readable — a user can answer a permission, send and queue a message, and arrange the panels they need.
**Mode:** mvp
**Depends on**: Phase 3
**Requirements**: SESSION-04, SESSION-05, SESSION-08, SESSION-09, SESSION-11
**Success Criteria** (what must be TRUE):
  1. A user answers a permission prompt inline; the resolved prompt shows who decided, and reloading the session's history keeps it answered rather than asking again.
  2. The composer sends on Enter, inserts a newline on Shift+Enter, offers `@` file mentions through a keyboard-navigable popup and `/` for client-local actions only, queues a message while the agent runs with its author shown, and keeps a draft per session.
  3. The context panel (Files / Diff / jj log / Todo) and the bottom panel (Terminal / Problems) resize, collapse, and come back at the same size after a restart on the same device class.
  4. The session screen draws in both themes at 1440×900 and at 390×844 with the composer above the status bar, and empty, mid-stream and permission-pending states all render legibly.
  5. At phone width every hit target still meets the minimum touch size and nothing overlaps the composer.
  6. A user can set the model for an existing session from the session screen; it applies to the next turn (never to a turn already running), persists on the session, and reaches every controller through `SessionUpdated`.
**Plans**: 9/9 plans executed, plus gap closure 04-10…04-14, the inserted 04-15 and wave-2 gap closure 04-16
Plans:
**Wave 1**
- [x] 04-01-PLAN.md — A permission answered inline settles its card: the fold, the component's four status arms, and one frame test that clicks and then finds no button

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 04-02-PLAN.md — The harness gains modifiers, text, drag and rectangles, with drag proved on the shell's own splitter

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 04-03-PLAN.md — The composer's exact key decision and egui's own completion popup, over the loaded tree and the palette's command list

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 04-04-PLAN.md — One composer on the session screen, a draft per session, and a client-side queue flushed after the turn

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 04-05-PLAN.md — `FocusRequest { target, token }`, a composer-scoped submit shortcut, and two mounted session views proved independent
- [x] 04-06-PLAN.md — Panel geometry persisted per device class, the 168/230 terminal heights, and a class that can salt an id

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 04-07-PLAN.md — The panels mount with class- and role-salted ids, remember their size and their collapse, and gain an honest Terminal|Problems pair

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 04-08-PLAN.md — The 44 px phone floor from one theme step, every control that bypasses it, and the walk that proves it

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 04-09-PLAN.md — The seven-state session matrix at both sizes, the phase's nine decisions, and the gate

**Gap closure** *(from `04-UAT.md` — 2 blockers, tests 12 and 13)*
- [x] 04-10-PLAN.md — Open on a conversation row opens that session (gap 1; pre-existing since spec phase 6, `6af4d84`)
- [x] 04-11-PLAN.md — A new session is idle by construction and by default (gap 2; introduced by plan 04-04)
- [x] 04-12-PLAN.md — An accepted turn is marked active before it starts (gap 2)
- [x] 04-13-PLAN.md — A restart heals sessions left mid-turn, and never a device-assigned one (gap 2)
- [x] 04-14-PLAN.md — Both invariants recorded, and the phase gate

**Inserted** *(user-requested, pulling `SESSION-11` forward from the v1.x backlog)*
- [x] 04-15-PLAN.md — Set the model in a running session: the `PATCH /sessions/{id}` write path and the picker behind the composer's dead model button

**Gap closure, wave 2** *(from `04-VERIFICATION.md` — 4 remaining must-haves)*
- [x] 04-16-PLAN.md — The four verification gaps: the seven-tab phone floor, the panel write-back clamp gate, the permission event authority and the queue arm-and-hold
**UI hint**: yes
**Notes**: Correct the terminal height to the design's 168 (session) / 230 (editor) from today's 280 and record it. Ids must be salted by screen from this phase on — two mounted chat screens must not share a scroll offset or a composer focus. `FocusRequest { target, token }` replaces the single `focus_composer` bool; the global Cmd/Ctrl+Enter path becomes composer-scoped.

### Phase 5: Agent chat focus mode
**Goal**: A user can drop the surrounding chrome and work in a narrow, centred conversation whose sidebar tells them only what the system actually knows.
**Mode:** mvp
**Depends on**: Phase 4
**Requirements**: CHAT-01, CHAT-02, CHAT-03, CHAT-04, CHAT-05
**Success Criteria** (what must be TRUE):
  1. Focus mode shows the same conversation at compact density, centred at 880 px under a 44 px header, with the same tool rows, markdown and permission prompts as the session screen.
  2. The sidebar reports context usage, what the turn is running on, and the modified files; any section the backend cannot answer says "not reported" rather than showing a plausible number.
  3. A thinking block collapses on its own when the answer starts, and stays open when the user opened it.
  4. A message sent in focus mode appears in the session screen (and vice versa) with no second renderer behind it — one stream implementation serves both.
  5. Both a populated and a sparse sidebar draw correctly in both themes and at phone width.
**Plans**: 7 plans

**Wave 1**
- [x] 05-01-PLAN.md — The route, one painter at two densities, the collapsed tool row, the exit pair, the shell chrome it must not paint and the live status line

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 05-02-PLAN.md — The 44 px header's one honest figure and the five-section sidebar, at desktop and stacked
- [x] 05-03-PLAN.md — Thinking collapses when the answer starts and stays open once the user opens it, per part, in memory

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 05-04-PLAN.md — The populated and sparse focus fixtures, the eight-pass sidebar matrix and the one-renderer proofs

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 05-05-PLAN.md — The phone floor walk over the focus route, the compressed header and the pinned composer

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 05-06-PLAN.md — The gate, the nine decisions (including D-56, the status line and its honest source) and the acceptance table

**Gap closure** *(from `05-VERIFICATION.md` — 26/27)*
- [x] 05-07-PLAN.md — The context figure measures the last call, not the session: cumulative usage divided by one model's window printed `usage(A) / window(B)` after a model switch
**UI hint**: yes
**Notes**: This phase is a recomposition of Phase 3/4's exports, not new rendering. If it starts needing a second message walk, stop — that is the failure this phase exists to prevent.

### Phase 6: Settings
**Goal**: A user can manage providers, models, devices and appearance as a real settings screen over the endpoints that exist — and sees an honest absence where the surface has no data.
**Mode:** mvp
**Depends on**: Phase 2
**Requirements**: SETTINGS-01, SETTINGS-02, SETTINGS-03, SETTINGS-04, SETTINGS-05, SETTINGS-06, SETTINGS-07, SETTINGS-08
**Success Criteria** (what must be TRUE):
  1. Settings opens as a full screen with a category nav and a content column, and searching for a label finds the category and lands on it.
  2. A user can add a provider — including a custom id and base URL — test its connection, edit it and remove it, and the list shows the status the server actually reports.
  3. An API key is write-only: an existing key reads as "unchanged" and is never echoed back, and save and cancel are explicit with dirty state visible.
  4. A user can choose the default and small model from what the server reports, list devices and revoke one, and change theme, accent and body size with the contrast test still passing.
  5. The provider list, the expanded provider form and the appearance category draw in both themes at phone width, and every other §4.5 category reads as server-managed instead of offering a control that does nothing.
**Plans**: TBD — except provider management, which landed ahead of the phase
**Landed so far**: SETTINGS-02 and SETTINGS-03 (add/edit/delete/test of user providers,
write-only keys) in `b3b379d`. Remaining: default/small model, devices, appearance,
search and the frame matrix.
**UI hint**: yes
**Notes**: The provider form is exported here for Phase 7 to reuse verbatim — building it twice is the alternative. Secret field is three-state (`Absent | Unchanged | New`). `PROJECT.md` is already amended: Settings is forms only, and **no JSON view ships in this milestone** — the Form/JSON toggle, schema validation and scope provenance are deferred with the config API they need. Record in `docs/decisions.md` that providers are form-only, that the write target is shown as a fact rather than a scope control, and that a disabled-looking or fake JSON tab is out of bounds.

### Phase 7: First run
**Goal**: A new user reaches a working session through five ordered steps, and every failure is named accurately enough to fix.
**Mode:** mvp
**Depends on**: Phase 6
**Requirements**: ONBOARD-01, ONBOARD-02, ONBOARD-03, ONBOARD-04, ONBOARD-05, ONBOARD-06
**Success Criteria** (what must be TRUE):
  1. A fresh client walks five steps in order — sign in, provider, project, sandbox, make it yours — with the project step before the sandbox step, and any step can be skipped and returned to.
  2. The server step reports distinct DNS, TLS, wrong-path and 401 failures against `/healthz` instead of one generic error.
  3. The provider step reuses the Settings provider form and tests the connection before letting the user continue.
  4. The sandbox step reports only what the executor reports and offers the terminal probe; it never shows a success state the system has not produced.
  5. Completion is remembered across restarts, setup can be re-run from Account, and each step draws in both themes at phone width.
**Plans**: TBD
**UI hint**: yes
**Notes**: The step order in the design is corrected (provider → **project** → sandbox): the terminal route needs a project before it can prove the sandbox. Route is derived once per frame from `(is_authed, onboarding_complete, projects.is_empty())`, not bolted onto the login path. `Persisted` gains `onboarding_complete` / `onboarding_step` with a frozen-blob test parsing a checked-in previous-release JSON.

### Phase 8: Editor and terminal
**Goal**: The editor stops being a text box with an agent beside it — changes are reviewable in place, a diagnostic says what it is, and terminal output can become conversation input.
**Mode:** mvp
**Depends on**: Phase 4
**Requirements**: EDITOR-01, EDITOR-02, EDITOR-03, EDITOR-04, EDITOR-05, EDITOR-06, EDITOR-07
**Success Criteria** (what must be TRUE):
  1. The spike is answered before scope is fixed: one presence caret painted from galley geometry is placed correctly over a ligature line and over a CJK line, or the phase is narrowed to a read-only painted viewer with the narrowing recorded.
  2. A floating hunk toolbar reads "agent change N of M" over the current change with accept and reject, reading the same hunk store as the chat tool card so the two never disagree.
  3. A diagnostic hover card shows the message, its source, and only actions that exist.
  4. The file tree shows modified and added badges and offers find-file; terminals are tabbed per terminal; "send output to the agent" puts the output in the composer with its origin recorded.
  5. The overlay geometry frame test passes for a caret after a ligature, a caret on a CJK line, the hunk band and the current-line highlight — all inside the text clip rect.
**Plans**: TBD
**UI hint**: yes
**Notes**: **Spike gate — do not plan this phase's remaining scope before it clears.** The spike decides between (a) carets plus wavy underlines and (b) a read-only painted viewer for hunk review. Record the outcome in `docs/decisions.md` and amend this phase here rather than carrying an unresolved scope forward. Geometry comes from `TextEditOutput`, never column arithmetic; a wrap-or-horizontal-scroll choice must be written down; no CRDT badge (`AF-10`).

### Phase 9: Accessibility and the both-theme sweep
**Goal**: The primary flows are operable without a mouse and announced to a screen reader, and every screen is verified in both themes at phone width — the last half of §7 and §8 step 7.
**Mode:** mvp
**Depends on**: Phase 8
**Requirements**: A11Y-01, A11Y-02, A11Y-03, A11Y-04, A11Y-05, A11Y-06, A11Y-07
**Success Criteria** (what must be TRUE):
  1. Each screen announces what is happening on one throttled live line, updated at turn boundaries ("finished · 3 tools, 1 file changed"), never per token.
  2. A permission prompt is an alert dialog inside a modal with a live region, so it is announced and focus is trapped.
  3. Every custom-painted hit target — top-bar toggles, executor pill, sidebar rows, jj nodes, presence carets, hunk buttons, terminal cells, diff rows — has a role and a label.
  4. A keyboard-only user can compose and send, answer a permission, switch tabs and open the palette end to end, with no mouse event involved.
  5. Reduced motion is honoured (zero animation time, no pulsing, no 60 Hz repaint), all five screens pass the both-themes phone-width sweep with the contrast matrix covering every new pairing, and a screen-reader pass on macOS or Windows is written down with the web build on `web_screen_reader`.
**Plans**: TBD
**UI hint**: yes
**Notes**: Labels and roles were added inside each screen phase; this phase adds the announcement policy and the cross-screen evidence, not a retrofit. CI can only prove that a labelled status node exists — the AT-SPI behaviour needs the manual pass, and a Linux dev box cannot verify it.

## Progress

**Execution Order:**
Phases execute in numeric order: 1 → 2 → 3 → 4 → 5 → 6 → 7 → 8 → 9

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 1. Typography and design tokens | 8/8 | Complete    | 2026-11-17 |
| 2. Routing, layout class and frame-test harness | 10/10 | Complete    | 2026-11-17 |
| 3. Session transcript | 8/8 | Complete    | 2026-11-18 |
| 4. Session interaction and shell | 16/16 | Complete    | 2026-11-20 |
| 5. Agent chat focus mode | 7/7 | Complete    | 2026-11-21 |
| 6. Settings | 0/TBD | Not started | - |
| 7. First run | 0/TBD | Not started | - |
| 8. Editor and terminal | 0/TBD | Not started | - |
| 9. Accessibility and the both-theme sweep | 0/TBD | Not started | - |

## Backlog (post-milestone)

Not phases. Parked here so they are not re-invented or faked inside one.

- **First v1.x protocol batch:** mid-session **agent** switch (the model half shipped in `04-15` via `PATCH /sessions/{id}`), provider key-source field. Each is copy-edited out of this milestone instead.
- **Settings milestone:** Form/JSON toggle with schema validation, inline errors and scope provenance — needs a config API, a schema and a validator.
- **Editor:** CRDT co-editing of open buffers.
- **Mobile:** phone chat, phone diff review, phone executor switcher (§4.7–§4.9, after spec phase 10).
- **Session/chat:** presence panel and carets for other participants (needs a presence channel).
