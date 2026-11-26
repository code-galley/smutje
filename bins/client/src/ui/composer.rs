// SPDX-License-Identifier: AGPL-3.0-or-later
//! The message composer (`docs/ui-design.md` §3).
//!
//! Two variants share one implementation: the session composer with a labelled
//! box, and the agent-chat prompt that leads with an accent `>`. Both can show
//! a message another participant queued while the agent was busy.

use egui::{Response, RichText, Stroke, Ui};
use smutje_protocol::SessionId;

use crate::theme::{self, Colors, Role, Weight, radius, space};
use crate::ui::primitives;

/// What the composer did this frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ComposerAction {
    /// The viewer asked to send the current text.
    pub send: bool,
    /// The viewer asked to stop the running turn.
    pub stop: bool,
    /// The viewer clicked the model button.
    pub pick_model: bool,
    /// The viewer clicked the agent button.
    pub pick_agent: bool,
    /// The model button this frame, so the caller can anchor the picker on the
    /// affordance the design names (`docs/ui-design.md` §4.1).
    ///
    /// `Some` on every frame the composer draws its buttons, whether or not one
    /// was clicked: the popup needs an anchor while it stays open.
    pub model_button: Option<egui::Rect>,
}

/// One client-local `/` command the composer can offer.
///
/// The name and hint are `&'static str` because the table is a constant: the
/// composer never invents a command, and the list it paints is the list
/// `ui_main::slash_commands()` returns.
pub struct SlashCommand {
    /// Command name, without the leading slash.
    pub name: &'static str,
    /// One-line description painted beside the name.
    pub hint: &'static str,
}

/// The composer at the bottom of a conversation.
pub struct Composer<'a> {
    text: &'a mut String,
    queued: &'a [String],
    agent: &'a str,
    model: &'a str,
    /// Agent-chat variant: accent prompt, key hints, no "Send" button.
    prompt_style: bool,
    /// Whether the session has a turn in flight, so the Stop control shows.
    running: bool,
    enabled: bool,
    /// The session this composer writes to; the only input to its id.
    session: Option<SessionId>,
    /// Take keyboard focus on this frame.
    ///
    /// The caller consumes the app's one-shot request and hands the answer
    /// here, so the widget never learns about `ClientApp`.
    focus: bool,
    /// Mention candidates: the project paths this client has loaded.
    suggestions: &'a [String],
    /// The client-local `/` commands.
    slash: &'a [SlashCommand],
}

impl<'a> Composer<'a> {
    /// A composer editing `text`.
    #[must_use]
    pub fn new(text: &'a mut String, agent: &'a str, model: &'a str) -> Self {
        Self {
            text,
            queued: &[],
            agent,
            model,
            prompt_style: false,
            running: false,
            enabled: true,
            session: None,
            focus: false,
            suggestions: &[],
            slash: &[],
        }
    }

    /// Messages another participant queued for the agent, oldest first.
    ///
    /// One notice per entry; the copy comes from [`queued_line`], so the queued
    /// line and a delivered message's meta line speak in the same voice.
    #[must_use]
    pub const fn queued(mut self, queued: &'a [String]) -> Self {
        self.queued = queued;
        self
    }

    /// Use the agent-chat prompt styling.
    #[must_use]
    pub const fn prompt_style(mut self, prompt_style: bool) -> Self {
        self.prompt_style = prompt_style;
        self
    }

    /// Whether a turn is running, which shows the Stop control beside Send.
    #[must_use]
    pub const fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// Disable input, e.g. while reconnecting.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// The session this composer belongs to.
    ///
    /// The id is derived from it, so two mounted composers keep separate popup
    /// state and focus. `None` is the agent-chat prompt's own composer.
    #[must_use]
    pub const fn session(mut self, session: Option<SessionId>) -> Self {
        self.session = session;
        self
    }

    /// Take keyboard focus on this frame.
    ///
    /// The caller consumes the app's one-shot focus request and hands the
    /// answer here, so the widget does not know about `ClientApp`.
    #[must_use]
    pub const fn focus(mut self, focus: bool) -> Self {
        self.focus = focus;
        self
    }

    /// The `@` mention candidates.
    ///
    /// Empty by default, so the gallery and every caller that has no loaded
    /// tree keep compiling.
    #[must_use]
    pub const fn suggestions(mut self, suggestions: &'a [String]) -> Self {
        self.suggestions = suggestions;
        self
    }

    /// The `/` commands the popup may offer.
    ///
    /// Same default as [`Composer::suggestions`].
    #[must_use]
    pub const fn slash(mut self, slash: &'a [SlashCommand]) -> Self {
        self.slash = slash;
        self
    }

    /// Paints the composer and reports what the viewer did.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> ComposerAction {
        let Self {
            text,
            queued,
            agent,
            model,
            prompt_style,
            running,
            enabled,
            session,
            focus,
            suggestions,
            slash,
        } = self;
        let mut action = ComposerAction::default();
        let scale = theme::type_scale(ui.ctx());
        let id = composer_id(session);

        if !queued.is_empty() {
            for line in queued {
                ui.add_space(space::P2);
                ui.label(RichText::new(line).small().color(colors.accent_tint_text));
            }
            ui.add_space(space::P2);
        }

        if !prompt_style {
            primitives::section_label(ui, "Message Smutje", colors);
        }

        // The key decision runs once, before the widget, on the real input:
        // `classify` mutates `input.events`, and that mutation has to land in
        // the input the `TextEdit` reads. Last frame's popup state is keyed by
        // the composer id, so two mounted composers cannot share it.
        let popup_was_open = ui.data(|data| {
            data.get_temp::<bool>(id.with("mention_open"))
                .unwrap_or(false)
        });
        // The decision belongs to *this* composer. Without the focus test,
        // `classify` strips the submit Enter from the global input state, so
        // the palette's own Enter never fires on the session screen and Enter
        // typed in the editor (or a dialog field) posts the draft instead.
        // `CompletionPopup::new(id)` hands that very id to the `TextEdit` it
        // wraps (its own doc says so), so the field's id is the composer's —
        // not a derived one.
        let owns_the_keyboard = popup_was_open || ui.memory(|memory| memory.has_focus(id));
        let submit = if owns_the_keyboard {
            ui.input_mut(|input| classify(input, popup_was_open))
        } else {
            Submit::Ignore
        };
        // `Newline` and `Ignore` are the widget's business; only `Send` is ours.
        action.send |= submit == Submit::Send;

        // Filled inside the frame closure, stored after it: the popup starts
        // intercepting the frame *after* it opens.
        let mut mention_open = false;
        let width = ui.available_width();

        egui::Frame::new()
            .fill(colors.bg_raised)
            .stroke(Stroke::new(1.0, colors.border_strong))
            .corner_radius(radius::CONTROL)
            .inner_margin(theme::margin(space::P8))
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    if prompt_style {
                        ui.label(
                            scale
                                .text(Weight::Bold, Role::Body)
                                .rich(">")
                                .color(colors.accent),
                        );
                    }
                    // `CompletionPopup::show` takes a `TextEdit`, not a widget
                    // response, so `ui.add_enabled` cannot express the disabled
                    // state; `interactive` is its equivalent.
                    let out = egui::CompletionPopup::new(id)
                        .align(egui::RectAlign::TOP_START)
                        .max_height(200.0)
                        .accept_keys([egui::Key::Enter, egui::Key::Tab])
                        .show(
                            ui,
                            egui::TextEdit::multiline(&mut *text)
                                .desired_rows(2)
                                // The surrounding frame is the box.
                                .frame(egui::Frame::NONE)
                                .interactive(enabled)
                                .hint_text(placeholder(prompt_style))
                                .desired_width(width)
                                .font(egui::TextStyle::Monospace),
                            |query| suggestions_for(query, suggestions, slash),
                        );
                    mention_open = out.is_open;
                    // The caller has already consumed the app's one-shot focus
                    // request; handing the answer in keeps this widget ignorant
                    // of `ClientApp` and of which screen mounted it.
                    if focus {
                        out.text_edit.response.request_focus();
                    }
                    out.text_edit.response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::TextInput, enabled, "Message")
                    });
                });
            });

        // This frame's popup state is next frame's `popup_was_open`. Accepting
        // needs no further work: the accepted word was replaced in place.
        ui.data_mut(|data| data.insert_temp(id.with("mention_open"), mention_open));

        // An unmatched mention must say so rather than leave the viewer staring
        // at nothing. The copy says *loaded* on purpose: the candidate set is
        // what this client has fetched, not the repository.
        if let Some(word) = trailing_word(text)
            && let Some(rest) = word.strip_prefix('@')
            && crate::editor_util::rank_files(rest, suggestions).is_empty()
        {
            ui.add_space(space::P2);
            primitives::hint(ui, &format!("no loaded file matches {word}"), colors);
        }

        ui.add_space(space::P4);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = space::P8;
            if prompt_style {
                action.pick_agent |= flat_button(ui, agent, colors).clicked();
            }
            // The design names this button, so the picker hangs off it. Its
            // accessible name says what the control does rather than echoing
            // the current value the header already shows (04-15); the visible
            // label stays the selection itself.
            let model_button = flat_button(ui, model, colors);
            model_button.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    true,
                    format!("Change model · {model}"),
                )
            });
            action.pick_model |= model_button.clicked();
            action.model_button = Some(model_button.rect);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if prompt_style {
                    // The cancel route exists now, so the hint is honest.
                    for hint in ["tab switch agent", "ctrl+p commands", "esc interrupt"] {
                        primitives::keycap(ui, hint, colors);
                    }
                } else {
                    let send = egui::Button::new(
                        scale
                            .text(Weight::Medium, Role::Label)
                            .rich("Send")
                            .color(colors.accent_on),
                    )
                    .fill(colors.accent)
                    .stroke(Stroke::NONE)
                    .corner_radius(radius::CONTROL);
                    action.send |= ui.add_enabled(enabled, send).clicked();

                    if running {
                        let stop = egui::Button::new(
                            scale
                                .text(Weight::Medium, Role::Label)
                                .rich("Stop")
                                .color(colors.danger_fg),
                        )
                        .fill(colors.bg_panel)
                        .stroke(Stroke::new(1.0, colors.danger_border))
                        .corner_radius(radius::CONTROL);
                        let response = ui.add(stop);
                        // The visible label is enough for the AccessKit name,
                        // but spell it out so a screen reader never hears the
                        // styled text run instead of the control.
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, "Stop")
                        });
                        action.stop |= response.clicked();
                    }
                }
            });
        });

        action
    }
}

/// The suggestions for the word under the caret, from the two sources the
/// client owns.
///
/// `word` includes the sigil, and accepting replaces the whole word, so every
/// insertion re-supplies it.
fn suggestions_for(
    query: &egui::CompletionQuery<'_>,
    suggestions: &[String],
    slash: &[SlashCommand],
) -> Vec<egui::Suggestion> {
    if let Some(rest) = query.word.strip_prefix('@') {
        return crate::editor_util::rank_files(rest, suggestions)
            .into_iter()
            .take(50)
            .map(|path| egui::Suggestion::new(format!("@{path}")))
            .collect();
    }
    if let Some(rest) = query.word.strip_prefix('/') {
        // A command only parses at the start of the buffer: mid-sentence a
        // slash is punctuation, and offering a command there would be a lie
        // about what Enter does.
        if query.is_at_start() {
            return slash
                .iter()
                // A fully typed command has nothing left to complete. Without
                // this the popup reopens on the accepted name and its own Enter
                // accepts it forever, so a `/name` could never be submitted
                // from the keyboard — only from the Send button.
                .filter(|command| command.name != rest && command.name.starts_with(rest))
                .map(|command| {
                    egui::Suggestion::new(format!("/{}", command.name)).description(command.hint)
                })
                .collect();
        }
    }
    Vec::new()
}

fn flat_button(ui: &mut Ui, label: &str, colors: &Colors) -> Response {
    ui.add(
        egui::Button::new(RichText::new(label).small().color(colors.text_muted))
            .fill(colors.bg_panel)
            .stroke(Stroke::new(1.0, colors.border))
            .corner_radius(radius::CHIP)
            // The theme's phone step already lifts a button to 44 px through
            // `interact_size.y`, but this is the composer's hand-drawn control
            // and the one `04-VERIFICATION.md` gap 1 is about: its floor is
            // asked for here, so the control cannot fall below it because a
            // later class or style change stops reaching it. At desktop width
            // `touch_min_size` is `Vec2::ZERO`, a no-op.
            .min_size(primitives::touch_min_size(ui)),
    )
}

/// The placeholder for each composer variant.
#[must_use]
pub const fn placeholder(prompt_style: bool) -> &'static str {
    if prompt_style {
        // No `!` advertisement: the composer has no shell-escape path.
        "Ask, or type / for commands, @ for files"
    } else {
        "Ask, or type / for commands and @ for files"
    }
}

/// What this frame's Enter key means for the composer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Submit {
    /// The viewer pressed Enter (or Cmd/Ctrl+Enter) to post the draft.
    ///
    /// The matching event has been removed from `input.events`, because
    /// removal is the only way to stop the [`egui::TextEdit`] seeing the key:
    /// it reads a *clone* of the filtered events.
    Send,
    /// Shift+Enter: the event is left in place so the widget's own
    /// `return_key` inserts the newline, selection and caret included.
    Newline,
    /// Nobody here owns this frame's keys — the popup, the IME, or a
    /// modifier the composer has no meaning for.
    Ignore,
}

/// Decides what Enter means this frame, before the widget sees the events.
///
/// Every rule is an **exact** modifier test. `consume_key` and
/// `consume_shortcut` match *logically* — extra Shift and Alt are ignored — so
/// a prior `consume_key(Modifiers::NONE, Key::Enter)` swallows Shift+Enter and
/// the newline never happens. That is the shipped bug this function replaces,
/// and it is why nothing here calls either of them.
#[must_use]
pub fn classify(input: &mut egui::InputState, popup_was_open: bool) -> Submit {
    // The popup owns Enter, the arrows, Tab and Escape while it is open, and
    // consumes them itself with exact modifiers. It starts intercepting the
    // frame *after* it opens, so the Enter that opens it still belongs to the
    // field. Touching `input.events` here would steal the accept key.
    if popup_was_open {
        return Submit::Ignore;
    }

    // An IME composition in progress owns Enter: the key confirms the
    // candidate list, it does not post the draft. Leave the events alone so
    // the platform's composition can finish.
    let composing = input.events.iter().any(|event| match event {
        egui::Event::Ime(egui::ImeEvent::Preedit { text, .. }) => !text.is_empty(),
        egui::Event::Ime(egui::ImeEvent::Commit(_))
        | egui::Event::Ime(egui::ImeEvent::DeleteSurrounding { .. }) => true,
        _ => false,
    });
    if composing {
        return Submit::Ignore;
    }

    let mut send = false;
    let mut newline = false;
    for event in &input.events {
        let egui::Event::Key {
            key: egui::Key::Enter,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            continue;
        };
        if submit_modifiers(*modifiers) {
            send = true;
        } else if newline_modifiers(*modifiers) {
            newline = true;
        }
    }

    // `Send` wins over `Newline` when one frame somehow carries both: the
    // viewer asked to post and the extra newline is immaterial. The scan above
    // already gives that precedence; this is the only code it needs.
    if send {
        input.events.retain(|event| !is_submit_enter(event));
        return Submit::Send;
    }
    if newline {
        return Submit::Newline;
    }
    Submit::Ignore
}

/// Enter with no modifier, or with Cmd/Ctrl and no Shift, posts the draft.
///
/// The Cmd/Ctrl form is what makes the keyboard submit composer-scoped: the
/// decision lives here rather than in a global shortcut that fires from
/// anywhere in the app.
fn submit_modifiers(modifiers: egui::Modifiers) -> bool {
    modifiers.is_none() || ((modifiers.command || modifiers.ctrl) && !modifiers.shift)
}

/// Shift+Enter and nothing else inserts a newline.
fn newline_modifiers(modifiers: egui::Modifiers) -> bool {
    modifiers.shift && !modifiers.command && !modifiers.ctrl && !modifiers.alt
}

/// Whether `event` is an Enter this function removes as a submit.
fn is_submit_enter(event: &egui::Event) -> bool {
    let egui::Event::Key {
        key: egui::Key::Enter,
        pressed: true,
        modifiers,
        ..
    } = event
    else {
        return false;
    };
    submit_modifiers(*modifiers)
}

/// The composer's stable identity: its `TextEdit` id, focus target, and the
/// key for its per-composer temp memory.
///
/// Derived from the session so two mounted composers (the session screen and
/// the agent chat) cannot share a popup state or a focus slot. A counter would
/// make the id depend on paint order.
#[must_use]
pub fn composer_id(session: Option<SessionId>) -> egui::Id {
    egui::Id::unique(("composer", session))
}

/// Whether the composer's mention/slash popup was open last frame.
///
/// The popup owns Escape while it is open (`CompletionPopup` consumes it), so
/// a global Esc handler must not treat the key as free when this is true.
#[must_use]
pub fn popup_open(ctx: &egui::Context, session: Option<SessionId>) -> bool {
    ctx.data(|data| {
        data.get_temp::<bool>(composer_id(session).with("mention_open"))
            .unwrap_or(false)
    })
}

/// The command name when the whole buffer is exactly `/name`.
///
/// This is what lets a submitted `/settings` run a command instead of posting a
/// message. `//`, a path, and `/ leading` are text, not commands.
#[must_use]
pub fn slash_of(text: &str) -> Option<&str> {
    let name = text.trim().strip_prefix('/')?;
    // A slash command name is one bare word: no whitespace, and no second
    // slash — `//` and `/a/b` are prose, not a command this client can run.
    if name.is_empty() || name.contains(char::is_whitespace) || name.contains('/') {
        return None;
    }
    Some(name)
}

/// One queued notice, in the same voice as a delivered message's meta line.
///
/// The device clause is optional because the client only knows a device name
/// when the user set one; inventing "web" or "desktop" would claim a fact it
/// does not have.
#[must_use]
pub fn queued_line(author: &str, device: Option<&str>, text: &str) -> String {
    match device {
        Some(device) => format!("Queued from {author} · {device}: {text}"),
        None => format!("Queued from {author}: {text}"),
    }
}

/// The last whitespace-delimited token of `text`, when it opens a mention or a
/// command.
///
/// `None` when the buffer ends with whitespace: the word is finished, and a
/// hint or popup for it would describe text the caret has already left.
#[must_use]
pub fn trailing_word(text: &str) -> Option<&str> {
    if text.ends_with(char::is_whitespace) {
        return None;
    }
    let word = text.split_whitespace().next_back()?;
    (word.starts_with('@') || word.starts_with('/')).then_some(word)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::ThemeChoice;
    use crate::ui::test_harness::Harness;

    /// The frame size every composer test renders at.
    const SIZE: egui::Vec2 = egui::vec2(1280.0, 720.0);

    /// A pressed Enter key event with `modifiers`.
    fn enter(modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// An `InputState` holding exactly `events`.
    ///
    /// Assigned rather than built with struct-update syntax: `InputState` has
    /// a private field, so only the public `events` may be replaced.
    fn state_with(events: Vec<egui::Event>) -> egui::InputState {
        let mut input = egui::InputState::default();
        input.events = events;
        input
    }

    #[test]
    fn two_sessions_get_two_composer_ids() {
        let first = SessionId::from_uuid(uuid::Uuid::from_u128(1));
        let second = SessionId::from_uuid(uuid::Uuid::from_u128(2));

        assert_eq!(composer_id(Some(first)), composer_id(Some(first)));
        assert_ne!(composer_id(Some(first)), composer_id(Some(second)));
        assert_ne!(
            composer_id(Some(first)),
            composer_id(None),
            "the agent-chat prompt and a session composer must not share popup state"
        );
    }

    #[test]
    fn enter_submits_and_removes_the_key() {
        let mut input = state_with(vec![enter(egui::Modifiers::NONE)]);
        assert_eq!(classify(&mut input, false), Submit::Send);
        assert!(
            input.events.is_empty(),
            "the submit Enter must be removed or the TextEdit consumes it too: {:?}",
            input.events
        );
    }

    #[test]
    fn shift_enter_is_a_newline_and_stays_for_the_widget() {
        let mut input = state_with(vec![enter(egui::Modifiers::SHIFT)]);
        assert_eq!(classify(&mut input, false), Submit::Newline);
        assert_eq!(
            input.events.len(),
            1,
            "Shift+Enter must survive: the TextEdit inserts the newline from it"
        );
        assert!(
            matches!(
                &input.events[0],
                egui::Event::Key {
                    modifiers,
                    ..
                } if modifiers.shift
            ),
            "the surviving event lost its Shift"
        );
    }

    #[test]
    fn cmd_enter_and_ctrl_enter_submit() {
        for modifiers in [
            egui::Modifiers {
                command: true,
                mac_cmd: true,
                ..egui::Modifiers::NONE
            },
            egui::Modifiers {
                ctrl: true,
                command: true,
                ..egui::Modifiers::NONE
            },
        ] {
            let mut input = state_with(vec![enter(modifiers)]);
            assert_eq!(classify(&mut input, false), Submit::Send, "{modifiers:?}");
            assert!(input.events.is_empty(), "{modifiers:?}");
        }
    }

    #[test]
    fn alt_enter_is_not_a_submit() {
        let mut input = state_with(vec![enter(egui::Modifiers::ALT)]);
        assert_eq!(classify(&mut input, false), Submit::Ignore);
        assert_eq!(
            input.events.len(),
            1,
            "an unrelated modifier must not consume the event"
        );
    }

    #[test]
    fn an_open_popup_owns_enter() {
        let mut input = state_with(vec![enter(egui::Modifiers::NONE)]);
        assert_eq!(classify(&mut input, true), Submit::Ignore);
        assert_eq!(
            input.events.len(),
            1,
            "the popup must see the Enter it is about to consume"
        );
    }

    #[test]
    fn an_ime_composition_owns_enter() {
        let mut input = state_with(vec![
            egui::Event::Ime(egui::ImeEvent::Preedit {
                text: "に".to_owned(),
                active_range_chars: None,
            }),
            enter(egui::Modifiers::NONE),
        ]);
        assert_eq!(classify(&mut input, false), Submit::Ignore);
        assert_eq!(
            input.events.len(),
            2,
            "the composition and its confirming Enter both belong to the IME"
        );
    }

    /// The queued notice names the author, the device when the client knows
    /// one, and the text — the same facts a delivered meta line carries.
    #[test]
    fn the_queued_line_names_its_author_and_device() {
        assert_eq!(
            queued_line("Ana", None, "also update the README"),
            "Queued from Ana: also update the README"
        );
        assert_eq!(
            queued_line("Jonas", Some("from phone"), "and add a changelog entry"),
            "Queued from Jonas · from phone: and add a changelog entry"
        );
    }

    #[test]
    fn slash_of_matches_only_a_bare_command_name() {
        assert_eq!(slash_of("/settings"), Some("settings"));
        assert_eq!(slash_of("  /files  "), Some("files"));
        assert_eq!(slash_of("/settings\n"), Some("settings"));
        assert_eq!(slash_of("//"), None);
        assert_eq!(slash_of("/"), None);
        assert_eq!(slash_of("/ leading"), None);
        assert_eq!(slash_of("/a b"), None);
        assert_eq!(slash_of("hello /settings"), None);
        assert_eq!(slash_of("settings"), None);
    }

    #[test]
    fn trailing_word_reads_the_last_token() {
        assert_eq!(trailing_word("@pu"), Some("@pu"));
        assert_eq!(trailing_word("look at @pu"), Some("@pu"));
        assert_eq!(trailing_word("line\n/set"), Some("/set"));
        assert_eq!(trailing_word("@pu "), None);
        assert_eq!(trailing_word("plain"), None);
        assert_eq!(trailing_word(""), None);
    }

    // The frame tests below assert the observable consequence of the popup's
    // state — the accepted text and the send flag — never `is_open` itself.
    // The popup's open/closed state is egui's own (`CompletionState` in temp
    // memory), and the criterion is what the user gets, not which private flag
    // produced it.

    #[test]
    fn typing_a_mention_and_pressing_enter_accepts_it() {
        let mut harness = Harness::new(SIZE, ThemeChoice::Dark);
        let mut text = String::new();
        let suggestions = ["push.rs".to_owned()];
        let mut action = ComposerAction::default();
        let mut draw = |ui: &mut egui::Ui| {
            let colors = crate::theme::colors(ui.ctx());
            let frame = Composer::new(&mut text, "build", "model")
                .suggestions(&suggestions)
                .show(ui, &colors);
            report(&mut action, frame);
        };

        focus_field(&mut harness, &mut draw);
        harness.type_text("@pu", &mut draw);
        harness.press(egui::Key::Enter, &mut draw);

        assert_eq!(text, "@push.rs", "Enter did not accept the mention");
        assert!(
            !action.send,
            "the accept key reached the composer as a submit as well"
        );
    }

    #[test]
    fn shift_enter_does_not_accept_the_mention() {
        let mut harness = Harness::new(SIZE, ThemeChoice::Dark);
        let mut text = String::new();
        let suggestions = ["push.rs".to_owned()];
        let mut action = ComposerAction::default();
        let mut draw = |ui: &mut egui::Ui| {
            let colors = crate::theme::colors(ui.ctx());
            let frame = Composer::new(&mut text, "build", "model")
                .suggestions(&suggestions)
                .show(ui, &colors);
            report(&mut action, frame);
        };

        focus_field(&mut harness, &mut draw);
        harness.type_text("@pu", &mut draw);
        harness.press_with(egui::Key::Enter, egui::Modifiers::SHIFT, &mut draw);

        assert!(
            text.ends_with('\n'),
            "Shift+Enter did not insert a newline: {text:?}"
        );
        assert!(
            text.contains("@pu"),
            "Shift+Enter accepted the mention instead of newlining: {text:?}"
        );
        assert!(!action.send, "Shift+Enter must not submit");
    }

    /// The submit Enter belongs to *this* composer only. A second field that
    /// holds the focus must keep its own Enter — otherwise the palette on the
    /// session screen never fires and typing Enter anywhere posts the draft.
    #[test]
    fn enter_belongs_to_another_field_while_it_has_the_focus() {
        let mut harness = Harness::new(SIZE, ThemeChoice::Dark);
        let mut text = String::new();
        let mut other = String::new();
        let other_id = egui::Id::unique("another-field");
        let mut action = ComposerAction::default();
        let mut draw = |ui: &mut egui::Ui| {
            ui.add(egui::TextEdit::singleline(&mut other).id(other_id))
                .request_focus();
            let colors = crate::theme::colors(ui.ctx());
            let frame = Composer::new(&mut text, "build", "model").show(ui, &colors);
            report(&mut action, frame);
        };

        harness.settle(&mut draw);
        harness.type_text("elsewhere", &mut draw);
        harness.press(egui::Key::Enter, &mut draw);

        assert!(
            !action.send,
            "a focused field of someone else's must keep its Enter"
        );
        assert_eq!(text, "", "the composer's buffer must be untouched");
    }

    #[test]
    fn enter_without_a_popup_submits() {
        let mut harness = Harness::new(SIZE, ThemeChoice::Dark);
        let mut text = String::new();
        let mut action = ComposerAction::default();
        let mut draw = |ui: &mut egui::Ui| {
            let colors = crate::theme::colors(ui.ctx());
            let frame = Composer::new(&mut text, "build", "model").show(ui, &colors);
            report(&mut action, frame);
        };

        focus_field(&mut harness, &mut draw);
        harness.type_text("ship it", &mut draw);
        harness.press(egui::Key::Enter, &mut draw);

        assert_eq!(text, "ship it", "the submitted text was altered");
        assert!(action.send, "a plain Enter with no popup must submit");
    }

    #[test]
    fn the_slash_popup_lists_only_the_commands_it_was_given() {
        let slash = [
            SlashCommand {
                name: "files",
                hint: "panel",
            },
            SlashCommand {
                name: "settings",
                hint: "command",
            },
        ];

        // First half: the Enter after `/` belongs to the popup, and the popup
        // offers the first command it was given — nothing else exists.
        let mut harness = Harness::new(SIZE, ThemeChoice::Dark);
        let mut text = String::new();
        let mut action = ComposerAction::default();
        let mut draw = |ui: &mut egui::Ui| {
            let colors = crate::theme::colors(ui.ctx());
            let frame = Composer::new(&mut text, "build", "model")
                .slash(&slash)
                .show(ui, &colors);
            report(&mut action, frame);
        };

        focus_field(&mut harness, &mut draw);
        harness.type_text("/", &mut draw);
        harness.press(egui::Key::Enter, &mut draw);

        assert_eq!(
            text, "/files",
            "the popup did not offer the first command it was given"
        );
        assert!(
            !action.send,
            "the popup's Enter also submitted the bare slash"
        );

        // Second half: the prefix narrows the list to the one command that
        // matches, and accepting inserts the whole name.
        let mut harness = Harness::new(SIZE, ThemeChoice::Dark);
        let mut text = String::new();
        let mut action = ComposerAction::default();
        let mut draw = |ui: &mut egui::Ui| {
            let colors = crate::theme::colors(ui.ctx());
            let frame = Composer::new(&mut text, "build", "model")
                .slash(&slash)
                .show(ui, &colors);
            report(&mut action, frame);
        };

        focus_field(&mut harness, &mut draw);
        harness.type_text("/", &mut draw);
        // The remaining letters only: the slash is already in the buffer.
        harness.type_text("set", &mut draw);
        harness.press(egui::Key::Enter, &mut draw);

        assert_eq!(text, "/settings", "the filtered command was not accepted");
        assert!(!action.send, "accepting a command must not submit it");
    }

    #[test]
    fn an_unmatched_mention_says_what_it_searched() {
        let mut harness = Harness::new(SIZE, ThemeChoice::Dark);
        let mut text = String::new();
        let suggestions = ["push.rs".to_owned()];
        let mut draw = |ui: &mut egui::Ui| {
            let colors = crate::theme::colors(ui.ctx());
            let _ = Composer::new(&mut text, "build", "model")
                .suggestions(&suggestions)
                .show(ui, &colors);
        };

        focus_field(&mut harness, &mut draw);
        let capture = harness.type_text("@zzz", &mut draw);

        capture.assert_drew("an unmatched mention", 1, &["no loaded file matches @zzz"]);
    }

    /// Focuses the composer's field through its AccessKit name.
    ///
    /// `type_text` routes `Event::Text` to the focused widget and nothing else,
    /// so this click is `type_text`'s documented precondition, not decoration.
    fn focus_field(harness: &mut Harness, draw: &mut impl FnMut(&mut egui::Ui)) {
        let settle = harness.settle(&mut *draw);
        let field = settle
            .label_center("Message")
            .expect("the composer's TextEdit is not addressable as \"Message\"");
        harness.click(field, &mut *draw);
    }

    /// Accumulates one frame's report.
    ///
    /// `Harness::press` draws three passes and only the first sees the key, so
    /// a plain assignment would erase the `send` that pass produced.
    fn report(total: &mut ComposerAction, frame: ComposerAction) {
        total.send |= frame.send;
        total.stop |= frame.stop;
        total.pick_model |= frame.pick_model;
        total.pick_agent |= frame.pick_agent;
    }

    /// Cmd/Ctrl+Enter submits from the focused composer and inserts nothing.
    ///
    /// This is the composer-scoped replacement for the deleted app-level arm.
    /// `Modifiers::COMMAND` is egui's logical "command" modifier: on non-macOS
    /// `egui-winit` sets `command = ctrl`, so one event covers both platforms —
    /// which is why `classify`'s `command || ctrl` clause is enough here.
    #[test]
    fn command_enter_submits_from_the_composer() {
        let mut harness = Harness::new(SIZE, ThemeChoice::Dark);
        let mut text = String::new();
        let mut action = ComposerAction::default();
        let mut draw = |ui: &mut egui::Ui| {
            let colors = crate::theme::colors(ui.ctx());
            let frame = Composer::new(&mut text, "build", "model").show(ui, &colors);
            report(&mut action, frame);
        };

        focus_field(&mut harness, &mut draw);
        harness.type_text("ship it", &mut draw);
        harness.press_with(egui::Key::Enter, egui::Modifiers::COMMAND, &mut draw);

        assert!(
            action.send,
            "Cmd/Ctrl+Enter in the focused composer must submit"
        );
        assert_eq!(
            text, "ship it",
            "the consumed key must not also insert a newline"
        );
    }

    #[test]
    fn the_agent_chat_prompt_advertises_no_shell_escape() {
        // Assemble the needles so this file does not itself contain the copy
        // the source scan forbids.
        assert!(!placeholder(true).contains(concat!("!", " for shell")));
        assert!(!placeholder(true).contains('!'));
        assert!(!placeholder(true).contains("esc"));
        assert!(
            placeholder(true).contains("@ for files"),
            "the surviving hints must still be advertised"
        );
    }

    /// Stop is a running-turn control: absent on an idle session, present and
    /// reporting one click while the turn is live.
    #[test]
    fn stop_is_shown_only_while_a_turn_is_running() {
        let mut harness = Harness::new(SIZE, ThemeChoice::Dark);
        let mut text = String::new();
        let running = std::cell::Cell::new(false);
        let stop_reports = std::cell::Cell::new(0_u32);
        let mut draw = |ui: &mut egui::Ui| {
            let colors = crate::theme::colors(ui.ctx());
            let frame = Composer::new(&mut text, "build", "model")
                .running(running.get())
                .show(ui, &colors);
            if frame.stop {
                stop_reports.set(stop_reports.get() + 1);
            }
        };

        let idle = harness.settle(&mut draw);
        assert!(
            idle.rect_of("Stop").is_none(),
            "an idle session must not show Stop: {:?}",
            idle.texts
        );

        running.set(true);
        let live = harness.settle(&mut draw);
        let stop = live
            .label_center("Stop")
            .expect("a running turn must show the Stop control");
        harness.click(stop, &mut draw);
        assert_eq!(
            stop_reports.get(),
            1,
            "one click must report Stop on exactly one frame, so the caller posts once"
        );
    }
}
