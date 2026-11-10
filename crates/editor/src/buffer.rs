// SPDX-License-Identifier: AGPL-3.0-or-later
//! Rope-backed text buffer with undo/redo and change reporting.
//!
//! All offsets in this module are **character** offsets, not bytes, because the
//! editor renders and navigates by character and `ropey` exposes the same
//! units. `ropey` line indices are zero-based and count lines the way an editor
//! shows them: every line break ends a line.

use std::ops::Range;
use std::path::{Path, PathBuf};

use ropey::Rope;
use smutje_protocol::TextEdit;

/// A single textual change in character offsets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextChange {
    /// Character offset where the change starts.
    pub start: usize,
    /// Text that was removed at `start`.
    pub removed: String,
    /// Text that was inserted at `start`.
    pub inserted: String,
}

impl TextChange {
    /// Number of characters that `inserted` occupies.
    fn inserted_chars(&self) -> usize {
        self.inserted.chars().count()
    }

    /// Number of characters that `removed` occupied.
    fn removed_chars(&self) -> usize {
        self.removed.chars().count()
    }
}

/// Outcome of an edit, in character offsets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditResult {
    /// First affected character.
    pub start: usize,
    /// Number of characters removed.
    pub removed: usize,
    /// Number of characters inserted.
    pub inserted: usize,
    /// The change itself, suitable for sending to the sync layer.
    pub change: TextChange,
}

impl EditResult {
    fn empty(start: usize) -> Self {
        Self {
            start,
            removed: 0,
            inserted: 0,
            change: TextChange {
                start,
                removed: String::new(),
                inserted: String::new(),
            },
        }
    }

    fn from_change(change: TextChange) -> Self {
        Self {
            start: change.start,
            removed: change.removed_chars(),
            inserted: change.inserted_chars(),
            change,
        }
    }
}

/// One undo step. Typing runs coalesce into a single group.
#[derive(Debug, Clone)]
struct EditGroup {
    /// Changes in the order they were applied.
    changes: Vec<TextChange>,
    /// Whether a following single-character insert may join this group.
    coalescable: bool,
}

/// A text buffer backed by a `ropey` rope.
#[derive(Debug)]
pub struct Buffer {
    rope: Rope,
    path: Option<PathBuf>,
    version: u64,
    undo_stack: Vec<EditGroup>,
    redo_stack: Vec<EditGroup>,
    saved_undo_len: usize,
    dirty: bool,
    last_edit: Vec<TextChange>,
}

impl Default for Buffer {
    fn default() -> Self {
        Self::new()
    }
}

impl Buffer {
    /// Creates an empty buffer.
    pub fn new() -> Self {
        Self {
            rope: Rope::new(),
            path: None,
            version: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            saved_undo_len: 0,
            dirty: false,
            last_edit: Vec::new(),
        }
    }

    /// Creates an unnamed buffer from `text`.
    #[allow(clippy::should_implement_trait)]
    // The name is part of the crate's public API; `FromStr` cannot report
    // fallible input and an editor buffer never fails to load a `&str`.
    pub fn from_str(text: &str) -> Self {
        Self {
            rope: Rope::from_str(text),
            ..Self::new()
        }
    }

    /// Creates a buffer for `path` loaded from `text`.
    ///
    /// The crate never touches the filesystem: the caller reads the file.
    pub fn open(path: impl Into<PathBuf>, text: &str) -> Self {
        Self {
            path: Some(path.into()),
            ..Self::from_str(text)
        }
    }

    /// Returns the full text.
    pub fn text(&self) -> String {
        self.rope.to_string()
    }

    /// Returns the path this buffer was opened from, if any.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Returns the monotonically increasing document version.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Returns whether the buffer has unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Marks the current content as saved.
    pub fn mark_saved(&mut self) {
        self.saved_undo_len = self.undo_stack.len();
        self.dirty = false;
    }

    /// Number of characters in the buffer.
    pub fn len_chars(&self) -> usize {
        self.rope.len_chars()
    }

    /// Number of lines in the buffer (always at least one).
    pub fn line_count(&self) -> usize {
        self.rope.len_lines()
    }

    /// Returns the text of `line` (zero-based) without its line break.
    pub fn line(&self, line: usize) -> Option<String> {
        if line >= self.line_count() {
            return None;
        }
        let text: String = self.rope.line(line).into();
        Some(text.trim_end_matches(['\n', '\r']).to_string())
    }

    /// Returns the character range covered by `line`, including its line break.
    ///
    /// This is the range an editor removes when deleting a whole line; use
    /// [`Buffer::line`] for the display text without the break.
    pub fn line_range(&self, line: usize) -> Option<Range<usize>> {
        if line >= self.line_count() {
            return None;
        }
        let start = self.rope.line_to_char(line);
        let end = if line + 1 < self.line_count() {
            self.rope.line_to_char(line + 1)
        } else {
            self.len_chars()
        };
        Some(start..end)
    }

    /// Converts a byte offset to a character offset, clamping to the text end.
    pub fn byte_to_char(&self, byte: usize) -> usize {
        let byte = byte.min(self.rope.len_bytes());
        self.rope.byte_to_char(byte)
    }

    /// Converts a character offset to a zero-based `(line, column)` pair.
    pub fn char_to_line_col(&self, char: usize) -> (usize, usize) {
        let char = char.min(self.len_chars());
        let line = self.rope.char_to_line(char);
        let line_start = self.rope.line_to_char(line);
        (line, char - line_start)
    }

    /// Converts a zero-based `(line, column)` pair to a character offset.
    ///
    /// Out-of-range values are clamped: the column never points past the end of
    /// the line's text (excluding the line break).
    pub fn line_col_to_char(&self, line: usize, col: usize) -> usize {
        let line = line.min(self.line_count().saturating_sub(1));
        let start = self.rope.line_to_char(line);
        start + col.min(self.line_content_chars(line))
    }

    /// Returns the character at `char`, if in range.
    pub fn char_at(&self, char: usize) -> Option<char> {
        self.rope.get_char(char)
    }

    /// Inserts `text` at `char_idx`, clamping the offset to the text end.
    pub fn insert(&mut self, char_idx: usize, text: &str) -> EditResult {
        self.apply_splice(char_idx..char_idx, text)
    }

    /// Deletes the characters in `range`.
    pub fn delete(&mut self, range: Range<usize>) -> EditResult {
        self.apply_splice(range, "")
    }

    /// Replaces the characters in `range` with `text`.
    pub fn replace(&mut self, range: Range<usize>, text: &str) -> EditResult {
        self.apply_splice(range, text)
    }

    /// Applies LSP-style edits (0-based line/character positions).
    ///
    /// All ranges are interpreted against the document as it is *before* the
    /// call, matching the language-server contract. Edits are applied from the
    /// end of the document backwards so earlier offsets stay valid. Overlapping
    /// edits are applied as given; callers are expected to send disjoint edits.
    ///
    /// The returned [`EditResult`] is one aggregate change spanning the whole
    /// touched region, which is what the sync layer needs to replay the edit.
    pub fn apply_edits(&mut self, edits: &[TextEdit]) -> EditResult {
        if edits.is_empty() {
            self.last_edit.clear();
            return EditResult::empty(0);
        }

        let mut ranges: Vec<(Range<usize>, String)> = edits
            .iter()
            .map(|edit| {
                let start = self.line_col_to_char(
                    usize::try_from(edit.range.start.line).unwrap_or(usize::MAX),
                    usize::try_from(edit.range.start.character).unwrap_or(usize::MAX),
                );
                let end = self.line_col_to_char(
                    usize::try_from(edit.range.end.line).unwrap_or(usize::MAX),
                    usize::try_from(edit.range.end.character).unwrap_or(usize::MAX),
                );
                (start.min(end)..start.max(end), edit.new_text.clone())
            })
            .collect();
        ranges.sort_by_key(|(range, _)| range.start);

        let min_start = ranges.first().map_or(0, |(range, _)| range.start);
        let max_end = ranges
            .iter()
            .map(|(range, _)| range.end)
            .max()
            .unwrap_or(min_start);
        let max_end = max_end.min(self.len_chars());
        let original_span: String = self.rope.slice(min_start..max_end).into();

        let total_delta: isize = ranges
            .iter()
            .map(|(range, text)| text.chars().count() as isize - range.len() as isize)
            .sum();
        let result_len = (max_end as isize - min_start as isize + total_delta).max(0) as usize;

        for (range, text) in ranges.iter().rev() {
            if !range.is_empty() {
                self.rope.remove(range.clone());
            }
            if !text.is_empty() {
                self.rope.insert(range.start, text);
            }
        }

        let inserted_span: String = self
            .rope
            .slice(min_start..(min_start + result_len).min(self.len_chars()))
            .into();
        let change = TextChange {
            start: min_start,
            removed: original_span,
            inserted: inserted_span,
        };
        self.version += 1;
        self.record(change.clone());
        EditResult::from_change(change)
    }

    /// Undoes the last edit group. Returns `false` if there is nothing to undo.
    pub fn undo(&mut self) -> bool {
        let Some(group) = self.undo_stack.pop() else {
            return false;
        };
        let mut applied = Vec::with_capacity(group.changes.len());
        for change in group.changes.iter().rev() {
            let range = change.start..change.start + change.inserted_chars();
            if let Some(inverse) = self.splice(range, &change.removed) {
                applied.push(inverse);
            }
        }
        applied.reverse();
        self.version += 1;
        self.last_edit = applied;
        self.redo_stack.push(group);
        self.dirty = self.undo_stack.len() != self.saved_undo_len;
        true
    }

    /// Redoes the last undone edit group. Returns `false` if there is none.
    pub fn redo(&mut self) -> bool {
        let Some(group) = self.redo_stack.pop() else {
            return false;
        };
        let mut applied = Vec::with_capacity(group.changes.len());
        for change in &group.changes {
            let range = change.start..change.start + change.removed_chars();
            if let Some(redo) = self.splice(range, &change.inserted) {
                applied.push(redo);
            }
        }
        self.version += 1;
        self.last_edit = applied;
        self.undo_stack.push(group);
        self.dirty = self.undo_stack.len() != self.saved_undo_len;
        true
    }

    /// Replaces the whole content from an external source (reload).
    ///
    /// Clears the undo/redo history and resets the dirty flag: the new text is
    /// assumed to be the saved state.
    pub fn set_text(&mut self, text: &str) {
        self.rope = Rope::from_str(text);
        self.version += 1;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.saved_undo_len = 0;
        self.last_edit.clear();
        self.dirty = false;
    }

    /// Returns the changes of the most recent operation, for the sync layer.
    pub fn edit(&self) -> &[TextChange] {
        &self.last_edit
    }

    /// Number of characters in the display text of `line`, excluding `\r\n`.
    fn line_content_chars(&self, line: usize) -> usize {
        if line >= self.line_count() {
            return 0;
        }
        let text: String = self.rope.line(line).into();
        text.trim_end_matches(['\n', '\r']).chars().count()
    }

    /// Mutates the rope without touching the undo stacks. Returns the actual
    /// change, or `None` for a no-op.
    fn splice(&mut self, range: Range<usize>, text: &str) -> Option<TextChange> {
        let start = range.start.min(self.len_chars());
        let end = range.end.max(range.start).min(self.len_chars());
        let removed: String = self.rope.slice(start..end).into();
        if removed.is_empty() && text.is_empty() {
            return None;
        }
        if end > start {
            self.rope.remove(start..end);
        }
        if !text.is_empty() {
            self.rope.insert(start, text);
        }
        Some(TextChange {
            start,
            removed,
            inserted: text.to_string(),
        })
    }

    /// Applies one replace operation and records it for undo.
    fn apply_splice(&mut self, range: Range<usize>, text: &str) -> EditResult {
        let start = range.start.min(self.len_chars());
        match self.splice(range, text) {
            Some(change) => {
                self.version += 1;
                self.record(change.clone());
                EditResult::from_change(change)
            }
            None => {
                self.last_edit.clear();
                EditResult::empty(start)
            }
        }
    }

    /// Records a change for undo and clears the redo stack.
    ///
    /// Consecutive single-character inserts without a newline coalesce into one
    /// undo group, which makes undo behave like a word processor rather than
    /// undoing keystroke by keystroke.
    fn record(&mut self, change: TextChange) {
        self.last_edit = vec![change.clone()];
        self.redo_stack.clear();

        let single_char_insert = change.removed.is_empty()
            && change.inserted_chars() == 1
            && !change.inserted.contains('\n');

        if single_char_insert
            && let Some(group) = self.undo_stack.last_mut()
            && group.coalescable
            && let Some(last) = group.changes.last()
            && last.start + last.inserted_chars() == change.start
        {
            group.changes.push(change);
            self.dirty = true;
            return;
        }

        self.undo_stack.push(EditGroup {
            changes: vec![change],
            coalescable: single_char_insert,
        });
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smutje_protocol::{TextEdit, TextPosition, TextRange};

    fn edit(start: (u32, u32), end: (u32, u32), text: &str) -> TextEdit {
        TextEdit {
            path: String::new(),
            range: TextRange {
                start: TextPosition {
                    line: start.0,
                    character: start.1,
                },
                end: TextPosition {
                    line: end.0,
                    character: end.1,
                },
            },
            new_text: text.to_string(),
        }
    }

    #[test]
    fn insert_delete_replace() {
        let mut buffer = Buffer::from_str("hello world");

        let result = buffer.insert(5, ",");
        assert_eq!(buffer.text(), "hello, world");
        assert_eq!(result.start, 5);
        assert_eq!(result.removed, 0);
        assert_eq!(result.inserted, 1);
        assert_eq!(result.change.inserted, ",");

        let result = buffer.delete(0..5);
        assert_eq!(buffer.text(), ", world");
        assert_eq!(result.removed, 5);
        assert_eq!(result.inserted, 0);
        assert_eq!(result.change.removed, "hello");

        let result = buffer.replace(0..2, "hi");
        assert_eq!(buffer.text(), "hiworld");
        assert_eq!(result.removed, 2);
        assert_eq!(result.inserted, 2);
        assert_eq!(result.change.removed, ", ");
        assert_eq!(result.change.inserted, "hi");

        // Out-of-range offsets are clamped instead of panicking.
        let clamped = buffer.insert(usize::MAX, "!");
        assert_eq!(buffer.text(), "hiworld!");
        assert_eq!(clamped.start, "hiworld".chars().count());

        let noop = buffer.insert(0, "");
        assert_eq!(noop.inserted, 0);
        assert!(buffer.edit().is_empty());
    }

    #[test]
    fn multi_byte_offsets() {
        // "a" (1 byte), "é" (2 bytes), "😀" (4 bytes), "b" (1 byte).
        let mut buffer = Buffer::from_str("aé😀b");
        assert_eq!(buffer.len_chars(), 4);
        assert_eq!(buffer.byte_to_char(0), 0);
        assert_eq!(buffer.byte_to_char(1), 1);
        assert_eq!(buffer.byte_to_char(3), 2);
        assert_eq!(buffer.byte_to_char(7), 3);
        assert_eq!(buffer.byte_to_char(usize::MAX), 4);
        assert_eq!(buffer.char_to_line_col(2), (0, 2));
        assert_eq!(buffer.line_col_to_char(0, 2), 2);
        assert_eq!(buffer.line_col_to_char(0, usize::MAX), 4);

        buffer.insert(2, "X");
        assert_eq!(buffer.text(), "aéX😀b");
        assert_eq!(buffer.len_chars(), 5);

        let removed = buffer.delete(1..3);
        assert_eq!(buffer.text(), "a😀b");
        assert_eq!(removed.change.removed, "éX");
    }

    #[test]
    fn line_conversions() {
        let buffer = Buffer::from_str("ab\ncd\nef");
        assert_eq!(buffer.line_count(), 3);
        assert_eq!(buffer.line(0).as_deref(), Some("ab"));
        assert_eq!(buffer.line(1).as_deref(), Some("cd"));
        assert_eq!(buffer.line(3), None);
        assert_eq!(buffer.line_range(0), Some(0..3));
        assert_eq!(buffer.line_range(1), Some(3..6));
        assert_eq!(buffer.line_range(2), Some(6..8));
        assert_eq!(buffer.line_range(3), None);

        assert_eq!(buffer.char_to_line_col(4), (1, 1));
        assert_eq!(buffer.line_col_to_char(1, 1), 4);
        assert_eq!(buffer.line_col_to_char(1, 99), 5);
        assert_eq!(buffer.line_col_to_char(99, 99), 8);

        // A trailing line break creates a final empty line.
        let trailing = Buffer::from_str("ab\n");
        assert_eq!(trailing.line_count(), 2);
        assert_eq!(trailing.line(1).as_deref(), Some(""));
    }

    #[test]
    fn undo_redo_groups_typing() {
        let mut buffer = Buffer::from_str("");
        buffer.insert(0, "a");
        buffer.insert(1, "b");
        buffer.insert(2, "c");
        assert_eq!(buffer.text(), "abc");

        assert!(buffer.undo());
        assert_eq!(buffer.text(), "");
        assert!(!buffer.undo());

        assert!(buffer.redo());
        assert_eq!(buffer.text(), "abc");
        assert!(!buffer.redo());

        // A word-level insert is its own group.
        buffer.insert(3, "XY");
        assert_eq!(buffer.text(), "abcXY");
        assert!(buffer.undo());
        assert_eq!(buffer.text(), "abc");

        // Deleting and typing again starts a new group after the delete.
        buffer.delete(0..1);
        buffer.insert(0, "z");
        assert_eq!(buffer.text(), "zbc");
        assert!(buffer.undo());
        assert_eq!(buffer.text(), "bc");
        assert!(buffer.undo());
        assert_eq!(buffer.text(), "abc");
    }

    #[test]
    fn dirty_and_saved() {
        let mut buffer = Buffer::from_str("x");
        assert!(!buffer.is_dirty());
        let version = buffer.version();

        buffer.insert(1, "y");
        assert!(buffer.is_dirty());
        assert_eq!(buffer.version(), version + 1);

        buffer.mark_saved();
        assert!(!buffer.is_dirty());

        // Undoing past the save point is dirty again, redoing back is clean.
        assert!(buffer.undo());
        assert!(buffer.is_dirty());
        assert!(buffer.redo());
        assert!(!buffer.is_dirty());

        buffer.set_text("reloaded");
        assert_eq!(buffer.text(), "reloaded");
        assert!(!buffer.is_dirty());
        assert!(!buffer.undo());
    }

    #[test]
    fn apply_edits_against_original_document() {
        let mut buffer = Buffer::from_str("line one\nline two\n");
        let edits = [edit((0, 5), (0, 8), "1"), edit((1, 5), (1, 8), "2")];
        let result = buffer.apply_edits(&edits);
        assert_eq!(buffer.text(), "line 1\nline 2\n");
        assert_eq!(result.start, 5);
        assert_eq!(result.change.removed, "one\nline two");
        assert_eq!(result.change.inserted, "1\nline 2");

        assert!(buffer.undo());
        assert_eq!(buffer.text(), "line one\nline two\n");
        assert!(buffer.redo());
        assert_eq!(buffer.text(), "line 1\nline 2\n");
    }

    #[test]
    fn apply_edits_insert_and_empty() {
        let mut buffer = Buffer::from_str("ab\ncd\n");
        let result = buffer.apply_edits(&[edit((1, 2), (1, 2), "X")]);
        assert_eq!(buffer.text(), "ab\ncdX\n");
        assert_eq!(result.start, 5);
        assert_eq!(result.removed, 0);
        assert_eq!(result.inserted, 1);

        let empty = buffer.apply_edits(&[]);
        assert_eq!(empty.inserted, 0);
        assert!(buffer.edit().is_empty());
    }

    #[test]
    fn open_keeps_path() {
        let buffer = Buffer::open("src/main.rs", "fn main() {}");
        assert_eq!(buffer.path(), Some(Path::new("src/main.rs")));
        assert_eq!(buffer.text(), "fn main() {}");
        assert!(!buffer.is_dirty());
    }
}
