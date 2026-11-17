# Deferred Items — Phase 3

Out-of-scope discoveries logged during plan execution. Not fixed here
(`SCOPE BOUNDARY` in the executor deviation rules).

## 2026-11-17 — `Api::patch_json` is dead on wasm32 (pre-existing)

- **Found during:** 03-01 task 3's wasm32 gate (`mbx build -p smutje-client
  --target wasm32-unknown-unknown`).
- **Warning:** `method patch_json is never used` at `bins/client/src/api.rs:702`.
- **Why it is pre-existing:** every caller (`executor_update_message`,
  `executor_set_status`) is `#[cfg(not(target_arch = "wasm32"))]`, so the
  method is only read on native targets. Plan 03-01 changes neither `api.rs`
  nor any wasm gating; the warning is a property of `api.rs` alone.
- **Not fixed because:** unrelated to this plan's files, and the fix (a
  `cfg_attr` allow or a cfg on the method) is a client-API cleanup that no
  plan in this phase owns.
- **Impact:** none on the wasm build, which succeeds. The plan's no-warning
  gate is satisfied for every file this plan touched; the remaining warning
  is recorded here for the phase gate to pick up.

## 2026-11-17 — `mbx deny check` cannot run here (pre-existing environment gap)

- **Found during:** 03-08 task 3's phase gate.
- **Failure:** `mbx deny check` exits 101 with `error: no such command: 'deny'`;
  `cargo-deny` is not installed in this worktree (`command -v cargo-deny` finds
  nothing). The same gap was recorded for every plan of Phase 2.
- **Why it is not auto-fixed:** installing `cargo-deny` is a package-manager
  install, which the executor deviation rules exclude from auto-fix; the
  environment, not the repository, is the cause.
- **Impact:** this phase adds no dependency, so there is no new licence
  surface, but "deny passed" cannot be claimed from here. The other five gate
  commands pass.

## 2026-11-17 — Markdown links have no hover destination (disclosed, not fixed)

- **Found during:** 03-08 task 2, checking the decision entry's claim against
  `ui/markdown.rs`.
- **Gap:** `Span::Link` keeps its destination, but the painter styles the label
  and never shows the destination on hover (`ui/markdown.rs:997-1008` has no
  `on_hover_text`); no `open_url` exists either.
- **Why it is not auto-fixed:** it is pre-existing UI work owned by the
  markdown plan (03-03), outside this plan's copy/docs scope; the decision
  entry records the truth rather than the plan's expected wording.
- **Impact:** a link is an absent affordance, not a fake one. A later phase
  that adds an opener should also add the hover text.
