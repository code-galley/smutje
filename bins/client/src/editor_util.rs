// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pure editor/terminal helpers that do not need a window.

use std::ops::Range;

use smutje_editor::{Buffer, Hunk, apply_hunk, diff_hunks, fuzzy_match, unified_patch};
use smutje_protocol::{EditorSeverity, TextPosition};

/// A minimal replacement derived from two mirror strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replacement {
    /// Character offset where the replacement starts.
    pub start: usize,
    /// Number of characters removed.
    pub removed: usize,
    /// Text inserted at `start`.
    pub inserted: String,
}

/// Converts a buffer character offset to an LSP position.
#[must_use]
pub fn lsp_position(buffer: &Buffer, char_offset: usize) -> TextPosition {
    let (line, character) = buffer.char_to_line_col(char_offset);
    TextPosition {
        line: u32::try_from(line).unwrap_or(u32::MAX),
        character: u32::try_from(character).unwrap_or(u32::MAX),
    }
}

/// Converts an LSP position to a buffer character offset.
#[must_use]
pub fn char_from_position(buffer: &Buffer, position: TextPosition) -> usize {
    let line = usize::try_from(position.line).unwrap_or(usize::MAX);
    let character = usize::try_from(position.character).unwrap_or(usize::MAX);
    buffer.line_col_to_char(line, character)
}

/// Human label for a diagnostic severity.
#[must_use]
pub const fn severity_label(severity: EditorSeverity) -> &'static str {
    match severity {
        EditorSeverity::Error => "error",
        EditorSeverity::Warning => "warning",
        EditorSeverity::Information => "info",
        EditorSeverity::Hint => "hint",
    }
}

/// Sort rank for diagnostics, with errors first.
#[must_use]
pub const fn severity_rank(severity: EditorSeverity) -> u8 {
    match severity {
        EditorSeverity::Error => 0,
        EditorSeverity::Warning => 1,
        EditorSeverity::Information => 2,
        EditorSeverity::Hint => 3,
    }
}

/// Converts `text` into `new` with the smallest single replacement, in
/// character offsets. Returns `None` when both strings are already equal.
#[must_use]
pub fn minimal_edit(text: &str, new: &str) -> Option<Replacement> {
    if text == new {
        return None;
    }
    let old_chars: Vec<char> = text.chars().collect();
    let new_chars: Vec<char> = new.chars().collect();

    let mut prefix = 0;
    while prefix < old_chars.len()
        && prefix < new_chars.len()
        && old_chars[prefix] == new_chars[prefix]
    {
        prefix += 1;
    }

    let mut suffix = 0;
    while suffix < old_chars.len().saturating_sub(prefix)
        && suffix < new_chars.len().saturating_sub(prefix)
        && old_chars[old_chars.len() - 1 - suffix] == new_chars[new_chars.len() - 1 - suffix]
    {
        suffix += 1;
    }

    let removed = old_chars.len().saturating_sub(prefix + suffix);
    let inserted: String = new_chars[prefix..new_chars.len().saturating_sub(suffix)]
        .iter()
        .collect();
    Some(Replacement {
        start: prefix,
        removed,
        inserted,
    })
}

/// Applies the accepted hunks of `disk` against the current buffer.
///
/// Hunks are computed as `diff_hunks(current, disk)`, so accepting a hunk moves
/// the buffer toward the agent's disk version. Hunks are applied from the end
/// so earlier character offsets stay valid. Rejecting all hunks leaves the
/// buffer untouched.
pub fn apply_accepted_hunks(buffer: &mut Buffer, disk: &str, accepted: &[usize]) -> usize {
    let hunks = diff_hunks(&buffer.text(), disk);
    let mut applied = 0;
    for (index, hunk) in hunks.iter().enumerate().rev() {
        if accepted.contains(&index) {
            apply_hunk(buffer, hunk);
            applied += 1;
        }
    }
    applied
}

/// Returns the accepted hunks for display without mutating a buffer.
#[must_use]
pub fn hunks_for(current: &str, disk: &str) -> Vec<Hunk> {
    diff_hunks(current, disk)
}

/// The unified patch text between `current` and `disk`, for painting.
///
/// The same `diffy` patch [`hunks_for`] walks for its character ranges, so the
/// editor's hunk view parses one patch rather than owning a second parse of
/// its own buffer (D-33).
#[must_use]
pub fn patch_for(current: &str, disk: &str) -> String {
    unified_patch(current, disk)
}

/// Returns selected text, or the caret's full line when the selection is empty.
#[must_use]
pub fn selection_or_line(buffer: &Buffer, selection: Option<Range<usize>>, caret: usize) -> String {
    if let Some(range) = selection
        && !range.is_empty()
    {
        return char_slice(&buffer.text(), range);
    }
    let (line, _) = buffer.char_to_line_col(caret);
    buffer.line(line).unwrap_or_default()
}

/// Character-offset slice of `text`.
#[must_use]
pub fn char_slice(text: &str, range: Range<usize>) -> String {
    text.chars()
        .skip(range.start)
        .take(range.end.saturating_sub(range.start))
        .collect()
}

/// Ranks project paths for the fuzzy file finder.
#[must_use]
pub fn rank_files(pattern: &str, candidates: &[String]) -> Vec<String> {
    let mut scored: Vec<(i64, usize, &String)> = candidates
        .iter()
        .filter_map(|candidate| {
            fuzzy_match(pattern, candidate)
                .map(|matched| (matched.score, candidate.chars().count(), candidate))
        })
        .collect();
    scored.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then_with(|| left.1.cmp(&right.1))
            .then_with(|| left.2.cmp(right.2))
    });
    scored
        .into_iter()
        .map(|(_, _, path)| path.clone())
        .collect()
}

/// Key bytes sent to the terminal for non-text keys.
#[must_use]
pub fn terminal_key_bytes(key: egui::Key, modifiers: egui::Modifiers) -> Option<Vec<u8>> {
    if modifiers.ctrl {
        return match key {
            egui::Key::C => Some(vec![0x03]),
            egui::Key::D => Some(vec![0x04]),
            egui::Key::Z => Some(vec![0x1a]),
            egui::Key::L => Some(vec![0x0c]),
            egui::Key::A => Some(vec![0x01]),
            egui::Key::E => Some(vec![0x05]),
            _ => None,
        };
    }
    let bytes: &[u8] = match key {
        egui::Key::Enter => b"\r",
        egui::Key::Backspace => b"\x7f",
        egui::Key::Tab => b"\t",
        egui::Key::Escape => b"\x1b",
        egui::Key::ArrowLeft => b"\x1b[D",
        egui::Key::ArrowRight => b"\x1b[C",
        egui::Key::ArrowUp => b"\x1b[A",
        egui::Key::ArrowDown => b"\x1b[B",
        egui::Key::Home => b"\x1b[H",
        egui::Key::End => b"\x1b[F",
        egui::Key::Delete => b"\x1b[3~",
        egui::Key::PageUp => b"\x1b[5~",
        egui::Key::PageDown => b"\x1b[6~",
        _ => return None,
    };
    Some(bytes.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use smutje_protocol::{TextEdit, TextRange};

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
            new_text: text.to_owned(),
        }
    }

    #[test]
    fn position_conversion_round_trips() {
        let mut buffer = Buffer::from_str("héllo\nworld\n");
        buffer.insert(1, "X");
        let position = lsp_position(&buffer, 8);
        assert_eq!(position.line, 1);
        assert_eq!(position.character, 1);
        assert_eq!(char_from_position(&buffer, position), 8);
        assert_eq!(
            char_from_position(
                &buffer,
                TextPosition {
                    line: 99,
                    character: 99
                }
            ),
            buffer.len_chars()
        );
    }

    #[test]
    fn apply_edits_use_zero_based_positions() {
        let mut buffer = Buffer::from_str("line one\nline two\n");
        buffer.apply_edits(&[edit((0, 5), (0, 8), "1")]);
        assert_eq!(buffer.text(), "line 1\nline two\n");
        assert_eq!(
            lsp_position(&buffer, 5),
            TextPosition {
                line: 0,
                character: 5
            }
        );
    }

    #[test]
    fn severity_mapping_is_stable() {
        assert_eq!(severity_label(EditorSeverity::Error), "error");
        assert_eq!(severity_label(EditorSeverity::Warning), "warning");
        assert_eq!(severity_label(EditorSeverity::Information), "info");
        assert_eq!(severity_label(EditorSeverity::Hint), "hint");
        assert!(severity_rank(EditorSeverity::Error) < severity_rank(EditorSeverity::Hint));
    }

    #[test]
    fn minimal_edit_handles_insert_delete_and_replace() {
        assert_eq!(
            minimal_edit("abc", "abXc"),
            Some(Replacement {
                start: 2,
                removed: 0,
                inserted: "X".into()
            })
        );
        assert_eq!(
            minimal_edit("abc", "ac"),
            Some(Replacement {
                start: 1,
                removed: 1,
                inserted: String::new()
            })
        );
        assert_eq!(
            minimal_edit("hello world", "hello there"),
            Some(Replacement {
                start: 6,
                removed: 5,
                inserted: "there".into()
            })
        );
        assert_eq!(minimal_edit("same", "same"), None);
    }

    #[test]
    fn hunk_accept_and_reject() {
        let current = "one\ntwo\nthree\nfour\n";
        let disk = "one\nTWO\nthree\nfour\n";
        let hunks = hunks_for(current, disk);
        assert_eq!(hunks.len(), 1);

        let mut buffer = Buffer::from_str(current);
        let applied = apply_accepted_hunks(&mut buffer, disk, &[]);
        assert_eq!(applied, 0);
        assert_eq!(buffer.text(), current);

        let applied = apply_accepted_hunks(&mut buffer, disk, &[0]);
        assert_eq!(applied, 1);
        assert_eq!(buffer.text(), disk);
        assert!(buffer.undo());
        assert_eq!(buffer.text(), current);
    }

    #[test]
    fn file_finder_ranks_dense_matches_first() {
        let candidates = vec![
            "src/deeply/nested/buffer.rs".to_owned(),
            "src/main.rs".to_owned(),
            "buffer.rs".to_owned(),
        ];
        let ranked = rank_files("buf", &candidates);
        assert_eq!(ranked.first().map(String::as_str), Some("buffer.rs"));
        assert!(rank_files("zzz", &candidates).is_empty());
    }

    #[test]
    fn terminal_keys_encode_expected_sequences() {
        let none = egui::Modifiers::NONE;
        assert_eq!(
            terminal_key_bytes(egui::Key::Enter, none),
            Some(b"\r".to_vec())
        );
        assert_eq!(
            terminal_key_bytes(egui::Key::Backspace, none),
            Some(vec![0x7f])
        );
        assert_eq!(
            terminal_key_bytes(egui::Key::ArrowUp, none),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            terminal_key_bytes(egui::Key::C, egui::Modifiers::CTRL),
            Some(vec![0x03])
        );
        assert_eq!(
            terminal_key_bytes(egui::Key::D, egui::Modifiers::CTRL),
            Some(vec![0x04])
        );
        assert_eq!(terminal_key_bytes(egui::Key::F, none), None);
    }

    #[test]
    fn selection_or_line_prefers_selection() {
        let buffer = Buffer::from_str("first\nsecond\n");
        assert_eq!(
            selection_or_line(&buffer, Some(0..5), 8),
            "first".to_owned()
        );
        assert_eq!(
            selection_or_line(&buffer, Some(8..8), 8),
            "second".to_owned()
        );
        assert_eq!(selection_or_line(&buffer, None, 0), "first".to_owned());
    }
}
