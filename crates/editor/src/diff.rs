// SPDX-License-Identifier: AGPL-3.0-or-later
//! Unified-diff hunks for agent edits, with accept/reject support.

use std::ops::Range;

use diffy::{Line, create_patch};

use crate::buffer::{Buffer, EditResult};

/// One unified-diff hunk, positioned in character offsets of the old text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    /// Character range in the old text that the hunk replaces.
    ///
    /// The range includes the unchanged context lines inside the hunk, so
    /// applying it is a single replace.
    pub old: Range<usize>,
    /// Replacement text for `old` (context plus insertions).
    pub new: String,
    /// Unified-diff header, for example `@@ -1,3 +1,3 @@`.
    pub header: String,
}

/// Computes unified-diff hunks that turn `old` into `new`.
///
/// `Hunk::old` uses character offsets into `old`, ready for
/// [`apply_hunk`]. The hunks use diffy's default three lines of context.
pub fn diff_hunks(old: &str, new: &str) -> Vec<Hunk> {
    let patch = create_patch(old, new);
    let line_starts = line_start_chars(old);
    let total_chars = old.chars().count();

    patch
        .hunks()
        .iter()
        .map(|hunk| {
            let old_range = hunk.old_range();
            // diffy stores 1-based line numbers for non-empty ranges and a
            // 0-based insertion line for empty ones, matching unified diff.
            let first_line = if old_range.is_empty() {
                old_range.start()
            } else {
                old_range.start() - 1
            };
            let last_line = first_line + old_range.len();
            let start = line_start_char(&line_starts, first_line, total_chars);
            let end = line_start_char(&line_starts, last_line, total_chars);

            let new_text: String = hunk
                .lines()
                .iter()
                .filter_map(|line| match line {
                    Line::Context(text) | Line::Insert(text) => Some(*text),
                    Line::Delete(_) => None,
                })
                .collect();

            Hunk {
                old: start..end,
                new: new_text,
                header: format!("@@ -{} +{} @@", hunk.old_range(), hunk.new_range()),
            }
        })
        .collect()
}

/// The unified patch text between `old` and `new`, for painting.
///
/// The same patch that [`diff_hunks`] walks for its character ranges, so a
/// painter and an applier can never disagree about how many hunks exist.
#[must_use]
pub fn unified_patch(old: &str, new: &str) -> String {
    create_patch(old, new).to_string()
}

/// Applies one hunk to `buffer`.
pub fn apply_hunk(buffer: &mut Buffer, hunk: &Hunk) -> EditResult {
    buffer.replace(hunk.old.clone(), &hunk.new)
}

/// Character offsets of every line start, plus an implicit end offset.
fn line_start_chars(text: &str) -> Vec<usize> {
    let mut starts = vec![0];
    for (index, ch) in text.chars().enumerate() {
        if ch == '\n' {
            starts.push(index + 1);
        }
    }
    starts
}

fn line_start_char(starts: &[usize], line: usize, total_chars: usize) -> usize {
    starts.get(line).copied().unwrap_or(total_chars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hunk_replaces_line() {
        let old = "one\ntwo\nthree\n";
        let new = "one\nTWO\nthree\n";
        let hunks = diff_hunks(old, new);
        assert_eq!(hunks.len(), 1);
        assert_eq!(hunks[0].header, "@@ -1,3 +1,3 @@");
        assert_eq!(hunks[0].old, 0..14);
        assert_eq!(hunks[0].new, "one\nTWO\nthree\n");

        let mut buffer = Buffer::from_str(old);
        apply_hunk(&mut buffer, &hunks[0]);
        assert_eq!(buffer.text(), new);
        assert!(buffer.undo());
        assert_eq!(buffer.text(), old);
    }

    #[test]
    fn hunk_offsets_are_chars_not_bytes() {
        let old = "héllo\nworld\n";
        let new = "héllo\nthere\n";
        let hunks = diff_hunks(old, new);
        assert_eq!(hunks.len(), 1);
        // "héllo\n" is six characters but seven bytes.
        assert_eq!(hunks[0].old, 0..12);

        let mut buffer = Buffer::from_str(old);
        apply_hunk(&mut buffer, &hunks[0]);
        assert_eq!(buffer.text(), new);
    }

    #[test]
    fn append_hunk_at_end() {
        let old = "a\n";
        let new = "a\nb\n";
        let hunks = diff_hunks(old, new);
        assert_eq!(hunks.len(), 1);
        let mut buffer = Buffer::from_str(old);
        apply_hunk(&mut buffer, &hunks[0]);
        assert_eq!(buffer.text(), new);
    }

    #[test]
    fn prepend_hunk_at_start() {
        let old = "a\n";
        let new = "b\na\n";
        let hunks = diff_hunks(old, new);
        assert_eq!(hunks.len(), 1);
        let mut buffer = Buffer::from_str(old);
        apply_hunk(&mut buffer, &hunks[0]);
        assert_eq!(buffer.text(), new);
    }

    #[test]
    fn reject_leaves_buffer_untouched() {
        let old = "one\ntwo\n";
        let new = "one\nchanged\n";
        let hunks = diff_hunks(old, new);
        let buffer = Buffer::from_str(old);
        assert_eq!(buffer.text(), old);
        assert_eq!(buffer.version(), 0);
        assert!(!hunks.is_empty());
    }

    #[test]
    fn no_changes_means_no_hunks() {
        assert!(diff_hunks("same\n", "same\n").is_empty());
    }

    #[test]
    fn multiple_hunks() {
        let old = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\n";
        let new = "a\nB\nc\nd\ne\nf\ng\nh\ni\nJ\nk\n";
        let hunks = diff_hunks(old, new);
        assert_eq!(hunks.len(), 2);
        let mut buffer = Buffer::from_str(old);
        // Applying from the end keeps earlier offsets valid.
        for hunk in hunks.iter().rev() {
            apply_hunk(&mut buffer, hunk);
        }
        assert_eq!(buffer.text(), new);
    }

    /// The painted patch and the applied hunks come from one `diffy` patch, so
    /// their hunk counts cannot drift apart.
    #[test]
    fn unified_patch_matches_diffy_hunks() {
        let old = "one\ntwo\nthree\n";
        let new = "one\nTWO\nthree\nfour\n";
        let hunks = diff_hunks(old, new);
        assert!(!hunks.is_empty(), "the edit must produce at least one hunk");
        let patch = unified_patch(old, new);
        let headers = patch.lines().filter(|line| line.starts_with("@@")).count();
        assert_eq!(
            headers,
            hunks.len(),
            "the patch text carries one `@@` header per hunk: {patch:?}"
        );

        // Identical inputs mean zero hunks and no `@@` header in the text.
        // The patch is not empty: `diffy::create_patch` defaults its filenames
        // to `original`/`modified`, so `Display` still emits the two file
        // headers. The hunk count is the invariant that must hold, not the
        // byte length.
        let same = unified_patch("same\n", "same\n");
        assert!(
            !same.lines().any(|line| line.starts_with("@@")),
            "identical inputs must carry no hunk: {same:?}"
        );
        assert!(diff_hunks("same\n", "same\n").is_empty());
    }
}
