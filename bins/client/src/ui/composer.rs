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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ComposerAction {
    /// The viewer asked to send the current text.
    pub send: bool,
    /// The viewer clicked the model button.
    pub pick_model: bool,
    /// The viewer clicked the agent button.
    pub pick_agent: bool,
}

/// The composer at the bottom of a conversation.
pub struct Composer<'a> {
    text: &'a mut String,
    queued: Option<&'a str>,
    agent: &'a str,
    model: &'a str,
    /// Agent-chat variant: accent prompt, key hints, no "Send" button.
    prompt_style: bool,
    enabled: bool,
}

impl<'a> Composer<'a> {
    /// A composer editing `text`.
    #[must_use]
    pub fn new(text: &'a mut String, agent: &'a str, model: &'a str) -> Self {
        Self {
            text,
            queued: None,
            agent,
            model,
            prompt_style: false,
            enabled: true,
        }
    }

    /// A message another participant queued for the agent.
    #[must_use]
    pub const fn queued(mut self, queued: &'a str) -> Self {
        self.queued = Some(queued);
        self
    }

    /// Use the agent-chat prompt styling.
    #[must_use]
    pub const fn prompt_style(mut self, prompt_style: bool) -> Self {
        self.prompt_style = prompt_style;
        self
    }

    /// Disable input, e.g. while reconnecting.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Paints the composer and reports what the viewer did.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> ComposerAction {
        let mut action = ComposerAction::default();
        let scale = theme::type_scale(ui.ctx());
        // Taken before the frame closure so the label capture does not borrow
        // `self`.
        let enabled = self.enabled;

        if let Some(queued) = self.queued {
            ui.label(
                RichText::new(format!("Queued from {queued}"))
                    .small()
                    .color(colors.accent_tint_text),
            );
            ui.add_space(space::P2);
        }

        if !self.prompt_style {
            primitives::section_label(ui, "Message Smutje", colors);
        }

        egui::Frame::new()
            .fill(colors.bg_raised)
            .stroke(Stroke::new(1.0, colors.border_strong))
            .corner_radius(radius::CONTROL)
            .inner_margin(theme::margin(space::P8))
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    if self.prompt_style {
                        ui.label(
                            scale
                                .text(Weight::Bold, Role::Body)
                                .rich(">")
                                .color(colors.accent),
                        );
                    }
                    let response = ui.add_enabled(
                        enabled,
                        egui::TextEdit::multiline(self.text)
                            .desired_rows(2)
                            // The surrounding frame is the box.
                            .frame(egui::Frame::NONE)
                            .hint_text(placeholder(self.prompt_style))
                            .desired_width(ui.available_width()),
                    );
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::TextInput, enabled, "Message")
                    });
                });
            });

        ui.add_space(space::P4);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = space::P8;
            if self.prompt_style {
                action.pick_agent |= flat_button(ui, self.agent, colors).clicked();
            }
            action.pick_model |= flat_button(ui, self.model, colors).clicked();

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.prompt_style {
                    // No interrupt key hint: there is no cancel route this
                    // milestone (SESSION-10 is deferred), and a key hint that
                    // does nothing is a lying control.
                    for hint in ["tab switch agent", "ctrl+p commands"] {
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
                    action.send |= ui.add_enabled(self.enabled, send).clicked();
                }
            });
        });

        action
    }
}

fn flat_button(ui: &mut Ui, label: &str, colors: &Colors) -> Response {
    ui.add(
        egui::Button::new(RichText::new(label).small().color(colors.text_muted))
            .fill(colors.bg_panel)
            .stroke(Stroke::new(1.0, colors.border))
            .corner_radius(radius::CHIP),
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

// The key decision and the two token readers are wired into `Composer::show`
// by the next task of this plan. Until that wiring lands the binary target has
// no caller for them, and the crate builds with `-D warnings`; the attribute
// goes away with the wiring rather than staying as a permanent hole.

/// What this frame's Enter key means for the composer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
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
#[allow(dead_code)]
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
#[allow(dead_code)]
fn submit_modifiers(modifiers: egui::Modifiers) -> bool {
    modifiers.is_none() || ((modifiers.command || modifiers.ctrl) && !modifiers.shift)
}

/// Shift+Enter and nothing else inserts a newline.
#[allow(dead_code)]
fn newline_modifiers(modifiers: egui::Modifiers) -> bool {
    modifiers.shift && !modifiers.command && !modifiers.ctrl && !modifiers.alt
}

/// Whether `event` is an Enter this function removes as a submit.
#[allow(dead_code)]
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
#[allow(dead_code)]
pub fn composer_id(session: Option<SessionId>) -> egui::Id {
    egui::Id::unique(("composer", session))
}

/// The command name when the whole buffer is exactly `/name`.
///
/// This is what lets a submitted `/settings` run a command instead of posting a
/// message. `//`, a path, and `/ leading` are text, not commands.
#[must_use]
#[allow(dead_code)]
pub fn slash_of(text: &str) -> Option<&str> {
    let name = text.trim().strip_prefix('/')?;
    // A slash command name is one bare word: no whitespace, and no second
    // slash — `//` and `/a/b` are prose, not a command this client can run.
    if name.is_empty() || name.contains(char::is_whitespace) || name.contains('/') {
        return None;
    }
    Some(name)
}

/// The last whitespace-delimited token of `text`, when it opens a mention or a
/// command.
///
/// `None` when the buffer ends with whitespace: the word is finished, and a
/// hint or popup for it would describe text the caret has already left.
#[must_use]
#[allow(dead_code)]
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

    #[test]
    fn the_agent_chat_prompt_advertises_no_shell_escape_or_interrupt() {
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
}
