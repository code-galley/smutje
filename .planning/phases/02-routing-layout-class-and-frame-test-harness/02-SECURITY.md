---
phase: "02"
slug: "routing-layout-class-and-frame-test-harness"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-11-17"
---

# Phase 2 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| server/agent → client renderer | Turn text, tool output and diffs arrive from the server and are painted; fixtures cross the same renderer in tests | untrusted display text |
| test harness → shipped shell | The harness must call the shipped frame function; a divergence makes every later screen test prove the wrong code | none (code identity) |
| unified patch → parser | A tool result or checkpoint can carry arbitrary patch text, including binary markers, CRLF and absent newlines | untrusted text |
| row model → editor apply path | Parsed rows drive a hunk action that writes to the editor buffer | untrusted indices |
| component constructors → AccessKit tree | Every interactive control publishes a role and a label to the accessibility tree | UI metadata |
| source tree → discipline scans | The scans enforce FOUND-05/11 and the single breakpoint; their allowlists are the enforcement surface | source text |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-02-01 | Spoofing | `ui/test_harness.rs` capture + assertions | high | mitigate | The harness calls `ClientApp::frame_ui`, the same function `eframe::App::ui` calls; three must-fail tests (zero shapes, missing signature, below minimum) prove it can fail; `assert_drew` refuses an empty signature list | closed |
| T-02-02 | Denial of service | route transition | high | mitigate | `Router::go` holds only a `Screen`; no route transition calls `close_session` or evicts `session_cache` | closed |
| T-02-03 | Denial of service | `Router::go`, `central()`, `handle_shortcuts` | high | mitigate | Escape is consumed only while a modal is open (`owns_escape`), so the editor keeps its own Escape; a test pins the boundary | closed |
| T-02-04 | Spoofing | five route bodies in `ui_main.rs` | medium | mitigate | Each route body draws only its own content; the 40-case matrix requires a string only that route paints | closed |
| T-02-05 | Denial of service | `main_ui` panel mounting | high | mitigate | One `LayoutClass` decides panel mounts; per-class tests assert the mounted set at 599/600 and 899/900 | closed |
| T-02-06 | Spoofing | per-class frame tests | medium | mitigate | Each class names its own resolution; a mis-labelled size fails its assertion | closed |
| T-02-07 | Tampering | `ui::diff::parse` | high | mitigate | Pure function over `&str`, no I/O, bounded at `MAX_DIFF_LINES`; the truncation count comes from `parse_with_remainder`, not re-derived | closed |
| T-02-08 | Information disclosure | `ui::diff::show` | low | accept | The painter draws only rows it was given; it renders exactly the text of a patch the client already holds | closed |
| T-02-09 | Tampering | `live_diff_hunks_ui` / `hunk_ranges` | high | mitigate | Ranges derive from the shared rows; `hunk_rows_match_the_editor_hunks` pins the equality | closed |
| T-02-10 | Tampering | `apply_hunk_actions` boundary | medium | mitigate | Actions are bounded by the parsed hunk ranges; out-of-range indices are rejected | closed |
| T-02-11 | Spoofing | `assert_controls_are_labelled`, all seven constructors | high | mitigate | Predicate is exactly `is_input(role) \|\| role == Role::Unknown`; egui's scroll bar is out, an anonymous clickable rect is in, and the must-fail test proves it panics | closed |
| T-02-12 | Tampering | keyboard activation | medium | mitigate | Tab+Enter reaches the `+` and the selected tab and fires their own actions | closed |
| T-02-13 | Spoofing | `screen_tests.rs` matrix | high | mitigate | Every case names a route-only signature and a measured floor; a screen that stops drawing fails | closed |
| T-02-14 | Denial of service | size coverage | medium | mitigate | Four sizes × two themes; a Phone destination now draws over any selected tab | closed |
| T-02-15 | Tampering | helper migration | medium | mitigate | The gallery frame test is the behavioural backstop, run green before each move | closed |
| T-02-16 | Tampering | `no_strong_in_ui` scan bypass | medium | mitigate | Needle built from `concat!` fragments; a whole literal in the scan's own file fails it | closed |
| T-02-17 | Tampering | six moved helpers | high | mitigate | Call sites repointed in the same commit; the gallery pins their rendering | closed |
| T-02-18 | Tampering | `no_strong_in_ui` | medium | mitigate | The scan walks `src/` with `rs_files_under` and fails on any occurrence | closed |
| T-02-19 | Tampering | `no_components_module_references` | high | mitigate | Rooted at `src/`, empty allowlist, self-match guard; the module is deleted | closed |
| T-02-20 | Spoofing | final gallery assertion | medium | mitigate | Tall capture asserts every group title and the full-tree label predicate | closed |
| T-02-SC | Tampering | `mbx`/cargo installs | high | mitigate | No dependency added; `Cargo.lock` unchanged for this phase; `mbx deny check` policy untouched | closed |

*Status: open · closed · open — below high threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| AR-02-1 | T-02-08 | The diff painter renders text the client already holds from the server; it introduces no new disclosure surface and logs nothing | project owner (roadmap decision) | 2026-11-17 |

*Accepted risks do not resurface in future audit runs.*

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-11-17 | 20 | 20 | 0 | gsd orchestrator (L1 artifact audit, asvs_level 1) |

**Findings raised by the phase's own code review and closed before verification** (they were not in the plan-time register; recorded here so the register is not read as "nothing was found"):

- **CR-01** — an unconditional global `consume_key(Escape)` removed the key before any UI, killing the editor's vim insert→normal, its finder and its popups. Fixed: `owns_escape()` gates the consume; `escape_belongs_to_the_focused_widget_when_nothing_is_open` pins it.
- **CR-02** — at Phone width a routed destination was drawn only under the `Chat` tab, so navigating from another tab showed the destination's breadcrumb over the previous panel. Fixed: Phone draws any non-`Session` route; `a_phone_destination_draws_over_any_selected_tab` pins it.

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-11-17
