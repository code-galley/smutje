// SPDX-License-Identifier: AGPL-3.0-or-later
//! The desktop status bar (`docs/ui-design.md` §3 and §9.1).
//!
//! An executor pill on the left, then facts about the session; facts about the
//! tooling on the right. The session and editor variants differ only in which
//! items they carry, so they share one component.

use egui::{Response, RichText, Ui};

use crate::theme::{Colors, space};
use crate::ui::primitives::{self, StatusTone};

/// One fact in the bar.
#[derive(Debug, Clone, Copy)]
pub struct StatusItem<'a> {
    /// What it says. It must read on its own: the tone only colours it.
    pub text: &'a str,
    /// Colours the text; `None` leaves it muted.
    pub tone: Option<StatusTone>,
}

impl<'a> StatusItem<'a> {
    /// A plain muted fact.
    #[must_use]
    pub const fn new(text: &'a str) -> Self {
        Self { text, tone: None }
    }

    /// A fact worth colouring, e.g. "jj synced" in the success colour.
    #[must_use]
    pub const fn toned(text: &'a str, tone: StatusTone) -> Self {
        Self {
            text,
            tone: Some(tone),
        }
    }

    fn color(self, colors: &Colors) -> egui::Color32 {
        self.tone
            .map_or(colors.text_muted, |tone| tone.color(colors))
    }
}

/// The status bar.
pub struct StatusBar<'a> {
    executor: Option<(StatusTone, &'a str)>,
    left: &'a [StatusItem<'a>],
    right: &'a [StatusItem<'a>],
}

impl<'a> StatusBar<'a> {
    /// A bar with `left` facts after the executor pill and `right` facts
    /// pushed to the far end.
    #[must_use]
    pub const fn new(left: &'a [StatusItem<'a>], right: &'a [StatusItem<'a>]) -> Self {
        Self {
            executor: None,
            left,
            right,
        }
    }

    /// The executor pill, which opens the switcher when clicked.
    #[must_use]
    pub const fn executor(mut self, tone: StatusTone, label: &'a str) -> Self {
        self.executor = Some((tone, label));
        self
    }

    /// Paints the bar; the response is the executor pill's, when there is one.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> Option<Response> {
        let mut pill = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::P16;
            if let Some((tone, label)) = self.executor {
                pill = Some(
                    primitives::pill(ui, tone, label, colors)
                        .on_hover_text("Choose where this session runs"),
                );
            }
            for item in self.left {
                ui.label(RichText::new(item.text).small().color(item.color(colors)));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for item in self.right.iter().rev() {
                    ui.label(RichText::new(item.text).small().color(item.color(colors)));
                }
            });
        });
        pill
    }
}

/// "3 connected", or nothing when the viewer is alone.
#[must_use]
pub fn connected_label(connected: usize) -> Option<String> {
    match connected {
        0 | 1 => None,
        count => Some(format!("{count} connected")),
    }
}

/// "build · anthropic/sonnet".
#[must_use]
pub fn agent_and_model(mode: &str, model: &str) -> String {
    format!("{mode} · {model}")
}

/// "12.4k tokens · $0.21 today".
#[must_use]
pub fn usage_label(tokens: &str, cost: &str) -> String {
    format!("{tokens} tokens · {cost} today")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn being_alone_shows_no_connected_count() {
        assert_eq!(connected_label(0), None);
        assert_eq!(connected_label(1), None);
        assert_eq!(connected_label(3).as_deref(), Some("3 connected"));
    }

    #[test]
    fn session_facts_read_as_one_line() {
        assert_eq!(
            agent_and_model("build", "anthropic/sonnet"),
            "build · anthropic/sonnet"
        );
        assert_eq!(usage_label("12.4k", "$0.21"), "12.4k tokens · $0.21 today");
    }

    #[test]
    fn an_untoned_item_stays_muted() {
        let colors = crate::theme::dark();
        assert_eq!(StatusItem::new("x").color(&colors), colors.text_muted);
        assert_eq!(
            StatusItem::toned("jj synced", StatusTone::Good).color(&colors),
            colors.success
        );
    }
}
