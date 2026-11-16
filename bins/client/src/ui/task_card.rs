// SPDX-License-Identifier: AGPL-3.0-or-later
//! A subagent run, summarised (`docs/ui-design.md` §3).
//!
//! Subagents produce their own transcript; in the parent conversation only the
//! title, the agent that ran, and the summary belong.

use egui::{RichText, Ui};

use crate::theme::{self, Colors, Role, Weight, space};
use crate::ui::primitives;

/// Marker colour for subagent cards, matching the design's keyword violet.
const TASK_MARKER: egui::Color32 = egui::Color32::from_rgb(0xc7, 0x92, 0xea);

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
        let scale = theme::type_scale(ui.ctx());
        primitives::card(colors).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = space::XS;
                ui.label(RichText::new("◆").small().color(TASK_MARKER));
                ui.label(
                    scale
                        .text(Weight::Bold, Role::Meta)
                        .rich("Task")
                        .color(TASK_MARKER),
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
}
