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

/// Source-scan tests that keep the widget set on the design's tokens.
///
/// Plans 01-05 and 01-06 add their own scans to this module and share
/// [`rs_files_under`], so the walk is written once rather than per scan.
#[cfg(test)]
mod discipline {
    use std::path::{Path, PathBuf};

    /// Every `.rs` file under `dir`, sorted so a failure names files in a
    /// stable order.
    pub(crate) fn rs_files_under(dir: &Path) -> Vec<PathBuf> {
        let mut files = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return files;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                files.extend(rs_files_under(&path));
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
        files.sort();
        files
    }

    /// The colour-only weight token, written in fragments.
    ///
    /// This module lives inside the directory it walks, so a whole literal
    /// would count itself and the test could never pass on a compliant tree.
    fn strong_needle() -> String {
        concat!(".str", "ong()").to_owned()
    }

    /// FOUND-03: no `RichText` weight shortcut remains anywhere under `ui/`.
    #[test]
    fn no_strong_in_ui() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("ui");
        let needle = strong_needle();

        let scan_source = std::fs::read_to_string(dir.join("mod.rs")).expect("read ui/mod.rs");
        assert_eq!(
            scan_source.matches(&needle).count(),
            0,
            "the scan's own source must not contain the needle it searches for"
        );

        let mut offenders = Vec::new();
        for file in rs_files_under(&dir) {
            let source = std::fs::read_to_string(&file).expect("read ui source");
            for (index, line) in source.lines().enumerate() {
                if line.contains(&needle) {
                    offenders.push(format!("{}:{}: {}", file.display(), index + 1, line.trim()));
                }
            }
        }
        assert!(
            offenders.is_empty(),
            "the ui/ widget set must express emphasis as a weight, not a colour:\n{}",
            offenders.join("\n")
        );
    }
}
