// SPDX-License-Identifier: AGPL-3.0-or-later
//! The shared widget set from `docs/ui-design.md` §3.
//!
//! Every component here is a plain data struct plus a `show` method: it takes
//! what it draws and the active [`Colors`](crate::theme::Colors) and paints
//! into a [`Ui`](egui::Ui). None of them reach into application state, so the
//! same component serves the session view, the agent chat, the editor, and the
//! phone layouts, and the gallery can draw all of them from fixtures.
//!
//! Pure logic (label and colour selection, truncation, counting) lives in
//! `#[must_use]` helpers next to each component so it can be unit tested
//! without a render pass.
//!
//! Callers reach components through their module (`ui::tool_card::ToolCard`);
//! only [`Gallery`] is re-exported, because the shell opens it by name.

pub mod composer;
pub mod executor_option;
pub mod gallery;
pub mod jj_log_item;
pub mod message;
pub mod mode_toggle;
pub mod permission_prompt;
pub mod primitives;
pub mod progress_steps;
pub mod shell_block;
pub mod sidebar;
pub mod status_bar;
pub mod tabs;
pub mod task_card;
pub mod thinking_block;
pub mod todo_list;
pub mod tool_card;
pub mod tool_line;
pub mod top_bar;

pub use gallery::Gallery;
