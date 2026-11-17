// SPDX-License-Identifier: AGPL-3.0-or-later
//! The desktop top bar (`docs/ui-design.md` §3 and §9.1).
//!
//! Wordmark, breadcrumb, then everything else pushed right: the command
//! palette button, the presence stack, view controls, and Share. The bar never
//! reads application state — the shell passes the crumbs, the participants,
//! and whatever buttons the current view needs.

use egui::{Response, RichText, Stroke, Ui, vec2};

use crate::theme::{self, Colors, Role, Weight, radius, space};
use crate::ui::primitives::{self, Avatar};

/// Someone in this session.
#[derive(Debug, Clone)]
pub struct Participant<'a> {
    /// One or two letters for the badge.
    pub initials: &'a str,
    /// Hover text, e.g. the person's name.
    pub label: &'a str,
    /// Slot in the presence palette; ignored for the agent.
    pub slot: usize,
    /// The agent wears the accent instead of a presence colour.
    pub is_agent: bool,
}

/// A small labelled button in the bar's right-hand group.
#[derive(Debug, Clone, Copy)]
pub struct TopBarButton<'a> {
    /// Button text.
    pub label: &'a str,
    /// Hover text explaining what it does.
    pub hint: &'a str,
    /// Drawn as pressed, for toggles that are currently on.
    pub active: bool,
}

/// What the viewer did in the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopBarAction {
    /// The command palette button, or its keyboard shortcut.
    OpenPalette,
    /// A crumb before the last one.
    Crumb(usize),
    /// One of the view buttons, by index.
    Button(usize),
    /// Share.
    Share,
}

/// The top bar.
pub struct TopBar<'a> {
    crumbs: &'a [&'a str],
    participants: &'a [Participant<'a>],
    buttons: &'a [TopBarButton<'a>],
    share: bool,
    compact: bool,
}

impl<'a> TopBar<'a> {
    /// A bar whose breadcrumb is `crumbs`; the last crumb is the current page.
    #[must_use]
    pub const fn new(crumbs: &'a [&'a str]) -> Self {
        Self {
            crumbs,
            participants: &[],
            buttons: &[],
            share: false,
            compact: false,
        }
    }

    /// People and the agent in this session, in join order.
    #[must_use]
    pub const fn participants(mut self, participants: &'a [Participant<'a>]) -> Self {
        self.participants = participants;
        self
    }

    /// View controls for the current screen.
    #[must_use]
    pub const fn buttons(mut self, buttons: &'a [TopBarButton<'a>]) -> Self {
        self.buttons = buttons;
        self
    }

    /// Offer the Share button.
    #[must_use]
    pub const fn share(mut self, share: bool) -> Self {
        self.share = share;
        self
    }

    /// Narrow layout: wordmark shrinks to the cursor block, the breadcrumb
    /// keeps only its last crumb, and the palette button loses its label.
    #[must_use]
    pub const fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Paints the bar and reports what the viewer did.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> Option<TopBarAction> {
        let mut action = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::P12;
            wordmark(ui, self.compact, colors);

            if let Some(clicked) = breadcrumb(ui, self.crumbs, self.compact, colors) {
                action = Some(TopBarAction::Crumb(clicked));
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.share && ui.add(outline_button("Share", colors)).clicked() {
                    action = Some(TopBarAction::Share);
                }
                for (index, button) in self.buttons.iter().enumerate() {
                    let response = ui
                        .add(view_button(button, colors))
                        .on_hover_text(button.hint);
                    if response.clicked() {
                        action = Some(TopBarAction::Button(index));
                    }
                }
                presence_stack(ui, self.participants, colors);
                if palette_button(ui, self.compact, colors).clicked() {
                    action = Some(TopBarAction::OpenPalette);
                }
            });
        });
        action
    }
}

/// The wordmark: lowercase `smutje` followed by a solid accent block cursor.
fn wordmark(ui: &mut Ui, compact: bool, colors: &Colors) {
    let scale = theme::type_scale(ui.ctx());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::P4;
        if !compact {
            ui.label(
                scale
                    .text(Weight::Bold, Role::Wordmark)
                    .rich("smutje")
                    .color(colors.text),
            );
        }
        let (rect, _) = ui.allocate_exact_size(vec2(8.0, 16.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 0.0, colors.accent);
    });
}

/// `org / project / page`, with every crumb but the last one clickable.
fn breadcrumb(ui: &mut Ui, crumbs: &[&str], compact: bool, colors: &Colors) -> Option<usize> {
    let mut clicked = None;
    let last = crumbs.len().saturating_sub(1);
    let start = if compact { last } else { 0 };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::P8;
        for (index, crumb) in crumbs.iter().enumerate().skip(start) {
            if index > start {
                ui.label(RichText::new("/").small().color(colors.text_faint));
            }
            if index == last {
                ui.label(RichText::new(*crumb).color(colors.text));
            } else {
                let link = ui.add(
                    egui::Button::new(RichText::new(*crumb).color(colors.text_muted))
                        .fill(egui::Color32::TRANSPARENT)
                        .stroke(Stroke::NONE),
                );
                if link.clicked() {
                    clicked = Some(index);
                }
            }
        }
    });
    clicked
}

/// Overlapping participant badges, the agent last.
fn presence_stack(ui: &mut Ui, participants: &[Participant<'_>], colors: &Colors) {
    if participants.is_empty() {
        return;
    }
    // Right-to-left layout, so walk the list backwards to keep join order.
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (index, participant) in participants.iter().enumerate().rev() {
            let avatar = if participant.is_agent {
                Avatar::agent(colors)
            } else {
                let (chip, _) = theme::presence(participant.slot);
                Avatar::new(participant.initials, chip)
            };
            avatar.show(ui, colors).on_hover_text(participant.label);
            if index > 0 {
                // The badges overlap by 6 px (§3).
                ui.add_space(-6.0);
            }
        }
    });
}

/// "Search or run a command" with its `Ctrl K` hint.
fn palette_button(ui: &mut Ui, compact: bool, colors: &Colors) -> Response {
    egui::Frame::new()
        .fill(colors.bg_raised)
        .stroke(Stroke::new(1.0, colors.border))
        .corner_radius(radius::CONTROL)
        .inner_margin(theme::margin_xy(space::P12, space::P4))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = space::P24;
                if !compact {
                    ui.label(RichText::new("Search or run a command").color(colors.text_muted));
                }
                primitives::keycap(ui, "Ctrl K", colors);
            });
        })
        .response
        .interact(egui::Sense::click())
        .on_hover_text("Command palette")
}

fn outline_button(label: &str, colors: &Colors) -> egui::Button<'static> {
    egui::Button::new(RichText::new(label.to_owned()).color(colors.text))
        .fill(egui::Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0, colors.border_strong))
        .corner_radius(radius::CONTROL)
}

fn view_button(button: &TopBarButton<'_>, colors: &Colors) -> egui::Button<'static> {
    let (fill, ink) = if button.active {
        (colors.accent_tint, colors.accent)
    } else {
        (egui::Color32::TRANSPARENT, colors.text_muted)
    };
    egui::Button::new(RichText::new(button.label.to_owned()).small().color(ink))
        .fill(fill)
        .stroke(Stroke::new(1.0, colors.border))
        .corner_radius(radius::CHIP)
}

/// Builds the breadcrumb for a session view.
///
/// Empty parts are dropped so the bar never shows `org / / page`.
#[must_use]
pub fn crumbs(parts: [Option<&str>; 3]) -> Vec<&str> {
    parts
        .into_iter()
        .flatten()
        .filter(|p| !p.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_crumbs_are_dropped() {
        assert_eq!(
            crumbs([Some("code-galley"), None, Some("Fix sync")]),
            vec!["code-galley", "Fix sync"]
        );
        assert_eq!(crumbs([Some("x"), Some(""), None]), vec!["x"]);
    }

    #[test]
    fn a_single_crumb_is_the_current_page() {
        assert_eq!(crumbs([None, None, Some("Smutje")]), vec!["Smutje"]);
    }
}
