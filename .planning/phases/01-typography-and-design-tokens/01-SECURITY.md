---
phase: "01"
slug: "typography-and-design-tokens"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-11-17"
---

# Phase 1 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| upstream release → repository | Font bytes enter the build from GitHub once, at authoring time; after that they are compile-time constants | binary font assets |
| font bytes → font parser | `skrifa`/`harfrust` parse the committed bytes at startup on every platform | untrusted-ish binary input |
| source tree → test scan | The scans read `.rs` files at test time; their allowlists are the enforcement surface of FOUND-05 and §2.3 | source text |
| persisted blob → client | `Persisted` is read from disk or `localStorage` and may come from an older or newer build | preferences, session token |
| `ctx.data` → every screen | The accent read by `colors(ctx)` on all 25 call sites | display preference |
| palette → painted pixel | An orphan literal is a colour the contrast matrix never measures | none (compile-time) |
| panic payload → visible DOM | Arbitrary formatted text crosses into the page at the worst possible moment | panic message + location |
| browser console → developer | The glyph probe line is logged verbatim | glyph-class summary |
| evidence artifacts → repository | Screenshots and quoted console lines are committed or pasted into planning evidence | images, console text |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-01-01 | Tampering | `assets/fonts/*.ttf` supply chain | high | mitigate | Fetched once from the pinned `v2.304` release URL; archive (5,622,857 B) and each face byte-count and sha256 verified and recorded in `01-01-SUMMARY.md`; bytes committed; nothing downloads at build or run time | closed |
| T-01-02 | Elevation of privilege | font parsing in `skrifa`/`harfrust` | low | accept | Bytes are constants from a pinned release, no new parser added, and `deny.toml` carries the `ttf-parser` advisory with a documented reason | closed |
| T-01-03 | Elevation of privilege | `no_strong_in_ui` source scan | low | mitigate | Scan roots itself at `env!("CARGO_MANIFEST_DIR")/src/ui`, skips non-`.rs`, reports file and line, and never executes what it reads (`ui/mod.rs`) | closed |
| T-01-04 | Tampering | `Persisted::accent` deserialization | medium | mitigate | `deserialize_with = "deserialize_accent"` degrades an unknown variant to `Rust` instead of failing the blob; `legacy_settings_without_an_accent_load` covers missing and unknown values (`state.rs`) | closed |
| T-01-05 | Information disclosure | settings blob contents | low | accept | The blob already holds the token; this phase adds one enum field and no secret, and adds no logging | closed |
| T-01-06 | Repudiation | contrast table completeness | medium | mitigate | Two-way completeness (listed-but-unmeasured and measured-but-unlisted both fail) plus `ROW_COUNT`/`SYNTAX_ROW_COUNT` constants (`theme.rs`) | closed |
| T-01-07 | Tampering | `colour_literals_live_only_in_theme` allowlist | low | mitigate | Per-file expected counts for `ui_terminal.rs`, non-zero visited-file assertion, and an asserted classifier (`ui/mod.rs`) | closed |
| T-01-08 | Tampering | spacing rename across 30 files | low | mitigate | Delete-and-enumerate in one commit, exact-value array test, and a diff proving no change but the `space::` identifier (`theme.rs`, `01-06` verification) | closed |
| T-01-09 | Information disclosure | `install_panic_hook` payload | high | mitigate | The hook formats `PanicHookInfo` only — no environment, argv, token or request body (`main.rs:95-119`) | closed |
| T-01-10 | Tampering | panic text rendered into the page | medium | mitigate | `Element::set_text_content` (never `inner_html`), fixed node id, fixed server-authored style (`main.rs:112-119`) | closed |
| T-01-11 | Information disclosure | gallery screenshots used as evidence | low | mitigate | Evidence is the gallery only (fixtures, no session state); no screenshot of the real client is committed | closed |
| T-01-SC | Tampering | npm/pip/cargo installs | high | mitigate | No package installed by this phase; `Cargo.lock` unchanged apart from the client's own already-declared `web-sys` features; `mbx deny check` policy unchanged | closed |

*Status: open · closed · open — below high threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| AR-01-1 | T-01-02 | The font parser handles only bytes from one pinned upstream release, with no user-supplied font input in this milestone; the `ttf-parser` advisory is already documented in `deny.toml` | project owner (roadmap decision) | 2026-11-17 |
| AR-01-2 | T-01-05 | The settings blob already stores the session token today; adding `accent` introduces no new secret and no new logging path | project owner (roadmap decision) | 2026-11-17 |

*Accepted risks do not resurface in future audit runs.*

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-11-17 | 12 | 12 | 0 | gsd orchestrator (L1 artifact audit, asvs_level 1) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-11-17
