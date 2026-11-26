// SPDX-License-Identifier: AGPL-3.0-or-later
//! Session view: streamed messages, tool cards, diffs, permissions, composer.

use std::collections::HashSet;

use egui::{CollapsingHeader, Frame, Label, Panel, RichText, ScrollArea, Ui};
use smutje_protocol::{MessageId, MessageRole, SessionStatus};

use crate::{
    app::{ClientApp, FocusTarget},
    chat_stream::{MessageRef, Presentation, StreamItem, ToolRef, ToolResultRef},
    reducer::short_time,
    task, theme,
    theme::Colors,
    theme::size,
    theme::space,
    ui::{
        permission_prompt::PermissionPrompt,
        primitives::{self, error_banner, hint, notice_banner},
        text,
    },
};

/// What the transcript's scroll area reported last frame, plus the pending jump.
///
/// The scroll position itself lives in egui's memory, keyed by the area's
/// salted id. `ScrollArea`'s `State` keeps `offset` and `max_offset` private and
/// there is no `is_at_bottom()`, so the screen records what the last
/// [`egui::containers::scroll_area::ScrollAreaOutput`] saw and reads it back
/// here — on the next frame for the layout, in the tests for the behaviour.
#[derive(Debug, Clone, Copy, Default)]
pub struct TranscriptView {
    /// True when the view was at the end of its content, within half a point.
    ///
    /// Defaults to `false`: the first frame has not measured anything yet.
    pub at_bottom: bool,
    /// Set by the jump control, consumed by the next frame's scroll closure.
    pub jump_to_latest: bool,
    /// The clamped vertical offset last frame, kept so a test can prove the
    /// view did not move. It is not used for layout; egui owns the position.
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the scroll tests"))]
    pub offset: f32,
    /// The scroll viewport's screen rect last frame, from the area's
    /// `ScrollAreaOutput::inner_rect`. Recorded so a frame test can assert a
    /// painted row sits inside the visible window (the prompt-reveal test).
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the reveal test"))]
    pub viewport: Option<egui::Rect>,
}

impl ClientApp {
    /// Fetches message history for a session.
    pub fn load_messages(&mut self, session_id: smutje_protocol::SessionId) {
        let api = self.api.clone();
        self.messages_pending = task::spawn(async move {
            let result = api.messages(session_id, 500).await;
            (session_id, result)
        });
    }

    /// Polls message, send, and permission promises.
    pub fn poll_session(&mut self, _ctx: &egui::Context) {
        if let Some((session_id, result)) = task::take_ready(&mut self.messages_pending)
            && self.selected_session == Some(session_id)
        {
            match result {
                Ok(messages) => self.session.apply_history(messages),
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not load messages: {error}"));
                }
            }
        }

        if let Some((session_id, result)) = task::take_ready(&mut self.send_pending) {
            let from_queue = std::mem::take(&mut self.pending_send_from_queue);
            match result {
                Ok(response) => {
                    self.pending_send_text = None;
                    if self.selected_session == Some(session_id) {
                        self.session.apply(response.event.payload);
                        // A post that landed leaves the caret in the composer,
                        // so the user can keep typing — the affordance the old
                        // bool provided, now a named request.
                        self.request_focus(FocusTarget::SessionComposer);
                    }
                }
                Err(error) => {
                    if from_queue {
                        // T-04-13: the text came from the queue, so it returns
                        // to the **front** of the queue — not into the draft,
                        // where the user would post it a second time. No turn can
                        // start from a post that never left, so the idle fallback
                        // must stay eligible.
                        if self.selected_session == Some(session_id)
                            && let Some(text) = self.pending_send_text.take()
                        {
                            let message = self.queued_message(text);
                            let entry = self.composers.entry(session_id).or_default();
                            entry.queue.insert(0, message);
                            entry.awaiting_turn_until = None;
                        }
                    } else if self.composer.is_empty()
                        && let Some(text) = self.pending_send_text.take()
                    {
                        self.composer = text;
                    }
                    self.note_error(&error);
                    self.toast_error(format!("Could not send message: {error}"));
                }
            }
        }

        if let Some((_session_id, result)) = task::take_ready(&mut self.model_pending) {
            match result {
                // The reply is the updated row: the one place a model change
                // becomes the selection. No optimistic flip before it, so a
                // failure below leaves the labels untouched.
                Ok(session) => self.apply_session_row(session),
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not change model: {error}"));
                }
            }
        }

        let ready: Vec<String> = self
            .permission_pending
            .iter()
            .filter(|(_, promise)| promise.poll().is_ready())
            .map(|(request, _)| request.clone())
            .collect();
        for request in ready {
            let Some(promise) = self.permission_pending.remove(&request) else {
                continue;
            };
            match promise.try_take() {
                Ok((_, Ok(()))) => {
                    // The POST only records the answer. The prompt stays open
                    // until `PermissionResolved` arrives: it is the only thing
                    // that can title the settled card, and the event is the
                    // authority on who won. The optimistic answer below keeps
                    // showing the user's pick until then.
                }
                Ok((_, Err(error))) => {
                    if error.status == Some(404) {
                        // The broker holds prompts in memory, so the server
                        // answering 404 means this request is not pending in
                        // the process that received the answer — a restart, or
                        // a prompt that timed out. No `PermissionResolved` is
                        // coming for it, so drop the stale card here instead of
                        // leaving a prompt the user can never settle.
                        self.session
                            .permissions
                            .retain(|prompt| prompt.request_id != request);
                        self.permission_answers.remove(&request);
                        // The status is the other half of the stale prompt: a
                        // replay can leave `waiting_for_permission` with no
                        // card to answer, and `flush_ready` refuses to post
                        // while it sees that status. There is nothing left to
                        // wait for, so settle the row to `idle` and let the
                        // queue move.
                        if self.session.permissions.is_empty()
                            && self.session.status() == SessionStatus::WaitingForPermission
                            && let Some(session) = self.session.session.as_mut()
                        {
                            session.status = SessionStatus::Idle;
                        }
                        self.toast_info("That permission prompt is no longer pending.");
                    } else {
                        self.toast_error(format!("Permission answer failed: {error}"));
                    }
                }
                Err(pending) => {
                    self.permission_pending.insert(request, pending);
                }
            }
        }

        // Keep the optimistic map no larger than the open prompts: an answer is
        // dropped once its prompt leaves `permissions`, which only the
        // `PermissionResolved` event does.
        self.permission_answers.retain(|request, _| {
            self.session
                .permissions
                .iter()
                .any(|prompt| &prompt.request_id == request)
        });

        // The queue moves on the polling path because that is where every other
        // promise is polled, and `flush_ready` makes the decision, so a frame
        // test can exercise it without waiting for a timer. Observe first: a
        // live turn (or a spent deadline) clears the awaiting-turn guard, and the
        // flush then reads that fresh state.
        self.observe_session();
        self.flush_queue();
    }

    /// Draws the open session.
    pub fn session_view(&mut self, ui: &mut Ui) {
        let colors = theme::colors(ui.ctx());
        let status = self.session.status();
        let metadata = self
            .session
            .session
            .clone()
            .or_else(|| self.selected_session_meta().cloned());
        let title = metadata.as_ref().map_or_else(
            || "untitled session".to_owned(),
            |session| session.title.clone(),
        );
        // The selection is the session row, never `last_model`: a cleared
        // session must say `server default` and must not keep showing what the
        // previous turn happened to run on (04-15).
        let model = self.selected_model_label();
        let agent = metadata
            .as_ref()
            .and_then(|session| session.agent.clone())
            .unwrap_or_else(|| "build".to_owned());
        let narrow = ui.available_width() < 540.0;
        // SESSION-06: the turn is the count of folded checkpoints and the change
        // is the last checkpoint's id — nothing is defaulted. Both conditions
        // are needed: a checkpoint can arrive before the counter is bumped, and
        // the counter alone would print a turn with no change id. With no
        // checkpoint, nothing is painted on the right: no `turn 0`, no `jj —`.
        let turn_label = self
            .session
            .last_checkpoint
            .as_ref()
            .filter(|_| self.session.checkpoints > 0)
            .map(|checkpoint| {
                format!(
                    "turn {} · jj {}",
                    self.session.checkpoints,
                    text::short_change(&checkpoint.change.change_id, 4)
                )
            });

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.add(
                    Label::new(
                        RichText::new(title)
                            .monospace()
                            .strong()
                            .size(17.0)
                            .color(colors.text),
                    )
                    .truncate(),
                );
                // The server-reported status chip is the only activity signal.
                // An inferred suffix was true before the first token and false
                // while text streamed (Pitfall 1), so it is gone for good.
                ui.label(
                    RichText::new(format!(
                        "{} · {} · {} events",
                        agent, model, self.session.event_count
                    ))
                    .small()
                    .color(colors.text_muted),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(label) = &turn_label {
                    ui.add(
                        Label::new(RichText::new(label).small().color(colors.text_muted))
                            .truncate(),
                    );
                }
                if narrow {
                    // SESSION-09/T-04-27: the small class gives a button no
                    // minimum, so a thumb cannot reliably hit it, and a glyph
                    // is not an accessible name. Both are fixed here, at the
                    // two controls the phone header carries.
                    let reconnect = ui
                        .add(
                            egui::Button::new("↻")
                                .small()
                                .min_size(primitives::touch_min_size(ui)),
                        )
                        .on_hover_text("Reconnect");
                    reconnect.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, "Reconnect")
                    });
                    if reconnect.clicked() {
                        let ctx = ui.ctx().clone();
                        self.live
                            .reconnect(&ctx, &self.api.base, &self.api.token, self.now);
                    }
                    let reload = ui
                        .add(
                            egui::Button::new("↻")
                                .small()
                                .min_size(primitives::touch_min_size(ui)),
                        )
                        .on_hover_text("Reload messages");
                    reload.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, "Reload messages")
                    });
                    if reload.clicked()
                        && let Some(session) = self.selected_session
                    {
                        self.load_messages(session);
                    }
                } else {
                    if ui
                        .button(RichText::new("RECONNECT").small())
                        .on_hover_text("Reconnect the event stream")
                        .clicked()
                    {
                        let ctx = ui.ctx().clone();
                        self.live
                            .reconnect(&ctx, &self.api.base, &self.api.token, self.now);
                    }
                    if ui.button(RichText::new("REFRESH").small()).clicked()
                        && let Some(session) = self.selected_session
                    {
                        self.load_messages(session);
                    }
                }
                primitives::status_chip(ui, status, &colors);
                primitives::dot(
                    ui,
                    if self.live.state.is_open() {
                        colors.accent
                    } else {
                        colors.warning
                    },
                    if narrow { "" } else { self.live.state.label() },
                    &colors,
                );
            });
        });

        ui.add_space(space::P4);
        if let Some(error) = &self.live.error {
            error_banner(ui, &colors, error);
        }
        if status == SessionStatus::WaitingForPermission && self.session.permissions.is_empty() {
            notice_banner(
                ui,
                &colors,
                "The executor is waiting for a permission answer that is not in this stream.",
            );
        }

        ui.add_space(space::P8);

        // The salt names the session: two mounted session views (Phase 5's
        // focus mode, a phone sheet) must not share the panel's state.
        Panel::bottom(("smutje-composer", self.selected_session))
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(colors.bg_panel)
                    .stroke(egui::Stroke::new(1.0, colors.border))
                    .inner_margin(theme::margin(space::P12)),
            )
            .show(ui, |ui| self.composer_ui(ui, &colors));

        // SESSION-07: the transcript sticks to the bottom only while the user is
        // already there. `stick_to_bottom(true)` *is* the un-stick/re-stick
        // behaviour — any consumed scroll clears the stuck flag, and the area
        // recomputes it when the offset reaches the end — so nothing here
        // re-implements the physics.
        //
        // The salt names the session: the route root already salts by screen
        // (`ui_main.rs`), but two mounted transcripts (Phase 5's focus mode, a
        // phone sheet) would otherwise share this area's offset, and the frame
        // harness disables egui's id-clash warning, so the collision would be
        // silent.
        let session_id = self.selected_session;
        let mut jump = self.transcript.jump_to_latest;
        let mut last_rect = None;
        let mut answers = Vec::new();
        // A new ask is the one arrival allowed to move the view (2026-11-26):
        // a request id not seen in this session's transcript arms a reveal to
        // the transcript's end, so the question the user must answer is at the
        // bottom of the chat even when they were reading further up. The arm
        // is once per id; the flight is pending — re-targeted, instantly, with
        // the live viewport until the view reports the bottom — because the
        // arm frame's viewport can shrink on the next one and streamed rows
        // extend the end under any stale target. Streamed rows never arm it:
        // SESSION-07's stick-only rule and the jump control keep governing
        // them.
        let reveal_pending = self.reveal_arm(ui);
        let out = ScrollArea::vertical()
            .id_salt(("transcript", session_id))
            .stick_to_bottom(true)
            // Targets apply inside the pass that sets them: a pending target
            // (the default `animated`) marks the frame `had_explicit` for the
            // area's own sticky follow and suppresses the stuck recompute
            // while it waits, which is how a reveal once left the view
            // stranded mid-transcript and how stickiness was lost on the
            // mount that armed it. Instant landing keeps the sticky flag
            // maintained every frame; the jump control snaps for the same
            // reason (see the 2026-11-26 decision).
            .animated(false)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let items = crate::chat_stream::items(&self.session);
                self.chat_items_ui(ui, &items, &colors, &mut last_rect);
                // The prompts are the transcript's final rows, not chrome
                // (D-41 superseded, 2026-11-26): the pending ask paints with
                // the tool call it interrupts and the settled cards follow it,
                // so they scroll with the history. They update `last_rect`, so
                // the tail below and the jump target both end at the prompts
                // and sticking still holds them in view.
                self.permission_rows_ui(ui, &colors, &mut last_rect, &mut answers);
                // Keep the last row clear of the composer edge. The gap is part
                // of the jump target below: a rect that stopped at the last row
                // would land the view 12 pt short of the end, where the offset
                // never equals the maximum — the area would stay un-stuck and
                // the jump control would never disappear.
                ui.add_space(space::P12);
                if last_rect.is_some() {
                    last_rect = Some(ui.min_rect());
                }
                if jump && let Some(rect) = last_rect {
                    // Never assign an infinite offset directly: that writes
                    // into the scroll state and lays the frame out at an
                    // unbounded offset before the clamp. `scroll_to_rect` sets
                    // a target and re-arms sticking when it arrives — with the
                    // instant area above, in the same pass.
                    ui.scroll_to_rect(rect, Some(egui::Align::BOTTOM));
                    jump = false;
                } else if reveal_pending && let Some(rect) = last_rect {
                    // The arrival's ride to the end. Instant via the area
                    // flag: a pending animated target is stale the moment it
                    // is computed (the viewport can shrink on the next frame;
                    // a streaming turn grows the end), so a pending reveal
                    // re-aims every frame it is alive until the view lands
                    // and the arm expires.
                    ui.scroll_to_rect(rect, Some(egui::Align::BOTTOM));
                }
            });
        // `State::offset`/`max_offset` are private and there is no
        // `is_at_bottom()`, so the verdict is measured from what the area
        // reported. The epsilon: clamped offsets are floats and a scrollbar's
        // rounding puts the last row within a fraction of a point; half a point
        // is smaller than any row.
        let at_bottom =
            out.content_size.y - out.inner_rect.height() - out.state.clamped_offset().y <= 0.5;
        self.transcript.at_bottom = at_bottom;
        self.transcript.offset = out.state.clamped_offset().y;
        self.transcript.jump_to_latest = jump;
        self.transcript.viewport = Some(out.inner_rect);
        // The flight ends the frame the view is at the bottom again; a user
        // scroll already cancelled it on the way in.
        self.transcript_reveal_pending = reveal_pending && !at_bottom;
        if !at_bottom {
            // An overlay, not a row: it must not scroll away with the content
            // it offers to leave. A real `Button`, so AccessKit carries a role
            // and a label. At phone width it is one touch target tall and its
            // top moves up by the extra height, so the 12 px gap above the
            // composer is unchanged (SESSION-09). This is the one control whose
            // position is computed by hand, so task 3's overlap assertion is
            // what catches an arithmetic slip here.
            let height = if theme::is_phone_width(ui.ctx()) {
                size::TOUCH_TARGET
            } else {
                28.0
            };
            let gap = 12.0;
            let rect = egui::Rect::from_min_size(
                egui::pos2(
                    out.inner_rect.right() - 132.0,
                    out.inner_rect.bottom() - (height + gap),
                ),
                egui::vec2(120.0, height),
            );
            if ui
                .put(
                    rect,
                    egui::Button::new(RichText::new("↓ latest").small().color(colors.text)),
                )
                .on_hover_text("Jump to the newest message")
                .clicked()
            {
                self.transcript.jump_to_latest = true;
            }
        }

        // Dispatch what the pass picked, after the area has let `self` go: the
        // rows painter takes `&self`, so the answers it collected during
        // layout post here — the same frame the click landed on, with the
        // optimistic card following from `permission_answers`.
        if let Some(session_id) = session_id {
            for (request_id, decision) in answers {
                self.answer_permission(session_id, &request_id, decision);
            }
        }
    }

    /// Decides whether this pass is riding a prompt arrival to the
    /// transcript's end, updating the pending flag.
    ///
    /// The one arrival allowed to move the view (2026-11-26): the user
    /// directed that a new ask appears at the bottom of the chat, so a request
    /// id not seen in this session's transcript arms the reveal. The arm is
    /// once per id — it is marked seen the moment it arms, so a reader who
    /// scrolls away after the reveal is never dragged back — and every other
    /// arrival keeps SESSION-07's stick-only contract. The flight stays
    /// pending until the view reports the bottom (the caller clears it) or
    /// the user scrolls themselves: the frame's own scroll delta is the
    /// escape hatch, so starting to read elsewhere cancels the ride before it
    /// moves anything. Switching sessions clears both the seen bookkeeping and
    /// the flight, so returning to a session with a pending ask reveals it
    /// once more. Volatile; never persisted.
    fn reveal_arm(&mut self, ui: &Ui) -> bool {
        // The frame's own scroll delta: a wheel, trackpad or touch drag the
        // user made this frame, before any widget consumed it.
        let user_scrolled = ui.input(|input| input.smooth_scroll_delta != egui::Vec2::ZERO);
        if user_scrolled {
            self.transcript_reveal_pending = false;
            return false;
        }
        let Some(session_id) = self.selected_session else {
            // No open session: nothing to reveal, and the bookkeeping of
            // whatever was open is dropped — the switch rule, applied to the
            // leave as well.
            self.transcript_prompts_seen = None;
            self.transcript_reveal_pending = false;
            return false;
        };
        let open: HashSet<String> = self
            .session
            .permissions
            .iter()
            .map(|prompt| prompt.request_id.clone())
            .collect();
        match &mut self.transcript_prompts_seen {
            Some((seen_for, seen)) if *seen_for == session_id => {
                let arrival = open.iter().any(|id| !seen.contains(id));
                seen.extend(open);
                if arrival {
                    self.transcript_reveal_pending = true;
                }
            }
            _ => {
                let arrival = !open.is_empty();
                self.transcript_prompts_seen = Some((session_id, open));
                self.transcript_reveal_pending = arrival;
            }
        }
        self.transcript_reveal_pending
    }

    /// Open prompts, then the ones answered this turn (SESSION-04), as the
    /// transcript's final rows.
    ///
    /// The user has overridden D-41 ("open state is chrome", 2026-11-26): a
    /// pending prompt belongs to the turn it interrupts, so it paints with the
    /// pending tool call instead of pinned above the composer, and the settled
    /// cards follow it as rows. Both scroll with the history. Reachability no
    /// longer comes from pinning: `stick_to_bottom` keeps the newest rows on
    /// screen while the user is at the bottom, the jump control is the way
    /// back when they are not, and a first-seen ask arms its own one-shot
    /// reveal to the end (`reveal_arm`) — the jump flag stays the user's
    /// control.
    ///
    /// Picks are collected into `answers` rather than posted here so this
    /// painter can take `&self` mid-layout; `session_view` dispatches them once
    /// the scroll area has returned. `last_rect` moves to the painted rows, so
    /// the caller's tail gap and jump target include them; an empty transcript
    /// paints its rows alone and still arms both.
    fn permission_rows_ui(
        &self,
        ui: &mut Ui,
        colors: &Colors,
        last_rect: &mut Option<egui::Rect>,
        answers: &mut Vec<(String, smutje_protocol::PermissionDecision)>,
    ) {
        let prompts = self.session.permissions.clone();
        let resolved = self.session.resolved.clone();
        if prompts.is_empty() && resolved.is_empty() {
            return;
        }

        for prompt in prompts {
            if let Some(decision) = self.permission_answers.get(&prompt.request_id).copied() {
                // The click is recorded; show it until the event lands. The
                // event always wins: once `PermissionResolved` arrives the
                // prompt leaves `permissions` and the settled card takes over.
                PermissionPrompt::new(&prompt.description, "")
                    .tool(&prompt.tool)
                    .answered(Some("you"), decision)
                    .show(ui, colors);
            } else {
                let picked = PermissionPrompt::new(&prompt.description, "")
                    .tool(&prompt.tool)
                    .choices(&prompt.choices)
                    .show(ui, colors);
                if let Some(decision) = picked {
                    answers.push((prompt.request_id.clone(), decision));
                }
            }
            ui.add_space(space::P8);
        }

        for settled in resolved {
            // An event-carried name wins; a present-but-nameless author and an
            // absent author both read as "who is not reported".
            let who = settled
                .decided_by
                .as_ref()
                .and_then(|author| author.display_name.as_deref());
            PermissionPrompt::new(&settled.prompt.description, "")
                .tool(&settled.prompt.tool)
                .answered(who, settled.decision)
                .show(ui, colors);
            ui.add_space(space::P8);
        }

        // The rows just painted are the transcript's end: hand the bottom to
        // the caller's jump target so a jump lands on the prompts and the
        // 12 pt tail below is measured from them.
        *last_rect = Some(ui.min_rect());
    }

    /// Draws the composer through [`crate::ui::composer`] (SESSION-05).
    ///
    /// The widget owns the key decision — [`crate::ui::composer::classify`] —
    /// so this screen never inspects an event: the inline `consume_key` block,
    /// its `ends_with('\n')` pop and its private `ime_active` scan are gone.
    fn composer_ui(&mut self, ui: &mut Ui, colors: &Colors) {
        let status = self.session.status();
        let narrow = ui.available_width() < 520.0;
        // The server-reported status stays beside the composer: it is the one
        // activity signal, and the widget paints only what a composer owns.
        ui.horizontal(|ui| {
            primitives::section_label(ui, "Message", colors);
            let (label, color) = text::session_status_style(status, colors);
            ui.label(RichText::new(label).small().color(color));
            if !self.session.permissions.is_empty() && !narrow {
                ui.label(
                    RichText::new(format!(
                        "{} permission(s) pending",
                        self.session.permissions.len()
                    ))
                    .small()
                    .color(colors.warning),
                );
            }
        });
        ui.add_space(space::P4);

        // Gather every prop before borrowing the buffer: the widget needs
        // `&mut String` while the rest of the app is still read for its props.
        let agent = self
            .session
            .session
            .as_ref()
            .and_then(|session| session.agent.clone())
            .unwrap_or_else(|| "build".to_owned());
        let model = self.selected_model_label();
        let candidates = crate::editor_util::mention_paths(&self.files, &self.session);
        let queued: Vec<String> = if let Some(session_id) = self.selected_session {
            let composer = self.composers.entry(session_id).or_default();
            composer
                .queue
                .iter()
                .map(|message| {
                    crate::ui::composer::queued_line(
                        &message.author,
                        message.device.as_deref(),
                        &message.text,
                    )
                })
                .collect()
        } else {
            Vec::new()
        };

        let mut buffer = std::mem::take(&mut self.composer);
        // Consume the app's one-shot request here, where the widget that will
        // act on it is about to draw: a Focus button on another screen cannot
        // move this caret.
        let focus = self.take_focus(FocusTarget::SessionComposer);
        let action = crate::ui::composer::Composer::new(&mut buffer, &agent, &model)
            .session(self.selected_session)
            .focus(focus)
            .suggestions(&candidates)
            .slash(crate::ui_main::slash_commands())
            .queued(&queued)
            // Never disabled: text written while a post is in flight becomes a
            // queued message, which is the point of SESSION-05.
            .enabled(true)
            .show(ui, colors);
        self.composer = buffer;

        // The model button is the affordance the design names, so the picker
        // hangs off it. Drawn before the send handling below, because a slash
        // command's early return must not swallow the popup the user just opened.
        self.model_picker_ui(ui, colors, action);

        ui.add_space(space::P2);
        if narrow {
            hint(ui, "Enter sends · Shift+Enter newline", colors);
        } else {
            ui.horizontal(|ui| {
                primitives::keycap(ui, "Enter to send · Shift+Enter for newline", colors);
            });
        }

        // `handle_shortcuts` no longer sets a send flag: the submit decision is
        // composer-scoped, made by `ui::composer::classify` before the widget
        // draws, and reported through `action.send` below.

        if action.send {
            // A `/name` this client owns runs here; anything else is text the
            // server expands itself (a leading-slash command with arguments).
            if let Some(name) = crate::ui::composer::slash_of(&self.composer)
                && let Some(kind) = crate::ui_main::slash_kind(name)
            {
                self.composer.clear();
                self.run_palette(ui.ctx(), kind);
                return;
            }
            self.submit_composer();
        }

        ui.add_space(space::P4);
        ui.horizontal(|ui| {
            if ui.button("Focus").clicked() {
                self.request_focus(FocusTarget::SessionComposer);
            }
            if self.send_pending.is_some() {
                ui.spinner();
                hint(ui, "sending", colors);
            }
        });
        if narrow {
            // Extra bottom inset for phones with a home indicator.
            ui.add_space(space::P4);
        }
    }

    /// The session's model *selection*, or `None` when the server default applies.
    ///
    /// The session row is the only source. `last_model` is evidence of what ran
    /// and is deliberately not consulted: after a clear, the selection is the
    /// server default again even though the previous turn left a model behind
    /// (04-15).
    fn selected_model_row(&self) -> Option<String> {
        self.session
            .session
            .as_ref()
            .or_else(|| self.selected_session_meta())
            .and_then(|session| session.model.clone())
    }

    /// [`ClientApp::selected_model_row`] as the word the header and composer
    /// print.
    pub(crate) fn selected_model_label(&self) -> String {
        self.selected_model_row()
            .unwrap_or_else(|| "server default".to_owned())
    }

    /// The picker anchored on the composer's model button (04-15).
    ///
    /// `Popup` owns Escape and the click-outside close; this function owns the
    /// contents, the single PATCH a pick issues, and the honest empty state.
    fn model_picker_ui(
        &mut self,
        ui: &mut Ui,
        colors: &Colors,
        action: crate::ui::composer::ComposerAction,
    ) {
        let Some(anchor) = action.model_button else {
            return;
        };
        let id = crate::ui::composer::composer_id(self.selected_session).with("model_picker");

        // The list may never have been fetched: Settings is where it usually
        // loads. Fetch it the first time the picker opens, once.
        if action.pick_model
            && self.settings_data.models.is_none()
            && self.settings_data.models_pending.is_none()
        {
            self.load_models();
        }

        let current = self.selected_model_row();
        let models = self.settings_data.models.clone();
        let loading = models.is_none() && self.settings_data.models_pending.is_some();
        let empty = models.as_ref().is_some_and(|models| models.is_empty());
        let mut picked: Option<Option<String>> = None;

        // The popup toggles on the frame the button is clicked, then keeps its
        // own state in egui memory keyed by the composer's id, so two mounted
        // session views cannot share one picker.
        let toggle = action.pick_model.then_some(egui::SetOpenCommand::Toggle);
        egui::Popup::new(id, ui.ctx().clone(), anchor, ui.layer_id())
            .align(egui::RectAlign::TOP_START)
            .open_memory(toggle)
            .layout(egui::Layout::top_down(egui::Align::Min))
            .show(|ui| {
                let width = (ui.ctx().viewport_rect().width() - 96.0).clamp(220.0, 320.0);
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = space::P4;
                // The change applies to the next turn; a turn already running
                // captured its model at start and is not rewritten.
                primitives::section_label(ui, "Model for the next turn", colors);
                ui.add_space(space::P4);

                if model_row(
                    ui,
                    colors,
                    "server default",
                    current.is_none(),
                    "Use server default",
                ) {
                    picked = Some(None);
                }
                for model in models.iter().flatten() {
                    let visible = format!("{} · {}", model.qualified_id(), model.name);
                    let qualified = model.qualified_id();
                    let selected = current.as_deref() == Some(qualified.as_str());
                    if model_row(ui, colors, &visible, selected, &format!("Use {visible}")) {
                        picked = Some(Some(qualified));
                    }
                }

                ui.add_space(space::P2);
                if empty {
                    primitives::hint(ui, "no models reported", colors);
                } else if loading {
                    primitives::hint(ui, "loading models…", colors);
                } else if models.is_none() {
                    primitives::hint(ui, "no models reported", colors);
                }
            });

        if let Some(model) = picked
            && let Some(session_id) = self.selected_session
        {
            self.set_session_model(session_id, model);
        }
    }

    /// Paints the transcript as the derived item list (D-38).
    ///
    /// `chat_stream::items` is the only place a protocol part becomes a row;
    /// this painter walks its result once and never scans `messages` itself.
    /// `last_rect` is set after the final row so the caller's jump target is
    /// the bottom of what was painted; the permission rows painted after this
    /// overwrite it when they exist. An empty transcript leaves it `None`.
    fn chat_items_ui(
        &self,
        ui: &mut Ui,
        items: &[StreamItem<'_>],
        colors: &Colors,
        last_rect: &mut Option<egui::Rect>,
    ) {
        if items.is_empty() {
            ui.add_space(space::P24);
            ui.vertical_centered(|ui| {
                primitives::emblem(ui, space::P24 * 2.0);
                ui.add_space(space::P8);
                hint(
                    ui,
                    "No messages yet. Send the first message to start the agent turn.",
                    colors,
                );
            });
            return;
        }

        let mut last_message: Option<MessageId> = None;
        let last_index = items.len() - 1;
        for (index, item) in items.iter().enumerate() {
            let is_last_item = index == last_index;
            // One id per item: `thinking_block`'s constant salt would otherwise
            // make every reasoning block share one collapsed state (Pitfall 2),
            // and D-39 needs the key stable across a commit.
            ui.push_id(item.key(), |ui| {
                self.paint_item(ui, item, &mut last_message, is_last_item, colors);
            });
            ui.add_space(space::P8);
        }
        *last_rect = Some(ui.min_rect());
    }

    /// Paints one item, drawing its message header once per message.
    fn paint_item(
        &self,
        ui: &mut Ui,
        item: &StreamItem<'_>,
        last_message: &mut Option<MessageId>,
        is_last_item: bool,
        colors: &Colors,
    ) {
        let key = item.key();
        let starts_message = match item.message() {
            Some(message) => {
                let starts = *last_message != Some(message.id);
                *last_message = Some(message.id);
                starts
            }
            None => true,
        };

        match item {
            StreamItem::Prose { message, text, .. } => match message.role {
                MessageRole::User => {
                    crate::ui::message::user_block(ui, colors, |ui| {
                        if starts_message {
                            crate::ui::message::UserMessageHeader::new(
                                message.author.unwrap_or("You"),
                                &short_time(message.at),
                            )
                            .show(ui, colors);
                        }
                        crate::ui::markdown::show_text(ui, key, text, colors);
                    });
                }
                MessageRole::Assistant => {
                    if starts_message {
                        self.agent_header(ui, message, colors);
                    }
                    crate::ui::markdown::show_text(ui, key, text, colors);
                }
                MessageRole::System => {
                    if starts_message {
                        self.message_meta(ui, *message, colors);
                    }
                    CollapsingHeader::new(
                        RichText::new(format!("system message · {} chars", text.chars().count()))
                            .small()
                            .color(colors.text_muted),
                    )
                    .id_salt("system-message")
                    .default_open(false)
                    .show(ui, |ui| prose_label(ui, text, colors));
                }
                MessageRole::Tool => {
                    if starts_message {
                        self.message_meta(ui, *message, colors);
                    }
                    // A tool result is data, not prose: markdown would eat the
                    // globs in a file tree. Prose above is never truncated — a
                    // truncated answer is a wrong answer — while tool output
                    // keeps its cap.
                    Frame::new()
                        .fill(colors.bg_panel)
                        .stroke(egui::Stroke::new(1.0, colors.border))
                        .corner_radius(4)
                        .inner_margin(theme::margin(space::P8))
                        .show(ui, |ui| {
                            ui.add(
                                Label::new(
                                    RichText::new(truncate_text(text, 8_000))
                                        .monospace()
                                        .color(colors.text),
                                )
                                .selectable(true)
                                .wrap(),
                            );
                        });
                }
            },
            StreamItem::Thinking { message, text, .. } => {
                if starts_message {
                    self.agent_header(ui, message, colors);
                }
                if !self.persisted.show_reasoning {
                    hint(
                        ui,
                        &format!("reasoning hidden · {} chars", text.chars().count()),
                        colors,
                    );
                    return;
                }
                // A block the model is still writing starts open; one that is
                // finished starts collapsed, and `default_open` only applies the
                // first time the header exists, so a user's own expansion is
                // never overridden.
                crate::ui::thinking_block::ThinkingBlock::new(text)
                    .default_open(is_last_item && self.session.is_streaming())
                    .show(ui, colors);
            }
            StreamItem::ToolRun {
                message,
                call,
                result,
                ..
            } => {
                if starts_message {
                    self.agent_header(ui, message, colors);
                }
                self.tool_run_ui(ui, call, result.as_ref(), colors);
            }
            StreamItem::OrphanResult {
                message, result, ..
            } => {
                if starts_message {
                    self.message_meta(ui, *message, colors);
                }
                self.orphan_result_ui(ui, result, colors);
            }
            StreamItem::FileDiff {
                message,
                path,
                patch,
                additions,
                deletions,
                ..
            } => {
                if starts_message {
                    self.agent_header(ui, message, colors);
                }
                CollapsingHeader::new(
                    RichText::new(format!("DIFF · {path}  +{additions} −{deletions}"))
                        .small()
                        .strong()
                        .color(colors.info),
                )
                .id_salt("file-diff")
                .default_open(true)
                .show(ui, |ui| {
                    crate::ui::diff::show_patch(ui, patch, self.persisted.compact_diffs, colors);
                });
            }
            StreamItem::CompactionMarker {
                summary,
                removed_messages,
                ..
            } => {
                self.compaction_marker_ui(ui, summary, *removed_messages, colors);
            }
        }
    }

    /// The agent message header.
    ///
    /// A message carries no model of its own, so the only evidence this client
    /// has is `last_model` — the most recent usage event. It is labelled as
    /// what it is ("last ran …") rather than passed off as the session's
    /// selection, which the header above and the composer show (04-15).
    fn agent_header(&self, ui: &mut Ui, message: &MessageRef<'_>, colors: &Colors) {
        let agent = self
            .session
            .session
            .as_ref()
            .and_then(|session| session.agent.clone())
            .unwrap_or_else(|| "build".to_owned());
        let model = self.session.last_model.as_deref().map_or_else(
            || "model not reported".to_owned(),
            |model| format!("last ran {model}"),
        );
        crate::ui::message::AgentMessageHeader::new(&agent, &model, &short_time(message.at))
            .show(ui, colors);
    }

    /// The role/author line a system or tool message carries.
    fn message_meta(&self, ui: &mut Ui, message: MessageRef<'_>, colors: &Colors) {
        let role_color = match message.role {
            MessageRole::User => colors.info,
            MessageRole::Assistant => colors.accent,
            MessageRole::System => colors.text_muted,
            MessageRole::Tool => colors.warning,
        };
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(text::role_label(message.role))
                    .small()
                    .strong()
                    .color(role_color),
            );
            ui.label(
                RichText::new(short_time(message.at))
                    .small()
                    .color(colors.text_muted),
            );
            if let Some(author) = message.author {
                ui.label(RichText::new(author).small().color(colors.text_muted));
            }
        });
        ui.add_space(space::P4);
    }

    /// One tool call, resolved into the component `presentation` chose.
    fn tool_run_ui(
        &self,
        ui: &mut Ui,
        call: &ToolRef<'_>,
        result: Option<&ToolResultRef<'_>>,
        colors: &Colors,
    ) {
        let target = tool_target(call.tool, call.input);
        match crate::chat_stream::presentation(call.tool, result.is_some()) {
            Presentation::Line => {
                let failed = result.is_some_and(|result| result.is_error);
                let detail = result
                    .map(|result| text::shorten(text::first_line(result.output), 60))
                    .filter(|detail| !detail.trim().is_empty());
                let line = crate::ui::tool_line::ToolLine::new(call.tool, &target).failed(failed);
                match &detail {
                    Some(detail) => line.detail(detail).show(ui, colors),
                    None => line.show(ui, colors),
                }
            }
            Presentation::Shell => {
                let output = result.map_or("", |result| result.output);
                let failed = result.is_some_and(|result| result.is_error);
                // No `.meta(..)`: the result carries no reliable duration, and
                // `sandbox_meta(false, 0.0)` would print an invented "host · 0.0s".
                crate::ui::shell_block::ShellBlock::new(&target, &truncate_text(output, 12_000))
                    .ok(!failed)
                    .show(ui, colors);
            }
            Presentation::Card => {
                let live = self.session.live_diffs.get(target.as_str());
                let body = if live.is_none() {
                    result.map(|result| truncate_text(result.output, 8_000))
                } else {
                    None
                };
                let mut card = crate::ui::tool_card::ToolCard::new(call.tool, &target);
                if let Some(live) = live {
                    card = card.counts(live.additions, live.deletions).body(
                        crate::ui::tool_card::ToolCardBody::Diff {
                            patch: &live.patch,
                            compact: self.persisted.compact_diffs,
                        },
                    );
                } else if let Some(body) = &body {
                    card = card.body(crate::ui::tool_card::ToolCardBody::Text(body.as_str()));
                }
                card.show(ui, colors);
            }
        }
    }

    /// A result whose call is genuinely absent (D-40).
    ///
    /// It names no call id and offers no affordance: the call is absent, not
    /// merely late. The row reads as "a result arrived with no call", which is
    /// the fact — never as a call block with a missing header.
    fn orphan_result_ui(&self, ui: &mut Ui, result: &ToolResultRef<'_>, colors: &Colors) {
        primitives::card(colors).show(ui, |ui| {
            ui.horizontal(|ui| {
                primitives::chip(ui, "RESULT WITHOUT A CALL", colors.warning, colors.bg_panel);
                primitives::chip(ui, result.tool, colors.text, colors.bg_panel);
            });
            ui.add_space(space::P4);
            ui.add(
                Label::new(
                    RichText::new(truncate_text(result.output, 12_000))
                        .small()
                        .monospace()
                        .color(if result.is_error {
                            colors.danger
                        } else {
                            colors.text_muted
                        }),
                )
                .selectable(true)
                .wrap(),
            );
        });
    }

    /// A compaction boundary in the transcript (D-41, T-03-12).
    ///
    /// One line, not a collapsing header: a marker is a boundary, not content to
    /// explore. The summary is painted verbatim and untruncated — it is the one
    /// sentence that explains why history is missing (T-03-14).
    fn compaction_marker_ui(
        &self,
        ui: &mut Ui,
        summary: &str,
        removed_messages: u32,
        colors: &Colors,
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = space::P4;
            ui.label(RichText::new("─").small().color(colors.border));
            ui.label(
                RichText::new(format!(
                    "CONTEXT COMPACTED · {removed_messages} older messages"
                ))
                .small()
                .color(colors.warning),
            );
            ui.label(RichText::new("─").small().color(colors.border));
        });
        ui.add(Label::new(RichText::new(summary).small().color(colors.text_muted)).wrap());
        ui.add_space(space::P4);
    }
}

/// One selectable row in the model picker.
///
/// Hand-allocated rather than a `Button`: a button centres its atoms, while a
/// list row needs a left-aligned label and a reserved selection marker. The
/// whole band is the hit target — and the rect AccessKit reports — so at phone
/// width it is `TOUCH_TARGET` tall, the same rule `primitives::pill` follows
/// (`04-VERIFICATION.md` gap 1 is exactly a control that grew its text without
/// growing its target).
fn model_row(ui: &mut Ui, colors: &Colors, label: &str, selected: bool, accessible: &str) -> bool {
    let touch = primitives::touch_min_size(ui);
    let height = if touch.y > 0.0 {
        touch.y
    } else {
        space::P24 + space::P8
    };
    let width = ui.available_width().max(1.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let fill = if selected {
        colors.accent_tint
    } else if response.hovered() || response.has_focus() {
        colors.bg_raised
    } else {
        colors.bg_panel
    };
    let border = if selected {
        colors.accent
    } else {
        colors.border
    };
    ui.painter().rect_filled(rect, theme::radius::CHIP, fill);
    ui.painter().rect_stroke(
        rect,
        theme::radius::CHIP,
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    // The marker column is reserved whether or not this row is current, so
    // every label starts at the same x and the selection does not shift the
    // list when it moves.
    let marker_x = rect.left() + space::P12 + 3.0;
    if selected {
        ui.painter()
            .circle_filled(egui::pos2(marker_x, rect.center().y), 3.0, colors.accent);
    }
    let ink = if selected {
        colors.text
    } else {
        colors.text_muted
    };
    let text_left = marker_x + space::P8;
    let galley = egui::WidgetText::from(RichText::new(label).small().color(ink)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        rect.right() - text_left - space::P8,
        egui::TextStyle::Body,
    );
    ui.painter().galley(
        egui::pos2(text_left, rect.center().y - galley.size().y * 0.5),
        galley,
        ink,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, accessible));
    response.clicked()
}

/// The prose body every text-bearing role shares.
fn prose_label(ui: &mut Ui, text: &str, colors: &Colors) {
    ui.add(
        Label::new(RichText::new(text).monospace().color(colors.text))
            .selectable(true)
            .wrap(),
    );
}

/// The one-line target a tool row or card shows.
///
/// Every tool names its subject under a different key; the first present key
/// wins, and a tool with none falls back to its own name, so the label is never
/// empty.
fn tool_target(tool: &str, input: &serde_json::Value) -> String {
    const KEYS: [&str; 5] = ["path", "filePath", "pattern", "command", "description"];
    for key in KEYS {
        if let Some(value) = input.get(key).and_then(serde_json::Value::as_str)
            && !value.is_empty()
        {
            return value.to_owned();
        }
    }
    tool.to_owned()
}

fn truncate_text(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let mut shortened: String = text.chars().take(max_chars).collect();
    shortened.push_str("\n... (truncated)");
    shortened
}

#[cfg(test)]
mod tests {
    use egui::vec2;
    use serde_json::json;
    use smutje_protocol::{
        EventPayload, Message, Part, PartId, PermissionDecision, PermissionPrompt, Session,
        SessionId,
    };
    use uuid::Uuid;

    use super::*;
    use crate::{
        api::ApiError,
        router::Screen,
        theme::ThemeChoice,
        ui::{
            fixtures,
            test_harness::{Capture, Harness},
        },
    };

    /// A transcript taller than the viewport, or `stick_to_bottom` has nothing
    /// to do.
    ///
    /// `mid_stream`'s three messages, then forty four-paragraph notes: roughly
    /// 3 000 pt of content against the ~600 pt a 1440×900 frame leaves the
    /// transcript. Blank lines are what make four paragraphs rather than one
    /// wrapped paragraph, so the height is not a font-metric accident.
    fn long_session() -> crate::app::ClientApp {
        let mut app = fixtures::mid_stream().app();
        let session_id = app
            .selected_session
            .expect("mid_stream selects its session");
        let mut at = app
            .session
            .messages
            .last()
            .expect("mid_stream carries messages")
            .created_at;
        for index in 0..40u128 {
            at += chrono::Duration::seconds(1);
            app.session.messages.push(Message {
                id: MessageId::from_uuid(Uuid::from_u128(1_000 + index)),
                session_id,
                role: MessageRole::Assistant,
                parts: vec![Part::Text {
                    id: PartId::from_uuid(Uuid::from_u128(2_000 + index)),
                    text: format!(
                        "Note {index} first line.\n\nNote {index} second line.\n\n\
                         Note {index} third line.\n\nNote {index} fourth line."
                    ),
                }],
                author: None,
                created_at: at,
            });
        }
        app.router.go(Screen::Session);
        app
    }

    /// One settle, for the tests that only need a frame.
    fn settle(harness: &mut Harness, app: &mut crate::app::ClientApp) -> Capture {
        harness.settle(|ui| app.frame_ui(ui))
    }

    /// Settles until the transcript reports it is at the bottom, returning the
    /// number of passes that took.
    ///
    /// It exists because the landing is asynchronous as far as the paint is
    /// concerned: a scroll target set in one pass applies to the state in that
    /// pass but the painted frame of the move can be one pass behind it, and
    /// each harness pass advances 1/60 s. With the instant area this is one to
    /// two passes for any landing; the bounded loop exists so a future
    /// regression back to animated or endless scrolling fails clearly instead
    /// of passing vacuously or hanging. The bound is two simulated seconds.
    fn settle_until_at_bottom(
        harness: &mut Harness,
        app: &mut crate::app::ClientApp,
        max_passes: usize,
    ) -> usize {
        for passes in 1..=max_passes {
            harness.settle(|ui| app.frame_ui(ui));
            if app.transcript.at_bottom {
                return passes;
            }
        }
        let offset = app.transcript.offset;
        let at_bottom = app.transcript.at_bottom;
        panic!(
            "the view never reached the bottom within {max_passes} passes \
             (last offset {offset}, at_bottom {at_bottom})"
        );
    }

    /// `tool_target` prefers the keys a tool actually uses, in one stable order,
    /// and never returns an empty label.
    ///
    /// What this catches: a painter that looks up only `path` would label a
    /// `bash` row with the tool name and a `grep` row with nothing; a missing
    /// key must fall back to the tool, never to `""`.
    #[test]
    fn a_tool_target_prefers_each_known_key_and_never_empties() {
        assert_eq!(
            tool_target(
                "read",
                &json!({
                    "path": "a.rs",
                    "filePath": "b.rs",
                    "pattern": "p",
                    "command": "c",
                    "description": "d"
                })
            ),
            "a.rs",
            "`path` wins when several keys are present"
        );
        assert_eq!(tool_target("read", &json!({ "filePath": "b.rs" })), "b.rs");
        assert_eq!(
            tool_target("grep", &json!({ "pattern": "needle" })),
            "needle"
        );
        assert_eq!(
            tool_target("bash", &json!({ "command": "mbx test" })),
            "mbx test"
        );
        assert_eq!(
            tool_target("task", &json!({ "description": "audit" })),
            "audit"
        );
        assert_eq!(
            tool_target("bash", &json!({})),
            "bash",
            "a tool with no key must fall back to its own name"
        );
        assert_eq!(
            tool_target("bash", &json!({ "command": "" })),
            "bash",
            "an empty value must not become an empty label"
        );
    }

    /// The item-driven transcript paints the fixture's rows in the order
    /// `chat_stream::items` returns them.
    ///
    /// What this catches: a painter that appends rows as it finds parts, that
    /// sorts them, or that drops an item whose text is not the first row.
    /// Asserting geometry (`y`) rather than sorted text presence is what fails
    /// when two match arms swap — a set of painted strings is order-blind.
    /// Running both themes stops a token regression passing on one palette.
    #[test]
    fn the_mid_stream_transcript_paints_its_items_in_order() {
        let size = vec2(1440.0, 900.0);
        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            let case = format!("mid_stream Session 1440×900 {theme:?}");
            let capture = Harness::render(&fixtures::mid_stream(), Screen::Session, size, theme);

            // Presence first, so a missing row names itself before the
            // geometry assertion below asks where it is.
            capture.assert_drew(
                &case,
                1,
                &[
                    "Add retries to the push path.",
                    "retry(|| send())?",
                    "DIFF · crates/sync/src/push.rs",
                ],
            );

            let user = capture
                .label_center("Add retries to the push path.")
                .unwrap_or_else(|| panic!("{case}: the user prose is missing"));
            let tool = capture
                .label_center("read")
                .unwrap_or_else(|| panic!("{case}: the `read` tool line is missing"));
            assert!(
                user.y < tool.y,
                "{case}: the user prose painted below the tool line ({user:?} then {tool:?})"
            );

            let diff = capture
                .label_center("DIFF · crates/sync/src/push.rs  +4 −1")
                .unwrap_or_else(|| panic!("{case}: the diff header is missing"));
            assert!(
                tool.y < diff.y,
                "{case}: the tool line painted below the diff row ({tool:?} then {diff:?})"
            );
        }
    }

    /// A session whose messages hold nothing paintable draws the empty hint.
    ///
    /// What this catches: `chat_items_ui` guarding on `messages.is_empty()` instead
    /// of `items.is_empty()`. With one message whose only part is empty text,
    /// the old guard would paint its (empty) body and neither assertion below
    /// holds: the hint must be present, and the fixture's prose must be gone
    /// (a silent item-list failure would show neither).
    #[test]
    fn a_session_with_nothing_paintable_draws_the_nothing_yet_hint() {
        let mut app = fixtures::mid_stream().app();
        let session_id = app
            .selected_session
            .expect("mid_stream selects its session");
        app.session.messages = vec![Message {
            id: MessageId::from_uuid(Uuid::from_u128(90)),
            session_id,
            role: MessageRole::Assistant,
            parts: vec![Part::Text {
                id: PartId::from_uuid(Uuid::from_u128(91)),
                text: String::new(),
            }],
            author: None,
            created_at: chrono::Utc::now(),
        }];
        app.router.go(Screen::Session);

        let capture =
            Harness::new(vec2(1440.0, 900.0), ThemeChoice::Dark).settle(|ui| app.frame_ui(ui));

        assert!(
            capture
                .texts
                .iter()
                .any(|text| text.contains("No messages yet")),
            "an unpaintable session must draw the empty hint: {:?}",
            capture.texts
        );
        assert!(
            !capture
                .texts
                .iter()
                .any(|text| text.contains("Add retries")),
            "the replaced messages must not survive in the frame: {:?}",
            capture.texts
        );
    }

    /// The compaction marker paints **between** the messages it preceded.
    ///
    /// What this catches: a marker appended at the end (the pre-plan 04 reducer
    /// had no anchor), a marker left as the deleted `compaction_ui` banner, and
    /// a marker painted as a collapsing header above everything. A banner would
    /// put it **above** the user message, so the lower bound is the assertion
    /// that proves the banner is gone (T-03-12). Both themes, because a token
    /// change must not pass one palette.
    #[test]
    fn the_compaction_marker_sits_between_the_messages_it_precedes() {
        let size = vec2(1440.0, 900.0);
        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            let case = format!("compacted Session 1440×900 {theme:?}");
            let capture = Harness::render(&fixtures::compacted(), Screen::Session, size, theme);

            let user = capture
                .label_center("Add retries to the push path.")
                .unwrap_or_else(|| {
                    panic!("{case}: the user prose is missing: {:?}", capture.texts)
                });
            let agent = capture
                .label_center("I'll wrap push() in a retry with exponential backoff.")
                .unwrap_or_else(|| {
                    panic!("{case}: the agent prose is missing: {:?}", capture.texts)
                });
            let marker_text = capture
                .texts
                .iter()
                .find(|text| text.contains("CONTEXT COMPACTED"))
                .unwrap_or_else(|| {
                    panic!("{case}: the marker line is missing: {:?}", capture.texts)
                })
                .clone();
            let marker = capture
                .label_center(&marker_text)
                .unwrap_or_else(|| panic!("{case}: the marker line {marker_text:?} has no centre"));

            assert!(
                user.y < marker.y,
                "{case}: the marker painted above the user message it followed ({user:?} then {marker:?}) — the retired banner is back"
            );
            assert!(
                marker.y < agent.y,
                "{case}: the marker painted below the message it preceded ({marker:?} then {agent:?})"
            );
        }
    }

    /// An orphan result paints where it arrived, as its own row, and never
    /// exposes a call id the user cannot act on.
    ///
    /// What this catches: appending the orphan to the end (it is the fourth
    /// message, below the diff row), hiding it, or dressing it up as a call by
    /// printing `call-missing` (T-03-13).
    #[test]
    fn an_orphan_result_paints_where_it_arrived() {
        let size = vec2(1440.0, 900.0);
        let case = "orphan_result Session 1440×900 Dark";
        let capture = Harness::render(
            &fixtures::orphan_result(),
            Screen::Session,
            size,
            ThemeChoice::Dark,
        );

        capture.assert_drew(case, 1, &["RESULT WITHOUT A CALL", "4 matches in 2 files"]);

        let diff = capture
            .label_center("DIFF · crates/sync/src/push.rs  +4 −1")
            .unwrap_or_else(|| {
                panic!(
                    "{case}: the file-diff header is missing: {:?}",
                    capture.texts
                )
            });
        let orphan = capture
            .label_center("4 matches in 2 files")
            .unwrap_or_else(|| {
                panic!(
                    "{case}: the orphan's output is missing: {:?}",
                    capture.texts
                )
            });
        assert!(
            diff.y < orphan.y,
            "{case}: the orphan painted above the item before it ({diff:?} then {orphan:?})"
        );
        assert!(
            !capture
                .texts
                .iter()
                .any(|text| text.contains("call-missing")),
            "{case}: the orphan exposes a call id the user cannot act on: {:?}",
            capture.texts
        );
    }

    /// A pending permission prompt is a row in the transcript, not chrome.
    ///
    /// What this catches: a return to the retired D-41 placement, where the
    /// prompt painted between the notice and the composer panel, above every
    /// transcript row and outside the scroll area. The user's 2026-11-26
    /// directive supersedes that decision, so the old assertion inverts: the
    /// prompt now paints **below** the newest stream rows, as the transcript's
    /// final rows, and still above the composer. Exactly one prompt paints —
    /// the row, with no second copy pinned in chrome.
    #[test]
    fn a_pending_permission_paints_as_the_transcripts_final_row() {
        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            for (width, height) in [(1440.0, 900.0), (390.0, 844.0)] {
                let size = vec2(width, height);
                let case = format!("permission_pending Session {width}×{height} {theme:?} inline");
                let mut app = fixtures::permission_pending().app();
                app.router.go(Screen::Session);
                let mut harness = Harness::new(size, theme);
                // The mount pass, then the landed one: the reveal rides the
                // transcript to its end and the paint catches up a pass later
                // (see `Harness::render_settled`).
                let _mount = harness.settle(|ui| app.frame_ui(ui));
                let capture = harness.settle(|ui| app.frame_ui(ui));

                capture.assert_drew(&case, 1, &["Run the test suite?"]);

                // One card, not two: the row inside the transcript must be the
                // only copy, so a half-removed pinned call fails here even
                // where both paints happen to sit plausibly. `Role::Label`
                // only: egui files the same paint again as a `TextRun` node,
                // which would double every count.
                let prompts = capture
                    .tree
                    .as_ref()
                    .expect("the capture carries an AccessKit tree")
                    .nodes
                    .iter()
                    .filter(|(_, node)| {
                        node.role() == egui::Role::Label
                            && (node.label() == Some("Run the test suite?")
                                || node.value() == Some("Run the test suite?"))
                    })
                    .count();
                assert_eq!(
                    prompts, 1,
                    "{case}: the prompt must paint once, in the transcript: {:?}",
                    capture.texts
                );

                let prompt = capture
                    .label_center("Run the test suite?")
                    .unwrap_or_else(|| {
                        panic!("{case}: the prompt is missing: {:?}", capture.texts)
                    });
                // `section_label` uppercases, so the composer's own heading paints MESSAGE.
                let composer = capture.label_center("MESSAGE").unwrap_or_else(|| {
                    panic!(
                        "{case}: the composer heading is missing: {:?}",
                        capture.texts
                    )
                });
                assert!(
                    prompt.y < composer.y,
                    "{case}: the permission row painted below the composer ({prompt:?} then {composer:?})"
                );

                // The row is inside the visible window — "the bottom of the
                // chat" in view, both sizes: the phone transcripts are short
                // enough to pin at the mount, the desktop one fits too, and a
                // row painted below the fold would fail here.
                let viewport = app
                    .transcript
                    .viewport
                    .expect("the transcript reported its viewport last frame");
                let prompt_rect = capture.rect_of("Run the test suite?").unwrap_or_else(|| {
                    panic!(
                        "{case}: the prompt's row rect is missing: {:?}",
                        capture.texts
                    )
                });
                assert!(
                    prompt_rect.min.y >= viewport.min.y - 1.0
                        && prompt_rect.max.y <= viewport.max.y + 1.0,
                    "{case}: the revealed prompt row must be inside the scroll viewport \
                     (prompt {prompt_rect:?}, viewport {viewport:?})"
                );

                // Below the newest stream row: the bound that inverts the old
                // pinned placement, which painted above every visible row.
                // Candidates descend the transcript, so whichever is visible
                // lowest is the comparison; the newest of them is the last
                // stream item when nothing is culled. A phone window can pin
                // so deep that a tall prompt card occupies it alone — there
                // the stream ordering is proven at desktop width and the
                // containment above.
                let last_stream_row = [
                    "DIFF · crates/sync/src/push.rs  +4 −1",
                    "retry(|| send())?",
                    "I'll wrap push() in a retry with exponential backoff.",
                ]
                .into_iter()
                .filter_map(|text| capture.label_center(text))
                .max_by(|first, second| first.y.total_cmp(&second.y));
                if let Some(last_stream_row) = last_stream_row {
                    assert!(
                        last_stream_row.y < prompt.y,
                        "{case}: the prompt painted above the stream rows it should follow \
                         ({prompt:?} then {last_stream_row:?}) — the pinned chrome is back"
                    );
                }
            }
        }
    }

    /// Settled prompts paint as rows too, and an open ask leads them.
    ///
    /// The 2026-11-26 decision moves the whole slot into the transcript: the
    /// settled cards the user just answered follow the open rows. What this
    /// catches: settled cards re-pinned to chrome, or their order flipped so
    /// the card a user is deciding on trails the ones already answered. The
    /// state is real (two asks in one turn, one already answered by another
    /// editor); desktop width only, because three cards exceed the phone
    /// transcript's window and the matrix covers the settled card there.
    #[test]
    fn a_settled_permission_paints_as_a_row_behind_the_open_one() {
        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            let size = vec2(1440.0, 900.0);
            let case = format!("permission_mixed Session 1440×900 {theme:?} inline");
            let mut app = fixtures::permission_resolved().app();
            app.session.permissions = vec![PermissionPrompt {
                request_id: "perm-3".to_owned(),
                tool: "bash".to_owned(),
                description: "Push to origin/?".to_owned(),
                choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
                any_editor: true,
            }];
            if let Some(session) = app.session.session.as_mut() {
                session.status = SessionStatus::WaitingForPermission;
            }
            app.router.go(Screen::Session);
            let mut harness = Harness::new(size, theme);
            // The mount pass, then the landed one (see
            // `Harness::render_settled`): the reveal rides the transcript to
            // its end and the paint follows the landed state by one pass.
            let _mount = harness.settle(|ui| app.frame_ui(ui));
            let capture = harness.settle(|ui| app.frame_ui(ui));

            capture.assert_drew(&case, 1, &["Push to origin/?", "For this session by Ana"]);

            let open = capture.label_center("Push to origin/?").unwrap_or_else(|| {
                panic!("{case}: the open prompt is missing: {:?}", capture.texts)
            });
            let settled = capture
                .label_center("For this session by Ana")
                .unwrap_or_else(|| {
                    panic!("{case}: the settled card is missing: {:?}", capture.texts)
                });
            let composer = capture.label_center("MESSAGE").unwrap_or_else(|| {
                panic!(
                    "{case}: the composer heading is missing: {:?}",
                    capture.texts
                )
            });
            let last_stream_row = [
                "DIFF · crates/sync/src/push.rs  +4 −1",
                "retry(|| send())?",
                "I'll wrap push() in a retry with exponential backoff.",
            ]
            .into_iter()
            .filter_map(|text| capture.label_center(text))
            .max_by(|first, second| first.y.total_cmp(&second.y))
            .unwrap_or_else(|| panic!("{case}: no stream row painted: {:?}", capture.texts));

            assert!(
                last_stream_row.y < open.y && open.y < settled.y && settled.y < composer.y,
                "{case}: the rows must run stream → open prompt → settled card → composer \
                 ({last_stream_row:?} then {open:?} then {settled:?} then {composer:?})"
            );
        }
    }

    /// A prompt arriving while the user is scrolled up brings the view to it:
    /// the reveal is the one arrival allowed to move the view.
    ///
    /// The 2026-11-26 follow-up measured the first cut: the row painted in the
    /// right slot but stayed below the fold (offset unchanged, the title
    /// culled — only a stub AccessKit node registered), so the user saw the
    /// chat where it was and not the ask. Now a first-seen request id arms a
    /// one-shot scroll to the transcript's end, aligned to the bottom. The
    /// arm is once per id — `jump_to_latest` stays the user's control — and
    /// ordinary rows still never move a scrolled-up view.
    #[test]
    fn a_prompt_arrival_reveals_itself_at_the_bottom_even_when_scrolled_up() {
        let mut app = long_session();
        let mut harness = Harness::new(vec2(1440.0, 900.0), ThemeChoice::Dark);
        settle(&mut harness, &mut app);
        harness.wheel(egui::pos2(720.0, 420.0), egui::vec2(0.0, 240.0), |ui| {
            app.frame_ui(ui)
        });
        settle(&mut harness, &mut app);
        assert!(
            !app.transcript.at_bottom,
            "the test needs the view scrolled up before the prompt arrives"
        );
        assert!(
            !app.transcript.jump_to_latest,
            "no user jump is pending before the arrival"
        );

        // The prompt arrives mid-read.
        app.session.permissions = vec![PermissionPrompt {
            request_id: "perm-1".to_owned(),
            tool: "bash".to_owned(),
            description: "Run the test suite?".to_owned(),
            choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
            any_editor: true,
        }];
        if let Some(session) = app.session.session.as_mut() {
            session.status = SessionStatus::WaitingForPermission;
        }

        // The ride lands within a pass or two: bounded, settled, at the end.
        let passes = settle_until_at_bottom(&mut harness, &mut app, 120);
        assert!(
            app.transcript.at_bottom,
            "the arrival must bring the view to the transcript's end \
             (reached it in {passes} passes)"
        );
        assert!(
            !app.transcript.jump_to_latest,
            "the reveal is not a jump: the flag stays the user's control"
        );

        let capture = settle(&mut harness, &mut app);
        let prompt = capture
            .rect_of("Run the test suite?")
            .unwrap_or_else(|| panic!("the revealed ask must paint: {:?}", capture.texts));
        // The composer heading is what was measured against the first cut:
        // the transcript viewport now ends below the revealed row, and the
        // control is gone because the view is at the bottom.
        assert!(
            capture.label_center("↓ latest").is_none(),
            "the view is back at the bottom, so the jump control is gone: {:?}",
            capture.texts
        );

        // The row is inside the visible window: the whole point of the
        // follow-up. Bounds here are painted ones, not culled stubs.
        let viewport = app
            .transcript
            .viewport
            .expect("the transcript reported its viewport last frame");
        assert!(
            prompt.min.y >= viewport.min.y - 1.0 && prompt.max.y <= viewport.max.y + 1.0,
            "the revealed prompt row must be inside the scroll viewport \
             (prompt {prompt:?}, viewport {viewport:?})"
        );

        // The reveal is spent: scrolling away again is the user's move, and no
        // further pass drags them back.
        harness.wheel(egui::pos2(720.0, 420.0), egui::vec2(0.0, 240.0), |ui| {
            app.frame_ui(ui)
        });
        let after_scroll = settle(&mut harness, &mut app);
        assert!(
            !app.transcript.at_bottom,
            "the test needs the user to have scrolled away from the revealed ask"
        );
        let held = app.transcript.offset;
        let held_capture = settle(&mut harness, &mut app);
        assert!(
            (app.transcript.offset - held).abs() < 1.0,
            "an already-revealed ask must not re-yank the reader \
             (held {held}, now {})",
            app.transcript.offset
        );
        assert!(
            held_capture.label_center("↓ latest").is_some(),
            "the user is scrolled up again, so the jump control is the way back: {:?}",
            after_scroll.texts
        );
    }

    /// Returning to a session re-reveals its pending ask once: the seen
    /// bookkeeping resets on session switch.
    ///
    /// `transcript_prompts_seen` keys on the selected session, and a switch to
    /// another session empties the set for the view being mounted — checked
    /// here because nothing else in the client resets `transcript` on a
    /// switch; the per-session offset only lives in egui's id-salted memory.
    /// The ask is revealed on the first visit, the user reads elsewhere (the
    /// view sits up), and only the return is allowed to bring it back.
    #[test]
    fn returning_to_a_session_reveals_its_prompt_once_more() {
        let mut app = long_session();
        let session_a = app
            .selected_session
            .expect("long_session selects its session");
        let project_id = app
            .session
            .session
            .as_ref()
            .expect("session A has metadata")
            .project_id;
        let mut harness = Harness::new(vec2(1440.0, 900.0), ThemeChoice::Dark);
        settle(&mut harness, &mut app);

        // A pending ask in A, already revealed by the first visit.
        app.session.permissions = vec![PermissionPrompt {
            request_id: "perm-1".to_owned(),
            tool: "bash".to_owned(),
            description: "Run the test suite?".to_owned(),
            choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
            any_editor: true,
        }];
        if let Some(session) = app.session.session.as_mut() {
            session.status = SessionStatus::WaitingForPermission;
        }
        let passes = settle_until_at_bottom(&mut harness, &mut app, 120);
        assert!(
            app.transcript.at_bottom,
            "the first visit must bring the ask into view (in {passes} passes)"
        );

        // The reader scrolls away before leaving, so a return that reveals
        // nothing stays up and the assertion below is not vacuous.
        harness.wheel(egui::pos2(720.0, 420.0), egui::vec2(0.0, 240.0), |ui| {
            app.frame_ui(ui)
        });
        settle(&mut harness, &mut app);
        assert!(
            !app.transcript.at_bottom,
            "the user read elsewhere before leaving"
        );

        // Switch to a second session with no asks, then back: the bookkeeping
        // for A is gone, so the still-open ask reveals itself once again.
        let session_a_state = app.session.clone();
        let session_b = SessionId::from_uuid(Uuid::from_u128(99));
        let mut state_b = crate::reducer::SessionState::new(Session {
            id: session_b,
            project_id,
            title: "Second session".to_owned(),
            status: SessionStatus::Active,
            executor_device_id: None,
            agent: None,
            model: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        });
        state_b.messages = vec![Message {
            id: MessageId::from_uuid(Uuid::from_u128(9_001)),
            session_id: session_b,
            role: MessageRole::Assistant,
            parts: vec![Part::Text {
                id: PartId::from_uuid(Uuid::from_u128(9_002)),
                text: "Second session has one short message.".to_owned(),
            }],
            author: None,
            created_at: chrono::Utc::now(),
        }];
        app.selected_session = Some(session_b);
        app.session = state_b;
        settle(&mut harness, &mut app);

        app.session = session_a_state;
        app.selected_session = Some(session_a);

        let passes = settle_until_at_bottom(&mut harness, &mut app, 120);
        let capture = settle(&mut harness, &mut app);
        assert!(
            app.transcript.at_bottom,
            "returning to A must reveal the pending ask again (in {passes} passes)"
        );
        assert!(
            capture
                .texts
                .iter()
                .any(|text| text.contains("Run the test suite?")),
            "the ask must be in view after the reveal: {:?}",
            capture.texts
        );
    }

    /// A prompt arriving while the user is already at the bottom keeps the
    /// view stuck where it is: the reveal arms, lands where they already are,
    /// and breaks nothing.
    ///
    /// What this catches: the reveal's explicit scroll target fighting
    /// `stick_to_bottom` — an arrival that would bounce the offset or leave
    /// the area un-stuck after the append. `scroll_to_rect` suppresses the
    /// re-stick for the arm's frame only, so the view must report itself
    /// still at the bottom once the pass lands.
    #[test]
    fn a_prompt_arriving_at_the_bottom_stays_stuck() {
        let mut app = long_session();
        let mut harness = Harness::new(vec2(1440.0, 900.0), ThemeChoice::Dark);
        settle(&mut harness, &mut app);
        assert!(
            app.transcript.at_bottom,
            "the test needs a reader already at the bottom"
        );

        app.session.permissions = vec![PermissionPrompt {
            request_id: "perm-1".to_owned(),
            tool: "bash".to_owned(),
            description: "Run the test suite?".to_owned(),
            choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
            any_editor: true,
        }];
        if let Some(session) = app.session.session.as_mut() {
            session.status = SessionStatus::WaitingForPermission;
        }

        let passes = settle_until_at_bottom(&mut harness, &mut app, 120);
        let capture = settle(&mut harness, &mut app);
        assert!(
            app.transcript.at_bottom,
            "an arrival while stuck must not un-stick the view (in {passes} passes)"
        );
        assert!(
            capture
                .texts
                .iter()
                .any(|text| text.contains("Run the test suite?")),
            "the ask is the newest row and must be in view: {:?}",
            capture.texts
        );
        assert!(
            capture.label_center("↓ latest").is_none(),
            "the view never left the bottom, so no control appears: {:?}",
            capture.texts
        );
    }

    /// A resolved bash call paints a shell block in place, above the orphan that
    /// arrived after it.
    ///
    /// What this catches: a call that stays a one-line `ToolLine` after its
    /// result lands, or a shell block appended after the later message. This is
    /// criterion 1's "resolves into … a shell block with its result" as a frame
    /// fact: the row the user watched while the call ran is the row that now
    /// carries the output.
    #[test]
    fn a_resolved_bash_call_paints_a_shell_block_in_place() {
        let size = vec2(1440.0, 900.0);
        let case = "orphan_result Session 1440×900 Dark shell block";
        let capture = Harness::render(
            &fixtures::orphan_result(),
            Screen::Session,
            size,
            ThemeChoice::Dark,
        );

        capture.assert_drew(
            case,
            1,
            &["cargo test -p smutje-sync", "test result: ok. 12 passed"],
        );

        let shell = capture
            .label_center("cargo test -p smutje-sync")
            .unwrap_or_else(|| {
                panic!(
                    "{case}: the shell block's command is missing: {:?}",
                    capture.texts
                )
            });
        let orphan = capture
            .label_center("4 matches in 2 files")
            .unwrap_or_else(|| {
                panic!(
                    "{case}: the orphan is missing: {:?}/{:?}",
                    capture.texts, shell
                )
            });
        assert!(
            shell.y < orphan.y,
            "{case}: the shell block painted below the orphan that arrived later ({shell:?} then {orphan:?})"
        );
    }

    /// The transcript renders agent prose instead of echoing its markdown.
    ///
    /// Criterion 3's in-transcript proof: plan 02 proved the renderer by calling
    /// `markdown::show_text` directly, and plan 03 gave `mid_stream` a
    /// markdown-bearing part; only this wiring test distinguishes rendered from
    /// echoed. What it catches: unwiring `markdown::show_text` from `paint_item`
    /// (the `**` survives), or a renderer that swallowed non-agent prose (the
    /// user message disappears). Both themes.
    #[test]
    fn the_agent_prose_in_mid_stream_is_rendered_not_echoed() {
        let size = vec2(1440.0, 900.0);
        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            let case = format!("mid_stream Session 1440×900 {theme:?} markdown");
            let capture = Harness::render(&fixtures::mid_stream(), Screen::Session, size, theme);

            assert!(
                capture.texts.iter().any(|text| text.contains("Plan:")),
                "{case}: the rendered agent prose is missing: {:?}",
                capture.texts
            );
            assert!(
                !capture.texts.iter().any(|text| text.contains("**")),
                "{case}: raw markdown survived a frame, so the prose is echoed: {:?}",
                capture.texts
            );
            assert!(
                capture
                    .texts
                    .iter()
                    .any(|text| text.contains("Add retries to the push path.")),
                "{case}: the user's own prose is painted by the same renderer and must survive: {:?}",
                capture.texts
            );
        }
    }

    /// An edit call paints a tool card fed by its live diff.
    ///
    /// The `Card` arm is the one criterion 1 names and no other test reaches it.
    /// What this catches: an empty card body, `counts(0, 0)` instead of the live
    /// numbers, or a text body in place of the diff — the exact `edit` chip plus
    /// the `+4`/`−1` labels from `diff_counts` and the patch line that exists
    /// only in this fixture's `SAMPLE_EDIT_PATCH` all have to paint.
    #[test]
    fn an_edit_call_paints_a_tool_card_from_its_live_diff() {
        let size = vec2(1440.0, 900.0);
        let case = "diff_card Session 1440×900 Dark";
        let capture = Harness::render(
            &fixtures::diff_card(),
            Screen::Session,
            size,
            ThemeChoice::Dark,
        );

        assert!(
            capture.texts.iter().any(|text| text == "edit"),
            "{case}: the card's tag chip is missing: {:?}",
            capture.texts
        );
        for count in ["+4", "−1"] {
            assert!(
                capture.texts.iter().any(|text| text == count),
                "{case}: the live diff's {count} count is missing (a zero count is skipped): {:?}",
                capture.texts
            );
        }
        assert!(
            capture
                .texts
                .iter()
                .any(|text| text.contains("retry_forever();")),
            "{case}: the live diff's unique added line is missing: {:?}",
            capture.texts
        );
    }

    /// A thinking block the model is still writing opens; a finished one starts
    /// collapsed.
    ///
    /// What this catches: the old constant `.default_open(false)`, which hid a
    /// block the model was actively writing, and a rule that ignored
    /// `is_streaming()` so a finished answer sprang open. The body string is
    /// unique to this test's single reasoning part, so it can only be painted
    /// by the expanded body.
    #[test]
    fn a_streaming_thinking_block_opens_and_a_finished_one_does_not() {
        let size = vec2(1440.0, 900.0);
        let theme = ThemeChoice::Dark;
        let reasoning = "The retry needs backoff, so wrap send() rather than the caller.";
        let part = PartId::from_uuid(Uuid::from_u128(81));

        let render = |streaming: bool| {
            let mut app = fixtures::mid_stream().app();
            let session_id = app
                .selected_session
                .expect("mid_stream selects its session");
            if let Some(session) = app.session.session.as_mut() {
                session.status = SessionStatus::Active;
            }
            app.session.messages = vec![Message {
                id: MessageId::from_uuid(Uuid::from_u128(80)),
                session_id,
                role: MessageRole::Assistant,
                parts: vec![Part::Reasoning {
                    id: part,
                    text: reasoning.to_owned(),
                }],
                author: None,
                created_at: chrono::Utc::now(),
            }];
            app.session.streaming = streaming;
            app.router.go(Screen::Session);
            Harness::new(size, theme).settle(|ui| app.frame_ui(ui))
        };

        let open = render(true);
        assert!(
            open.texts
                .iter()
                .any(|text| text.contains("retry needs backoff")),
            "a block the model is still writing must start open: {:?}",
            open.texts
        );

        let collapsed = render(false);
        assert!(
            !collapsed
                .texts
                .iter()
                .any(|text| text.contains("retry needs backoff")),
            "a finished block must start collapsed: {:?}",
            collapsed.texts
        );
    }

    /// The first frame of a long transcript lands at the newest message.
    ///
    /// What this catches: an area that opens at the top (the pre-plan state for
    /// any explicit offset), or a verdict that is never measured so every frame
    /// reads `at_bottom == false`. A view at the top reports a zero offset and
    /// `at_bottom == false`.
    #[test]
    fn a_long_transcript_opens_at_the_bottom() {
        let mut app = long_session();
        let mut harness = Harness::new(vec2(1440.0, 900.0), ThemeChoice::Dark);

        settle(&mut harness, &mut app);

        assert!(
            app.transcript.at_bottom,
            "a long transcript must open at the newest message: offset {}",
            app.transcript.offset
        );
        assert!(
            app.transcript.offset > 0.0,
            "the frame reported at-bottom with a zero offset, so nothing scrolled"
        );
    }

    /// A wheel up un-sticks the transcript, and the next appended messages do
    /// not move it.
    ///
    /// The automated half of "does not yank": `stick_to_bottom` must stop
    /// following once the user leaves the bottom. What this catches: a stored
    /// `at_bottom` flag that keeps forcing the end, and a jump control that
    /// steals the scroll on its own. The tolerance is one point because clamped
    /// offsets are floats; `03-VALIDATION.md` covers the feel by hand.
    #[test]
    fn scrolling_up_stops_the_follow_and_new_output_does_not_move_the_view() {
        let mut app = long_session();
        let mut harness = Harness::new(vec2(1440.0, 900.0), ThemeChoice::Dark);
        settle(&mut harness, &mut app);
        assert!(
            app.transcript.at_bottom,
            "the test needs the view at the bottom before it scrolls up"
        );

        harness.wheel(egui::pos2(720.0, 420.0), egui::vec2(0.0, 240.0), |ui| {
            app.frame_ui(ui)
        });
        settle(&mut harness, &mut app);
        assert!(
            !app.transcript.at_bottom,
            "a wheel up must un-stick the transcript: offset {}",
            app.transcript.offset
        );

        let before = app.transcript.offset;
        let session_id = app
            .selected_session
            .expect("long_session selects its session");
        let mut at = app
            .session
            .messages
            .last()
            .expect("long_session carries messages")
            .created_at;
        for index in 0..5u128 {
            at += chrono::Duration::seconds(1);
            app.session.messages.push(Message {
                id: MessageId::from_uuid(Uuid::from_u128(3_000 + index)),
                session_id,
                role: MessageRole::Assistant,
                parts: vec![Part::Text {
                    id: PartId::from_uuid(Uuid::from_u128(4_000 + index)),
                    text: format!("Live note {index} arrived while the view was up."),
                }],
                author: None,
                created_at: at,
            });
        }

        settle(&mut harness, &mut app);
        assert!(
            (app.transcript.offset - before).abs() < 1.0,
            "appended content moved a scrolled-up view: before {before}, after {}",
            app.transcript.offset
        );
    }

    /// The jump control exists because the view is up, and using it lands at
    /// the bottom — where it then disappears.
    ///
    /// What this catches: a control painted unconditionally (or not at all), a
    /// flag that is set but never consumed, and a jump implemented by
    /// assigning an infinite offset (which would lay frames out unbounded).
    /// The wait is bounded by the helper, so a correct landing cannot fail it
    /// and a broken one cannot hang it.
    #[test]
    fn the_jump_control_returns_to_the_bottom() {
        let mut app = long_session();
        let mut harness = Harness::new(vec2(1440.0, 900.0), ThemeChoice::Dark);
        settle(&mut harness, &mut app);
        harness.wheel(egui::pos2(720.0, 420.0), egui::vec2(0.0, 240.0), |ui| {
            app.frame_ui(ui)
        });
        let capture = settle(&mut harness, &mut app);
        assert!(
            !app.transcript.at_bottom,
            "the control only exists while the view is up"
        );

        let centre = capture.label_center("↓ latest").unwrap_or_else(|| {
            panic!(
                "the jump control must exist while the view is up: {:?}",
                capture.texts
            )
        });
        harness.click(centre, |ui| app.frame_ui(ui));

        let passes = settle_until_at_bottom(&mut harness, &mut app, 120);
        let capture = settle(&mut harness, &mut app);
        assert!(
            capture.label_center("↓ latest").is_none(),
            "the control must disappear once the view is back at the bottom \
             (reached it in {passes} passes): {:?}",
            capture.texts
        );
    }

    /// Two transcripts with different session ids keep different offsets.
    ///
    /// What this catches: the constant `"chat-scroll"` salt — the second
    /// session would inherit the first one's offset and report itself
    /// scrolled-up, or the first would lose its position on the way back. The
    /// harness disables egui's id-clash warning, so nothing else would say so
    /// (T-03-22).
    #[test]
    fn two_sessions_keep_different_offsets() {
        let mut app = long_session();
        let session_a = app
            .selected_session
            .expect("long_session selects its session");
        let mut harness = Harness::new(vec2(1440.0, 900.0), ThemeChoice::Dark);
        settle(&mut harness, &mut app);
        harness.wheel(egui::pos2(720.0, 420.0), egui::vec2(0.0, 240.0), |ui| {
            app.frame_ui(ui)
        });
        settle(&mut harness, &mut app);
        assert!(
            !app.transcript.at_bottom,
            "session A must be scrolled up before the switch"
        );

        let session_a_state = app.session.clone();
        let project_id = session_a_state
            .session
            .as_ref()
            .expect("session A has metadata")
            .project_id;
        let session_b = SessionId::from_uuid(Uuid::from_u128(99));
        let mut state_b = crate::reducer::SessionState::new(Session {
            id: session_b,
            project_id,
            title: "Second session".to_owned(),
            status: SessionStatus::Active,
            executor_device_id: None,
            agent: None,
            model: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        });
        state_b.messages = vec![Message {
            id: MessageId::from_uuid(Uuid::from_u128(9_001)),
            session_id: session_b,
            role: MessageRole::Assistant,
            parts: vec![Part::Text {
                id: PartId::from_uuid(Uuid::from_u128(9_002)),
                text: "Second session has one short message.".to_owned(),
            }],
            author: None,
            created_at: chrono::Utc::now(),
        }];
        app.selected_session = Some(session_b);
        app.session = state_b;

        let capture = settle(&mut harness, &mut app);
        assert!(
            app.transcript.at_bottom,
            "a short second transcript must open at its own bottom: offset {}",
            app.transcript.offset
        );
        assert!(
            capture
                .texts
                .iter()
                .any(|text| text.contains("Second session has one short message.")),
            "the frame must paint session B's message: {:?}",
            capture.texts
        );

        app.selected_session = Some(session_a);
        app.session = session_a_state;
        settle(&mut harness, &mut app);
        assert!(
            !app.transcript.at_bottom,
            "session A's offset must survive the round trip, or both transcripts \
             share one id: offset {}",
            app.transcript.offset
        );
    }

    /// A submitted `/name` this client owns runs locally; an unknown one is
    /// posted as text (SESSION-05).
    ///
    /// The route change is the assertion that proves the command ran: a
    /// composer that posted `/settings` instead would leave the session screen
    /// exactly where it was. The unknown half asserts the fall-through took the
    /// send path — the queue stayed empty, which is the one observable that
    /// separates "posted as text" from "queued it as a message" without an
    /// async runtime to make the post itself observable.
    #[test]
    fn a_known_slash_runs_and_an_unknown_one_is_posted() {
        let size = vec2(1440.0, 900.0);
        let theme = ThemeChoice::Dark;

        // Known: `/settings` runs the route and clears the buffer.
        let mut app = fixtures::mid_stream().app();
        app.router.go(Screen::Session);
        let mut harness = Harness::new(size, theme);
        let capture = settle(&mut harness, &mut app);
        let field = capture
            .label_center("Message")
            .expect("the composer's TextEdit is addressable as \"Message\"");
        harness.click(field, |ui| app.frame_ui(ui));
        harness.type_text("/settings", |ui| app.frame_ui(ui));
        // A complete command closes the popup, so one Enter submits it.
        harness.press(egui::Key::Enter, |ui| app.frame_ui(ui));

        assert_eq!(
            app.router.screen(),
            Screen::Settings,
            "a known slash command must run instead of being posted: {:?}",
            app.composer
        );
        assert!(app.composer.is_empty(), "the command must clear the buffer");
        assert!(app.send_pending.is_none(), "the command must not be posted");
        assert!(
            app.composers
                .get(&app.selected_session.expect("a session is open"))
                .is_none_or(|queued| queued.queue.is_empty()),
            "the command must not be queued as a message"
        );

        // Unknown: `/unknown-thing` falls through to the send path.
        let mut app = fixtures::mid_stream().app();
        app.router.go(Screen::Session);
        if let Some(session) = app.session.session.as_mut() {
            session.status = SessionStatus::Idle;
        }
        let mut harness = Harness::new(size, theme);
        let capture = settle(&mut harness, &mut app);
        let field = capture
            .label_center("Message")
            .expect("the composer's TextEdit is addressable as \"Message\"");
        harness.click(field, |ui| app.frame_ui(ui));
        harness.type_text("/unknown-thing", |ui| app.frame_ui(ui));
        harness.press(egui::Key::Enter, |ui| app.frame_ui(ui));

        assert_eq!(
            app.router.screen(),
            Screen::Session,
            "an unknown slash command is text, not a route"
        );
        assert!(
            app.composers
                .get(&app.selected_session.expect("a session is open"))
                .is_none_or(|queued| queued.queue.is_empty()),
            "an unknown slash command must be posted as text, not queued"
        );
    }

    /// T-04-05: the POST resolving before the event must not delete the prompt.
    ///
    /// `poll_session` polls the answer POST before `live.poll` folds the event
    /// (`app.rs:977` then `:986`), so this drives that exact order: a ready
    /// successful POST first, then `PermissionResolved` on the following poll.
    /// The prompt is the only thing that can title the settled card, so the
    /// POST-success arm records nothing; the event moves it, and until then the
    /// optimistic answer stays on the open card.
    #[test]
    fn a_resolved_post_keeps_the_prompt_until_the_event() {
        let mut app = fixtures::permission_pending().app();
        let ctx = egui::Context::default();
        let session_id = app.selected_session.expect("the fixture selects a session");

        app.permission_answers
            .insert("perm-1".to_owned(), PermissionDecision::AllowOnce);
        app.permission_pending.insert(
            "perm-1".to_owned(),
            poll_promise::Promise::from_ready(("perm-1".to_owned(), Ok(()))),
        );

        // The frame where `poll_session` sees the successful POST. The event
        // has not been folded yet: `live.poll` runs after this.
        app.poll_session(&ctx);

        assert_eq!(
            app.session.permissions.len(),
            1,
            "the POST success must not remove the prompt the event needs: {:?}",
            app.session.permissions
        );
        assert!(
            app.session.resolved.is_empty(),
            "no settled card exists before PermissionResolved: {:?}",
            app.session.resolved
        );
        assert_eq!(
            app.permission_answers.get("perm-1"),
            Some(&PermissionDecision::AllowOnce),
            "the optimistic answer must stay visible until the event"
        );
        assert_eq!(
            app.session.session.as_ref().map(|session| session.id),
            Some(session_id)
        );

        // The following live poll folds the event, then the next poll prunes
        // the optimistic map now that the prompt is gone.
        app.session.apply(EventPayload::PermissionResolved {
            request_id: "perm-1".to_owned(),
            decision: PermissionDecision::AllowOnce,
            decided_by: None,
        });
        app.poll_session(&ctx);

        assert!(
            app.session.permissions.is_empty(),
            "the event must move the prompt out of the open list: {:?}",
            app.session.permissions
        );
        assert_eq!(
            app.session.resolved.len(),
            1,
            "exactly one settled card: {:?}",
            app.session.resolved
        );
        assert_eq!(
            app.session.resolved[0].prompt.description, "Run the test suite?",
            "the settled card keeps the prompt's title, which the POST must not delete"
        );
        assert!(
            app.permission_answers.is_empty(),
            "the optimistic answer is dropped once the event settles the prompt: {:?}",
            app.permission_answers
        );
    }

    /// A 404 on the answer route means the prompt is not pending in the process
    /// that received the answer: a restart emptied the broker, or the prompt
    /// timed out. No `PermissionResolved` is coming, so the stale card and its
    /// optimistic answer must go, with a toast that says why.
    ///
    /// What this catches: treating the 404 as a generic failure — the prompt
    /// stays painted and every retry answers 404 again, which is the stuck-card
    /// half of the restart bug.
    #[test]
    fn a_404_answer_drops_the_stale_prompt() {
        let mut app = fixtures::permission_pending().app();
        let ctx = egui::Context::default();

        app.permission_answers
            .insert("perm-1".to_owned(), PermissionDecision::AllowOnce);
        app.permission_pending.insert(
            "perm-1".to_owned(),
            poll_promise::Promise::from_ready((
                "perm-1".to_owned(),
                Err(ApiError {
                    message: "permission request not found".to_owned(),
                    status: Some(404),
                }),
            )),
        );

        app.poll_session(&ctx);

        assert!(
            app.session.permissions.is_empty(),
            "a 404 must drop the stale prompt: {:?}",
            app.session.permissions
        );
        assert!(
            app.permission_answers.is_empty(),
            "the optimistic answer must go with the prompt: {:?}",
            app.permission_answers
        );
        assert!(
            app.toasts
                .iter()
                .any(|toast| toast.text == "That permission prompt is no longer pending."),
            "the 404 must be explained, not reported as a generic answer failure: {:?}",
            app.toasts
        );

        // The stale status is the other half of the bug: `flush_ready` refuses
        // to post while the row says `waiting_for_permission`, so dropping the
        // card alone still queues every new message forever.
        assert_eq!(
            app.session.status(),
            SessionStatus::Idle,
            "the 404 must settle the stale waiting status once no prompt is left"
        );

        // A message submitted after the heal takes the send path, not the
        // queue. The post itself is asynchronous and not observed here; the
        // queue is the one synchronous observable that separates send from
        // queue without a live server.
        app.router.go(Screen::Session);
        let mut harness = Harness::new(vec2(1440.0, 900.0), ThemeChoice::Dark);
        let capture = settle(&mut harness, &mut app);
        let field = capture
            .label_center("Message")
            .expect("the composer's TextEdit is addressable as \"Message\"");
        harness.click(field, |ui| app.frame_ui(ui));
        harness.type_text("after the stale prompt", |ui| app.frame_ui(ui));
        harness.press(egui::Key::Enter, |ui| app.frame_ui(ui));

        assert!(
            app.composers
                .get(&app.selected_session.expect("a session is open"))
                .is_none_or(|queued| queued.queue.is_empty()),
            "a message after the 404 must be sent, not queued: {:?}",
            app.composers
        );
    }
}
