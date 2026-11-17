// SPDX-License-Identifier: AGPL-3.0-or-later
//! The message composer (`docs/ui-design.md` §3).
//!
//! Two variants share one implementation: the session composer with a labelled
//! box, and the agent-chat prompt that leads with an accent `>`. Both can show
//! a message another participant queued while the agent was busy.

use egui::{Response, RichText, Stroke, Ui};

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

#[cfg(test)]
mod tests {
    use super::*;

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
