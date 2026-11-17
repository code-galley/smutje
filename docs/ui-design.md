<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Smutje UI Design Handoff

This file describes the Smutje client UI so a coding agent can build it in Rust with egui/eframe. It complements `docs/spec.md` (product and architecture) and `AGENTS.md` (working rules).

Source of truth for visuals: the "Smutje App Design" and "Smutje Logo" design canvases. Where this file and the canvases differ, this file wins for implementation details; the canvases win for look.

---

## 1. Design principles

- Hybrid of terminal and GUI: monospace-first, dense, keyboard-driven, but with real panels, rounded cards, and touch support.
- The agent view is modeled on OpenCode: tool calls as compact lines, edits as inline diffs, todos as a checklist, agent/mode and model always visible.
- One accent color (rust) marks the agent, the active selection, and primary actions. Everything else is navy greys.
- Colour is never the only signal: diff lines also carry `+` / `−`, status dots also carry a word ("online", "offline").
- Every screen works with keyboard alone and with a screen reader (AccessKit).

---

## 2. Theme tokens

Default theme is dark ("Galley Night"). A light theme must exist with the same token names (see 2.4). Themes are loaded from OpenCode's JSON theme format; these tokens map onto it.

### 2.1 Colours (dark)

| Token | Hex | Use |
|---|---|---|
| `bg.app` | `#0B1222` | Window background, editor background, main chat area |
| `bg.panel` | `#111A2E` | Top bar, sidebars, status bar, cards, tool cards |
| `bg.raised` | `#18233B` | Selected list item, inputs on panels, buttons on panels |
| `bg.terminal` | `#0E1628` | Terminal panels, shell output blocks |
| `bg.muted` | `#141E33` | Expanded forms, skeleton placeholders |
| `border` | `#26324D` | Panel dividers, card borders |
| `border.strong` | `#33405F` | Input borders, secondary button borders |
| `text` | `#ECE8DF` | Primary text |
| `text.muted` | `#AEB7CB` | Secondary text, labels, metadata |
| `text.faint` | `#8E98AE` | Disabled, offline, dimmed reasoning |
| `accent` | `#E06A34` | Agent, active tab underline, primary buttons, prompt symbol |
| `accent.tint` | `#22170F` | Background of accent-bordered cards (permission prompt, selected executor) |
| `accent.tint.text` | `#E3C3B3` | Secondary text on `accent.tint` |
| `accent.on` | `#0B1222` | Text on accent-filled buttons |
| `success` | `#74C69D` | Online dots, passing tests, `+` counts |
| `success.bg` | `#17352A` | Added diff lines |
| `success.fg` | `#A8E6C3` | Text on added diff lines |
| `success.button` | `#1F4D38` / text `#C9F2DA` | Accept buttons |
| `danger` | `#F08A80` | `−` counts |
| `danger.bg` | `#3A1F22` | Removed diff lines |
| `danger.fg` | `#F7B5AE` | Text on removed diff lines, Deny/Reject text |
| `danger.border` | `#5A3A3A` | Reject button border |
| `warning` | `#E9C46A` | LSP warnings, modified-file marker `M` |
| `info` | `#9DBBFF` on `#1D2A45` | Tool tag chips (`read`, `edit`, `bash`) |
| `user.bubble` | `#1D2A45` | User message bubble on phone |
| `user.bar` | `#7AA7FF` | 3 px inset bar on user messages in agent chat |

Presence colours (one per participant, assigned in join order): `#3B5BA9`, `#2F7D6B` (cursor `#3FB59A`), then reuse categorical colours. The agent is always `accent`.

Syntax highlighting (dark): keyword `#C792EA`, type `#7AA7FF`, function `#F2D07A`, number `#E9C46A`, string `#74C69D`, comment `#8A93A8`, line numbers `#8591AC`, current line `#131D33`.

#### Accent swatches

The accent is user-configurable, with three named swatches — Rust (the default), Ember and Clay. Each carries its own four accent fields per theme. Rust is field-identical to the rows above and to §2.4's light palette, so the default theme is unchanged.

| Swatch | Theme | `accent` | `accent.tint` | `accent.tint.text` | `accent.on` |
|---|---|---|---|---|---|
| Rust | dark | `#E06A34` | `#22170F` | `#E3C3B3` | `#0B1222` |
| Rust | light | `#B7410E` | `#FBEDE4` | `#8A3A17` | `#FFFFFF` |
| Ember | dark | `#F08A4B` | `#2A1A10` | `#F3C9B0` | `#0B1222` |
| Ember | light | `#A84418` † | `#FBEEE2` | `#7A3010` | `#FFFFFF` |
| Clay | dark | `#D96A38` † | `#2A160C` | `#F0C4AD` | `#0B1222` |
| Clay | light | `#9C4418` † | `#FAEDE0` | `#762F0D` | `#FFFFFF` |

† Corrected from the canvas to clear 4.5:1: Ember's light accent replaces `#F08A4B`, and Clay's replaces `#C9562A` in both columns. Every value in the table was measured against all four text grounds (`bg.app`, `bg.panel`, `bg.raised`, `bg.terminal`) and clears 4.5:1 in its theme; the two failing design hexes are replaced, not shipped. `accent.on` is picked by rule — whichever of the theme's `bg.app` and white clears 4.5:1 on that accent — and then pinned per (swatch, theme), so a wrong constant fails a test instead of being recomputed per frame.

Syntax and presence colours do not follow the accent: syntax keeps its own palette and the agent's presence is always `accent`.

### 2.2 Typography

**Font.** JetBrains Mono, bundled as four static NL faces — Regular (400), Medium (500), Bold (700) and Italic — each compiled in with `include_bytes!`, with `OFL.txt` beside them in `assets/fonts/`. egui 0.37's `FontId` has no weight field, so each weight is its own named family. Regular alone leads `Proportional` and `Monospace`, because all four faces cover the same codepoints and any other order would hide the chain behind the head. Every named family repeats the complete fallback chain behind its own face: egui's own `Hack`, `Ubuntu-Light` and `egui-icons`, then the platform font provider on native or the browser's glyph rasterizer on web. There is **no Nerd Font and no bundled emoji or CJK face**; subsetting the four faces is a recorded later optimisation with its own recipe, not part of this design. The terminal's own font-size preference sizes a character grid and stays outside this ramp.

**Shaping.** Ligatures and complex shaping are met by the framework: epaint 0.37 already shapes with harfrust, so no shaping library is integrated on top of egui and cosmic-text and parley are not needed. (Earlier revisions of this document asked for one of them; that requirement is satisfied by egui itself.)

**Roles.** Call sites name a role from this closed table, never a size. Every figure is a projection of the 13 px default body: one body-size preference in the 11–16 range scales the whole ramp proportionally, and phone adds one point on top of it — phone body is 14 px at the default. Nothing else sizes text.

| Role | Default size (logical px) | Ratio of 13 | Line-height ratio | Letter spacing |
|---|---|---|---|---|
| label | 11 | 11/13 | 1.6 | 1 px |
| meta | 11 | 11/13 | 1.6 | 0 |
| code | 12 | 12/13 | 1.7 | 0 |
| body | 13 | 1 | 1.6 | 0 |
| wordmark | 16 | 16/13 | 1.6 | 0 |
| dialog title | 18 | 18/13 | 1.6 | 0 |
| page title | 20 | 20/13 | 1.6 | 0 |
| hero | 24 | 24/13 | 1.6 | 0 |

Line heights are ratios of each role's own size, so a bold run in a fixed-height row cannot clip. Terminal output and diffs use the `code` role at 1.7. The editor's 24 px line is the one fixed line box: it is 24/13 ≈ 1.85 of the base and applies per call site rather than as a role.

**Section labels** are the `label` role: 11 px, uppercase, 1 px letter-spacing, `text.muted` (e.g. "PROJECTS", "CONTEXT"). Fixed chrome heights (top bar 48, status bar 30) stay fixed and do not scale.

### 2.3 Spacing, radius, sizes

- Spacing scale: 2, 4, 6, 8, 10, 12, 14, 16, 20, 24, 32, 40, 48 — the **closed set**, exposed as `P2`…`P48` named by their point value. The semantic names (`XXS`/`XS`/`SM`/`MD`/`LG`/`XL`) are gone, so a call site reads the same number this table prints. Every rung has a call site or a gallery sample; none ships unused.
- Radius: 4 small chips and inline buttons (`CHIP`), 6 buttons and inputs (`CONTROL`), 8 cards (`CARD`), 12 dialogs and phone cards (`DIALOG`), 16 large containers (`LARGE`), 20 bottom sheets (`SHEET`), 50% avatars and dots.
- Desktop: top bar 48 px, status bar 30 px, sidebar 232 px, right context panel 340 px, bottom terminal 168 px (session) / 230 px (editor), all resizable and collapsible.
- Phone: minimum touch target 44 px; primary buttons 48–52 px tall, with the primary button at 48 px (`PHONE_BUTTON`).
- Borders 1 px; accent emphasis 2 px.

The table is closed: the large radii and the phone-button height exist as constants now, with the gallery as their one call site, so a later phase does not reopen the theme for a number.

### 2.4 Light theme

Same tokens, inverted grounds: `bg.app #F4F1EA`, `bg.panel #FFFFFF`, `bg.raised #EDE8DD`, `border #D9D2C3`, `text #14213D`, `text.muted #4A5368`, accent `#B7410E`. Diff and status colours use darker variants that pass 4.5:1 on white. The light accent swatches are the light column of §2.1's accent table.

Syntax highlighting (light): keyword `#7B3FA0`, type `#1C5D99`, function `#8A5A00`, number `#8A5A00`, string `#1F6B3A`, comment `#5F6778`, line numbers `#5A6275`, current line `#F2EFE6`. Every text token in both themes is listed on its declared ground in the contrast contract test, so a new token or a new ground fails until it is measured.

---

## 3. Shared components

Build these once in a `ui` module of `bins/client` and reuse everywhere.

- **TopBar**: logo (wordmark "smutje" + 8×16 accent block cursor), breadcrumb (`org / project / session`), command palette button ("Search or run a command" + `Ctrl K` key hint), presence stack (28 px avatars overlapping by 6 px, agent last in accent with "S"), Share button.
- **StatusBar**: left: executor chip (pill, green dot, "desktop · executor", chevron) that opens the switcher; connected count; agent and model. Right: LSP status, tokens and cost today, jj sync status ("jj synced" in `success`). Editor variant adds cursor position, language, vim mode, warnings count, "N editing · CRDT live".
- **Sidebar**: sections "PROJECTS" and "SESSIONS"; selected item on `bg.raised`; session items show a second line with status ("running on desktop" with green dot, "waiting for you", "done · yesterday"); "+ New session" dashed button pinned to bottom.
- **ModeToggle**: segmented control with `build` / `plan`; active segment `accent.tint` ground, 1 px `accent` border, `accent.tint.text` label — the same selected convention as **ExecutorOption** below. The design's warmed ground is dropped.
- **Message (user)**: avatar + meta line ("Jonas · from phone · 14:02") + text. In agent chat: `bg.panel` block with 3 px `user.bar` inset on the left.
- **Message (agent)**: accent "S" avatar or a header line "build · smutje · model · time"; markdown body.
- **ToolLine** (OpenCode style, compact): `→ Read path`, `→ Glob pattern · no matches`, `→ Grep "x" · 4 matches in 2 files`. Verb in `info` colour, details muted.
- **ToolCard**: rounded `bg.panel` card. Header: tag chip (`read`, `edit`, `bash · sandbox`), path, `+N` / `−N`, optional action ("Open in editor"). Body for edits: diff lines with line number column (36 px), sign column (16 px), code. Footer may show LSP result ("rust-analyzer: no errors").
- **ShellBlock**: `bg.terminal` card; `$` in accent, command, muted meta ("sandbox · 4.1s"), output lines with `ok` in `success`.
- **TaskCard** (subagent): `◆ Task` in the syntax `keyword` colour (`theme::syntax_for(colors).keyword` — the design's violet in dark, a darker one in light), title, meta "subagent · general · 3 tools", indented summary. The marker is a syntax token, not a colour of its own.
- **ThinkingBlock**: collapsible, italic, `text.faint`, summary "Thinking · 6s". The reasoning body is the bundled italic face, not a tessellator shear.
- **TodoList**: `[x]` items struck through in `text.faint`; open item in accent.
- **PermissionPrompt**: `accent.tint` card, 1 px accent border. Title ("Smutje wants network access"), meta ("waiting · any editor can answer"), reason text, buttons: "Allow once" (accent filled), "For this session", "Always for project", "Deny" (danger text). Phone variant: big Allow / Deny + "More options" link.
- **Composer**: optional queued-message line ("Queued from Ana: …"), label "Message Smutje", multiline input with placeholder "Ask, or type / for commands and @ for files", model button, Send (accent). Agent-chat variant: `>` prompt in accent, placeholder adds "! for shell", below it agent and model buttons and key hints "tab switch agent · ctrl+p commands · esc interrupt".
- **Tabs**: text buttons with 2 px bottom border; active = accent border + `text`.
- **jjLogItem**: node marker (filled accent dot = working copy, hollow dot = earlier change, diamond = bookmark like `main`), change id in colour, description, meta ("turn 6"), optional "Undo turn".
- **ExecutorOption**: radio row: name, sub-line, status dot + word. Selected = 2 px accent border on `accent.tint`; offline = dashed border, faint text, disabled.
- **ProgressSteps**: ordered list; done = green check circle; current = accent ring and accent text; pending = grey ring, faint text; thin progress bar below.
- **Avatar / presence cursor**: in editor, 2 px caret in participant colour plus a name flag ("Ana", "smutje · agent") above the line.

---

## 4. Screens

Desktop screens are 1440×900 reference, fluid. Phone screens are 390×844.

### 4.1 Desktop · Session (default screen)

Layout: TopBar / [Sidebar | (Chat | Context panel) over Terminal] / StatusBar.

- Chat header: session title, ModeToggle, right-aligned "turn 6 · jj change kxqz".
- Chat stream example: user message from phone → agent message → ToolCard read → ToolCard edit with diff → ToolCard bash ("2 passed") → PermissionPrompt for network access.
- Composer at bottom with queued message from another participant.
- Context panel tabs: Files, Diff, jj log (active), Todo. jj log list, then "CHANGED IN THIS SESSION" with per-file counts and "Create pull request".
- Bottom panel tabs: "Terminal · sandbox", "Problems 0", "Debug"; right meta "podman · rust image · network off"; shell output with a block cursor.

### 4.2 Desktop · Agent chat (focus mode)

Full-width OpenCode-style conversation; reachable from the session view and as its own route.

- Header (44 px): logo, `# session title`, "42% context · $0.21", Share session.
- Centered column, max width 880 px: user block, agent header line, ThinkingBlock, ToolLines, TaskCard, prose, ToolCard edit with LSP footer, ShellBlock, TodoList, live status line with pulsing accent dot ("Writing docs/decisions.md…").
- Prompt area as in Composer (agent-chat variant).
- Right sidebar (280–320 px, wraps below on narrow windows): CONTEXT bar (used / max tokens, auto-compact threshold), RUNNING ON (executor + sandbox state), LSP AND MCP (status dots per server), MODIFIED FILES, IN THIS SESSION (participants).

### 4.3 Desktop · Editor and terminal

- TopBar variant: breadcrumb to the file, "Following Ana" pill (follow mode, participant colour), "Back to chat".
- File tree sidebar with "Find file" input, expand markers, `M` (warning colour) and `A` (success) badges.
- Editor tabs; active tab has 2 px accent top border and small presence dots of who is in that file.
- Code area: gutter with line numbers, syntax colours, current line highlight, agent hunk lines on `success.bg` with a 3 px green inset bar, floating hunk toolbar "agent change 1 of 2 · Accept · Reject", LSP wavy underline with hover card (message, source "rust-analyzer · in sandbox", actions "Remove import", "Ask Smutje"), presence carets with name flags.
- Bottom terminals: tabs per terminal ("sandbox 1", "sandbox 2 · Ana", "Debug console", "+"), "Send output to Smutje".
- Status bar: editor variant.

### 4.4 Desktop · Executor switcher and handoff

- Opens over the current screen with a dark scrim (rgba(4,8,18,0.72)).
- Dialog (560 px): title "Run this session on", explanation line, EXECUTORS (Server, current desktop, offline laptop), CONNECTED TO THIS SESSION (device · person, activity, Disconnect), buttons Cancel / "Move to <target>" (accent).
- After confirming: handoff card (340 px) with ProgressSteps: Paused after current step → jj snapshot pushed → Server pulling changes → Starting sandbox, LSP, MCP → Session resumes. Shown next to the dialog, then as a toast-sized card in the corner while the user keeps working.

### 4.5 Desktop · Settings

- TopBar variant with settings search field.
- Left category nav (260 px): Account and devices, Providers and models (active, accent ring), Agents and permissions, MCP and LSP, Sandbox, Plugins, Appearance, Keybindings, Notifications and budgets.
- Content (max 860 px): page title + Form / JSON toggle; "Save to" scope segmented control (User · all devices | Project | This device) + "writes to opencode.json".
- Providers list card: each row name, key source ("key stored encrypted", "from env OPENAI_API_KEY"), status. Expanded custom provider form in a 2-column grid: Provider id, Base URL, API key or env var, Models; buttons Test connection (accent), Save, Remove.
- "+ Add provider" dashed button; Default model and Small model selects; note "Context sizes and prices come from models.dev".
- JSON view: the same data as editable JSONC with schema validation and inline errors; both views stay in sync.

### 4.6 First run · Sign in

- Centered two-column card (max 1040 px), stacks on narrow screens.
- Left: Smutje character illustration (see 5.3), "Ahoy, I'm Smutje.", "Your ship's cook for code. Sign in, and we'll have your first session cooking in five quick steps."
- Right: step chips (1 Sign in, 2 Provider, 3 Sandbox, 4 Project, 5 Make it yours), Server URL input, AT Protocol handle input + "Continue with handle" (accent, 44 px), divider "or sign in with", buttons GitHub / Google / Keycloak (from admin-configured OIDC providers), note about the per-device revocable token.
- Steps 2–5 follow the same card layout (provider test, sandbox runtime check, first project, theme and notifications).

### 4.7 Phone · Chat

- Header: back button (44 px), session title + "smutje · build agent", executor chip "on desktop" (opens 4.9).
- Stream: right-aligned user bubble, agent text, tappable tool rows (min 44 px) that open diff review, PermissionPrompt phone variant.
- Input row: rounded field + round Send button (44 px).
- Bottom tab bar: Chat, Files, Terminal, More (icons + labels, active in accent).

### 4.8 Phone · Diff review

- Header: back, file name, "agent change 1 of 2 · +4 −1".
- Diff lines (26 px line height), "Swipe for the next change" hint; swipe left/right moves between hunks.
- Edit toolbar: Edit, Comment, Ask Smutje.
- Bottom: large Accept / Reject (52 px).

### 4.9 Phone · Executor switcher

- Bottom sheet over dimmed chat; drag handle; title "Run this session on"; executor rows (60 px); "ALSO HERE" list of other connected devices; primary button reads "Keep on desktop" until another executor is selected, then "Move to <name>".

---

## 5. Brand assets

### 5.1 Names

- App: **Smutje** (German for a ship's cook). Written lowercase in the wordmark: `smutje` followed by a solid block cursor in accent.
- GitHub organisation: **code-galley** (the galley is where the Smutje cooks). Tagline: "home of smutje, the ship's cook".

### 5.2 App icon

Shipped: the avatar bust (§5.3) on the navy tile. The three sketches below are kept
for history; the shape rule is the one that survived.

- A · Porthole prompt: a thick navy ring with 8 rivets, `>_` prompt inside in accent. Reads best at small sizes.
- B · Anchor ladle: anchor whose top ring is a filled ladle bowl in accent.
- C · Code pot: cooking pot with three curly steam wisps in accent.
- App icon: navy rounded square (radius ≈ 22% of size) carrying the avatar bust; the mark keeps its cream, peach, and rust details on the tile.

### 5.3 Character (mascot and avatar)

Smutje is a friendly cartoon ship's cook drawn as a bust: white rectangular toque
with a band carrying the `>_` shell prompt, peach rectangular face (`#F2C8A0`,
30 px corner radius at 400 px height) with ears, closed curved eyes, rust blush
tabs, peach nose, navy mustache and a small smile, white shoulders with a rust
neckerchief. Angular, thick navy outlines (6 px at 400 px height). There is no
body below the shoulders, and no apron or ladle: the mark is the bust.

Avatar crops: circular navy field, head and hat only. At 40 px simplify to toque
band, face and mustache. Use the avatar for the agent in chat (where the "S"
avatar is today), notifications, and the GitHub/Bluesky profile.

### 5.4 code-galley logo

Small navy ship: hull with `{ }` in cream, cabin with a porthole, stovepipe with accent steam, accent wavy waterline. Wordmark `code-galley` with `code-` in accent. Org avatar: rounded square, navy ground, cream ship.

Export all marks as SVG into `assets/brand/` and rasterise PNGs (16, 32, 48, 64, 128, 256, 512, 1024) for app icons and favicons in CI.

---

## 6. Interaction and behaviour notes

- Streaming: agent text streams token by token; tool lines appear when called and update in place with results; ThinkingBlock collapses when the answer starts.
- Permission prompts appear inline in chat on every controller, plus as notifications; first answer wins and the card then shows who answered.
- Queued messages from other participants appear above the composer until the agent picks them up.
- Diff accept/reject in chat, editor, and phone all act on the same hunk state.
- Executor chip in the status bar and phone header always opens the switcher; `Ctrl+Shift+E` opens it on desktop.
- Command palette (`Ctrl K` / `Ctrl P`) lists commands, sessions, files, and slash commands.
- Follow mode: clicking a presence avatar follows that person's (or the agent's) cursor across files.
- Offline: executor offline greys its rows and shows "last seen"; controller reconnect replays missed events without a visible jump.
- Reduced motion: no pulsing dot, no slide-in sheet animation.

---

## 7. egui implementation notes

- One `Theme` struct holding the tokens above, loaded from OpenCode theme JSON with these names as fallbacks; apply to `egui::Visuals` and use tokens directly in custom painters.
- Layout: `TopBottomPanel` for top bar, status bar and bottom terminal; `SidePanel` for sidebar and context panel (resizable, collapsible, sizes saved per device class); `CentralPanel` for chat or editor.
- Responsive: below ~900 px window width, collapse side panels into overlays; below ~600 px use the phone layout (tab bar, single panel).
- Cards: `egui::Frame` with `fill`, `stroke`, `rounding` from tokens; diff lines as full-width painted rects behind monospace text rows.
- Presence carets and name flags: painted over the editor text layout using glyph positions from the shaping engine.
- Dialogs and bottom sheets: `egui::Area` with a scrim layer; sheets anchored to the bottom on phone.
- Accessibility: give every custom widget an AccessKit role and label; icon-only buttons need labels ("Send", "Back to sessions").
- Keep all widgets in `bins/client/src/ui/`, one file per component in section 3, with a demo screen per component for visual checks.

---

## 8. Build order (fits spec Phases 6, 7, 9, 10)

1. Theme tokens, fonts, and shared components (section 3) with a component gallery screen.
2. Session view (4.1) and Agent chat (4.2) wired to the protocol event stream.
3. Settings (4.5) with Form/JSON sync, and First run (4.6).
4. Editor and terminal (4.3) in Phase 7.
5. Executor switcher and handoff (4.4) in Phase 9.
6. Phone screens (4.7–4.9) in Phase 10, reusing the same components.
7. Light theme (2.4) and accessibility pass across all screens.

---

## 9. Screens

Each screen below has an ASCII wireframe (layout and copy) and, in Appendix A, the full HTML source of the mockup it was drawn from. The HTML is a static reference for exact colours, sizes, spacing and copy: do not ship it, rebuild it in egui. In the HTML, `{{accent}}` means the `accent` token (`#E06A34`).

### 9.1 Desktop · Session (`Main.dc.html`)

```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ smutje█  code-galley / smutje / Fix sync push retries     [Search or run a command  Ctrl K] (JK)(AM)(S) [Share] │ 48px
├────────────┬──────────────────────────────────────────────────────────┬──────────────────────────┤
│ PROJECTS   │ Fix sync push retries  [build|plan]        turn 6 · jj kxqz│ Files  Diff  jj log  Todo │
│ ▸smutje    ├──────────────────────────────────────────────────────────┤ ───────────── ━━━━━━      │
│  website   │ (JK) Jonas · from phone · 14:02                          │ ● kxqz agent: push retries│
│  dotfiles  │      Add retries with exponential backoff to the sync... │   working copy · turn 6   │
│            │ (S)  Smutje · build agent                                │              [Undo turn]  │
│ SESSIONS   │      I'll wrap push() in a retry with exponential backoff│ ○ pnrw agent: read sync   │
│ ▸Fix sync  │      ┌ [read] crates/sync/src/push.rs   148 lines ──────┐│ ○ tlvm you: pin jj-lib    │
│  ● running │      └──────────────────────────────────────────────────┘│ ◆ main origin/main        │
│  on desktop│      ┌ [edit] crates/sync/src/push.rs  +4 −1 [Open in ed]┐│                           │
│ Add LSP    │      │ 41   pub async fn push(&self, repo) -> Result {   ││                           │
│  waiting   │      │ 42 − self.transport.push(repo).await       (red)  ││                           │
│ Flaky test │      │ 42 + retry(Backoff::exponential(200, 3), || {(grn)││ CHANGED IN THIS SESSION   │
│  done      │      │ 43 +     self.transport.push(repo)          (grn) ││ sync/src/push.rs   +4 −1  │
│            │      │ 44 + }).await                               (grn) ││ sync/tests/push.rs   new  │
│            │      └──────────────────────────────────────────────────┘│ [  Create pull request  ] │
│            │      ┌ [bash · sandbox] cargo test -p sync      2 passed ┐│                           │
│            │      ┌═ Smutje wants network access   waiting · any editor┐                          │
│            │      ║ cargo fetch needs crates.io to download backoff... ║ (accent border, tint bg) │
│            │      ║ [Allow once] [For this session] [Always for project] [Deny]                   │
│            │      └════════════════════════════════════════════════════┘                          │
│            ├──────────────────────────────────────────────────────────┴──────────────────────────┤
│            │ Queued from Ana: "also log each retry at debug level"                                │
│            │ Message Smutje                                                                       │
│            │ [ Ask, or type / for commands and @ for files      ] [anthropic · sonnet] [Send]     │
│            ├──────────────────────────────────────────────────────────────────────────────────────┤
│            │ Terminal · sandbox   Problems 0   Debug                podman · rust image · network off│ 168px
│            │ smutje@sandbox:~/smutje$ cargo test -p sync                                          │
│[+ New sess]│ test push_retries_on_transient_error ... ok                                          │
├────────────┴──────────────────────────────────────────────────────────────────────────────────────┤
│ (● desktop · executor ▾)  3 connected  build · anthropic/sonnet   rust-analyzer ok  12.4k · $0.21  jj synced │ 30px
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
  232px sidebar                    flexible chat                                    340px context
```

### 9.2 Desktop · Agent chat (`AgentChat.dc.html`)

```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ smutje█  # Fix sync push retries                                  42% context · $0.21 [Share session]│ 44px
├──────────────────────────────────────────────────────────────────────────────┬───────────────────┤
│        ┃ Jonas · phone · 14:02                                               │ CONTEXT           │
│        ┃ Add retries with exponential backoff ... Check @crates/sync/...     │ ████████░░░░░░░░  │
│        build  smutje · anthropic/sonnet · 14:02                              │ 84k of 200k tokens│
│        ▸ Thinking · 6s   (italic, dim, collapsible)                          │ auto-compact 90%  │
│        → Read crates/sync/src/push.rs                                        │                   │
│        → Glob crates/**/retry*.rs · no matches                               │ RUNNING ON        │
│        → Grep "TransportError" · 4 matches in 2 files                        │ ● desktop-jonas   │
│        ┌ ◆ Task  Explore how sync tests mock the transport  subagent·general ┐│ podman · net off  │
│        │   Found MockTransport in sync/tests/common.rs ...                   ││                   │
│        └─────────────────────────────────────────────────────────────────────┘│ LSP AND MCP       │
│        There's no retry helper yet, so I'm adding one in sync/src/retry.rs...│ ● rust-analyzer   │
│        ┌ ← Edit crates/sync/src/push.rs                              +4 −1  ┐│ ● github (mcp)    │
│        │ 42 − self.transport.push(repo).await                               ││ ○ postgres · idle │
│        │ 42 + retry(Backoff::exponential(200, 3), || {                      ││                   │
│        │ rust-analyzer: no errors                                           ││ MODIFIED FILES    │
│        └────────────────────────────────────────────────────────────────────┘│ push.rs     +4 −1 │
│        ┌ $ cargo test -p sync push · sandbox · 4.1s                         ┐│ retry.rs      +31 │
│        │ test push_retries_on_transient_error ... ok                        ││ tests/push.rs +42 │
│        └────────────────────────────────────────────────────────────────────┘│                   │
│        Todo  [x] retry helper  [x] wrap push  [x] tests  [ ] decisions.md    │ IN THIS SESSION   │
│        ● Writing docs/decisions.md…                                          │ Jonas · phone     │
├──────────────────────────────────────────────────────────────────────────────┤ Ana · browser     │
│        ┌ > Ask anything, / for commands, @ for files, ! for shell          ┐│                   │
│        [build] [anthropic/sonnet]       tab switch agent  ctrl+p  esc interrupt│                  │
└──────────────────────────────────────────────────────────────────────────────┴───────────────────┘
          centered column, max 880px                                            280–320px sidebar
```

### 9.3 Desktop · Editor and terminal (`Editor.dc.html`)

```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ smutje█  smutje / crates/sync/src / push.rs                    (● Following Ana) [Back to chat]  │
├────────────┬─────────────────────────────────────────────────────────────────────────────────────┤
│ Find file  │ [push.rs ●●] [retry.rs] [Cargo.toml]          (active tab: accent top border)        │
│ [push    ] ├─────────────────────────────────────────────────────────────────────────────────────┤
│ ▾ crates   │  1  use std::time::Duration;   ← wavy warning underline                              │
│  ▸ agent   │      ┌ warning: unused import: `Duration` ─────────┐                                 │
│  ▸ protocol│      │ rust-analyzer · in sandbox                   │                                 │
│  ▾ sync    │      │ [Remove import] [Ask Smutje]                 │                                 │
│   ▾ src    │      └──────────────────────────────────────────────┘                                 │
│    lib.rs  │  5  /// Pushes local jj operations to the server.                                    │
│   ▸push.rs │  6  pub struct Pusher {|[Ana]   ← green caret + name flag                            │
│ M          │ 10  impl Pusher {                                                                    │
│    retry.rs│ 11      pub async fn push(&self, repo: &Repo) -> Result<()> {   (current line)       │
│ A          │ 12 ▌        retry(Backoff::exponential(200, 3), || {   (green bg)  [agent change 1 of 2 · Accept · Reject] │
│  ▸ tests   │ 13 ▌            self.transport.push(repo)              (green bg)                    │
│  ▸ sandbox │ 14 ▌        })                                          (green bg)                    │
│ Cargo.toml │ 15 ▌        .await|[smutje · agent]   ← accent caret + name flag                     │
│ AGENTS.md  ├─────────────────────────────────────────────────────────────────────────────────────┤
│            │ sandbox 1 │ sandbox 2 · Ana │ Debug console │ +            [Send output to Smutje]  │ 230px
│            │ smutje@sandbox:~/smutje$ cargo clippy -p sync                                        │
│            │ warning: unused import: `std::time::Duration`                                        │
├────────────┴─────────────────────────────────────────────────────────────────────────────────────┤
│ (● desktop · executor) Ln 15, Col 15  Rust  vim: NORMAL        1 warning  3 editing · CRDT live  jj synced │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### 9.4 Desktop · Executor switcher (`Switcher.dc.html`)

```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ (session screen behind a dark scrim)                                                             │
│                                                                                                  │
│      ┌──────────────────────────────────────────────────┐   ┌──────────────────────────────┐     │
│      │ Run this session on                              │   │ Moving to server             │     │
│      │ Smutje finishes the current step, snapshots ...  │   │ Everyone stays connected.    │     │
│      │ EXECUTORS                                        │   │ ✓ Paused after current step  │     │
│      │ ( ) Server                         ● online      │   │ ✓ jj snapshot pushed         │     │
│      │     smutje.code-galley.dev · always on           │   │ ◌ Server pulling changes     │     │
│      │ ╔(•) desktop-jonas · current       ● online ════╗│   │ ○ Starting sandbox, LSP, MCP │     │
│      │ ║    Linux · podman · running this session      ║│   │ ○ Session resumes            │     │
│      │ ╚═══════════════════════════════════════════════╝│   │ ██████████░░░░░░░░░░         │     │
│      │ ┄( ) laptop  last seen 2 h ago        offline ┄┄ │   └──────────────────────────────┘     │
│      │ CONNECTED TO THIS SESSION                        │                                        │
│      │ phone · Jonas     answered last prompt [Disconn] │                                        │
│      │ browser · Ana     in editor            [Disconn] │                                        │
│      │ desktop · Jonas (this device)    executor        │                                        │
│      │                         [Cancel] [Move to server]│                                        │
│      └──────────────────────────────────────────────────┘                                        │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
        dialog 560px                                          handoff card 340px
```

### 9.5 Desktop · Settings (`Settings.dc.html`)

```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│ smutje█  / Settings                                                     [ Search settings       ] │
├──────────────────────┬───────────────────────────────────────────────────────────────────────────┤
│ Account and devices  │ Providers and models                                       [Form|JSON]    │
│╔Providers and models╗│ Save to [User · all devices|Project|This device]  writes to opencode.json │
│ Agents and permiss.  │ ┌───────────────────────────────────────────────────────────────────────┐ │
│ MCP and LSP          │ │ Anthropic                     key stored encrypted        ● connected │ │
│ Sandbox              │ ├───────────────────────────────────────────────────────────────────────┤ │
│ Plugins              │ │ OpenAI                        from env OPENAI_API_KEY     ● connected │ │
│ Appearance           │ ├───────────────────────────────────────────────────────────────────────┤ │
│ Keybindings          │ │ Ollama · OpenAI-compatible                                 not tested │ │
│ Notifications and    │ │ Provider id [ollama            ]  Base URL [http://gpu-box:11434/v1]  │ │
│   budgets            │ │ API key or env var [{env:...}  ]  Models   [qwen-coder, llama      ]  │ │
│                      │ │ [Test connection] [Save] Remove                                       │ │
│                      │ └───────────────────────────────────────────────────────────────────────┘ │
│                      │ [+ Add provider]                                                          │
│                      │ Default model [anthropic / sonnet ▾]  Small model [anthropic / haiku ▾]   │
│                      │ Context sizes and prices come from models.dev and update daily.           │
└──────────────────────┴───────────────────────────────────────────────────────────────────────────┘
   260px nav                content max 860px
```

### 9.6 First run · Sign in (`Onboarding.dc.html`)

```text
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│          ┌──────────────────────────────────────┬───────────────────────────────────────┐        │
│          │                                      │ (1 Sign in)(2 Provider)(3 Sandbox)    │        │
│          │        [ Smutje character ]          │ (4 Project)(5 Make it yours)          │        │
│          │     toque with >_, mustache,         │ Server                                │        │
│          │     bust, rust neckerchief           │ [https://smutje.code-galley.dev     ] │        │
│          │                                      │ Your AT Protocol handle               │        │
│          │        Ahoy, I'm Smutje.             │ [you.bsky.social                    ] │        │
│          │  Your ship's cook for code. Sign in, │ [      Continue with handle         ] │        │
│          │  and we'll have your first session   │ ───────── or sign in with ─────────   │        │
│          │  cooking in five quick steps.        │ [GitHub]   [Google]   [Keycloak]      │        │
│          │                                      │ This device gets its own token, which │        │
│          │                                      │ you can revoke any time ...           │        │
│          └──────────────────────────────────────┴───────────────────────────────────────┘        │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
                 card max 1040px, columns stack on narrow screens
```

### 9.7 Phone · Chat (`PhoneChat.dc.html`)

```text
┌──────────────────────────────────┐
│ [<]  Fix sync push retries  (● on desktop) │  ← chip opens 9.9
│      smutje · build agent        │
├──────────────────────────────────┤
│        ┌─────────────────────────┐│
│        │Add retries with backoff ││  user bubble, right
│        └─────────────────────────┘│
│ Smutje                           │
│ Wrapping push() in a retry, ...  │
│ [edit]  push.rs          +4 −1   │  44px rows, tap → 9.8
│ [bash]  cargo test -p sync   ok  │
│ ╔══════════════════════════════╗ │
│ ║ Allow network access?        ║ │
│ ║ cargo fetch needs crates.io  ║ │
│ ║ [   Allow   ] [   Deny    ]  ║ │  48px
│ ║  More options: session, proj ║ │
│ ╚══════════════════════════════╝ │
├──────────────────────────────────┤
│ ( Message Smutje           ) (➜) │  44px
├──────────────────────────────────┤
│  Chat    Files   Terminal  More  │  tab bar, active = accent
└──────────────────────────────────┘
            390 × 844
```

### 9.8 Phone · Diff review (`PhoneDiff.dc.html`)

```text
┌──────────────────────────────────┐
│ [<]  push.rs                      │
│      agent change 1 of 2 · +4 −1 │
├──────────────────────────────────┤
│ 40   impl Pusher {               │
│ 41     pub async fn push(..) {   │
│ 42 −     self.transport.push(repo)│ red
│    −       .await                │ red
│ 42 +     retry(Backoff::exponent │ green
│ 43 +       200, 3), || {         │ green
│ 44 +       self.transport.push(r │ green
│ 45 +     }).await                │ green
│ 46     }                         │
│                                  │
│   < >  Swipe for the next change │
├──────────────────────────────────┤
│ [ Edit ] [ Comment ] [Ask Smutje]│
├──────────────────────────────────┤
│ [    Accept    ] [    Reject   ] │  52px
└──────────────────────────────────┘
```

### 9.9 Phone · Executor switcher (`PhoneSwitcher.dc.html`)

```text
┌──────────────────────────────────┐
│ (dimmed chat behind)             │
│                                  │
│                                  │
├──────────────── ▬ ───────────────┤  bottom sheet, radius 20
│ Run this session on              │
│ Pick the strongest device online.│
│ ╔(•) desktop-jonas          ● ╗  │  60px rows
│ ║    current · running         ║  │
│ ╚══════════════════════════════╝  │
│ ( ) Server                    ●  │
│     always on                    │
│ ┄( ) laptop  offline · 2 h ago ┄ │
│ ALSO HERE                        │
│ browser · Ana · in editor        │
│ phone · you · this device        │
│ [        Keep on desktop       ] │  52px, label → "Move to …"
└──────────────────────────────────┘
```

---

## Appendix A. Mockup HTML sources

Static reference for each screen above. Ignore `<x-dc>`, `<helmet>`, `support.js` and the `data-dc-script` block: they belong to the design tool. Read the inline styles for exact values.

### A.1 Desktop · Session (`Main.dc.html`, see 9.1)

````html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Smutje session view</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500;700&amp;display=swap">
<style>
body{margin:0;background:#0B1222}
a{color:#AEB7CB;text-decoration:none}a:hover{color:#ECE8DF}
button,textarea,input{font:inherit}
</style>
</helmet>
<div style="width: 100%; height: 900px; display: flex; flex-direction: column; background: #0B1222; color: #ECE8DF; font-family: 'JetBrains Mono', monospace; font-size: 13px">

<header style="height: 48px; flex-shrink: 0; display: flex; align-items: center; gap: 16px; padding: 0 16px; background: #111A2E; border-bottom: 1px solid #26324D">
<div style="display: flex; align-items: center; gap: 4px; font-size: 16px; font-weight: 700"><span>smutje</span><span style="display: inline-block; width: 8px; height: 16px; background: {{accent}}"></span></div>
<nav aria-label="Breadcrumb" style="display: flex; align-items: center; gap: 8px; color: #AEB7CB"><a href="#">code-galley</a><span>/</span><a href="#">smutje</a><span>/</span><span style="color: #ECE8DF">Fix sync push retries</span></nav>
<div style="flex: 1"></div>
<button type="button" style="display: flex; align-items: center; gap: 24px; height: 32px; padding: 0 12px; background: #18233B; border: 1px solid #26324D; border-radius: 6px; color: #AEB7CB; cursor: pointer"><span>Search or run a command</span><span style="padding: 2px 6px; border: 1px solid #33405F; border-radius: 4px; font-size: 11px">Ctrl K</span></button>
<div aria-label="3 people and the agent in this session" style="display: flex; align-items: center">
<span title="Jonas" style="width: 28px; height: 28px; border-radius: 50%; background: #3B5BA9; border: 2px solid #111A2E; display: flex; align-items: center; justify-content: center; font-size: 11px; font-weight: 700">JK</span>
<span title="Ana" style="width: 28px; height: 28px; margin-left: -6px; border-radius: 50%; background: #2F7D6B; border: 2px solid #111A2E; display: flex; align-items: center; justify-content: center; font-size: 11px; font-weight: 700">AM</span>
<span title="Smutje, the agent" style="width: 28px; height: 28px; margin-left: -6px; border-radius: 50%; background: {{accent}}; border: 2px solid #111A2E; display: flex; align-items: center; justify-content: center; font-size: 11px; font-weight: 700; color: #0B1222">S</span>
</div>
<button type="button" style="height: 32px; padding: 0 14px; background: transparent; border: 1px solid #33405F; border-radius: 6px; color: #ECE8DF; cursor: pointer">Share</button>
</header>

<div style="flex: 1; min-height: 0; display: flex">

<nav aria-label="Projects and sessions" style="width: 232px; flex-shrink: 0; display: flex; flex-direction: column; gap: 24px; padding: 16px 12px; background: #111A2E; border-right: 1px solid #26324D">
<div style="display: flex; flex-direction: column; gap: 4px">
<p style="margin: 0 8px 6px; font-size: 11px; letter-spacing: 1px; color: #AEB7CB">PROJECTS</p>
<a href="#" style="padding: 8px; border-radius: 6px; background: #18233B; color: #ECE8DF">smutje</a>
<a href="#" style="padding: 8px; border-radius: 6px">website</a>
<a href="#" style="padding: 8px; border-radius: 6px">dotfiles</a>
</div>
<div style="display: flex; flex-direction: column; gap: 4px">
<p style="margin: 0 8px 6px; font-size: 11px; letter-spacing: 1px; color: #AEB7CB">SESSIONS</p>
<a href="#" style="display: flex; flex-direction: column; gap: 4px; padding: 8px; border-radius: 6px; background: #18233B; color: #ECE8DF"><span>Fix sync push retries</span><span style="display: flex; align-items: center; gap: 6px; font-size: 11px; color: #AEB7CB"><span style="width: 7px; height: 7px; border-radius: 50%; background: #74C69D"></span>running on desktop</span></a>
<a href="#" style="display: flex; flex-direction: column; gap: 4px; padding: 8px; border-radius: 6px"><span>Add LSP rename tool</span><span style="font-size: 11px">waiting for you</span></a>
<a href="#" style="display: flex; flex-direction: column; gap: 4px; padding: 8px; border-radius: 6px"><span>Flaky handoff test</span><span style="font-size: 11px">done · yesterday</span></a>
</div>
<button type="button" style="margin-top: auto; height: 36px; background: transparent; border: 1px dashed #33405F; border-radius: 6px; color: #ECE8DF; cursor: pointer">+ New session</button>
</nav>

<div style="flex: 1; min-width: 0; display: flex; flex-direction: column">
<div style="flex: 1; min-height: 0; display: flex">

<main style="flex: 1; min-width: 0; display: flex; flex-direction: column">
<div style="display: flex; align-items: center; gap: 12px; padding: 10px 24px; border-bottom: 1px solid #26324D">
<h1 style="margin: 0; font-size: 14px; font-weight: 700">Fix sync push retries</h1>
<div role="group" aria-label="Agent mode" style="display: flex; padding: 2px; background: #111A2E; border: 1px solid #26324D; border-radius: 6px">
<button type="button" aria-pressed="true" style="padding: 3px 10px; background: #2A1C17; border: 0; border-radius: 4px; color: {{accent}}; cursor: pointer">build</button>
<button type="button" aria-pressed="false" style="padding: 3px 10px; background: transparent; border: 0; border-radius: 4px; color: #AEB7CB; cursor: pointer">plan</button>
</div>
<div style="flex: 1"></div>
<span style="color: #AEB7CB; font-size: 12px">turn 6 · jj change kxqz</span>
</div>

<div style="flex: 1; min-height: 0; overflow: hidden; padding: 20px 24px; display: flex; flex-direction: column; gap: 14px">

<div style="display: flex; gap: 12px">
<span aria-hidden="true" style="width: 26px; height: 26px; flex-shrink: 0; border-radius: 50%; background: #3B5BA9; display: flex; align-items: center; justify-content: center; font-size: 10px; font-weight: 700">JK</span>
<div style="display: flex; flex-direction: column; gap: 4px"><span style="font-size: 11px; color: #AEB7CB">Jonas · from phone · 14:02</span><span style="line-height: 1.6">Add retries with exponential backoff to the sync push, and a test for it.</span></div>
</div>

<div style="display: flex; gap: 12px">
<span aria-hidden="true" style="width: 26px; height: 26px; flex-shrink: 0; border-radius: 50%; background: {{accent}}; color: #0B1222; display: flex; align-items: center; justify-content: center; font-size: 11px; font-weight: 700">S</span>
<div style="flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 8px">
<span style="font-size: 11px; color: #AEB7CB">Smutje · build agent</span>
<span style="line-height: 1.6">I'll wrap push() in a retry with exponential backoff and add a test that fails the first two attempts.</span>

<div style="display: flex; align-items: center; gap: 10px; padding: 8px 12px; background: #111A2E; border: 1px solid #26324D; border-radius: 8px">
<span style="padding: 1px 6px; border-radius: 4px; background: #1D2A45; color: #9DBBFF; font-size: 11px">read</span><span>crates/sync/src/push.rs</span><span style="color: #AEB7CB; font-size: 12px">148 lines</span>
</div>

<div style="background: #111A2E; border: 1px solid #26324D; border-radius: 8px; overflow: hidden">
<div style="display: flex; align-items: center; gap: 10px; padding: 8px 12px; border-bottom: 1px solid #26324D">
<span style="padding: 1px 6px; border-radius: 4px; background: #1D2A45; color: #9DBBFF; font-size: 11px">edit</span><span>crates/sync/src/push.rs</span><span style="color: #74C69D">+4</span><span style="color: #F08A80">−1</span>
<div style="flex: 1"></div>
<button type="button" style="padding: 3px 10px; background: transparent; border: 1px solid #33405F; border-radius: 4px; color: #ECE8DF; cursor: pointer">Open in editor</button>
</div>
<div style="padding: 6px 0; font-size: 12px; line-height: 1.7">
<div style="display: flex; padding: 0 12px; color: #AEB7CB"><span style="width: 36px">41</span><span style="width: 16px"></span><span>pub async fn push(&amp;self, repo: &amp;Repo) -&gt; Result&lt;()&gt; {</span></div>
<div style="display: flex; padding: 0 12px; background: #3A1F22; color: #F7B5AE"><span style="width: 36px">42</span><span style="width: 16px">−</span><span>    self.transport.push(repo).await</span></div>
<div style="display: flex; padding: 0 12px; background: #17352A; color: #A8E6C3"><span style="width: 36px">42</span><span style="width: 16px">+</span><span>    retry(Backoff::exponential(200, 3), || {</span></div>
<div style="display: flex; padding: 0 12px; background: #17352A; color: #A8E6C3"><span style="width: 36px">43</span><span style="width: 16px">+</span><span>        self.transport.push(repo)</span></div>
<div style="display: flex; padding: 0 12px; background: #17352A; color: #A8E6C3"><span style="width: 36px">44</span><span style="width: 16px">+</span><span>    }).await</span></div>
<div style="display: flex; padding: 0 12px; color: #AEB7CB"><span style="width: 36px">45</span><span style="width: 16px"></span><span>}</span></div>
</div>
</div>

<div style="display: flex; align-items: center; gap: 10px; padding: 8px 12px; background: #111A2E; border: 1px solid #26324D; border-radius: 8px">
<span style="padding: 1px 6px; border-radius: 4px; background: #1D2A45; color: #9DBBFF; font-size: 11px">bash · sandbox</span><span>cargo test -p sync</span><div style="flex: 1"></div><span style="color: #74C69D">2 passed</span>
</div>

<div style="display: flex; flex-direction: column; gap: 10px; padding: 14px 16px; background: #22170F; border: 1px solid {{accent}}; border-radius: 8px">
<div style="display: flex; align-items: center; gap: 8px"><span style="font-weight: 700">Smutje wants network access</span><span style="font-size: 11px; color: #E3C3B3">waiting · any editor can answer</span></div>
<span style="color: #E3C3B3; line-height: 1.5">cargo fetch needs crates.io to download the backoff crate. The sandbox is offline by default.</span>
<div style="display: flex; flex-wrap: wrap; gap: 8px">
<button type="button" style="height: 32px; padding: 0 14px; background: {{accent}}; border: 0; border-radius: 6px; color: #0B1222; font-weight: 700; cursor: pointer">Allow once</button>
<button type="button" style="height: 32px; padding: 0 14px; background: transparent; border: 1px solid #5A4033; border-radius: 6px; color: #ECE8DF; cursor: pointer">For this session</button>
<button type="button" style="height: 32px; padding: 0 14px; background: transparent; border: 1px solid #5A4033; border-radius: 6px; color: #ECE8DF; cursor: pointer">Always for project</button>
<button type="button" style="height: 32px; padding: 0 14px; background: transparent; border: 1px solid #5A4033; border-radius: 6px; color: #F7B5AE; cursor: pointer">Deny</button>
</div>
</div>
</div>
</div>
</div>

<div style="padding: 12px 24px 16px; border-top: 1px solid #26324D; display: flex; flex-direction: column; gap: 8px">
<p style="margin: 0; font-size: 12px; color: #AEB7CB">Queued from Ana: "also log each retry at debug level"</p>
<label for="composer" style="font-size: 11px; color: #AEB7CB">Message Smutje</label>
<div style="display: flex; align-items: flex-end; gap: 10px; padding: 10px 12px; background: #111A2E; border: 1px solid #33405F; border-radius: 8px">
<textarea id="composer" rows="2" placeholder="Ask, or type / for commands and @ for files" style="flex: 1; resize: none; background: transparent; border: 0; outline: none; color: #ECE8DF; line-height: 1.5"></textarea>
<button type="button" style="height: 30px; padding: 0 10px; background: #18233B; border: 1px solid #26324D; border-radius: 6px; color: #AEB7CB; cursor: pointer">anthropic · sonnet</button>
<button type="button" style="height: 30px; padding: 0 14px; background: {{accent}}; border: 0; border-radius: 6px; color: #0B1222; font-weight: 700; cursor: pointer">Send</button>
</div>
</div>
</main>

<aside aria-label="Context" style="width: 340px; flex-shrink: 0; display: flex; flex-direction: column; background: #111A2E; border-left: 1px solid #26324D">
<div role="tablist" aria-label="Context panels" style="display: flex; gap: 4px; padding: 0 12px; border-bottom: 1px solid #26324D">
<button type="button" role="tab" aria-selected="false" style="padding: 12px 10px; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #AEB7CB; cursor: pointer">Files</button>
<button type="button" role="tab" aria-selected="false" style="padding: 12px 10px; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #AEB7CB; cursor: pointer">Diff</button>
<button type="button" role="tab" aria-selected="true" style="padding: 12px 10px; background: transparent; border: 0; border-bottom: 2px solid {{accent}}; color: #ECE8DF; cursor: pointer">jj log</button>
<button type="button" role="tab" aria-selected="false" style="padding: 12px 10px; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #AEB7CB; cursor: pointer">Todo</button>
</div>
<div style="display: flex; flex-direction: column; gap: 2px; padding: 12px">
<div style="display: flex; gap: 10px; padding: 10px; border-radius: 6px; background: #18233B">
<span aria-hidden="true" style="width: 10px; height: 10px; margin-top: 3px; border-radius: 50%; background: {{accent}}"></span>
<div style="flex: 1; display: flex; flex-direction: column; gap: 4px"><span><span style="color: {{accent}}">kxqz</span> agent: push retries</span><span style="font-size: 11px; color: #AEB7CB">working copy · turn 6</span></div>
<button type="button" style="align-self: center; padding: 2px 8px; background: transparent; border: 1px solid #33405F; border-radius: 4px; color: #ECE8DF; font-size: 11px; cursor: pointer">Undo turn</button>
</div>
<div style="display: flex; gap: 10px; padding: 10px">
<span aria-hidden="true" style="width: 10px; height: 10px; margin-top: 3px; border-radius: 50%; border: 2px solid #AEB7CB; box-sizing: border-box"></span>
<div style="display: flex; flex-direction: column; gap: 4px"><span><span style="color: #9DBBFF">pnrw</span> agent: read sync module</span><span style="font-size: 11px; color: #AEB7CB">turn 5</span></div>
</div>
<div style="display: flex; gap: 10px; padding: 10px">
<span aria-hidden="true" style="width: 10px; height: 10px; margin-top: 3px; border-radius: 50%; border: 2px solid #AEB7CB; box-sizing: border-box"></span>
<div style="display: flex; flex-direction: column; gap: 4px"><span><span style="color: #9DBBFF">tlvm</span> you: pin jj-lib version</span><span style="font-size: 11px; color: #AEB7CB">2 h ago</span></div>
</div>
<div style="display: flex; gap: 10px; padding: 10px">
<span aria-hidden="true" style="width: 10px; height: 10px; margin-top: 3px; transform: rotate(45deg); background: #AEB7CB"></span>
<div style="display: flex; flex-direction: column; gap: 4px"><span>main</span><span style="font-size: 11px; color: #AEB7CB">origin/main · in sync</span></div>
</div>
</div>
<div style="margin-top: auto; padding: 14px 16px; border-top: 1px solid #26324D; display: flex; flex-direction: column; gap: 8px">
<p style="margin: 0; font-size: 11px; letter-spacing: 1px; color: #AEB7CB">CHANGED IN THIS SESSION</p>
<div style="display: flex; justify-content: space-between"><span>sync/src/push.rs</span><span><span style="color: #74C69D">+4</span> <span style="color: #F08A80">−1</span></span></div>
<div style="display: flex; justify-content: space-between"><span>sync/tests/push.rs</span><span style="color: #74C69D">new</span></div>
<button type="button" style="margin-top: 6px; height: 34px; background: transparent; border: 1px solid #33405F; border-radius: 6px; color: #ECE8DF; cursor: pointer">Create pull request</button>
</div>
</aside>
</div>

<section aria-label="Terminal" style="height: 168px; flex-shrink: 0; display: flex; flex-direction: column; background: #0E1628; border-top: 1px solid #26324D">
<div style="display: flex; align-items: center; gap: 4px; padding: 0 12px; border-bottom: 1px solid #26324D">
<button type="button" style="padding: 8px 10px; background: transparent; border: 0; border-bottom: 2px solid {{accent}}; color: #ECE8DF; cursor: pointer">Terminal · sandbox</button>
<button type="button" style="padding: 8px 10px; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #AEB7CB; cursor: pointer">Problems 0</button>
<button type="button" style="padding: 8px 10px; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #AEB7CB; cursor: pointer">Debug</button>
<div style="flex: 1"></div>
<span style="font-size: 11px; color: #AEB7CB">podman · rust image · network off</span>
</div>
<div style="padding: 10px 16px; font-size: 12px; line-height: 1.7">
<div><span style="color: {{accent}}">smutje@sandbox</span><span style="color: #AEB7CB">:~/smutje$</span> cargo test -p sync</div>
<div style="color: #AEB7CB">test push_retries_on_transient_error ... <span style="color: #74C69D">ok</span></div>
<div style="color: #AEB7CB">test push_gives_up_after_three_tries ... <span style="color: #74C69D">ok</span></div>
<div><span style="color: {{accent}}">smutje@sandbox</span><span style="color: #AEB7CB">:~/smutje$</span> <span style="display: inline-block; width: 8px; height: 15px; vertical-align: middle; background: #ECE8DF"></span></div>
</div>
</section>
</div>
</div>

<footer style="height: 30px; flex-shrink: 0; display: flex; align-items: center; gap: 20px; padding: 0 12px; background: #111A2E; border-top: 1px solid #26324D; font-size: 12px; color: #AEB7CB">
<button type="button" aria-label="Executor: desktop. Open device switcher" style="display: flex; align-items: center; gap: 8px; height: 22px; padding: 0 10px; background: #18233B; border: 1px solid #33405F; border-radius: 11px; color: #ECE8DF; cursor: pointer"><span style="width: 7px; height: 7px; border-radius: 50%; background: #74C69D"></span>desktop · executor<svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M2 4l3 3 3-3" fill="none" stroke="currentColor" stroke-width="1.5"></path></svg></button>
<span>3 connected</span>
<span>build · anthropic/sonnet</span>
<div style="flex: 1"></div>
<span>rust-analyzer ok</span>
<span>12.4k tokens · $0.21 today</span>
<span style="color: #74C69D">jj synced</span>
</footer>
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{"accent":{"editor":"color","default":"#E06A34","options":["#E06A34","#F08A4B","#C9562A"]},"$preview":{"width":1440,"height":900}}'>
class Component extends DCLogic {
renderVals() {
return { accent: this.props.accent ?? '#E06A34' };
}
}
</script>
</body>
</html>
````

### A.2 Desktop · Agent chat (`AgentChat.dc.html`, see 9.2)

````html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Smutje agent chat</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500;700&amp;display=swap">
<style>
body{margin:0;background:#0B1222}
a{color:#AEB7CB;text-decoration:none}a:hover{color:#ECE8DF}
button,textarea,input{font:inherit}
</style>
</helmet>
<div style="width: 100%; height: 900px; display: flex; flex-direction: column; background: #0B1222; color: #ECE8DF; font-family: 'JetBrains Mono', monospace; font-size: 13px">

<header style="height: 44px; flex-shrink: 0; display: flex; align-items: center; gap: 16px; padding: 0 20px; border-bottom: 1px solid #26324D">
<div style="display: flex; align-items: center; gap: 4px; font-weight: 700"><span>smutje</span><span style="display: inline-block; width: 7px; height: 14px; background: {{accent}}"></span></div>
<span style="color: #AEB7CB">#</span><span>Fix sync push retries</span>
<div style="flex: 1"></div>
<span style="color: #AEB7CB">42% context · $0.21</span>
<button type="button" style="height: 28px; padding: 0 12px; background: transparent; border: 1px solid #33405F; border-radius: 6px; color: #ECE8DF; cursor: pointer">Share session</button>
</header>

<div style="flex: 1; min-height: 0; display: flex; flex-wrap: wrap">

<main style="flex: 999 1 640px; min-width: 0; display: flex; flex-direction: column">
<div style="flex: 1; min-height: 0; overflow: hidden; padding: 24px 32px">
<div style="max-width: 880px; margin: 0 auto; display: flex; flex-direction: column; gap: 18px; line-height: 1.65">

<div style="padding: 10px 16px; background: #111A2E; box-shadow: inset 3px 0 0 #7AA7FF; border-radius: 0 6px 6px 0">
<div style="font-size: 11px; color: #AEB7CB; margin-bottom: 4px">Jonas · phone · 14:02</div>
Add retries with exponential backoff to the sync push, and a test for it. Check @crates/sync/src/push.rs first.
</div>

<div style="display: flex; flex-direction: column; gap: 10px">
<div style="display: flex; align-items: center; gap: 8px; font-size: 11px; color: #AEB7CB"><span style="color: {{accent}}; font-weight: 700">build</span><span>smutje · anthropic/sonnet · 14:02</span></div>

<details style="color: #9AA4BA">
<summary style="cursor: pointer; font-style: italic">Thinking · 6s</summary>
<p style="margin: 6px 0 0 14px; font-style: italic">The push call is a single await with no error handling. Transient transport errors should retry; auth errors should not. I'll check retry.rs for an existing helper before adding a dependency.</p>
</details>

<div style="display: flex; flex-direction: column; gap: 4px; color: #AEB7CB">
<div><span style="color: #9DBBFF">→ Read</span> crates/sync/src/push.rs</div>
<div><span style="color: #9DBBFF">→ Glob</span> crates/**/retry*.rs <span style="color: #8E98AE">· no matches</span></div>
<div><span style="color: #9DBBFF">→ Grep</span> "TransportError" <span style="color: #8E98AE">· 4 matches in 2 files</span></div>
</div>

<div style="background: #111A2E; border: 1px solid #26324D; border-radius: 8px; padding: 12px 14px; display: flex; flex-direction: column; gap: 8px">
<div style="display: flex; align-items: center; gap: 8px"><span style="color: #C792EA">◆ Task</span><span>Explore how sync tests mock the transport</span><span style="flex: 1"></span><span style="font-size: 11px; color: #AEB7CB">subagent · general · 3 tools</span></div>
<div style="padding-left: 14px; color: #AEB7CB; font-size: 12px">Found MockTransport in sync/tests/common.rs. It can be told to fail the next N calls, so a retry test needs no new helpers.</div>
</div>

<p style="margin: 0">There's no retry helper yet, so I'm adding a small one in <span style="color: {{accent}}">sync/src/retry.rs</span> and wrapping the push. Only transient errors are retried; auth failures still return at once.</p>

<div style="background: #111A2E; border: 1px solid #26324D; border-radius: 8px; overflow: hidden">
<div style="display: flex; align-items: center; gap: 8px; padding: 8px 14px; border-bottom: 1px solid #26324D"><span style="color: #74C69D">← Edit</span><span>crates/sync/src/push.rs</span><span style="flex: 1"></span><span style="color: #74C69D">+4</span><span style="color: #F08A80">−1</span></div>
<div style="padding: 6px 0; font-size: 12px; line-height: 1.7">
<div style="display: flex; padding: 0 14px; background: #3A1F22; color: #F7B5AE"><span style="width: 34px">42</span><span style="width: 14px">−</span><span>self.transport.push(repo).await</span></div>
<div style="display: flex; padding: 0 14px; background: #17352A; color: #A8E6C3"><span style="width: 34px">42</span><span style="width: 14px">+</span><span>retry(Backoff::exponential(200, 3), || {</span></div>
<div style="display: flex; padding: 0 14px; background: #17352A; color: #A8E6C3"><span style="width: 34px">43</span><span style="width: 14px">+</span><span>    self.transport.push(repo)</span></div>
<div style="display: flex; padding: 0 14px; background: #17352A; color: #A8E6C3"><span style="width: 34px">44</span><span style="width: 14px">+</span><span>}).await</span></div>
</div>
<div style="padding: 6px 14px; border-top: 1px solid #26324D; font-size: 11px; color: #74C69D">rust-analyzer: no errors</div>
</div>

<div style="background: #0E1628; border: 1px solid #26324D; border-radius: 8px; padding: 10px 14px; font-size: 12px; line-height: 1.7">
<div><span style="color: {{accent}}">$</span> cargo test -p sync push <span style="color: #8E98AE">· sandbox · 4.1s</span></div>
<div style="color: #AEB7CB">test push_retries_on_transient_error ... <span style="color: #74C69D">ok</span></div>
<div style="color: #AEB7CB">test push_does_not_retry_auth_error ... <span style="color: #74C69D">ok</span></div>
</div>

<div style="display: flex; flex-direction: column; gap: 4px">
<div style="font-size: 11px; color: #AEB7CB">Todo</div>
<div style="color: #8E98AE; text-decoration: line-through">[x] Add retry helper with backoff</div>
<div style="color: #8E98AE; text-decoration: line-through">[x] Wrap push in retry</div>
<div style="color: #8E98AE; text-decoration: line-through">[x] Tests for transient and auth errors</div>
<div style="color: {{accent}}">[ ] Note the decision in docs/decisions.md</div>
</div>

<div style="display: flex; align-items: center; gap: 8px; color: #AEB7CB"><span style="display: inline-block; width: 8px; height: 8px; border-radius: 50%; background: {{accent}}"></span>Writing docs/decisions.md…</div>
</div>
</div>
</div>

<div style="padding: 12px 32px 16px; border-top: 1px solid #26324D">
<div style="max-width: 880px; margin: 0 auto; display: flex; flex-direction: column; gap: 8px">
<label for="ac-input" style="position: absolute; left: -9999px">Message Smutje</label>
<div style="display: flex; align-items: flex-start; gap: 12px; padding: 12px 14px; background: #111A2E; border: 1px solid #33405F; border-radius: 8px">
<span style="color: {{accent}}; font-weight: 700">&gt;</span>
<textarea id="ac-input" rows="2" placeholder="Ask anything, / for commands, @ for files, ! for shell" style="flex: 1; resize: none; background: transparent; border: 0; outline: none; color: #ECE8DF; line-height: 1.5"></textarea>
</div>
<div style="display: flex; flex-wrap: wrap; align-items: center; gap: 16px; font-size: 11px; color: #AEB7CB">
<button type="button" style="padding: 2px 8px; background: #2A1C17; border: 0; border-radius: 4px; color: {{accent}}; font-weight: 700; cursor: pointer">build</button>
<button type="button" style="padding: 2px 8px; background: transparent; border: 1px solid #33405F; border-radius: 4px; color: #ECE8DF; cursor: pointer">anthropic/sonnet</button>
<span style="flex: 1"></span>
<span>tab switch agent</span><span>ctrl+p commands</span><span>esc interrupt</span>
</div>
</div>
</div>
</main>

<aside aria-label="Session details" style="flex: 1 1 280px; max-width: 320px; display: flex; flex-direction: column; gap: 22px; padding: 20px; border-left: 1px solid #26324D; font-size: 12px">
<div style="display: flex; flex-direction: column; gap: 8px">
<p style="margin: 0; font-size: 11px; letter-spacing: 1px; color: #AEB7CB">CONTEXT</p>
<div aria-hidden="true" style="height: 6px; border-radius: 3px; background: #26324D; overflow: hidden"><div style="width: 42%; height: 100%; background: {{accent}}"></div></div>
<span style="color: #AEB7CB">84k of 200k tokens · auto-compact at 90%</span>
</div>
<div style="display: flex; flex-direction: column; gap: 6px">
<p style="margin: 0; font-size: 11px; letter-spacing: 1px; color: #AEB7CB">RUNNING ON</p>
<span><span style="display: inline-block; width: 7px; height: 7px; margin-right: 6px; border-radius: 50%; background: #74C69D"></span>desktop-jonas</span>
<span style="color: #AEB7CB">sandbox: podman · network off</span>
</div>
<div style="display: flex; flex-direction: column; gap: 6px">
<p style="margin: 0; font-size: 11px; letter-spacing: 1px; color: #AEB7CB">LSP AND MCP</p>
<span><span style="color: #74C69D">●</span> rust-analyzer</span>
<span><span style="color: #74C69D">●</span> github (mcp)</span>
<span><span style="color: #8E98AE">○</span> postgres (mcp) · idle</span>
</div>
<div style="display: flex; flex-direction: column; gap: 6px">
<p style="margin: 0; font-size: 11px; letter-spacing: 1px; color: #AEB7CB">MODIFIED FILES</p>
<span style="display: flex; justify-content: space-between"><span>sync/src/push.rs</span><span><span style="color: #74C69D">+4</span> <span style="color: #F08A80">−1</span></span></span>
<span style="display: flex; justify-content: space-between"><span>sync/src/retry.rs</span><span style="color: #74C69D">+31</span></span>
<span style="display: flex; justify-content: space-between"><span>sync/tests/push.rs</span><span style="color: #74C69D">+42</span></span>
</div>
<div style="display: flex; flex-direction: column; gap: 6px">
<p style="margin: 0; font-size: 11px; letter-spacing: 1px; color: #AEB7CB">IN THIS SESSION</p>
<span>Jonas · phone</span>
<span>Ana · browser</span>
</div>
</aside>
</div>
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{"accent":{"editor":"color","default":"#E06A34","options":["#E06A34","#F08A4B","#C9562A"]},"$preview":{"width":1440,"height":900}}'>
class Component extends DCLogic {
renderVals() {
return { accent: this.props.accent ?? '#E06A34' };
}
}
</script>
</body>
</html>
````

### A.3 Desktop · Editor and terminal (`Editor.dc.html`, see 9.3)

````html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Smutje editor and terminal</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500;700&amp;display=swap">
<style>
body{margin:0;background:#0B1222}
a{color:#AEB7CB;text-decoration:none}a:hover{color:#ECE8DF}
button,input{font:inherit}
</style>
</helmet>
<div style="width: 100%; height: 900px; display: flex; flex-direction: column; background: #0B1222; color: #ECE8DF; font-family: 'JetBrains Mono', monospace; font-size: 13px">

<header style="height: 48px; flex-shrink: 0; display: flex; align-items: center; gap: 16px; padding: 0 16px; background: #111A2E; border-bottom: 1px solid #26324D">
<div style="display: flex; align-items: center; gap: 4px; font-size: 16px; font-weight: 700"><span>smutje</span><span style="display: inline-block; width: 8px; height: 16px; background: {{accent}}"></span></div>
<nav aria-label="Breadcrumb" style="display: flex; align-items: center; gap: 8px; color: #AEB7CB"><a href="#">smutje</a><span>/</span><a href="#">crates/sync/src</a><span>/</span><span style="color: #ECE8DF">push.rs</span></nav>
<div style="flex: 1"></div>
<button type="button" style="display: flex; align-items: center; gap: 8px; height: 30px; padding: 0 12px; background: #13283A; border: 1px solid #2F7D6B; border-radius: 15px; color: #9FE0CF; cursor: pointer"><span style="width: 8px; height: 8px; border-radius: 50%; background: #3FB59A"></span>Following Ana</button>
<button type="button" style="height: 32px; padding: 0 14px; background: transparent; border: 1px solid #33405F; border-radius: 6px; color: #ECE8DF; cursor: pointer">Back to chat</button>
</header>

<div style="flex: 1; min-height: 0; display: flex">

<nav aria-label="Files" style="width: 232px; flex-shrink: 0; display: flex; flex-direction: column; gap: 2px; padding: 12px; background: #111A2E; border-right: 1px solid #26324D; font-size: 12px">
<label for="filefind" style="font-size: 11px; color: #AEB7CB; margin: 0 6px 4px">Find file</label>
<input id="filefind" type="text" placeholder="push" style="height: 30px; margin-bottom: 10px; padding: 0 10px; background: #0B1222; border: 1px solid #33405F; border-radius: 6px; color: #ECE8DF">
<a href="#" style="padding: 5px 6px">▾ crates</a>
<a href="#" style="padding: 5px 6px 5px 18px">▸ agent</a>
<a href="#" style="padding: 5px 6px 5px 18px">▸ protocol</a>
<a href="#" style="padding: 5px 6px 5px 18px">▾ sync</a>
<a href="#" style="padding: 5px 6px 5px 30px">▾ src</a>
<a href="#" style="padding: 5px 6px 5px 42px">lib.rs</a>
<a href="#" style="display: flex; justify-content: space-between; padding: 5px 6px 5px 42px; border-radius: 4px; background: #18233B; color: #ECE8DF"><span>push.rs</span><span style="color: #E9C46A">M</span></a>
<a href="#" style="display: flex; justify-content: space-between; padding: 5px 6px 5px 42px"><span>retry.rs</span><span style="color: #74C69D">A</span></a>
<a href="#" style="padding: 5px 6px 5px 30px">▸ tests</a>
<a href="#" style="padding: 5px 6px 5px 18px">▸ sandbox</a>
<a href="#" style="padding: 5px 6px">Cargo.toml</a>
<a href="#" style="padding: 5px 6px">AGENTS.md</a>
</nav>

<div style="flex: 1; min-width: 0; display: flex; flex-direction: column">

<div role="tablist" aria-label="Open files" style="display: flex; align-items: stretch; background: #111A2E; border-bottom: 1px solid #26324D">
<button type="button" role="tab" aria-selected="true" style="display: flex; align-items: center; gap: 8px; padding: 10px 16px; background: #0B1222; border: 0; border-right: 1px solid #26324D; border-top: 2px solid {{accent}}; color: #ECE8DF; cursor: pointer">push.rs<span aria-label="3 people editing" style="display: flex"><span style="width: 8px; height: 8px; border-radius: 50%; background: #3FB59A"></span><span style="width: 8px; height: 8px; margin-left: 2px; border-radius: 50%; background: {{accent}}"></span></span></button>
<button type="button" role="tab" aria-selected="false" style="padding: 10px 16px; background: transparent; border: 0; border-right: 1px solid #26324D; border-top: 2px solid transparent; color: #AEB7CB; cursor: pointer">retry.rs</button>
<button type="button" role="tab" aria-selected="false" style="padding: 10px 16px; background: transparent; border: 0; border-right: 1px solid #26324D; border-top: 2px solid transparent; color: #AEB7CB; cursor: pointer">Cargo.toml</button>
</div>

<div style="flex: 1; min-height: 0; overflow: hidden; display: flex; padding: 14px 0; font-size: 13px; line-height: 24px">
<div aria-hidden="true" style="width: 56px; flex-shrink: 0; padding-right: 14px; text-align: right; color: #6F7A93">
<div>1</div><div>2</div><div>3</div><div>4</div><div>5</div><div>6</div><div>7</div><div>8</div><div>9</div><div>10</div><div style="color: #ECE8DF">11</div><div>12</div><div>13</div><div>14</div><div>15</div><div>16</div><div>17</div>
</div>
<div style="flex: 1; min-width: 0; position: relative">
<div><span style="color: #C792EA">use</span> std::time::<span style="text-decoration: underline wavy #E9C46A; text-underline-offset: 4px; color: #7AA7FF">Duration</span>;</div>
<div><span style="color: #C792EA">use</span> crate::transport::<span style="color: #7AA7FF">Transport</span>;</div>
<div><span style="color: #C792EA">use</span> crate::retry::{retry, <span style="color: #7AA7FF">Backoff</span>};</div>
<div> </div>
<div style="color: #8A93A8">/// Pushes local jj operations to the server.</div>
<div><span style="color: #C792EA">pub struct</span> <span style="color: #7AA7FF">Pusher</span> {<span style="display: inline-block; width: 2px; height: 18px; margin-left: 1px; vertical-align: middle; background: #3FB59A"></span><span style="position: relative; top: -14px; padding: 1px 6px; border-radius: 3px; background: #3FB59A; color: #0B1222; font-size: 10px; font-weight: 700">Ana</span></div>
<div>    transport: <span style="color: #7AA7FF">Transport</span>,</div>
<div>}</div>
<div> </div>
<div><span style="color: #C792EA">impl</span> <span style="color: #7AA7FF">Pusher</span> {</div>
<div style="background: #131D33">    <span style="color: #C792EA">pub async fn</span> <span style="color: #F2D07A">push</span>(&amp;<span style="color: #C792EA">self</span>, repo: &amp;<span style="color: #7AA7FF">Repo</span>) -&gt; <span style="color: #7AA7FF">Result</span>&lt;()&gt; {</div>
<div style="background: #17352A; box-shadow: inset 3px 0 0 #74C69D">        retry(<span style="color: #7AA7FF">Backoff</span>::exponential(<span style="color: #E9C46A">200</span>, <span style="color: #E9C46A">3</span>), || {</div>
<div style="background: #17352A; box-shadow: inset 3px 0 0 #74C69D">            <span style="color: #C792EA">self</span>.transport.push(repo)</div>
<div style="background: #17352A; box-shadow: inset 3px 0 0 #74C69D">        })</div>
<div style="background: #17352A; box-shadow: inset 3px 0 0 #74C69D">        .await<span style="display: inline-block; width: 2px; height: 18px; margin-left: 1px; vertical-align: middle; background: {{accent}}"></span><span style="position: relative; top: -14px; padding: 1px 6px; border-radius: 3px; background: {{accent}}; color: #0B1222; font-size: 10px; font-weight: 700">smutje · agent</span></div>
<div>    }</div>
<div>}</div>

<div style="position: absolute; top: 30px; left: 120px; width: 360px; padding: 10px 12px; background: #18233B; border: 1px solid #33405F; border-radius: 6px; font-size: 12px; line-height: 1.5; box-shadow: 0 8px 24px rgba(0,0,0,0.35)">
<div style="color: #E9C46A">warning: unused import: `Duration`</div>
<div style="color: #AEB7CB">rust-analyzer · in sandbox</div>
<div style="display: flex; gap: 8px; margin-top: 8px"><button type="button" style="padding: 2px 8px; background: transparent; border: 1px solid #33405F; border-radius: 4px; color: #ECE8DF; cursor: pointer">Remove import</button><button type="button" style="padding: 2px 8px; background: transparent; border: 1px solid #33405F; border-radius: 4px; color: #ECE8DF; cursor: pointer">Ask Smutje</button></div>
</div>

<div style="position: absolute; top: 254px; right: 24px; display: flex; align-items: center; gap: 6px; padding: 4px; background: #111A2E; border: 1px solid #33405F; border-radius: 6px">
<span style="padding: 0 6px; font-size: 11px; color: #AEB7CB">agent change 1 of 2</span>
<button type="button" style="height: 26px; padding: 0 10px; background: #1F4D38; border: 0; border-radius: 4px; color: #C9F2DA; cursor: pointer">Accept</button>
<button type="button" style="height: 26px; padding: 0 10px; background: transparent; border: 1px solid #5A3A3A; border-radius: 4px; color: #F7B5AE; cursor: pointer">Reject</button>
</div>
</div>
</div>

<section aria-label="Terminals" style="height: 230px; flex-shrink: 0; display: flex; flex-direction: column; background: #0E1628; border-top: 1px solid #26324D">
<div style="display: flex; align-items: center; gap: 4px; padding: 0 12px; border-bottom: 1px solid #26324D">
<button type="button" style="padding: 8px 10px; background: transparent; border: 0; border-bottom: 2px solid {{accent}}; color: #ECE8DF; cursor: pointer">sandbox 1</button>
<button type="button" style="padding: 8px 10px; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #AEB7CB; cursor: pointer">sandbox 2 · Ana</button>
<button type="button" style="padding: 8px 10px; background: transparent; border: 0; border-bottom: 2px solid transparent; color: #AEB7CB; cursor: pointer">Debug console</button>
<button type="button" aria-label="New terminal" style="padding: 6px 8px; background: transparent; border: 0; color: #AEB7CB; cursor: pointer">+</button>
<div style="flex: 1"></div>
<button type="button" style="padding: 3px 10px; background: transparent; border: 1px solid #33405F; border-radius: 4px; color: #ECE8DF; font-size: 12px; cursor: pointer">Send output to Smutje</button>
</div>
<div style="padding: 10px 16px; font-size: 12px; line-height: 1.7">
<div><span style="color: {{accent}}">smutje@sandbox</span><span style="color: #AEB7CB">:~/smutje$</span> cargo clippy -p sync</div>
<div style="color: #E9C46A">warning: unused import: `std::time::Duration`</div>
<div style="color: #AEB7CB">  --&gt; crates/sync/src/push.rs:1:5</div>
<div style="color: #AEB7CB">    Finished dev profile, 1 warning</div>
<div><span style="color: {{accent}}">smutje@sandbox</span><span style="color: #AEB7CB">:~/smutje$</span> <span style="display: inline-block; width: 8px; height: 15px; vertical-align: middle; background: #ECE8DF"></span></div>
</div>
</section>
</div>
</div>

<footer style="height: 30px; flex-shrink: 0; display: flex; align-items: center; gap: 20px; padding: 0 12px; background: #111A2E; border-top: 1px solid #26324D; font-size: 12px; color: #AEB7CB">
<button type="button" aria-label="Executor: desktop. Open device switcher" style="display: flex; align-items: center; gap: 8px; height: 22px; padding: 0 10px; background: #18233B; border: 1px solid #33405F; border-radius: 11px; color: #ECE8DF; cursor: pointer"><span style="width: 7px; height: 7px; border-radius: 50%; background: #74C69D"></span>desktop · executor</button>
<span>Ln 15, Col 15</span>
<span>Rust</span>
<span>vim: NORMAL</span>
<div style="flex: 1"></div>
<span style="color: #E9C46A">1 warning</span>
<span>3 editing · CRDT live</span>
<span style="color: #74C69D">jj synced</span>
</footer>
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{"accent":{"editor":"color","default":"#E06A34","options":["#E06A34","#F08A4B","#C9562A"]},"$preview":{"width":1440,"height":900}}'>
class Component extends DCLogic {
renderVals() {
return { accent: this.props.accent ?? '#E06A34' };
}
}
</script>
</body>
</html>
````

### A.4 Desktop · Executor switcher (`Switcher.dc.html`, see 9.4)

````html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Smutje executor switcher</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500;700&amp;display=swap">
<style>
body{margin:0;background:#0B1222}
a{color:#AEB7CB;text-decoration:none}a:hover{color:#ECE8DF}
button,input{font:inherit}
</style>
</helmet>
<div style="width: 100%; height: 900px; position: relative; overflow: hidden; background: #0B1222; color: #ECE8DF; font-family: 'JetBrains Mono', monospace; font-size: 13px">

<div aria-hidden="true" style="position: absolute; inset: 0; display: flex; flex-direction: column">
<div style="height: 48px; background: #111A2E; border-bottom: 1px solid #26324D"></div>
<div style="flex: 1; display: flex">
<div style="width: 232px; background: #111A2E; border-right: 1px solid #26324D"></div>
<div style="flex: 1; display: flex; flex-direction: column; gap: 14px; padding: 24px">
<div style="width: 60%; height: 44px; border-radius: 8px; background: #141E33"></div>
<div style="width: 80%; height: 120px; border-radius: 8px; background: #141E33"></div>
<div style="width: 70%; height: 44px; border-radius: 8px; background: #141E33"></div>
</div>
<div style="width: 340px; background: #111A2E; border-left: 1px solid #26324D"></div>
</div>
<div style="height: 30px; background: #111A2E; border-top: 1px solid #26324D"></div>
</div>
<div aria-hidden="true" style="position: absolute; inset: 0; background: rgba(4,8,18,0.72)"></div>

<div style="position: relative; height: 100%; display: flex; align-items: center; justify-content: center; gap: 32px; flex-wrap: wrap; padding: 24px; box-sizing: border-box">

<div role="dialog" aria-labelledby="sw-title" style="width: 560px; max-width: 100%; display: flex; flex-direction: column; gap: 18px; padding: 24px; background: #111A2E; border: 1px solid #33405F; border-radius: 12px; box-shadow: 0 24px 64px rgba(0,0,0,0.5)">
<div style="display: flex; flex-direction: column; gap: 6px">
<h2 id="sw-title" style="margin: 0; font-size: 18px">Run this session on</h2>
<p style="margin: 0; color: #AEB7CB; line-height: 1.5">Smutje finishes the current step, snapshots the work with jj, and picks it up on the device you choose.</p>
</div>

<fieldset style="margin: 0; padding: 0; border: 0; display: flex; flex-direction: column; gap: 8px">
<legend style="margin-bottom: 8px; font-size: 11px; letter-spacing: 1px; color: #AEB7CB">EXECUTORS</legend>
<label style="display: flex; align-items: center; gap: 12px; padding: 12px 14px; background: #18233B; border: 1px solid #33405F; border-radius: 8px; cursor: pointer">
<input type="radio" name="exec" style="accent-color: {{accent}}">
<div style="flex: 1; display: flex; flex-direction: column; gap: 3px"><span style="font-weight: 700">Server</span><span style="font-size: 12px; color: #AEB7CB">smutje.code-galley.dev · always on</span></div>
<span style="display: flex; align-items: center; gap: 6px; font-size: 12px; color: #74C69D"><span style="width: 7px; height: 7px; border-radius: 50%; background: #74C69D"></span>online</span>
</label>
<label style="display: flex; align-items: center; gap: 12px; padding: 12px 14px; background: #22170F; border: 2px solid {{accent}}; border-radius: 8px; cursor: pointer">
<input type="radio" name="exec" checked style="accent-color: {{accent}}">
<div style="flex: 1; display: flex; flex-direction: column; gap: 3px"><span style="font-weight: 700">desktop-jonas <span style="font-weight: 400; color: #E3C3B3">· current</span></span><span style="font-size: 12px; color: #E3C3B3">Linux · podman · running this session</span></div>
<span style="display: flex; align-items: center; gap: 6px; font-size: 12px; color: #74C69D"><span style="width: 7px; height: 7px; border-radius: 50%; background: #74C69D"></span>online</span>
</label>
<label style="display: flex; align-items: center; gap: 12px; padding: 12px 14px; border: 1px dashed #33405F; border-radius: 8px; color: #8E98AE">
<input type="radio" name="exec" disabled>
<div style="flex: 1; display: flex; flex-direction: column; gap: 3px"><span style="font-weight: 700">laptop</span><span style="font-size: 12px">last seen 2 h ago</span></div>
<span style="font-size: 12px">offline</span>
</label>
</fieldset>

<div style="display: flex; flex-direction: column; gap: 8px">
<p style="margin: 0 0 4px; font-size: 11px; letter-spacing: 1px; color: #AEB7CB">CONNECTED TO THIS SESSION</p>
<div style="display: flex; align-items: center; gap: 10px"><span style="flex: 1">phone · Jonas</span><span style="font-size: 12px; color: #AEB7CB">answered last prompt</span><button type="button" style="padding: 2px 8px; background: transparent; border: 1px solid #33405F; border-radius: 4px; color: #ECE8DF; font-size: 12px; cursor: pointer">Disconnect</button></div>
<div style="display: flex; align-items: center; gap: 10px"><span style="flex: 1">browser · Ana</span><span style="font-size: 12px; color: #AEB7CB">in editor</span><button type="button" style="padding: 2px 8px; background: transparent; border: 1px solid #33405F; border-radius: 4px; color: #ECE8DF; font-size: 12px; cursor: pointer">Disconnect</button></div>
<div style="display: flex; align-items: center; gap: 10px"><span style="flex: 1">desktop · Jonas <span style="color: #AEB7CB">(this device)</span></span><span style="font-size: 12px; color: #AEB7CB">executor</span></div>
</div>

<div style="display: flex; justify-content: flex-end; gap: 10px">
<button type="button" style="height: 38px; padding: 0 16px; background: transparent; border: 1px solid #33405F; border-radius: 6px; color: #ECE8DF; cursor: pointer">Cancel</button>
<button type="button" style="height: 38px; padding: 0 18px; background: {{accent}}; border: 0; border-radius: 6px; color: #0B1222; font-weight: 700; cursor: pointer">Move to server</button>
</div>
</div>

<section aria-label="Handoff in progress" style="width: 340px; display: flex; flex-direction: column; gap: 14px; padding: 20px; background: #111A2E; border: 1px solid #33405F; border-radius: 12px">
<div style="display: flex; flex-direction: column; gap: 4px"><span style="font-weight: 700">Moving to server</span><span style="font-size: 12px; color: #AEB7CB">Everyone stays connected.</span></div>
<ol style="margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 10px">
<li style="display: flex; align-items: center; gap: 10px"><span aria-hidden="true" style="width: 18px; height: 18px; border-radius: 50%; background: #1F4D38; color: #C9F2DA; display: flex; align-items: center; justify-content: center; font-size: 11px">✓</span>Paused after current step</li>
<li style="display: flex; align-items: center; gap: 10px"><span aria-hidden="true" style="width: 18px; height: 18px; border-radius: 50%; background: #1F4D38; color: #C9F2DA; display: flex; align-items: center; justify-content: center; font-size: 11px">✓</span>jj snapshot pushed</li>
<li style="display: flex; align-items: center; gap: 10px; color: {{accent}}"><span aria-hidden="true" style="width: 18px; height: 18px; box-sizing: border-box; border-radius: 50%; border: 2px solid {{accent}}"></span>Server pulling changes</li>
<li style="display: flex; align-items: center; gap: 10px; color: #8E98AE"><span aria-hidden="true" style="width: 18px; height: 18px; box-sizing: border-box; border-radius: 50%; border: 2px solid #33405F"></span>Starting sandbox, LSP, MCP</li>
<li style="display: flex; align-items: center; gap: 10px; color: #8E98AE"><span aria-hidden="true" style="width: 18px; height: 18px; box-sizing: border-box; border-radius: 50%; border: 2px solid #33405F"></span>Session resumes</li>
</ol>
<div aria-hidden="true" style="height: 4px; border-radius: 2px; background: #26324D; overflow: hidden"><div style="width: 50%; height: 100%; background: {{accent}}"></div></div>
</section>
</div>
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{"accent":{"editor":"color","default":"#E06A34","options":["#E06A34","#F08A4B","#C9562A"]},"$preview":{"width":1440,"height":900}}'>
class Component extends DCLogic {
renderVals() {
return { accent: this.props.accent ?? '#E06A34' };
}
}
</script>
</body>
</html>
````

### A.5 Desktop · Settings (`Settings.dc.html`, see 9.5)

````html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Smutje settings</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500;700&amp;display=swap">
<style>
body{margin:0;background:#0B1222}
a{color:#AEB7CB;text-decoration:none}a:hover{color:#ECE8DF}
button,input,select{font:inherit}
</style>
</helmet>
<div style="width: 100%; height: 900px; display: flex; flex-direction: column; background: #0B1222; color: #ECE8DF; font-family: 'JetBrains Mono', monospace; font-size: 13px">

<header style="height: 48px; flex-shrink: 0; display: flex; align-items: center; gap: 16px; padding: 0 16px; background: #111A2E; border-bottom: 1px solid #26324D">
<div style="display: flex; align-items: center; gap: 4px; font-size: 16px; font-weight: 700"><span>smutje</span><span style="display: inline-block; width: 8px; height: 16px; background: {{accent}}"></span></div>
<span style="color: #AEB7CB">/ Settings</span>
<div style="flex: 1"></div>
<label for="setsearch" style="position: absolute; left: -9999px">Search settings</label>
<input id="setsearch" type="search" placeholder="Search settings" style="width: 320px; height: 32px; padding: 0 12px; background: #18233B; border: 1px solid #26324D; border-radius: 6px; color: #ECE8DF">
</header>

<div style="flex: 1; min-height: 0; display: flex; flex-wrap: wrap">
<nav aria-label="Settings categories" style="width: 260px; flex-shrink: 0; display: flex; flex-direction: column; gap: 2px; padding: 16px 12px; background: #111A2E; border-right: 1px solid #26324D">
<a href="#" style="padding: 9px 10px; border-radius: 6px">Account and devices</a>
<a href="#" style="padding: 9px 10px; border-radius: 6px; background: #22170F; color: #ECE8DF; box-shadow: inset 0 0 0 1px {{accent}}">Providers and models</a>
<a href="#" style="padding: 9px 10px; border-radius: 6px">Agents and permissions</a>
<a href="#" style="padding: 9px 10px; border-radius: 6px">MCP and LSP</a>
<a href="#" style="padding: 9px 10px; border-radius: 6px">Sandbox</a>
<a href="#" style="padding: 9px 10px; border-radius: 6px">Plugins</a>
<a href="#" style="padding: 9px 10px; border-radius: 6px">Appearance</a>
<a href="#" style="padding: 9px 10px; border-radius: 6px">Keybindings</a>
<a href="#" style="padding: 9px 10px; border-radius: 6px">Notifications and budgets</a>
</nav>

<main style="flex: 999 1 560px; min-width: 0; overflow: hidden; padding: 28px 40px">
<div style="max-width: 860px; display: flex; flex-direction: column; gap: 24px">
<div style="display: flex; flex-wrap: wrap; align-items: center; gap: 16px">
<h1 style="margin: 0; font-size: 20px">Providers and models</h1>
<div style="flex: 1"></div>
<div role="group" aria-label="View" style="display: flex; padding: 2px; background: #111A2E; border: 1px solid #26324D; border-radius: 6px">
<button type="button" aria-pressed="true" style="padding: 5px 14px; background: #2A1C17; border: 0; border-radius: 4px; color: {{accent}}; cursor: pointer">Form</button>
<button type="button" aria-pressed="false" style="padding: 5px 14px; background: transparent; border: 0; border-radius: 4px; color: #AEB7CB; cursor: pointer">JSON</button>
</div>
</div>

<div style="display: flex; flex-wrap: wrap; align-items: center; gap: 12px; color: #AEB7CB">
<span>Save to</span>
<div role="group" aria-label="Scope" style="display: flex; padding: 2px; background: #111A2E; border: 1px solid #26324D; border-radius: 6px">
<button type="button" aria-pressed="true" style="padding: 4px 12px; background: #18233B; border: 0; border-radius: 4px; color: #ECE8DF; cursor: pointer">User · all devices</button>
<button type="button" aria-pressed="false" style="padding: 4px 12px; background: transparent; border: 0; border-radius: 4px; color: #AEB7CB; cursor: pointer">Project</button>
<button type="button" aria-pressed="false" style="padding: 4px 12px; background: transparent; border: 0; border-radius: 4px; color: #AEB7CB; cursor: pointer">This device</button>
</div>
<span style="font-size: 12px">writes to opencode.json</span>
</div>

<div style="display: flex; flex-direction: column; border: 1px solid #26324D; border-radius: 10px; overflow: hidden">
<div style="display: flex; align-items: center; gap: 14px; padding: 14px 18px; background: #111A2E; border-bottom: 1px solid #26324D">
<span style="flex: 1; font-weight: 700">Anthropic</span><span style="font-size: 12px; color: #AEB7CB">key stored encrypted</span><span style="display: flex; align-items: center; gap: 6px; color: #74C69D"><span style="width: 7px; height: 7px; border-radius: 50%; background: #74C69D"></span>connected</span>
</div>
<div style="display: flex; align-items: center; gap: 14px; padding: 14px 18px; background: #111A2E; border-bottom: 1px solid #26324D">
<span style="flex: 1; font-weight: 700">OpenAI</span><span style="font-size: 12px; color: #AEB7CB">from env OPENAI_API_KEY</span><span style="display: flex; align-items: center; gap: 6px; color: #74C69D"><span style="width: 7px; height: 7px; border-radius: 50%; background: #74C69D"></span>connected</span>
</div>
<div style="display: flex; flex-direction: column; gap: 16px; padding: 18px; background: #141E33">
<div style="display: flex; align-items: center; gap: 14px"><span style="flex: 1; font-weight: 700">Ollama <span style="font-weight: 400; color: #AEB7CB">· OpenAI-compatible</span></span><span style="color: #E9C46A">not tested</span></div>
<div style="display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px">
<div style="display: flex; flex-direction: column; gap: 6px"><label for="p-id" style="font-size: 12px; color: #AEB7CB">Provider id</label><input id="p-id" type="text" value="ollama" style="height: 34px; padding: 0 10px; background: #0B1222; border: 1px solid #33405F; border-radius: 6px; color: #ECE8DF"></div>
<div style="display: flex; flex-direction: column; gap: 6px"><label for="p-url" style="font-size: 12px; color: #AEB7CB">Base URL</label><input id="p-url" type="url" value="http://gpu-box:11434/v1" style="height: 34px; padding: 0 10px; background: #0B1222; border: 1px solid #33405F; border-radius: 6px; color: #ECE8DF"></div>
<div style="display: flex; flex-direction: column; gap: 6px"><label for="p-key" style="font-size: 12px; color: #AEB7CB">API key or env var</label><input id="p-key" type="text" placeholder="{env:OLLAMA_KEY}" style="height: 34px; padding: 0 10px; background: #0B1222; border: 1px solid #33405F; border-radius: 6px; color: #ECE8DF"></div>
<div style="display: flex; flex-direction: column; gap: 6px"><label for="p-models" style="font-size: 12px; color: #AEB7CB">Models</label><input id="p-models" type="text" value="qwen-coder, llama" style="height: 34px; padding: 0 10px; background: #0B1222; border: 1px solid #33405F; border-radius: 6px; color: #ECE8DF"></div>
</div>
<div style="display: flex; gap: 10px">
<button type="button" style="height: 34px; padding: 0 14px; background: {{accent}}; border: 0; border-radius: 6px; color: #0B1222; font-weight: 700; cursor: pointer">Test connection</button>
<button type="button" style="height: 34px; padding: 0 14px; background: transparent; border: 1px solid #33405F; border-radius: 6px; color: #ECE8DF; cursor: pointer">Save</button>
<button type="button" style="height: 34px; padding: 0 14px; background: transparent; border: 0; color: #F7B5AE; cursor: pointer">Remove</button>
</div>
</div>
</div>

<button type="button" style="align-self: flex-start; height: 36px; padding: 0 16px; background: transparent; border: 1px dashed #33405F; border-radius: 6px; color: #ECE8DF; cursor: pointer">+ Add provider</button>

<div style="display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px">
<div style="display: flex; flex-direction: column; gap: 6px"><label for="m-def" style="font-size: 12px; color: #AEB7CB">Default model</label><select id="m-def" style="height: 34px; padding: 0 10px; background: #0B1222; border: 1px solid #33405F; border-radius: 6px; color: #ECE8DF"><option>anthropic / sonnet</option></select></div>
<div style="display: flex; flex-direction: column; gap: 6px"><label for="m-small" style="font-size: 12px; color: #AEB7CB">Small model, for titles and summaries</label><select id="m-small" style="height: 34px; padding: 0 10px; background: #0B1222; border: 1px solid #33405F; border-radius: 6px; color: #ECE8DF"><option>anthropic / haiku</option></select></div>
</div>
<p style="margin: 0; font-size: 12px; color: #AEB7CB">Context sizes and prices come from models.dev and update daily.</p>
</div>
</main>
</div>
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{"accent":{"editor":"color","default":"#E06A34","options":["#E06A34","#F08A4B","#C9562A"]},"$preview":{"width":1440,"height":900}}'>
class Component extends DCLogic {
renderVals() {
return { accent: this.props.accent ?? '#E06A34' };
}
}
</script>
</body>
</html>
````

### A.6 First run · Sign in (`Onboarding.dc.html`, see 9.6)

````html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Smutje first run sign in</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500;700&amp;display=swap">
<style>
body{margin:0;background:#0B1222}
a{color:#AEB7CB}a:hover{color:#ECE8DF}
button,input{font:inherit}
</style>
</helmet>
<div style="width: 100%; min-height: 900px; box-sizing: border-box; display: flex; align-items: center; justify-content: center; padding: 40px 24px; background: #0B1222; color: #ECE8DF; font-family: 'JetBrains Mono', monospace; font-size: 14px">
<div style="width: 100%; max-width: 1040px; display: flex; flex-wrap: wrap; border: 1px solid #26324D; border-radius: 16px; overflow: hidden; background: #111A2E">

<div style="flex: 1 1 400px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 24px; padding: 48px 32px; background: #0E1628">
<svg width="240" height="290" viewBox="90 0 220 300" role="img" aria-label="Smutje, the ship's cook, waving hello">
<path d="M120,300 Q120,268 165,262 L235,262 Q280,268 280,300 Z" fill="#FFFFFF" stroke="#0B1222" stroke-width="6"></path>
<line x1="100" y1="282" x2="300" y2="282" stroke="#14213D" stroke-width="10"></line>
<path d="M170,262 L230,262 L200,298 Z" fill="{{accent}}"></path>
<circle cx="150" cy="82" r="44" fill="#FFFFFF" stroke="#0B1222" stroke-width="6"></circle>
<circle cx="250" cy="82" r="44" fill="#FFFFFF" stroke="#0B1222" stroke-width="6"></circle>
<circle cx="200" cy="62" r="54" fill="#FFFFFF" stroke="#0B1222" stroke-width="6"></circle>
<circle cx="200" cy="200" r="70" fill="#F2C8A0" stroke="#0B1222" stroke-width="6"></circle>
<rect x="128" y="96" width="144" height="56" rx="12" fill="#FFFFFF" stroke="#0B1222" stroke-width="6"></rect>
<text x="200" y="135" text-anchor="middle" font-family="JetBrains Mono, monospace" font-weight="700" font-size="32" fill="{{accent}}">&gt;_</text>
<path d="M163,196 Q174,184 185,196" fill="none" stroke="#0B1222" stroke-width="6" stroke-linecap="round"></path>
<path d="M215,196 Q226,184 237,196" fill="none" stroke="#0B1222" stroke-width="6" stroke-linecap="round"></path>
<circle cx="158" cy="222" r="9" fill="{{accent}}" fill-opacity="0.35"></circle>
<circle cx="242" cy="222" r="9" fill="{{accent}}" fill-opacity="0.35"></circle>
<circle cx="200" cy="212" r="10" fill="#E3A77F"></circle>
<path d="M200,224 Q180,214 162,232 Q182,240 200,230 Q218,240 238,232 Q220,214 200,224 Z" fill="#0B1222"></path>
<path d="M186,246 Q200,257 214,246" fill="none" stroke="#0B1222" stroke-width="5" stroke-linecap="round"></path>
</svg>
<div style="display: flex; flex-direction: column; gap: 10px; text-align: center; max-width: 340px">
<h1 style="margin: 0; font-size: 24px">Ahoy, I'm Smutje.</h1>
<p style="margin: 0; color: #AEB7CB; line-height: 1.6">Your ship's cook for code. Sign in, and we'll have your first session cooking in five quick steps.</p>
</div>
</div>

<div style="flex: 1 1 440px; display: flex; flex-direction: column; gap: 24px; padding: 48px 44px">
<ol aria-label="Setup steps" style="margin: 0; padding: 0; list-style: none; display: flex; flex-wrap: wrap; gap: 8px; font-size: 12px">
<li style="padding: 4px 10px; border-radius: 12px; background: #22170F; border: 1px solid {{accent}}; color: #ECE8DF">1 Sign in</li>
<li style="padding: 4px 10px; border-radius: 12px; border: 1px solid #33405F; color: #AEB7CB">2 Provider</li>
<li style="padding: 4px 10px; border-radius: 12px; border: 1px solid #33405F; color: #AEB7CB">3 Sandbox</li>
<li style="padding: 4px 10px; border-radius: 12px; border: 1px solid #33405F; color: #AEB7CB">4 Project</li>
<li style="padding: 4px 10px; border-radius: 12px; border: 1px solid #33405F; color: #AEB7CB">5 Make it yours</li>
</ol>

<div style="display: flex; flex-direction: column; gap: 8px">
<label for="server" style="font-size: 12px; color: #AEB7CB">Server</label>
<input id="server" type="url" value="https://smutje.code-galley.dev" style="height: 42px; padding: 0 12px; background: #0B1222; border: 1px solid #33405F; border-radius: 8px; color: #ECE8DF">
</div>

<div style="display: flex; flex-direction: column; gap: 8px">
<label for="handle" style="font-size: 12px; color: #AEB7CB">Your AT Protocol handle</label>
<input id="handle" type="text" placeholder="you.bsky.social" style="height: 42px; padding: 0 12px; background: #0B1222; border: 1px solid #33405F; border-radius: 8px; color: #ECE8DF">
<button type="button" style="height: 44px; background: {{accent}}; border: 0; border-radius: 8px; color: #0B1222; font-weight: 700; cursor: pointer">Continue with handle</button>
</div>

<div aria-hidden="true" style="display: flex; align-items: center; gap: 12px; color: #8E98AE; font-size: 12px"><span style="flex: 1; height: 1px; background: #26324D"></span>or sign in with<span style="flex: 1; height: 1px; background: #26324D"></span></div>

<div style="display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px">
<button type="button" style="height: 44px; background: transparent; border: 1px solid #33405F; border-radius: 8px; color: #ECE8DF; cursor: pointer">GitHub</button>
<button type="button" style="height: 44px; background: transparent; border: 1px solid #33405F; border-radius: 8px; color: #ECE8DF; cursor: pointer">Google</button>
<button type="button" style="height: 44px; background: transparent; border: 1px solid #33405F; border-radius: 8px; color: #ECE8DF; cursor: pointer">Keycloak</button>
</div>

<p style="margin: 0; font-size: 12px; color: #AEB7CB; line-height: 1.6">This device gets its own token, which you can revoke any time under Account and devices.</p>
</div>
</div>
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{"accent":{"editor":"color","default":"#E06A34","options":["#E06A34","#F08A4B","#C9562A"]},"$preview":{"width":1440,"height":900}}'>
class Component extends DCLogic {
renderVals() {
return { accent: this.props.accent ?? '#E06A34' };
}
}
</script>
</body>
</html>
````

### A.7 Phone · Chat (`PhoneChat.dc.html`, see 9.7)

````html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Smutje phone chat</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500;700&amp;display=swap">
<style>
body{margin:0;background:#0B1222}
a{color:#AEB7CB}a:hover{color:#ECE8DF}
button,input{font:inherit}
</style>
</helmet>
<div style="width: 390px; height: 844px; display: flex; flex-direction: column; background: #0B1222; color: #ECE8DF; font-family: 'JetBrains Mono', monospace; font-size: 14px">

<header style="display: flex; align-items: center; gap: 8px; padding: 16px 12px 12px; background: #111A2E; border-bottom: 1px solid #26324D">
<button type="button" aria-label="Back to sessions" style="width: 44px; height: 44px; background: transparent; border: 0; color: #ECE8DF; cursor: pointer"><svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><path d="M12 4l-6 6 6 6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"></path></svg></button>
<div style="flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px"><span style="font-weight: 700; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">Fix sync push retries</span><span style="font-size: 11px; color: #AEB7CB">smutje · build agent</span></div>
<button type="button" style="height: 36px; padding: 0 12px; display: flex; align-items: center; gap: 6px; background: #22170F; border: 1px solid {{accent}}; border-radius: 18px; color: #ECE8DF; font-size: 12px; cursor: pointer"><span style="width: 7px; height: 7px; border-radius: 50%; background: #74C69D"></span>on desktop</button>
</header>

<div style="flex: 1; min-height: 0; overflow: hidden; display: flex; flex-direction: column; gap: 12px; padding: 16px">
<div style="align-self: flex-end; max-width: 82%; padding: 10px 12px; background: #1D2A45; border-radius: 12px 12px 4px 12px; line-height: 1.5">Add retries with backoff to the sync push, plus a test.</div>
<div style="display: flex; flex-direction: column; gap: 8px">
<span style="font-size: 11px; color: #AEB7CB">Smutje</span>
<span style="line-height: 1.5">Wrapping push() in a retry, three tries with exponential backoff.</span>
<button type="button" style="display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 0 12px; background: #111A2E; border: 1px solid #26324D; border-radius: 8px; color: #ECE8DF; text-align: left; cursor: pointer"><span style="padding: 1px 6px; border-radius: 4px; background: #1D2A45; color: #9DBBFF; font-size: 11px">edit</span><span style="flex: 1">push.rs</span><span style="color: #74C69D">+4</span><span style="color: #F08A80">−1</span></button>
<button type="button" style="display: flex; align-items: center; gap: 10px; min-height: 44px; padding: 0 12px; background: #111A2E; border: 1px solid #26324D; border-radius: 8px; color: #ECE8DF; text-align: left; cursor: pointer"><span style="padding: 1px 6px; border-radius: 4px; background: #1D2A45; color: #9DBBFF; font-size: 11px">bash</span><span style="flex: 1">cargo test -p sync</span><span style="color: #74C69D">ok</span></button>
</div>

<div style="display: flex; flex-direction: column; gap: 12px; padding: 14px; background: #22170F; border: 1px solid {{accent}}; border-radius: 12px">
<span style="font-weight: 700">Allow network access?</span>
<span style="font-size: 13px; color: #E3C3B3; line-height: 1.5">cargo fetch needs crates.io for the backoff crate.</span>
<div style="display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px">
<button type="button" style="height: 48px; background: {{accent}}; border: 0; border-radius: 10px; color: #0B1222; font-weight: 700; cursor: pointer">Allow</button>
<button type="button" style="height: 48px; background: transparent; border: 1px solid #5A4033; border-radius: 10px; color: #F7B5AE; cursor: pointer">Deny</button>
</div>
<button type="button" style="height: 40px; background: transparent; border: 0; color: #E3C3B3; font-size: 12px; cursor: pointer">More options: session, project</button>
</div>
</div>

<div style="display: flex; align-items: center; gap: 8px; padding: 10px 12px; border-top: 1px solid #26324D">
<label for="m-msg" style="position: absolute; left: -9999px">Message Smutje</label>
<input id="m-msg" type="text" placeholder="Message Smutje" style="flex: 1; height: 44px; padding: 0 14px; background: #111A2E; border: 1px solid #33405F; border-radius: 22px; color: #ECE8DF">
<button type="button" aria-label="Send" style="width: 44px; height: 44px; background: {{accent}}; border: 0; border-radius: 50%; color: #0B1222; cursor: pointer"><svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true"><path d="M3 9h11M10 4l5 5-5 5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"></path></svg></button>
</div>

<nav aria-label="Main" style="display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); padding: 6px 8px 22px; background: #111A2E; border-top: 1px solid #26324D; font-size: 11px">
<a href="#" aria-current="page" style="display: flex; flex-direction: column; align-items: center; gap: 4px; min-height: 48px; justify-content: center; color: {{accent}}; text-decoration: none"><svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><path d="M3 4h14v9H8l-4 3V4z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"></path></svg>Chat</a>
<a href="PhoneDiff.dc.html" style="display: flex; flex-direction: column; align-items: center; gap: 4px; min-height: 48px; justify-content: center; text-decoration: none"><svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><path d="M5 2h7l3 3v13H5z" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"></path></svg>Files</a>
<a href="#" style="display: flex; flex-direction: column; align-items: center; gap: 4px; min-height: 48px; justify-content: center; text-decoration: none"><svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><path d="M3 4h14v12H3zM6 8l3 2-3 2M11 13h3" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round"></path></svg>Terminal</a>
<a href="#" style="display: flex; flex-direction: column; align-items: center; gap: 4px; min-height: 48px; justify-content: center; text-decoration: none"><svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><circle cx="5" cy="10" r="1.5" fill="currentColor"></circle><circle cx="10" cy="10" r="1.5" fill="currentColor"></circle><circle cx="15" cy="10" r="1.5" fill="currentColor"></circle></svg>More</a>
</nav>
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{"accent":{"editor":"color","default":"#E06A34","options":["#E06A34","#F08A4B","#C9562A"]},"$preview":{"width":390,"height":844}}'>
class Component extends DCLogic {
renderVals() {
return { accent: this.props.accent ?? '#E06A34' };
}
}
</script>
</body>
</html>
````

### A.8 Phone · Diff review (`PhoneDiff.dc.html`, see 9.8)

````html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Smutje phone diff review</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500;700&amp;display=swap">
<style>
body{margin:0;background:#0B1222}
a{color:#AEB7CB}a:hover{color:#ECE8DF}
button{font:inherit}
</style>
</helmet>
<div style="width: 390px; height: 844px; display: flex; flex-direction: column; background: #0B1222; color: #ECE8DF; font-family: 'JetBrains Mono', monospace; font-size: 14px">

<header style="display: flex; align-items: center; gap: 8px; padding: 16px 12px 12px; background: #111A2E; border-bottom: 1px solid #26324D">
<a href="PhoneChat.dc.html" aria-label="Back to chat" style="width: 44px; height: 44px; display: flex; align-items: center; justify-content: center; color: #ECE8DF"><svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true"><path d="M12 4l-6 6 6 6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"></path></svg></a>
<div style="flex: 1; display: flex; flex-direction: column; gap: 2px"><span style="font-weight: 700">push.rs</span><span style="font-size: 11px; color: #AEB7CB">agent change 1 of 2 · <span style="color: #74C69D">+4</span> <span style="color: #F08A80">−1</span></span></div>
</header>

<div style="flex: 1; min-height: 0; overflow: hidden; padding: 12px 0; font-size: 12px; line-height: 26px">
<div style="display: flex; padding: 0 12px; color: #AEB7CB"><span style="width: 30px">40</span><span style="width: 14px"></span><span>impl Pusher {</span></div>
<div style="display: flex; padding: 0 12px; color: #AEB7CB"><span style="width: 30px">41</span><span style="width: 14px"></span><span>  pub async fn push(..) {</span></div>
<div style="display: flex; padding: 0 12px; background: #3A1F22; color: #F7B5AE"><span style="width: 30px">42</span><span style="width: 14px">−</span><span>    self.transport.push(repo)</span></div>
<div style="display: flex; padding: 0 12px; background: #3A1F22; color: #F7B5AE"><span style="width: 30px"></span><span style="width: 14px"></span><span>      .await</span></div>
<div style="display: flex; padding: 0 12px; background: #17352A; color: #A8E6C3"><span style="width: 30px">42</span><span style="width: 14px">+</span><span>    retry(Backoff::exponential(</span></div>
<div style="display: flex; padding: 0 12px; background: #17352A; color: #A8E6C3"><span style="width: 30px">43</span><span style="width: 14px">+</span><span>      200, 3), || {</span></div>
<div style="display: flex; padding: 0 12px; background: #17352A; color: #A8E6C3"><span style="width: 30px">44</span><span style="width: 14px">+</span><span>      self.transport.push(repo)</span></div>
<div style="display: flex; padding: 0 12px; background: #17352A; color: #A8E6C3"><span style="width: 30px">45</span><span style="width: 14px">+</span><span>    }).await</span></div>
<div style="display: flex; padding: 0 12px; color: #AEB7CB"><span style="width: 30px">46</span><span style="width: 14px"></span><span>  }</span></div>
<div style="display: flex; padding: 0 12px; color: #AEB7CB"><span style="width: 30px">47</span><span style="width: 14px"></span><span>}</span></div>

<div style="margin: 18px 16px 0; display: flex; align-items: center; justify-content: center; gap: 10px; color: #AEB7CB; font-size: 12px">
<svg width="18" height="18" viewBox="0 0 18 18" aria-hidden="true"><path d="M6 5L2 9l4 4M12 5l4 4-4 4" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"></path></svg>
Swipe for the next change
</div>
</div>

<div role="toolbar" aria-label="Edit tools" style="display: flex; gap: 6px; padding: 8px 12px; border-top: 1px solid #26324D; background: #111A2E">
<button type="button" style="flex: 1; height: 44px; background: #18233B; border: 1px solid #26324D; border-radius: 8px; color: #ECE8DF; cursor: pointer">Edit</button>
<button type="button" style="flex: 1; height: 44px; background: #18233B; border: 1px solid #26324D; border-radius: 8px; color: #ECE8DF; cursor: pointer">Comment</button>
<button type="button" style="flex: 1; height: 44px; background: #18233B; border: 1px solid #26324D; border-radius: 8px; color: #ECE8DF; cursor: pointer">Ask Smutje</button>
</div>

<div style="display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; padding: 12px 16px 26px; background: #111A2E">
<button type="button" style="height: 52px; background: #1F4D38; border: 0; border-radius: 12px; color: #C9F2DA; font-weight: 700; cursor: pointer">Accept</button>
<button type="button" style="height: 52px; background: transparent; border: 1px solid #5A3A3A; border-radius: 12px; color: #F7B5AE; font-weight: 700; cursor: pointer">Reject</button>
</div>
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{"accent":{"editor":"color","default":"#E06A34","options":["#E06A34","#F08A4B","#C9562A"]},"$preview":{"width":390,"height":844}}'>
class Component extends DCLogic {
renderVals() {
return { accent: this.props.accent ?? '#E06A34' };
}
}
</script>
</body>
</html>
````

### A.9 Phone · Executor switcher (`PhoneSwitcher.dc.html`, see 9.9)

````html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Smutje phone executor switcher</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=JetBrains+Mono:wght@400;500;700&amp;display=swap">
<style>
body{margin:0;background:#0B1222}
a{color:#AEB7CB}a:hover{color:#ECE8DF}
button,input{font:inherit}
</style>
</helmet>
<div style="width: 390px; height: 844px; position: relative; overflow: hidden; background: #0B1222; color: #ECE8DF; font-family: 'JetBrains Mono', monospace; font-size: 14px">

<div aria-hidden="true" style="position: absolute; inset: 0; display: flex; flex-direction: column">
<div style="height: 72px; background: #111A2E; border-bottom: 1px solid #26324D"></div>
<div style="display: flex; flex-direction: column; gap: 12px; padding: 16px">
<div style="align-self: flex-end; width: 70%; height: 48px; border-radius: 12px; background: #1D2A45"></div>
<div style="width: 80%; height: 20px; border-radius: 6px; background: #141E33"></div>
<div style="width: 100%; height: 44px; border-radius: 8px; background: #141E33"></div>
<div style="width: 100%; height: 44px; border-radius: 8px; background: #141E33"></div>
</div>
</div>
<div aria-hidden="true" style="position: absolute; inset: 0; background: rgba(4,8,18,0.7)"></div>

<div role="dialog" aria-labelledby="ps-title" style="position: absolute; left: 0; right: 0; bottom: 0; display: flex; flex-direction: column; gap: 16px; padding: 12px 16px 28px; background: #111A2E; border-top: 1px solid #33405F; border-radius: 20px 20px 0 0">
<div aria-hidden="true" style="align-self: center; width: 40px; height: 5px; border-radius: 3px; background: #33405F"></div>
<div style="display: flex; flex-direction: column; gap: 4px">
<h2 id="ps-title" style="margin: 0; font-size: 17px">Run this session on</h2>
<p style="margin: 0; font-size: 12px; color: #AEB7CB">Pick the strongest device that's online.</p>
</div>

<fieldset style="margin: 0; padding: 0; border: 0; display: flex; flex-direction: column; gap: 8px">
<legend style="position: absolute; left: -9999px">Executors</legend>
<label style="display: flex; align-items: center; gap: 12px; min-height: 60px; padding: 0 14px; background: #22170F; border: 2px solid {{accent}}; border-radius: 12px">
<input type="radio" name="pexec" checked style="width: 20px; height: 20px; accent-color: {{accent}}">
<div style="flex: 1; display: flex; flex-direction: column; gap: 2px"><span style="font-weight: 700">desktop-jonas</span><span style="font-size: 12px; color: #E3C3B3">current · running</span></div>
<span style="width: 8px; height: 8px; border-radius: 50%; background: #74C69D"></span>
</label>
<label style="display: flex; align-items: center; gap: 12px; min-height: 60px; padding: 0 14px; background: #18233B; border: 1px solid #33405F; border-radius: 12px">
<input type="radio" name="pexec" style="width: 20px; height: 20px; accent-color: {{accent}}">
<div style="flex: 1; display: flex; flex-direction: column; gap: 2px"><span style="font-weight: 700">Server</span><span style="font-size: 12px; color: #AEB7CB">always on</span></div>
<span style="width: 8px; height: 8px; border-radius: 50%; background: #74C69D"></span>
</label>
<label style="display: flex; align-items: center; gap: 12px; min-height: 60px; padding: 0 14px; border: 1px dashed #33405F; border-radius: 12px; color: #8E98AE">
<input type="radio" name="pexec" disabled style="width: 20px; height: 20px">
<div style="flex: 1; display: flex; flex-direction: column; gap: 2px"><span style="font-weight: 700">laptop</span><span style="font-size: 12px">offline · 2 h ago</span></div>
</label>
</fieldset>

<div style="display: flex; flex-direction: column; gap: 6px; font-size: 13px">
<p style="margin: 0; font-size: 11px; letter-spacing: 1px; color: #AEB7CB">ALSO HERE</p>
<span>browser · Ana <span style="color: #AEB7CB">· in editor</span></span>
<span>phone · you <span style="color: #AEB7CB">· this device</span></span>
</div>

<button type="button" style="height: 52px; background: {{accent}}; border: 0; border-radius: 12px; color: #0B1222; font-weight: 700; cursor: pointer">Keep on desktop</button>
</div>
</div>
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{"accent":{"editor":"color","default":"#E06A34","options":["#E06A34","#F08A4B","#C9562A"]},"$preview":{"width":390,"height":844}}'>
class Component extends DCLogic {
renderVals() {
return { accent: this.props.accent ?? '#E06A34' };
}
}
</script>
</body>
</html>
````
