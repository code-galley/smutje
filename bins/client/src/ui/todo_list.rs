// SPDX-License-Identifier: AGPL-3.0-or-later
//! The agent's checklist (`docs/ui-design.md` §3).
//!
//! Done items are struck through and faint; the one item in progress is the
//! only thing in the list wearing the accent.

use egui::{RichText, Ui};

use crate::theme::{Colors, space};

/// State of a single checklist entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodoState {
    /// Not started.
    Pending,
    /// Being worked on now.
    InProgress,
    /// Finished.
    Done,
}

/// One checklist entry.
#[derive(Debug, Clone)]
pub struct TodoItem {
    /// What the entry says.
    pub text: String,
    /// Where it stands.
    pub state: TodoState,
}

impl TodoItem {
    /// A checklist entry.
    #[must_use]
    pub fn new(text: impl Into<String>, state: TodoState) -> Self {
        Self {
            text: text.into(),
            state,
        }
    }

    /// A checklist entry from a reducer status string.
    ///
    /// `reducer::TodoItem` carries four statuses (`pending`, `in_progress`,
    /// `completed`, `cancelled`) and this component has three states by
    /// design: a cancelled item is closed, and painting it as pending would
    /// ask the user to do work the agent abandoned. The distinction survives
    /// in the reducer for a later phase that wants a fourth state.
    ///
    /// An unrecognised status is [`TodoState::Pending`], never
    /// [`TodoState::Done`], so a typo in the reducer cannot silently mark
    /// work finished.
    #[must_use]
    pub fn from_status(text: impl Into<String>, status: &str) -> Self {
        let state = match status {
            "in_progress" => TodoState::InProgress,
            "completed" | "cancelled" => TodoState::Done,
            _ => TodoState::Pending,
        };
        Self::new(text, state)
    }
}

/// The agent's checklist.
#[derive(Debug, Clone)]
pub struct TodoList<'a> {
    items: &'a [TodoItem],
}

impl<'a> TodoList<'a> {
    /// A list over `items`.
    #[must_use]
    pub const fn new(items: &'a [TodoItem]) -> Self {
        Self { items }
    }

    /// Paints the list.
    pub fn show(self, ui: &mut Ui, colors: &Colors) {
        for item in self.items {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = space::P4;
                let (marker, color) = match item.state {
                    TodoState::Done => ("[x]", colors.text_faint),
                    TodoState::InProgress => ("[~]", colors.accent),
                    TodoState::Pending => ("[ ]", colors.text_muted),
                };
                ui.label(RichText::new(marker).monospace().small().color(color));
                let mut text = RichText::new(&item.text).small().color(color);
                if item.state == TodoState::Done {
                    text = text.strikethrough();
                }
                ui.label(text);
            });
        }
    }
}

/// Progress summary, e.g. "2 of 5 done".
#[must_use]
pub fn todo_progress(items: &[TodoItem]) -> String {
    let done = items
        .iter()
        .filter(|item| item.state == TodoState::Done)
        .count();
    format!("{done} of {} done", items.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_counts_only_finished_items() {
        let items = vec![
            TodoItem::new("a", TodoState::Done),
            TodoItem::new("b", TodoState::InProgress),
            TodoItem::new("c", TodoState::Pending),
        ];
        assert_eq!(todo_progress(&items), "1 of 3 done");
    }

    #[test]
    fn an_empty_list_reports_nothing_done() {
        assert_eq!(todo_progress(&[]), "0 of 0 done");
    }

    /// Every status string the reducer can produce lands on exactly one
    /// component state, and an unknown one degrades to `Pending` — never to
    /// `Done`, so a typo cannot silently mark work finished (T-03-19).
    #[test]
    fn every_reducer_status_maps_to_one_state() {
        for (status, expected) in [
            ("pending", TodoState::Pending),
            ("in_progress", TodoState::InProgress),
            ("completed", TodoState::Done),
            ("cancelled", TodoState::Done),
            ("", TodoState::Pending),
            ("bogus", TodoState::Pending),
        ] {
            let item = TodoItem::from_status("add a retry", status);
            assert_eq!(item.state, expected, "status {status:?} mapped wrong");
            assert_eq!(item.text, "add a retry", "the text must survive verbatim");
        }
    }

    /// The one deliberate collapse: a cancelled item is closed, so the header
    /// counts it as done and cannot say "1 of 3" over two struck-through rows.
    #[test]
    fn a_cancelled_item_counts_as_done() {
        let items = vec![
            TodoItem::from_status("done already", "completed"),
            TodoItem::from_status("abandoned", "cancelled"),
            TodoItem::from_status("still to do", "pending"),
        ];
        assert_eq!(todo_progress(&items), "2 of 3 done");
    }
}
