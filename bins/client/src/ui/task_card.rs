// SPDX-License-Identifier: AGPL-3.0-or-later
//! A subagent run, summarised (`docs/ui-design.md` §3).
//!
//! Subagents produce their own transcript; in the parent conversation only the
//! title, the agent that ran, and the summary belong.

use egui::{Color32, RichText, Ui};

use crate::theme::{self, Colors, Role, Weight, space};
use crate::ui::primitives;

/// The violet marker a task card draws.
///
/// D-13: the marker is `Syntax::keyword`, the same violet in both themes, not
/// a colour of its own. The palette is the single source.
#[must_use]
pub fn marker(colors: &Colors) -> Color32 {
    theme::syntax_for(colors).keyword
}

/// One subagent run.
#[derive(Debug, Clone)]
pub struct TaskCard<'a> {
    title: &'a str,
    agent: &'a str,
    tools: usize,
    summary: &'a str,
}

impl<'a> TaskCard<'a> {
    /// A card for a subagent run.
    #[must_use]
    pub const fn new(title: &'a str, agent: &'a str, tools: usize, summary: &'a str) -> Self {
        Self {
            title,
            agent,
            tools,
            summary,
        }
    }

    /// Paints the card.
    pub fn show(self, ui: &mut Ui, colors: &Colors) {
        let marker = marker(colors);
        let scale = theme::type_scale(ui.ctx());
        primitives::card(colors).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = space::XS;
                ui.label(RichText::new("◆").small().color(marker));
                ui.label(
                    scale
                        .text(Weight::Bold, Role::Meta)
                        .rich("Task")
                        .color(marker),
                );
                ui.label(RichText::new(self.title).small().color(colors.text));
            });
            ui.label(
                RichText::new(task_meta(self.agent, self.tools))
                    .small()
                    .color(colors.text_muted),
            );
            if !self.summary.is_empty() {
                ui.add_space(space::XS);
                ui.indent("task-summary", |ui| {
                    ui.label(RichText::new(self.summary).small().color(colors.text_muted));
                });
            }
        });
    }
}

/// The meta line under a subagent title.
#[must_use]
pub fn task_meta(agent: &str, tools: usize) -> String {
    let word = if tools == 1 { "tool" } else { "tools" };
    format!("subagent · {agent} · {tools} {word}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_names_the_agent_and_counts_tools() {
        assert_eq!(task_meta("general", 3), "subagent · general · 3 tools");
        assert_eq!(task_meta("review", 1), "subagent · review · 1 tool");
    }

    #[test]
    fn the_task_marker_is_the_keyword_violet() {
        for palette in [theme::dark(), theme::light()] {
            let drawn = marker(&palette);
            assert_eq!(drawn, theme::syntax_for(&palette).keyword);
            assert_ne!(
                drawn, palette.accent,
                "the marker must not silently be re-sourced from the UI accent"
            );
        }
    }
}
