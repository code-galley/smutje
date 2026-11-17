// SPDX-License-Identifier: AGPL-3.0-or-later
//! UI-agnostic editor core: rope buffer, selections, diff hunks, syntax
//! highlighting, fuzzy matching, keymaps, Vim mode, and open documents.
//!
//! The crate deliberately has no UI, no async runtime, and no filesystem
//! access. The client drives it from its own event loop, loads and saves files
//! itself, and forwards the resulting [`TextChange`]s to the sync layer.
//!
//! `smutje-editor` compiles for `wasm32-unknown-unknown` with its default
//! feature set. Tree-sitter highlighting is a native-only optional feature
//! (`tree-sitter`) because the grammars are C code.

#![forbid(unsafe_code)]

mod buffer;
mod cursor;
mod diff;
mod fuzzy;
mod keymap;
mod language;
mod store;
mod vim;

pub use buffer::{Buffer, EditResult, TextChange};
pub use cursor::{CursorSet, Selection};
pub use diff::{Hunk, apply_hunk, diff_hunks, unified_patch};
pub use fuzzy::{FuzzyMatch, fuzzy_match};
pub use keymap::{EditorCommand, Key, Keymap, VimMode};
pub use language::{HighlightKind, HighlightSpan, Language, LineHighlights, highlight_line};
pub use store::{EditorStore, OpenDocument};
pub use vim::{VimEditor, VimOutcome};

#[cfg(feature = "tree-sitter")]
pub use language::TreeSitterHighlighter;

/// Errors produced by the editor core.
#[derive(Debug, thiserror::Error)]
pub enum EditorError {
    /// The requested language has no tree-sitter grammar in this build.
    #[error("tree-sitter highlighting is not available for {0}")]
    UnsupportedLanguage(&'static str),
    /// A tree-sitter grammar could not be loaded.
    #[error("failed to load a tree-sitter grammar")]
    Grammar,
}
