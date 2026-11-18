---
phase: 04-session-interaction-and-shell
reviewed: 2026-11-18T00:00:00Z
depth: standard
files_reviewed: 22
files_reviewed_list:
  - bins/client/src/app.rs
  - bins/client/src/editor_util.rs
  - bins/client/src/reducer.rs
  - bins/client/src/router.rs
  - bins/client/src/state.rs
  - bins/client/src/theme.rs
  - bins/client/src/ui/composer.rs
  - bins/client/src/ui/fixtures.rs
  - bins/client/src/ui/gallery.rs
  - bins/client/src/ui/mod.rs
  - bins/client/src/ui/permission_prompt.rs
  - bins/client/src/ui/primitives.rs
  - bins/client/src/ui/screen_tests.rs
  - bins/client/src/ui/sidebar.rs
  - bins/client/src/ui/test_harness.rs
  - bins/client/src/ui/text.rs
  - bins/client/src/ui_context.rs
  - bins/client/src/ui_editor.rs
  - bins/client/src/ui_main.rs
  - bins/client/src/ui_session.rs
  - bins/client/src/ui_terminal.rs
  - docs/decisions.md
findings:
  critical: 3
  warning: 10
  info: 7
  total: 20
  necessity: 2
status: issues_found
---

# Phase 4: Code Review Report

**Reviewed:** 2026-11-18
**Depth:** standard
**Files Reviewed:** 22
**Status:** issues_found

## Summary

Phase 4's structure is good: the reducer stays free of egui, the key decision is pure
(`classify`, `send_plan`, `flush_ready`), the panel salts are correctly derived from the
same helpers the panels mount with, and the "who decided" honesty rule is enforced in one
table (`ui/text.rs::permission_decision_label`). The per-class `Persisted` blob parses old
blobs, `LayoutClass` in the salt does keep two classes apart, and `PanelState` eviction is
keyed identically to `Panel::id` (`egui-0.37.0/src/containers/panel.rs:974-976`,
`id_salt.rs:38-41`) — those three claims hold.

What does not hold is the central interaction claim of the phase. `classify` is documented
as "composer-scoped" but it runs unconditionally whenever the composer draws and consumes
the frame's Enter from the *global* `InputState`, so it owns Enter on the whole session
screen (CR-01). The settled-permission list is documented as "bounded by the turn" but its
only clear is the `SyncCheckpoint` arm, and the server does not emit that event for every
turn (CR-02). And the queue's "never into a live turn" guard is armed on the flush path
only, so a message queued because `send_pending` was set is posted into the turn the
in-flight post just started (CR-03) — the exact stranding T-04-11 was written to prevent.

The phone floor is the least complete part: the walk covers 2 of the 7 phone tabs, and the
tabs it skips mount 21 px rows and four `.small_button`s that bypass `interact_size`.

The queue's bookkeeping itself (`armed_at` vs `checkpoints`, the 5 s deadline, FIFO order,
re-arming per turn) is sound on the paths it covers; the defects are at the edges — session
switching, the draft-send path, and the missing repaint.

---

## Critical Issues

### CR-01: `classify` consumes the frame's Enter globally, so the command palette's Enter dies and a draft posts from any field

**File:** `bins/client/src/ui/composer.rs:178` (decision at `:367-419`); consequence at `bins/client/src/ui_main.rs:1481-1482`

**Issue:** `Composer::show` calls `classify` on every frame the composer draws, with no
focus gate:

```rust
let submit = ui.input_mut(|input| classify(input, popup_was_open));
```

`classify` removes the submit Enter from `input.events` (`composer.rs:412`,
`input.events.retain(...)`) — the global `InputState`, not a focus-filtered view. The
composer is mounted on every Session-route frame (`ui_session.rs:307-315`), and
`main_ui` draws it *before* the palette and the dialogs (`app.rs:1027-1038`: `main_ui` →
`dialogs_ui` → `palette_ui`). Two provable consequences:

1. **The command palette's Enter never works on the session screen.** `palette_ui`
   activates the selected row with `consume_key(Modifiers::NONE, Key::Enter)`
   (`ui_main.rs:1481-1482`). That event was already stripped by `classify` earlier in the
   same frame, so `consume_key` finds nothing. This happens even with an *empty* draft —
   `classify` strips the event before anyone asks whether there is text.
2. **Enter in any other text field posts the draft.** With a draft in the composer,
   pressing Enter in the editor's code area, the jj checkpoint field, or the create-session
   dialog title returns `Submit::Send`; `composer_ui` then calls `submit_composer`
   (`ui_session.rs:544-555`) and posts whatever the composer held. The editor (drawn in the
   right panel, before `CentralPanel`) also inserts its newline from its own clone of the
   events, so one keystroke does two things.

The phase's own discipline test (`ui/mod.rs`, `no_enter_shortcut_in_handle_shortcuts`)
pins only that `app.rs` has no Enter arm; it cannot see this, and no frame test presses
Enter with focus anywhere but the composer. `handle_shortcuts`' comment ("runs only while
the composer draws") conflates *drawn* with *focused*.

**Fix:** gate the decision on the widget's own focus. The popup gives the `TextEdit` the
composer id (`egui-0.37.0/src/widgets/text_edit/completion.rs:273`, `text_edit.id(id)`), so
the previous frame's focus is exactly the right predicate:

```rust
// The field's id is the composer id (`CompletionPopup::show` calls `text_edit.id(id)`).
let focused = ui.memory(|memory| memory.has_focus(id));
let submit = if focused {
    ui.input_mut(|input| classify(input, popup_was_open))
} else {
    Submit::Ignore
};
```

Add a regression test that focuses the palette's query field (or a second `TextEdit`) on the
Session route and asserts (a) the palette's Enter runs its action and (b) `action.send` is
false.

---

### CR-02: Settled permission cards are cleared only by `SyncCheckpoint`, which many sessions never receive — the list is neither turn-bounded nor bounded at all

**File:** `bins/client/src/reducer.rs:252-274` (the only clear), `bins/client/src/ui_session.rs:408-452` (unbounded paint)

**Issue:** `SessionState::resolved` is appended on every `PermissionResolved`
(`reducer.rs:193-204`) and cleared in exactly one place — the `SyncCheckpoint` arm:

```rust
self.resolved.clear();
```

That event is not guaranteed. `bins/server/src/turn.rs:154-170` appends `SyncCheckpoint`
only when `state.sync.is_some()` **and** `sync.checkpoint(...)` succeeds, and
`sync_service.rs:226` requires the project to be jj-initialised. `state.sync` is `None`
whenever `SMUTJE_SYNC` is off or `jj` is not runnable (`bins/server/src/state.rs:124-138`),
and `checkpoint` returns `Err` for any project that was never sync-initialised. Permission
prompts do not depend on sync at all — they run over the broker — so on a non-jj project or
a sync-disabled deployment:

- every answered prompt appends to `resolved` and nothing ever removes it;
- `permissions_ui` paints every entry above the composer, outside the scroll area
  (`ui_session.rs:303`, `:439-451`), so the settled cards grow until they push the
  transcript and the composer off the screen — the exact failure the arm's comment claims
  to prevent;
- `SessionState` is cached across session switches (`app.rs:606-617`), so the growth
  survives navigation.

Even with sync enabled the bound is weak: `resolved` has no cap, so one turn that asks
twenty prompts stacks twenty full cards in a non-scrolling slot. Separately, the *open*
`permissions` list is never reconciled at a turn boundary either, so a prompt whose turn
died stays answerable forever.

**Fix:** drive the clear from a turn boundary the client can always see. The cheapest
in-reducer fix is to clear `resolved` (and drop stale open prompts) on `MessageUpdated` of
the turn's final assistant message — but the robust one is an explicit turn-end signal.
Short of a protocol change, bound it: clear on `SessionUpdated` when the status leaves
`Active`/`WaitingForPermission`, and cap the paint (e.g. keep the last 3 and render
"+N earlier"), and render the block inside a `ScrollArea` with `max_height`. Also clear
`resolved` in `apply_history`/session selection so a cached state cannot carry it in.

```rust
EventPayload::SessionUpdated { session } => {
    if !matches!(session.status, SessionStatus::Active | SessionStatus::WaitingForPermission) {
        self.resolved.clear();      // the turn this client is watching is over
        self.permissions.clear();   // and nothing in it is still answerable
    }
    self.session = Some(session);
}
```

---

### CR-03: A message queued because a post was in flight is flushed into the turn that post started

**File:** `bins/client/src/app.rs:777-811` (`flush_queue`), `:669-698` (`submit_composer`), `:156-170` (`flush_ready`); ordering at `:892`/`:901`

**Issue:** `awaiting_turn_until` is only ever armed by `flush_queue` (`app.rs:809`). The
`SendPlan::Queue` arm explicitly leaves it alone:

```rust
SendPlan::Queue => {  // reached when send_pending is true and the session is Idle
    ...
    entry.queue.push(message);
    // Arming is not flushing: the deadline is left alone here.
}
```

So: idle session, user presses Enter, then presses Enter again before the POST resolves
(a user who sees nothing happen and hits it again). The second submit queues because
`send_plan` returns `Queue` on `send_pending` (`app.rs:119-122`). When the POST resolves,
`poll_session` runs `observe_session` then `flush_queue` (`ui_session.rs:146-147`) — and
`flush_queue` runs *before* `live.poll` in the same frame (`app.rs:892` vs `:901`), so the
client's status is still the previous frame's `Idle` and the server's
`SessionUpdated{Active}` has not been folded:

- `known`, `queued == 1`, `status == Idle`, `streaming == false`, `send_pending == false`;
- `checkpoints == armed_at` (armed at enqueue), `awaiting_turn == false`;

→ `flush_ready` returns true via the idle fallback and posts message 2 into the turn
message 1 just started. `maybe_start` then refuses to start a second turn and `run_turn`'s
message snapshot is already taken, so message 2 is stored, shown, and never answered — the
T-04-31 defect this phase exists to remove, on a path its tests do not drive.

The same latency also means the *Send* path can double-post directly (second Enter after the
first POST resolved but before `Active` is folded). That manifestation predates this diff;
the queue version is new.

**Fix:** arm the deadline on every successful post, not only on a flush, so the guard is a
property of "a post left this client":

```rust
fn post_message(&mut self, text: String, from_queue: bool) {
    ...
    if promise.is_some() {
        if let Some(entry) = self.composers.get_mut(&session_id) {
            entry.awaiting_turn_until = Some(self.now + TURN_START_GRACE_SECS);
        }
        ...
    }
}
```

and drop the duplicate arm in `flush_queue` (or keep both; idempotent). Add a test that
drives `poll_session` with a ready *successful* `send_pending` promise, a queue that was
filled by the `send_pending` branch, and a still-`Idle` session, and asserts
`flush_queue` posts nothing.

---

## Warnings

### WR-01: A send in flight on a session switch is dropped with no recovery

**File:** `bins/client/src/app.rs:520-535` (`close_session`), `bins/client/src/ui_session.rs:67-104`

**Issue:** `close_session` unconditionally clears the only record of the in-flight text:

```rust
self.send_pending = None;
self.pending_send_text = None;
self.pending_send_from_queue = false;
```

The spawned request keeps running, but its result is never observed, so neither the success
arm nor the error arm runs. If the request failed — the case that exists precisely so the
text can be restored — the message is gone: not in the draft (`clear_session` then clears
the buffer), not back at the front of the queue, and no toast. The error arm has a second
hole of its own: `if self.selected_session == Some(session_id) && let Some(text) =
self.pending_send_text.take()` (`ui_session.rs:87-94`) silently discards a queued message
when the promise resolves after a switch *within* `poll_session`'s frame window, leaving
`pending_send_text` set to a stale value.

**Fix:** in `close_session`, before clearing, route the in-flight text back where it
belongs (draft if `!pending_send_from_queue`, front of that session's queue otherwise), or
return the promise's outcome into a per-session "unconfirmed" slot. At minimum drop the
`selected_session` guard from the queue re-insert — the entry is keyed by `session_id`
already, so it can be restored even when another session is open.

### WR-02: The panel write-back is gated on "any pointer down anywhere", so a clamped window is persisted — and it flushes to disk every frame of a drag

**File:** `bins/client/src/ui_main.rs:290-306`

**Issue:** the doc (and `docs/decisions.md`, "The write-back is gated on
`pointer.any_down()`… A clamped frame … is not something the user chose") claims the gate
distinguishes a user drag from a clamp. It does not: `ctx.input(|i| i.pointer.any_down())`
is true for a press *anywhere* in the window. A window narrower than `size_range.min` (or
the terminal's 120 px floor) makes `observed` differ from `stored` by more than 0.5 pt on
every frame; the next click anywhere in the app writes the clamped value into `Persisted`
and silently shrinks the saved layout — the T-04-21 failure, still reachable.

Second issue: `dirty_persist` is set on every frame the size changes during a drag, and
`persist_if_dirty` runs every frame (`app.rs:1117`) with `storage.flush()` — a full blob
write per frame while dragging, for the duration of the drag.

**Fix:** gate on the panel's own resize handle, which the panel already knows: use the
`Panel`'s `drag_stopped()`/`dragged()` response (egui exposes it on the resize handle id,
`panel.rs:751-762`) instead of `pointer.any_down()`, and write only when `drag_stopped()`.
If you keep a per-frame write, at least require `observed` to be strictly inside
`size_range` so a clamp can never be stored.

### WR-03: The phone touch floor misses the tabs the walk does not visit — 21 px file rows and four `.small_button`s

**File:** `bins/client/src/ui_context.rs:500` (rows), `:412`, `:471`, `:554`, `:765` (buttons); coverage at `bins/client/src/ui/screen_tests.rs:1250-1290`

**Issue:** `every_phone_hit_target_meets_the_touch_floor` walks only the Chat and Sessions
tabs (`screen_tests.rs:1252-1288`). At 390 px the mobile tab bar mounts
`MobileTab::Files | Diff | Sync` (`ui_main.rs:91-99`), and those panels contain:

- the file tree's rows, a hand-painted 21 px `allocate_exact_size` rect with
  `Sense::click()` (`clickable_row(ui, 21.0, …)`, `ui_context.rs:500` — an anonymous node the
  walk *would* catch, via its `Role::Unknown` clause);
- `ui.small_button("↻")` (`:412`, `:554`, `:765`) and `ui.small_button("Open editor")`
  (`:471`) — `.small_button` carries `min_size: Vec2::ZERO`, which is exactly the class the
  plan says `interact_size` cannot reach.

The rows also never appear in any frame test: no fixture loads a file tree
(`ui/fixtures.rs` has no `files.root`), so `files_panel` always paints the spinner.

**Fix:** extend the walk to every `MobileTab` (a loop over the seven variants, with a
non-vacuity floor per tab), and raise the two offenders: give the tree row
`primitives::touch_min_size(ui).y.max(21.0)` and replace the four `small_button`s with
`egui::Button::new(…).small().min_size(primitives::touch_min_size(ui))`, as
`ui_terminal.rs:339-355` and `ui/sidebar.rs:93-108` already do.

### WR-04: The phone pill reports 44 px but the interactive band is clipped

**File:** `bins/client/src/ui/primitives.rs:297-314`

**Issue:** `pill` registers a `TOUCH_TARGET`-tall band centred on the capsule:

```rust
let response = ui.interact(rect, drawn.id.with("touch-floor"), egui::Sense::click());
```

`Ui::interact` stores `interact_rect: self.clip_rect().intersect(rect)`
(`egui-0.37.0/src/ui.rs:964`). On the phone the status panel is exactly 44 px with zero
vertical inner margin (`ui_main.rs:68-74`, `status_frame(…, true)`), and its single row is a
top-aligned `ui.horizontal` (`ui/status_bar.rs:73`) whose capsule is ~20 px tall. The band
therefore runs from about −12 to +32 in panel space; everything above 0 is clipped away, so
the hit area is ~32 px while the AccessKit node — and the test assertion
(`screen_tests.rs:1269-1280`, `capture.rect_of("no executor")`) — reports 44. The claim in
the doc comment that "the bounds AccessKit reports are the bounds a thumb has to hit" is not
what the code produces.

**Fix:** allocate the band instead of overlaying it, so the row is as tall as the target:
`let (rect, _) = ui.allocate_exact_size(vec2(capsule_width, size::TOUCH_TARGET), Sense::hover())`
and paint the capsule centred in `rect`, then `ui.interact(rect, …)`. Alternatively, centre
the status row vertically (`ui.with_layout(Layout::centered_and_justified(...).with_main_axis…)`)
so the band fits inside the clip, and assert the *intersection of the node rect with the
panel rect* in the test.

### WR-05: A prompt answered from this client never renders as a settled card — it vanishes

**File:** `bins/client/src/ui_session.rs:112-121` (pre-existing `retain`, now load-bearing), `bins/client/src/reducer.rs:193-204`

**Issue:** `SESSION-04` says an answered prompt "settles rather than vanishes". The settled
card is fed only by `PermissionResolved` finding the prompt still in `permissions`
(`reducer.rs:193-204`; "a resolution without an ask settles nothing" is deliberate). But the
POST arm removes the prompt first:

```rust
Ok((request_id, Ok(()))) => {
    self.session.permissions.retain(|prompt| prompt.request_id != request_id);
}
```

The `permission_pending` poll runs before `live.poll` in the same frame (`app.rs:892` vs
`:901`), and the HTTP response is produced as soon as the oneshot is signalled
(`bins/server/src/agent_support.rs:157-182`) — the `PermissionResolved` event
(`agent_support.rs:283-292`) is appended afterwards by the agent task — so the retain is
what the client sees first.
The optimistic `permission_answers` entry is then pruned in the same pass
(`ui_session.rs:134-139`), so the card disappears with no confirmation, and the event that
arrives next frame finds no prompt. Net effect: the settled card only ever appears for
prompts answered by *another* editor.

**Fix:** don't remove the prompt locally on a successful POST; let the event settle it (the
optimistic `answered(...)` card already covers the round trip). If the local removal is kept
for a prompt the server will not re-report, move the prompt into `resolved` instead of
dropping it.

### WR-06: A failed permission POST leaves the card permanently "answered"

**File:** `bins/client/src/ui_session.rs:122-124`, `bins/client/src/app.rs:813-834`

**Issue:** `answer_permission` inserts into `permission_answers` optimistically, and entries
are pruned only when the prompt leaves `permissions` (`ui_session.rs:134-139`). The error arm
of the promise only toasts:

```rust
Ok((_, Err(error))) => { self.toast_error(format!("Permission answer failed: {error}")); }
```

so the prompt stays in `permissions`, the optimistic answer stays in the map, and
`permissions_ui` (which keys on `permission_answers`) keeps painting the card as
`answered(Some("you"), decision)` — with the buttons gone, so the user cannot retry. Only a
session switch or a stream replay recovers it.

**Fix:** in the error arm, `self.permission_answers.remove(&request_id)` so the card returns
to its button state.

### WR-07: `composers` is not cleared on logout or on a new login, unlike every other per-account field

**File:** `bins/client/src/ui_login.rs:183-215` (`logout`), `:132-178` (`apply_auth`); field at `bins/client/src/app.rs:252-253`

**Issue:** both flows enumerate every piece of per-account state (`session_cache.clear()`,
`permission_pending.clear()`, `close_session()`, `settings_data` default, …) but neither
clears `composers`. Worse, `logout` calls `close_session()`
(`ui_login.rs:205`), which calls `save_composer()` — so the signed-out account's *current
draft* is deliberately written into `composers` and survives the logout, alongside every
other session's draft and any queued messages (`QueuedMessage.text` is unpublished user
text). It cannot be replayed into another account (session ids differ), but it is residual
in-memory user content on a shared device and it defeats the "nothing is persisted"
hygiene the decision record claims.

**Fix:** `self.composers.clear();` in both `logout` and `apply_auth`, next to
`session_cache.clear()`. Consider a `clear_account_state()` helper so the list cannot be
extended without this being noticed.

### WR-08: The queue can stall forever because nothing requests a repaint for it

**File:** `bins/client/src/app.rs:936-987` (`has_pending`), `:777-811`

**Issue:** `has_pending` enumerates in-flight promises but not `composers` — neither a
non-empty queue nor a pending `awaiting_turn_until` deadline. After a flushed post that
starts no turn, `send_pending` resolves, nothing else is pending, no `request_repaint_after`
is issued, and eframe will not run another pass until an input event arrives. The 5 s
deadline therefore never expires until the user moves the mouse: exactly the "wedge" the
deadline exists to prevent, degraded to "until the next interaction".

**Fix:** add `|| self.composers.values().any(|c| !c.queue.is_empty())` to `has_pending`
(the 120 ms poll already there is a fine cadence), or request a repaint at the deadline
explicitly when arming it.

### WR-09: `FocusRequest` is not scoped to a session and its token check cannot fire

**File:** `bins/client/src/app.rs:637-663`

**Issue:** the doc says "`token` distinguishes successive requests for the same target" and
"a consumer that somehow reads a stale request still cannot act on a newer one", but the
only use is `debug_assert!(request.token <= self.focus_token);` — trivially true, since
every request is issued from `request_focus`, which just incremented the counter. The request
carries no session id, so a request issued while session A is open (e.g. `post_message`
resolving while the route is `Settings`, or `ui_editor`'s "insert into chat" while the user
navigates) is consumed by whichever composer draws next — possibly session B's — and moves
the caret there.

**Fix:** give `FocusRequest` the session it was issued for (`Option<SessionId>`) and let
`take_focus(target, session)` refuse a mismatch; or drop `token`/`focus_token` entirely and
document that the request is target-only. Both are fine; the current shape promises a
guarantee it does not implement.

### WR-10: The terminal height is persisted per class only, while the panel id is salted per role — the 230 px default is unreachable

**File:** `bins/client/src/state.rs:42-51` (`PanelPrefs`), `bins/client/src/ui_main.rs:142-178`; dead helper at `bins/client/src/theme.rs:491-502`

**Issue:** `terminal_panel_salt(layout, role)` puts the role in the id salt ("so one role
cannot remember the other's size"), but the *default size* always comes from
`self.persisted.panels(layout).terminal`, and `PanelPrefs` has one `terminal` field per
class. `PanelPrefs::default` uses `size::TERMINAL_SESSION` for all three classes, so
`theme::terminal_height(TerminalRole::Editor)` / `size::TERMINAL_EDITOR` (230) are never
read by anything. When Phase 8 mounts the editor terminal with `TerminalRole::Editor`, it
will open at the session's dragged height, and a drag there will overwrite the session's
value — the salt gives two `PanelState`s but only one persisted number.

**Fix:** make the persisted height role-keyed (`terminal_session` / `terminal_editor`, or
`PanelPrefs::terminal: [f32; 2]` indexed by role), have `PanelPrefs::default` take its two
values from `theme::terminal_height`, and use the role to select the field in
`write_back_panel_size`. That also makes `terminal_height` live code again.

---

## Info

### IN-01: Two `Composer`s with `session: None` share one id

**File:** `bins/client/src/ui/composer.rs:456-458`

**Issue:** `composer_id(session) = Id::unique(("composer", session))`; the claim is "two
mounted composers … cannot share a popup state or a focus slot", and the test only compares
`Some(a)`/`Some(b)`/`None`. `ui/gallery.rs:515-527` mounts two composers, both `session:
None`, so they share `mention_open` and the completion-popup state: typing `@x` into one
makes the other's `classify` see `popup_was_open == true` and ignore Enter.
**Fix:** add a discriminant (`Id::unique(("composer", session, slot))` from a caller-supplied
`&'static str`) or amend the doc to say the id is unique per *session*, not per mount.

### IN-02: `send_plan`'s `streaming` parameter is dead by design

**File:** `bins/client/src/app.rs:96-124`
**Category:** necessity
**Issue:** **Generality without instantiation.** The parameter exists "so a caller passes
everything the decision could need", but the body discards it (`let _ = streaming;`) and
there is exactly one call site (`app.rs:674-680`), so the state a caller might key on is
never instantiated. A parameter that must never be read is a trap for the next editor, who
will "fix" the `let _ =` and reintroduce the stranding bug the doc goes on to describe.
**Fix:** drop the parameter and keep the reasoning in the doc comment; the call site reads
better without a value the callee must ignore.

### IN-03: `theme::terminal_height`, `TerminalRole::Editor`'s 230 px, and stale `#[allow(dead_code)]`s

**File:** `bins/client/src/theme.rs:487-502`, `bins/client/src/editor_util.rs:206-244`, `bins/client/src/state.rs:199-222`
**Issue:** `terminal_height` has no caller (`#[allow(dead_code)]`); its only reason to exist
is the 230 value, covered by WR-10. In the other direction, `editor_util::mention_paths`
still carries `#[allow(dead_code)]` **and** a doc comment saying "the binary target has no
caller" — it has had one since `ui_session.rs:496`. `Persisted::panels`/`panels_mut` and
`PanelLayout::get`/`get_mut` also carry dead-code allows while being called from
`ui_main.rs:124/151/239/253`.
**Fix:** delete `terminal_height` if WR-10 is fixed differently; drop the stale allows and
the stale paragraph so a real dead-code warning can surface next time.

### IN-04: `PanelPrefs.phone.*` and `compact.right` are written or read by nothing

**File:** `bins/client/src/state.rs:72-110`, `bins/client/src/ui_main.rs:61-102`, `:119`
**Issue:** Phone returns before any resizable panel is mounted and Compact never mounts the
right panel (`!compact && self.right_open`), so `panels(Phone)` and `panels(Compact).right`
are never read, and only Desktop writes `right`. Four of the twelve persisted numbers are
dead weight in the blob (they do make the per-class test pass).
**Fix:** keep them if the intent is future-proofing, but say so; otherwise store only what
can be observed and default the rest.

### IN-05: `FocusTarget::SessionMention` has no constructor

**File:** `bins/client/src/app.rs:48-56`
**Category:** necessity
**Issue:** **Generality without instantiation.** The variant is added "so a mention insert
and Phase 5's chat composer have a target to ask for", but nothing constructs it
(`#[allow(dead_code)]` on the variant is the proof), and a second *variant* is not what
makes a target list matchable — `take_focus` compares a single value.
**Fix:** land the variant with its first consumer; the enum is already exhaustive-checked,
so adding it later costs nothing.

### IN-06: `TranscriptView.at_bottom` is write-only in the product

**File:** `bins/client/src/ui_session.rs:29-41`, `:362-366`
**Issue:** the screen stores `at_bottom` every frame, but the only reads are the tests
(`settle_until_at_bottom`, `:1035`, `:1040`) — the layout and the jump control both use the
local. The doc claims "read back here — on the next frame for the layout, in the tests for
the behaviour"; the first half is not true.
**Fix:** either use it (it is the natural predicate for "should the ↓ latest control exist")
or mark it `#[cfg(test)]`.

### IN-07: `seed_open_flags` runs once, for whichever class happens to be first

**File:** `bins/client/src/ui_main.rs:50-54`, `:238-242`
**Issue:** starting the app at Phone width seeds `right_open`/`terminal.open` from
`panels.phone`; growing the window to Desktop then mounts the desktop panels from the
*phone* flags, ignoring `panels.desktop` for that run. (The documented intent — a mid-run
class change must not override the user — is about the user's *current* choice, which was
never made at Desktop.)
**Fix:** seed per class on the first frame that class is in force, tracking the seeded class
rather than a single bool, and only re-seed when no user toggle has happened for that class.

---

_Reviewed: 2026-11-18_
_Reviewer: the agent (gsd-code-reviewer)_
_Depth: standard_
