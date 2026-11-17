// SPDX-License-Identifier: AGPL-3.0-or-later
//! The inline permission request (`docs/ui-design.md` §3).
//!
//! The prompt appears in the chat on every controller at once, so it says who
//! may answer and, once answered, who did. The first answer wins; the card
//! then stops offering buttons rather than racing them.

use egui::{RichText, Stroke, Ui};

use crate::theme::{self, Colors, Role, Weight, radius, space};
use crate::ui::primitives;

/// What the viewer chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionAnswer {
    /// Allow this one call.
    Once,
    /// Allow for the rest of the session.
    Session,
    /// Allow for this project from now on.
    Always,
    /// Refuse.
    Deny,
}

impl PermissionAnswer {
    /// The button label for this answer.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Once => "Allow once",
            Self::Session => "For this session",
            Self::Always => "Always for project",
            Self::Deny => "Deny",
        }
    }
}

/// A pending or settled permission request.
pub struct PermissionPrompt<'a> {
    title: &'a str,
    reason: &'a str,
    /// Who answered, if anybody has.
    answered_by: Option<&'a str>,
    answer: Option<PermissionAnswer>,
    /// Compact layout for phones: Allow and Deny only.
    compact: bool,
}

impl<'a> PermissionPrompt<'a> {
    /// A prompt asking for `title`, explained by `reason`.
    #[must_use]
    pub const fn new(title: &'a str, reason: &'a str) -> Self {
        Self {
            title,
            reason,
            answered_by: None,
            answer: None,
            compact: false,
        }
    }

    /// Records that somebody already answered.
    #[must_use]
    pub const fn answered(mut self, who: &'a str, answer: PermissionAnswer) -> Self {
        self.answered_by = Some(who);
        self.answer = Some(answer);
        self
    }

    /// Phone layout: Allow and Deny, with the rest behind "More options".
    #[must_use]
    pub const fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Paints the prompt and returns the answer the viewer picked, if any.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> Option<PermissionAnswer> {
        let mut picked = None;
        let scale = theme::type_scale(ui.ctx());
        primitives::accent_card(colors).show(ui, |ui| {
            ui.label(
                scale
                    .text(Weight::Bold, Role::Body)
                    .rich(self.title)
                    .color(colors.text),
            );
            ui.label(
                scale
                    .text(Weight::Medium, Role::Meta)
                    .rich(status_line(self.answered_by, self.answer))
                    .color(colors.accent_tint_text),
            );
            ui.add_space(space::P4);
            ui.label(RichText::new(self.reason).small().color(colors.text));
            ui.add_space(space::P8);

            if self.answer.is_some() {
                return;
            }

            let choices: &[PermissionAnswer] = if self.compact {
                &[PermissionAnswer::Once, PermissionAnswer::Deny]
            } else {
                &[
                    PermissionAnswer::Once,
                    PermissionAnswer::Session,
                    PermissionAnswer::Always,
                    PermissionAnswer::Deny,
                ]
            };
            ui.horizontal_wrapped(|ui| {
                for choice in choices {
                    let button = match choice {
                        PermissionAnswer::Once => egui::Button::new(
                            scale
                                .text(Weight::Bold, Role::Label)
                                .rich(choice.label())
                                .color(colors.accent_on),
                        )
                        .fill(colors.accent)
                        .stroke(Stroke::NONE),
                        PermissionAnswer::Deny => egui::Button::new(
                            RichText::new(choice.label())
                                .small()
                                .color(colors.danger_fg),
                        )
                        .fill(egui::Color32::TRANSPARENT)
                        .stroke(Stroke::new(1.0, colors.danger_border)),
                        _ => egui::Button::new(
                            RichText::new(choice.label()).small().color(colors.text),
                        )
                        .fill(colors.bg_raised)
                        .stroke(Stroke::new(1.0, colors.border_strong)),
                    };
                    if ui.add(button.corner_radius(radius::CONTROL)).clicked() {
                        picked = Some(*choice);
                    }
                }
            });
            if self.compact {
                ui.add_space(space::P4);
                ui.label(RichText::new("More options").small().color(colors.accent));
            }
        });
        picked
    }
}

/// The meta line under the prompt title.
#[must_use]
pub fn status_line(answered_by: Option<&str>, answer: Option<PermissionAnswer>) -> String {
    match (answered_by, answer) {
        (Some(who), Some(answer)) => format!("{} by {who}", answer.label()),
        (Some(who), None) => format!("answered by {who}"),
        (None, _) => "waiting · any editor can answer".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unanswered_prompt_says_who_may_answer() {
        assert_eq!(status_line(None, None), "waiting · any editor can answer");
    }

    #[test]
    fn an_answered_prompt_credits_the_first_answer() {
        assert_eq!(
            status_line(Some("Ana"), Some(PermissionAnswer::Session)),
            "For this session by Ana"
        );
    }
}
