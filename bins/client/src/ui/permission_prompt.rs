// SPDX-License-Identifier: AGPL-3.0-or-later
//! The inline permission request (`docs/ui-design.md` §3).
//!
//! The prompt appears in the chat on every controller at once, so it says who
//! may answer and, once answered, who did. The first answer wins; the card
//! then stops offering buttons rather than racing them.
//!
//! The component speaks the protocol's [`PermissionDecision`] rather than a
//! private enum, and takes its button set from the prompt the server sent. That
//! is what keeps "Always for project" off a card whose server never asked for
//! it, and makes "Deny this session" expressible.

use egui::{RichText, Stroke, Ui};
use smutje_protocol::PermissionDecision;

use crate::theme::{self, Colors, Role, Weight, radius, space};
use crate::ui::{primitives, text};

/// The choices a desktop prompt offers when the caller does not name any.
///
/// This is the set the session screen shipped before the component took the
/// server's list; it exists only so the gallery and a caller with no prompt in
/// hand still paint a complete card.
const DEFAULT_CHOICES: &[PermissionDecision] = &[
    PermissionDecision::AllowOnce,
    PermissionDecision::AllowSession,
    PermissionDecision::AllowAlways,
    PermissionDecision::DenyOnce,
];

/// A pending or settled permission request.
pub struct PermissionPrompt<'a> {
    title: &'a str,
    reason: &'a str,
    /// Who answered, if the event named anybody.
    answered_by: Option<&'a str>,
    answer: Option<PermissionDecision>,
    /// The button set the server asked for; `None` means [`DEFAULT_CHOICES`].
    choices: Option<&'a [PermissionDecision]>,
    /// The tool that asked, painted as a chip beside the title.
    tool: Option<&'a str>,
    /// Compact layout for phones: the first allow and the first deny only.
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
            choices: None,
            tool: None,
            compact: false,
        }
    }

    /// Records that somebody already answered.
    ///
    /// `who` is optional because the wire may carry an author with no
    /// `display_name` even when it carries an author. The decider is shown only
    /// when the event names one: this milestone cannot make the server record
    /// it (`bins/server/src/routes/permissions.rs` drops the `AuthContext`),
    /// so a fabricated "you" would attribute another editor's decision to this
    /// user.
    #[must_use]
    pub fn answered(mut self, who: Option<&'a str>, answer: PermissionDecision) -> Self {
        self.answered_by = who;
        self.answer = Some(answer);
        self
    }

    /// Offers exactly the choices the server asked for.
    #[must_use]
    pub const fn choices(mut self, choices: &'a [PermissionDecision]) -> Self {
        self.choices = Some(choices);
        self
    }

    /// Paints the tool that asked as a chip beside the title.
    #[must_use]
    pub const fn tool(mut self, tool: &'a str) -> Self {
        self.tool = Some(tool);
        self
    }

    /// Phone layout: one allow and one deny from the offered set.
    #[must_use]
    pub const fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// The buttons this card offers, in the caller's order.
    ///
    /// The full set when not compact. Compact keeps the **first** allow and the
    /// **first** deny *from the provided list* — so the phone variant is honest:
    /// "Deny this session" becomes expressible, and an allow the server never
    /// offered is not invented.
    #[must_use]
    fn offered_choices(&self) -> Vec<PermissionDecision> {
        let all = self.choices.unwrap_or(DEFAULT_CHOICES);
        if !self.compact {
            return all.to_vec();
        }
        let first_allow = all.iter().copied().find(|decision| decision.is_allow());
        let first_deny = all.iter().copied().find(|decision| !decision.is_allow());
        first_allow.into_iter().chain(first_deny).collect()
    }

    /// Paints the prompt and returns the answer the viewer picked, if any.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> Option<PermissionDecision> {
        let mut picked = None;
        let scale = theme::type_scale(ui.ctx());
        primitives::accent_card(colors).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    scale
                        .text(Weight::Bold, Role::Body)
                        .rich(self.title)
                        .color(colors.text),
                );
                if let Some(tool) = self.tool {
                    primitives::chip(ui, tool, colors.text, colors.bg_panel);
                }
            });
            ui.label(
                scale
                    .text(Weight::Medium, Role::Meta)
                    .rich(status_line(self.answered_by, self.answer))
                    .color(colors.accent_tint_text),
            );
            if !self.reason.is_empty() {
                ui.add_space(space::P4);
                ui.label(RichText::new(self.reason).small().color(colors.text));
            }
            ui.add_space(space::P8);

            if self.answer.is_some() {
                return;
            }

            let choices = self.offered_choices();
            let first_allow = choices.iter().copied().find(|decision| decision.is_allow());
            ui.horizontal_wrapped(|ui| {
                for choice in choices {
                    let label = text::permission_decision_label(choice);
                    let button = if Some(choice) == first_allow {
                        egui::Button::new(
                            scale
                                .text(Weight::Bold, Role::Label)
                                .rich(label)
                                .color(colors.accent_on),
                        )
                        .fill(colors.accent)
                        .stroke(Stroke::NONE)
                    } else if choice.is_allow() {
                        egui::Button::new(RichText::new(label).small().color(colors.text))
                            .fill(colors.bg_raised)
                            .stroke(Stroke::new(1.0, colors.border_strong))
                    } else {
                        egui::Button::new(RichText::new(label).small().color(colors.danger_fg))
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0, colors.danger_border))
                    };
                    if ui.add(button.corner_radius(radius::CONTROL)).clicked() {
                        picked = Some(choice);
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
///
/// The decider is printed only when the event carries one. Today's server
/// always sends `decided_by: None`, so `(None, Some(decision))` is the exact
/// state a real answered prompt produces — and it must read as answered, not as
/// still waiting.
#[must_use]
pub fn status_line(answered_by: Option<&str>, answer: Option<PermissionDecision>) -> String {
    match (answered_by, answer) {
        (Some(who), Some(decision)) => {
            format!("{} by {who}", text::permission_decision_label(decision))
        }
        (Some(who), None) => format!("answered by {who}"),
        (None, Some(decision)) => {
            format!(
                "{} · who is not reported",
                text::permission_decision_label(decision)
            )
        }
        (None, None) => "waiting · any editor can answer".to_owned(),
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
            status_line(Some("Ana"), Some(PermissionDecision::AllowSession)),
            "For this session by Ana"
        );
    }

    /// The arm that was missing: a known decision and an unknown decider is the
    /// exact state today's server produces, and it must not say "waiting".
    #[test]
    fn a_settled_prompt_with_no_named_decider_does_not_say_waiting() {
        let line = status_line(None, Some(PermissionDecision::AllowOnce));
        assert!(
            line.contains("Allow once"),
            "the settled line must name the decision: {line:?}"
        );
        assert!(
            !line.contains("waiting"),
            "an answered prompt is not waiting: {line:?}"
        );
        assert!(
            !line.contains("any editor"),
            "an answered prompt is not still up for grabs: {line:?}"
        );
    }

    /// The button set is the server's, not a hardcoded four: a two-choice prompt
    /// offers exactly two controls.
    #[test]
    fn a_prompt_offers_exactly_the_choices_it_is_given() {
        let offered = [
            PermissionDecision::AllowOnce,
            PermissionDecision::DenySession,
        ];
        let prompt = PermissionPrompt::new("Run the tests?", "").choices(&offered);
        assert_eq!(prompt.offered_choices(), offered.to_vec());
    }

    /// Compact keeps one allow and one deny, both from the provided list, so a
    /// phone prompt cannot offer a grant the server never asked for.
    #[test]
    fn a_compact_prompt_keeps_one_allow_and_one_deny_from_the_list() {
        let offered = [
            PermissionDecision::AllowSession,
            PermissionDecision::DenySession,
            PermissionDecision::DenyAlways,
        ];
        let prompt = PermissionPrompt::new("Run the tests?", "")
            .choices(&offered)
            .compact(true);
        assert_eq!(
            prompt.offered_choices(),
            vec![
                PermissionDecision::AllowSession,
                PermissionDecision::DenySession
            ]
        );
    }
}
