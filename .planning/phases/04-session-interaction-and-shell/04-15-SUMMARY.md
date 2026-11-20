---
phase: 04-session-interaction-and-shell
plan: 15
subsystem: session-model
tags: [protocol-dto, storage-write, rest-route, egui-picker, honesty, session-11]
inserted: true

# Dependency graph
requires:
  - phase: 04-session-interaction-and-shell
    provides: "`Session.model: Option<String>` and the `sessions.model` column — the slot existed, the writer did not"
  - phase: 04-session-interaction-and-shell
    provides: "04-04 — the composer's model button and `ComposerAction::pick_model`, unconsumed since that plan"
  - phase: 04-session-interaction-and-shell
    provides: "04-14 — the gate and the rule that session mutations announce themselves through `ServerAgentStore`"
provides:
  - "`UpdateSessionRequest` (double-optional `model`) in `crates/protocol`: absent, `null` and a value are three distinct bodies"
  - "`SessionRepository::set_session_model` on `PgStore` — the only post-creation writer of `sessions.model`"
  - "`ServerAgentStore::set_session_model` — row write + `SessionUpdated` append + hub publish, best-effort append"
  - "`PATCH /api/v1/sessions/{id}` — ownership-checked, trims, 400s an empty/absent field, returns the updated row"
  - "a picker anchored on the composer's model button, feeding `server default` + the reported models, with next-turn copy"
  - "`last ran …` / `model not reported` in the agent message header, so `last_model` can no longer stand in for the selection"
affects: ["SESSION-11", "Phase 5 focus mode (reuses the same composer)", "any later agent-switch plan — `agent` is an additive field on the same route"]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "A double-optional request field (absent / null / value) with a local deserializer instead of a new dependency"
    - "A session mutation goes through `ServerAgentStore` so it appends and publishes `SessionUpdated`; the row is authoritative, the event is the announcement"
    - "A selection reads the session row; anything else (the last usage event's model) is evidence and is labelled as such"
    - "A hand-drawn control asks for `primitives::touch_min_size` where it is drawn, so a later style step cannot silently drop it"

key-files:
  created:
    - .planning/phases/04-session-interaction-and-shell/04-15-PLAN.md
  modified:
    - crates/protocol/src/api.rs
    - crates/storage/src/lib.rs
    - crates/storage/tests/postgres.rs
    - crates/agent/src/run.rs
    - bins/server/src/app.rs
    - bins/server/src/routes/sessions.rs
    - bins/server/src/agent_support.rs
    - bins/server/tests/api.rs
    - bins/client/src/api.rs
    - bins/client/src/app.rs
    - bins/client/src/ui_session.rs
    - bins/client/src/ui/composer.rs
    - bins/client/src/ui_main.rs
    - bins/client/src/ui/screen_tests.rs
    - docs/decisions.md
    - .planning/REQUIREMENTS.md
    - .planning/ROADMAP.md
    - .planning/phases/04-session-interaction-and-shell/deferred-items.md

key-decisions:
  - "Next-turn semantics, not interrupt semantics: `run_inner` resolves the model once per turn, `run_turn` reloads the row, so a PATCH is inert until the next turn and no cancel route is needed. The picker's heading says 'Model for the next turn'."
  - "`{}` is a 400, not a silent no-op: a request that changes nothing must not answer 200 as if it had."
  - "No model-membership validation: `ProviderRegistry::resolve` synthesizes unknown `provider/model` ids and OpenCode accepts them; only whitespace is rejected."
  - "No protocol version bump: `PROTOCOL_VERSION`'s doc exempts added endpoints and optional fields, and no existing shape changed."
  - "`last_model` is demoted, not deleted: the chat header, composer and status bar now read the session row, and the agent message header labels the old value 'last ran …'. Without this, clearing to the default looked like a switch that did nothing."
  - "The client does not flip the selection optimistically; the PATCH reply (or the `SessionUpdated` event) is the only writer, so a failure needs no rollback."
  - "The plan's premise that `flat_button` is sub-44 px on a phone was wrong — `RichText::small()` does not shrink a button, so the phone style step already lifts it. `min_size(touch_min_size)` was kept anyway so the floor is a property of this control; the comment records the correction rather than repeating the claim."
  - "`maybe_start`'s guard is narrower than the resolution chain (`config.model`/`agent.model` are honoured by `resolve_model_id` but not by the guard). Left unchanged because it implements a recorded decision; documented in `deferred-items.md` under 04-15."

# Metrics
duration: ~35min
completed: 2026-11-20
---

# 04-15 — Set the model in a running session

## What shipped

The composer's model button was a control that reported an action nothing
handled. It now opens a picker over the server's reported models plus
`server default`; a pick issues one `PATCH /api/v1/sessions/{id}`, the session
row is written, and the update is announced as `SessionUpdated` so every
controller converges.

- **Wire:** `UpdateSessionRequest` with `model: Option<Option<String>>` — absent
  leaves it, `null` clears to the server default, a string sets it.
- **Storage:** `set_session_model` updates `model` and `updated_at` in one
  statement and returns the row; `NotFound("session")` otherwise. It is the only
  post-creation writer.
- **Server:** `ServerAgentStore::set_session_model` mirrors `set_session_status`
  (row → append `SessionUpdated` → publish; a failed append is warned). The route
  reuses `load_owned_session`, so another user's session is 404, and trims and
  rejects an empty model. `pick_model_id` was extracted from `resolve_model_id`
  so the precedence chain is unit-testable.
- **Client:** `Api::patch_session`; `ClientApp::set_session_model` +
  `apply_session_row` as the single place a reply becomes the selection;
  `model_picker_ui` anchored on the model button's rect, keyed by the composer's
  id so two mounted sessions cannot share it; `server default` sends `null`;
  failure leaves the selection untouched and toasts.

## Verification

All commands through `mbx`, exit statuses recorded.

| Command | Exit | Result |
|---|---|---|
| `mbx fmt --all` | 0 | no changes |
| `mbx clippy --workspace --all-targets -- -D warnings` | 0 | clean |
| `mbx test --workspace -- --test-threads=1` | 0 | **726 passed, 0 failed, 1 ignored, 54 targets** |
| `mbx build -p smutje-protocol --target wasm32-unknown-unknown` | 0 | 0 warnings |
| `mbx build -p smutje-client --target wasm32-unknown-unknown` | 0 | 0 warnings — the `Api::patch_json` dead-code warning from `deferred-items.md` (04-04) is gone, not moved |
| `mbx deny check` | 0 | advisories ok, bans ok, licenses ok, sources ok |

New tests, by layer:

- `crates/protocol`: `update_session_request_distinguishes_absent_null_and_value`
  (round-trips all three bodies).
- `crates/storage`: `set_session_model_writes_clears_and_bumps_updated_at`.
- `crates/agent`: `session_model_outranks_agent_config_and_default` (all four
  chain levels plus the no-model case).
- `bins/server`: `updating_a_session_model_sets_clears_and_announces_it` (trim,
  returned row, published `SessionUpdated`, event-log record, clear),
  `updating_a_session_rejects_empty_bodies_and_unknown_sessions`,
  `updating_a_session_in_another_users_project_is_not_found`.
- `bins/client`: `picking_a_model_patches_once_and_the_header_reads_it`,
  `clearing_to_the_server_default_patches_null_and_stops_showing_the_last_model`,
  `escape_closes_the_model_picker_without_patching`,
  `an_empty_model_list_says_so_instead_of_an_empty_popup`,
  `a_failed_model_change_leaves_the_selection_and_surfaces_the_error`, and the
  existing 390×844 walk extended to the trigger and every row with the picker
  open, in both themes.

## Deviations from the plan

1. **`flat_button` was not sub-44 px.** Measured by removing the new `min_size`
   and re-running the phone walk: it still passed. The explicit floor was kept
   and the comment corrected; no visual change was needed.
2. **The response is `Json<Session>`, not `Json<Event>`.** Changing this before
   dispatch made the append best-effort like `set_session_status`, so a PATCH
   cannot fail after already writing the row.
3. **`set_session_model` returns `Result<Session, StorageError>`** rather than
   `AgentError`, so the route uses the existing `From<StorageError>` mapping
   instead of inventing a conversion for an error the method never produces.

## Open item for the orchestrator

Phase 4 is still **unverified**: `04-VERIFICATION.md` records 57/61 must-haves
and four gaps (phone floor on Files/Diff/jj/Editor, the panel write-back clamp
gate, the permission POST-before-event race, and the queue flushing into a
just-started turn). This plan closes none of them and touches two of the files
they touch (`ui_session.rs`, `app.rs`), so the gap-closure plans must be written
against the tree as it now stands. `SESSION-11` is marked Complete; `SESSION-04`,
`SESSION-08` and `SESSION-09` are still `Pending` and should be flipped only as
their gaps close.
