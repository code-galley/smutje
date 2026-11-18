---
phase: "04"
slug: "session-interaction-and-shell"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-11-18"
---

# Phase 4 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| user keystroke → composer | Enter, Shift+Enter, arrows and Escape decide between submit, newline, popup and nothing | input events |
| composer → server | A draft or a queued message is posted as a session message | user-authored text |
| event stream → permission card | `PermissionAsked` / `PermissionResolved` decide what may be answered and what is settled | decisions, decider |
| panel drag → persisted blob | A size and two collapse booleans leave the process and come back on restart | panel geometry |
| layout class → egui id space | The class and role salt every panel, scroll and composer id | id space |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-04-01 | Spoofing / Repudiation | `permission_prompt::status_line` | high | mitigate | An answered prompt has its own arm and never reports "waiting"; the decider prints only when the event carries one, otherwise "who is not reported" | closed |
| T-04-02 | Denial of service | `ui_session::permissions_ui` + `reducer::resolved` | medium | mitigate | The settled list clears at each checkpoint **and is capped** (`MAX_SETTLED_PERMISSIONS`) because a non-jj project emits no checkpoint — a review finding, now closed | closed |
| T-04-03 | Tampering | `permission_prompt::choices` | medium | mitigate | The buttons come from the prompt's own `choices`, so a decision the server did not offer cannot be posted | closed |
| T-04-04 | Spoofing | harness `press_with` / `type_text` / `drag` | high | mitigate | Each helper injects real events across the passes egui needs; the drag probe was proved on the shipped splitter, not a stub | closed |
| T-04-05 | Repudiation | the drag probe | high | mitigate | The probe fails if the splitter does not move; its evidence is a measured rect change, not a narration | closed |
| T-04-06 | Tampering | `tab_until_focused` promotion | low | mitigate | Promoted, not duplicated: one walk shared by the gallery and the phone sweep | closed |
| T-04-07 | Tampering / DoS | `composer::classify` | high | mitigate | One exact `modifiers.is_none()` decision before the widget; Shift+Enter reaches the field, and the old global `consume_key` is **deleted** | closed |
| T-04-08 | Spoofing | composer popup + key decision | high | mitigate | The decision is scoped to the composer's own focus id (`CompletionPopup` gives that id to the `TextEdit`), so another field keeps its Enter — a review finding, now closed | closed |
| T-04-09 | Elevation of privilege | `slash_commands` / `run_palette` | high | mitigate | `/` is derived from `palette_actions()`, and a totality test proves every offered name maps to a handled action | closed |
| T-04-10 | Information disclosure | `editor_util::mention_paths` | low | mitigate | Mentions come from the loaded tree and session-touched paths; an empty list is honest and no search endpoint is invented | closed |
| T-04-11 | Repetition / stranding (flush) | `flush_queue` + `flush_ready` | high | mitigate | One message per completed turn: `armed_at` re-arms on every pop and a second message waits for the next checkpoint | closed |
| T-04-12 | DoS (self-inflicted) | `flush_ready` | high | mitigate | Queues only while `status == Active`; an unknown session sends rather than queues, so nothing can wedge | closed |
| T-04-13 | Tampering | `post_message` error arm | medium | mitigate | A failed queued send returns to the front of the queue and resets the deadline | closed |
| T-04-14 | Information disclosure | `save_composer` | low | mitigate | Drafts live in memory per session and never reach the persisted blob | closed |
| T-04-15 | Tampering (state collision) | `request_focus` / session ids | high | mitigate | `FocusRequest { target, token }` plus per-session composer ids; the two-mounted test compares AccessKit ids, not labels | closed |
| T-04-16 | Repetition | `handle_shortcuts` | high | mitigate | The global Cmd/Ctrl+Enter arm is deleted and a `concat!`-needle scan keeps it gone | closed |
| T-04-17 | DoS (silent) | discipline scans | low | mitigate | The scans still run and still fail on a new violation; the phase adds two | closed |
| T-04-18 | Data loss / tampering | `Persisted.panels` | high | mitigate | `#[serde(default)]` + a lenient deserializer; a frozen old blob and a partial object both parse, and the token survives | closed |
| T-04-19 | Tampering (state collision) | `LayoutClass` + panel salts | high | mitigate | Every panel id carries the class (and role); a salt-distinctness test proves two classes cannot share a `PanelState` | closed |
| T-04-20 | DoS (UI) | `theme::terminal_height` | low | mitigate | The terminal keeps a bounded `size_range`; 168/230 are defaults, not fixed sizes | closed |
| T-04-21 | Tampering (silent corruption) | `ui_main` write-back | high | mitigate | The write is gated on a >0.5 pt change and persisted once the drag ends; two differing `Persisted` sizes prove the read, and a drag lands on disk | closed |
| T-04-22 | Spoofing (stale state) | first-frame `PanelState` eviction | medium | mitigate | A stale `PanelState` is evicted before the first frame so the persisted size wins | closed |
| T-04-23 | Repudiation | `problems_panel` | medium | mitigate | Problems lists only diagnostics from open files; an empty list is honest | closed |
| T-04-24 | Repudiation (vacuous evidence) | `screen_tests` walk | high | mitigate | The walk carries a minimum checked count and excludes only `ScrollBar`/`Splitter`; a 32 px target fails it | closed |
| T-04-25 | DoS (usability) | composer geometry | high | mitigate | The composer sits above the whole chrome stack (status bar *and* mobile tabs), asserted geometrically and arithmetically | closed |
| T-04-26 | Tampering (density regression) | `theme::apply` | high | mitigate | One `interact_size` step raises the touch floor without retuning the type ramp | closed |
| T-04-27 | Spoofing | icon-only buttons | low | mitigate | The `+` carries "New project" and is keyboard-activatable | closed |
| T-04-28 | Repudiation (vacuous acceptance) | the session matrix | high | mitigate | Seven states × two sizes × two themes with route-specific signatures and a coverage guard | closed |
| T-04-29 | Repudiation (lost rationale) | `docs/decisions.md` | high | mitigate | Nine entries record the phase's decisions, including the decider shortfall and the `Active`-not-`streaming` correction | closed |
| T-04-30 | Tampering (build slip) | the phase gate | medium | mitigate | fmt, clippy `-D warnings`, the workspace suite and both wasm builds run at the gate | closed |
| T-04-31 | Repetition / stranding (send side) | `send_plan` | high | mitigate | `status == Active` alone queues (not `streaming`), and a draft send that leaves a queue arms the grace deadline — a review finding, now closed | closed |
| T-04-SC | Tampering | `mbx`/cargo installs | high | mitigate | No dependency added; the popup ships inside the pinned egui | closed |

*Status: open · closed · open — below high threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| AR-04-1 | T-04-01 | The server writes `decided_by: None` for every resolution (the permission route drops `AuthContext`), so "who decided" cannot be named on screen. The prompt shows the decision and says the answer was not reported; the gap is recorded in `docs/decisions.md` and fixing it is server work this milestone forbids | project owner (explicit decision) | 2026-11-18 |
| AR-04-2 | T-04-19 | `LayoutClass` is derived from width only, so two windows of different classes never coexist in one process; the class salt is for a restart on a different device class, which is the requirement | project owner (roadmap decision) | 2026-11-18 |

*Accepted risks do not resurface in future audit runs.*

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-11-18 | 31 | 31 | 0 | gsd orchestrator (L1 artifact audit, asvs_level 1) |

**Findings raised by the phase's own code review and closed before verification** (not in the plan-time register; recorded so the register is not read as "nothing was found"):

- **CR-01** — the composer's `classify` ran unconditionally and stripped the submit Enter from the **global** input, so the palette's own Enter never fired on the session screen and Enter in any other field posted the draft. Fixed: the decision is gated on `has_focus(composer_id)` — `CompletionPopup` gives its id to the `TextEdit` — with `enter_belongs_to_another_field_while_it_has_the_focus` pinning it.
- **CR-02** — the settled-permission list cleared only on `SyncCheckpoint`, which a non-jj project never emits, so cards accumulated forever in a slot that does not scroll. Fixed: `MAX_SETTLED_PERMISSIONS` caps it, pinned by `the_settled_list_stays_bounded_without_a_checkpoint`.
- **CR-03** — a message queued behind a *draft* send had no grace deadline, so the idle fallback posted it into the turn the draft had just started. Fixed: the deadline is armed before the spawn when a queue is left behind, pinned by `a_draft_send_with_a_queue_arms_the_grace_deadline`.

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-11-18
