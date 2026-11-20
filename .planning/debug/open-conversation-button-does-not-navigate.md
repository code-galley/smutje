---
status: diagnosed
trigger: "the button does not react to my click (Open button on a CONVERSATIONS card in the project screen)"
created: 2026-11-20T00:00:00Z
updated: 2026-11-20T00:00:00Z
---

## Current Focus

hypothesis: CONFIRMED — `select_session` (bins/client/src/app.rs:587) never touches the router, the only writer of the route is `Router::go`, and nothing derives a route from `selected_session`; the Open arm (ui_main.rs:1056-1058) calls `select_session` without the `router.go(Screen::Session)` the sidebar arm pairs with it.
test: exhaustive read of every `Router::go` call site and every read of `router.screen()`; cross-checked `select_session`'s body and the persisted-restore path.
expecting: no routing side effect anywhere → confirmed.
next_action: diagnosis complete (goal: find_root_cause_only).

## Symptoms

expected: Projects -> "UAT demo" -> CONVERSATIONS list -> click **Open** on a row opens that session's screen.
actual: "the button does not react to my click" — the frame stays on the project screen.
errors: none.
reproduction: open a project whose conversation row is already the selected session (e.g. open the session, click the project crumb to go back — the breadcrumb leaves `selected_session` set), then press Open.
started: pre-existing since 6af4d84 (2026-11-10, spec phase 6), not a phase-4 regression.

## Evidence

- timestamp: 2026-11-20
  checked: bins/client/src/ui_main.rs:1048-1058 (the CONVERSATIONS card's Open button)
  found: `if ui.button("Open").clicked() { open = true; }` ... `if open { self.select_session(&ctx, session.id); }` — one call, no route change.
  implication: the arm performs half of what the working arm performs.

- timestamp: 2026-11-20
  checked: bins/client/src/ui_main.rs:761-766 (the working sidebar arm)
  found: `self.select_session(&ctx, session); self.router.go(Screen::Session);` — the two calls side by side.
  implication: the sidebar navigates only because of its extra `router.go`; it is not evidence that `select_session` navigates.

- timestamp: 2026-11-20
  checked: bins/client/src/app.rs:587-630 (`ClientApp::select_session`, in full)
  found: early `return` when `self.selected_session == Some(session_id)`; otherwise swaps caches, sets `persisted.selected_session`, forces `mobile_tab = Chat`, loads composer/messages and connects the live stream. No mention of `self.router`.
  implication: selection is not navigation, and re-selecting the current session is a complete no-op.

- timestamp: 2026-11-20
  checked: bins/client/src/router.rs:104-131 (`Router`, field `screen` private) and every `.router` use in bins/client/src
  found: the only writers are `router.go` at ui_main.rs:432 (breadcrumbs), :758/:764 (sidebar), :1658/:1659 (palette AgentChat/FirstRun) and ui_settings.rs:32 (`open_settings`). Every other mention is a read (`router.screen()` at ui_main.rs:87, :448, :844) or a test.
  implication: `Screen` cannot change except through `Router::go`; nothing observes `selected_session` in order to set a route. There is no hidden navigation path.

- timestamp: 2026-11-20
  checked: bins/client/src/ui_main.rs:843-883 (`central` / `projects_route` / `session_route`) and main_ui:20-140
  found: the body is a pure function of `router.screen()`; `Screen::Projects` draws `project_overview` whenever a project is selected, regardless of `selected_session`.
  implication: with the route left on Projects, even a session that *was* successfully selected changes nothing on screen — hence "does not react".

- timestamp: 2026-11-20
  checked: bins/client/src/ui_main.rs:423-433 (breadcrumb arm)
  found: clicking the project crumb only calls `self.router.go(Screen::Projects)`; `selected_session` is deliberately kept (D-24 keeps session state across route changes).
  implication: the reported repro is almost certainly the *already-selected* case: the user came back from the session screen via the breadcrumb, so `select_session` early-returned and not one field changed.

- timestamp: 2026-11-20
  checked: `grep -rn "select_session"` — all call sites
  found: ui_main.rs:763 sidebar (has `router.go` at :764 → works); :1057 Open (none → broken); :1224 after "New session" creation (none → stays on the project screen); :1262 startup restore of `pending_restore_session` (none → a restart lands on Projects with a session selected); :1627 `PaletteActionKind::Session` from the "Open session · {title}" palette row (none → broken). Also `PaletteActionKind::Project` at :1626 calls `select_project` with no `router.go(Screen::Projects)` (same omission, project-shaped).
  implication: the Open button is one of four session-shaped instances of the same omission; only the sidebar arm is complete.

- timestamp: 2026-11-20
  checked: git show 6af4d84 hunk for the card and the sidebar
  found: both landed together in the phase-6 commit, and the Open arm never had a route call.
  implication: pre-existing defect, not a regression from phase 4.

- timestamp: 2026-11-20
  checked: bins/client/src/ui_main.rs:2044-2078 (`selecting_a_session_opens_the_session_screen`) and ui/screen_tests.rs:43-72 (`CASES`)
  found: the existing "reachability proof" calls `app.select_session(...)` **and** `app.router.go(Screen::Session)` by hand, so it asserts the two-call convention rather than the button's arm — it cannot fail when the arm is missing its half. `CASES` maps `Screen::Projects` to `fixtures::empty()`, which draws the welcome screen, so the CONVERSATIONS card is never rendered by the route matrix.
  implication: the defect is invisible to the current tests; a test must click the real control.

- timestamp: 2026-11-20
  checked: bins/client/src/ui/test_harness.rs (Harness::new/settle/click at :61-174, Capture::rect_of/label_center at :412-448), ui_main.rs:2251-2271 (`a_crumb_stays_clickable_at_compact_width`), screen_tests.rs:705-740 (`the_permission_answer_settles_the_card`), fixtures.rs:229-253 (`seed_projects`)
  found: `Harness::new(size, theme)` + `.settle(|ui| app.frame_ui(ui))` → `Capture`; `Capture::label_center("Open")` (AccessKit is enabled in `Harness::new`, `label`/`value` both consulted); `Harness::click(pos, |ui| app.frame_ui(ui))`; `fixtures::projects()` is "one project selected with one active session in the list", `selected_session` unset, `sessions_pending` unset. The crumb test is already the exact click-and-assert-route pattern on the Projects screen.
  implication: the project screen *can* be driven headlessly and the Open button is addressable; only the assertion is missing. With one session in the fixture, "Open" is unambiguous; `label_center` picks the topmost match, so a multi-row case would need a purpose-built fixture.

## Eliminated

- hypothesis: pointer input or hit testing is broken / an overlay absorbs the click on the card.
  evidence: `Router::go` is the only writer of the route and no code routes from `selected_session`, so a *successfully* registered click still cannot leave Projects; independently, the sidebar click on the same session navigates, and the right panel's TODO tab click switched panels. Click delivery is fine; the missing route call explains the symptom with or without it.
  timestamp: 2026-11-20

- hypothesis: `select_session` itself routes as a side effect (or a frame loop routes on `selected_session`).
  evidence: app.rs:587-630 contains no router access; grep of every `.router` use shows reads only outside `Router::go`; `central()` branches purely on `router.screen()`.
  timestamp: 2026-11-20

- hypothesis: the card's `open` flag pattern is wrong (borrow/`clicked()` on the wrong Response).
  evidence: `open` is set by exactly the Open button's `.clicked()` and consumed after the `Frame` closure in the same iteration; one "Open" literal exists in the whole crate (ui_main.rs:1049), so no shadowing.
  timestamp: 2026-11-20

## Resolution

root_cause: >
  `ClientApp::select_session` selects but never navigates, and the CONVERSATIONS card's Open arm
  (bins/client/src/ui_main.rs:1056-1058) calls it without the `self.router.go(Screen::Session)` that the
  working sidebar arm (ui_main.rs:761-765) pairs with it. The route is written only by `Router::go` and the
  body is drawn purely from `router.screen()`, so after the click the frame still renders `projects_route`.
  The reported repro is the already-selected case: the user returned to the project via the breadcrumb,
  which keeps `selected_session`, so `select_session` early-returns at app.rs:588 and *nothing* happens —
  no repaint-worthy state change at all, which matches "the button does not react to my click".

fix: (not applied — diagnose-only)
verification: (not applied)
files_changed: []

## Files Involved

- `bins/client/src/ui_main.rs:1056-1058` — the Open arm: calls `select_session` and never `router.go(Screen::Session)`.
- `bins/client/src/app.rs:587-590` — `select_session` has no router access and early-returns when the session is already selected.
- `bins/client/src/ui_main.rs:761-765` — the sidebar arm that works, and the shape a fix should copy.
- `bins/client/src/router.rs:104-131` — `screen` is private, so `Router::go` is the only way to change the route (proof that no implicit routing exists).
- Same omission, other affordances: `ui_main.rs:1224` (session just created), `:1262` (startup restore), `:1627` (palette "Open session · …", and `:1626` for the project-shaped twin).

## Suggested Fix Direction

Two shapes, both one line; the **placement** is what matters.

1. **Call site (minimal, mirrors the shipped convention)** — in the Open arm:

   ```rust
   if open {
       self.select_session(&ctx, session.id);
       self.router.go(Screen::Session);   // <- the missing half
   }
   ```

   Works for the reported repro (the route call is outside `select_session`, so the already-selected early return cannot swallow it) and matches ui_main.rs:763-764 and the doc comment on the existing reachability test. Fixes only the Open button.

2. **Centralised (one line, fixes all four session call sites)** — first statement of `select_session`, **before** the already-selected guard at app.rs:588:

   ```rust
   pub fn select_session(&mut self, ctx: &Context, session_id: SessionId) {
       self.router.go(Screen::Session);
       if self.selected_session == Some(session_id) { return; }
       ...
   ```

   Precedent: `open_settings` (ui_settings.rs:31-32) routes inside the method. Side effect to decide explicitly: the startup restore path (`pending_restore_session`, ui_main.rs:1262) would then land on the session screen instead of Projects — plausible, but it is a UX change that belongs in `docs/decisions.md`. No `router` is stored in `Persisted`, so nothing contradicts it today.

**Trap to avoid:** adding `self.router.go(Screen::Session)` *after* the early return inside `select_session` leaves the exact reported repro broken (already-selected session still does nothing).

No structural change is needed: the router, the fixture and the harness all already support the fix; only the missing call is absent.

## Test That Should Pin It

Add beside `selecting_a_session_opens_the_session_screen` (`bins/client/src/ui_main.rs:2044`), which today performs the two calls by hand and therefore cannot catch this. Drive the real control:

```rust
#[test]
fn the_conversation_open_button_opens_the_session() {
    let mut app = fixtures::projects().app();      // project selected, one session, none open
    let mut harness = Harness::new(egui::vec2(1440.0, 900.0), theme::ThemeChoice::Dark);
    let mut draw = |ui: &mut egui::Ui| app.frame_ui(ui);

    // First case: nothing selected. Open must select *and* navigate.
    let capture = harness.settle(&mut draw);
    let open = capture
        .label_center("Open")
        .expect("the CONVERSATIONS card drew no Open control");
    harness.click(open, &mut draw);
    assert_eq!(app.selected_session, Some(app.sessions[0].id), "the click must select the session");
    assert_eq!(app.router.screen(), Screen::Session, "Open must open the session screen");

    // Second case — the reported repro: back to the project via the crumb,
    // which keeps `selected_session`, then press Open again.
    app.router.go(Screen::Projects);
    let capture = harness.settle(&mut draw);
    let open = capture.label_center("Open").expect("Open vanished");
    harness.click(open, &mut draw);
    assert_eq!(
        app.router.screen(),
        Screen::Session,
        "Open must reach a session that is already selected"
    );
}
```

Harness entry points to use (all in `bins/client/src/ui/test_harness.rs`): `Harness::new(size, theme)` (:61), `Harness::settle` (:80), `Capture::label_center` (:446) or `Capture::rect_of` (:412), `Harness::click` (:146). Fixture: `ui::fixtures::projects()` (fixtures.rs:229). Precedent for exactly this pattern on the Projects screen: `a_crumb_stays_clickable_at_compact_width` (ui_main.rs:2251) — settle, `label_center`, click, assert `app.router.screen()`; the second case's "click does something" half follows `the_permission_answer_settles_the_card` (screen_tests.rs:705).

Yes, the project screen is drivable there: `ui_main.rs`'s test module already builds `fixtures::projects().app()` and renders through `app.frame_ui`, and `Harness::render(&fixtures::projects(), Screen::Projects, …)` draws `project_overview`. The route matrix (`screen_tests.rs:43-48`) is not the place — it pairs Projects with `fixtures::empty()`, i.e. the welcome screen, so no conversation card exists there.
