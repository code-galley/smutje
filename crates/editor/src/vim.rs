// SPDX-License-Identifier: AGPL-3.0-or-later
//! A small Vim subset on top of [`Buffer`] and [`CursorSet`].
//!
//! # Supported
//!
//! Normal mode: `i`, `a`, `I`, `A`, `Esc`, `h`, `j`, `k`, `l` (and the arrow
//! keys), `w`, `b`, `0`, `$`, `x`, `dd`, `yy`, `p`, `u`, `Ctrl+r`, `gg`, `v`
//! reports that visual mode is unsupported, `:w`, `:q`, `:wq`, and `/` starts a
//! search prompt.
//!
//! Insert mode: every key is translated by [`crate::Keymap`] and returned to the
//! caller, which applies the command. Only `Esc` is consumed here.
//!
//! # Not supported
//!
//! Counts (`3dd`, `2w`), operators other than `dd`/`yy` (`dw`, `cw`, `ciw`,
//! `>`/`<`), visual mode, registers other than one unnamed line register,
//! `f`/`t`/`;`/`,` motions, marks, macros, `.` repeat, search execution (`/`
//! only collects a query and reports it in the status line), and `:q`/`:q!`
//! (`:q` reports that the caller owns tab closing). Unknown keys are consumed as
//! `Noop` and never panic.
//!
//! Search execution, file saving, and tab closing belong to the caller: the core
//! performs buffer and cursor mutation only.

use crate::buffer::Buffer;
use crate::cursor::{CursorSet, Selection};
use crate::keymap::{EditorCommand, Key, Keymap, VimMode};

/// Result of feeding one key to [`VimEditor`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VimOutcome {
    /// Command the client should apply, if any.
    pub command: Option<EditorCommand>,
    /// Text for the status line, for example `written`.
    pub status: Option<String>,
    /// Mode after handling the key.
    pub mode: VimMode,
}

/// Small Vim-style editor state machine.
#[derive(Debug, Clone)]
pub struct VimEditor {
    /// Current mode.
    pub mode: VimMode,
    /// Pending normal-mode prefix, for example the first `d` of `dd`.
    pending: Option<char>,
    /// Unnamed line-wise yank register.
    register: String,
    /// Command line buffer while `:` is active.
    colon: Option<String>,
    /// Search query while `/` is active.
    search: Option<String>,
}

impl Default for VimEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl VimEditor {
    /// Creates an editor in normal mode.
    pub fn new() -> Self {
        Self {
            mode: VimMode::Normal,
            pending: None,
            register: String::new(),
            colon: None,
            search: None,
        }
    }

    /// Returns the pending normal-mode prefix, if any.
    pub fn pending(&self) -> Option<char> {
        self.pending
    }

    /// Returns the current unnamed register.
    pub fn register(&self) -> &str {
        &self.register
    }

    /// Feeds one key into the editor.
    ///
    /// Buffer and cursor mutations that belong to normal mode are performed
    /// here. Insert-mode keys are translated and returned; the caller applies
    /// them because it owns undo grouping and multi-cursor replay.
    pub fn handle(&mut self, key: Key, buffer: &mut Buffer, cursors: &mut CursorSet) -> VimOutcome {
        if key == Key::Esc {
            self.mode = VimMode::Normal;
            self.pending = None;
            self.colon = None;
            self.search = None;
            return self.outcome(Some(EditorCommand::Escape), None);
        }

        if self.search.is_some() {
            return self.handle_search(key);
        }
        if self.colon.is_some() {
            return self.handle_colon(key);
        }

        match self.mode {
            VimMode::Insert => {
                let command = Keymap::map(key, true, VimMode::Insert);
                self.outcome(Some(command), None)
            }
            VimMode::Visual => self.outcome(
                Some(EditorCommand::Noop),
                Some("visual mode is not implemented".to_string()),
            ),
            VimMode::Normal => {
                if key == Key::Char(':') {
                    self.colon = Some(String::new());
                    return self.outcome(None, Some(":".to_string()));
                }
                if key == Key::Char('/') {
                    self.search = Some(String::new());
                    return self.outcome(None, Some("/".to_string()));
                }
                self.handle_normal(key, buffer, cursors)
            }
        }
    }

    fn handle_normal(
        &mut self,
        key: Key,
        buffer: &mut Buffer,
        cursors: &mut CursorSet,
    ) -> VimOutcome {
        if let Some(prefix) = self.pending.take() {
            match (prefix, key) {
                ('d', Key::Char('d')) => {
                    self.delete_line(buffer, cursors);
                    return self.outcome(Some(EditorCommand::Noop), Some("1 line deleted".into()));
                }
                ('y', Key::Char('y')) => {
                    let pos = cursors.primary().head;
                    let (line, _) = buffer.char_to_line_col(pos);
                    self.register = buffer
                        .line(line)
                        .map(|text| format!("{text}\n"))
                        .unwrap_or_default();
                    return self.outcome(Some(EditorCommand::Noop), Some("1 line yanked".into()));
                }
                ('g', Key::Char('g')) => {
                    set_caret(cursors, 0);
                    return self.outcome(Some(EditorCommand::MoveHome), None);
                }
                _ => return self.outcome(Some(EditorCommand::Noop), None),
            }
        }

        let position = cursors.primary().head;
        match key {
            Key::Char('i') => {
                self.mode = VimMode::Insert;
                self.outcome(Some(EditorCommand::Noop), None)
            }
            Key::Char('a') => {
                let end = line_end(buffer, position);
                set_caret(cursors, (position + 1).min(end));
                self.mode = VimMode::Insert;
                self.outcome(Some(EditorCommand::Noop), None)
            }
            Key::Char('I') => {
                set_caret(cursors, line_start(buffer, position));
                self.mode = VimMode::Insert;
                self.outcome(Some(EditorCommand::Noop), None)
            }
            Key::Char('A') => {
                set_caret(cursors, line_end(buffer, position));
                self.mode = VimMode::Insert;
                self.outcome(Some(EditorCommand::Noop), None)
            }
            Key::Char('h') | Key::Left => {
                let start = line_start(buffer, position);
                if position > start {
                    set_caret(cursors, position - 1);
                }
                self.outcome(Some(EditorCommand::MoveLeft), None)
            }
            Key::Char('l') | Key::Right => {
                let end = line_end(buffer, position);
                if position < end {
                    set_caret(cursors, position + 1);
                }
                self.outcome(Some(EditorCommand::MoveRight), None)
            }
            Key::Char('j') | Key::Down => {
                self.move_vertical(buffer, cursors, true);
                self.outcome(Some(EditorCommand::MoveDown), None)
            }
            Key::Char('k') | Key::Up => {
                self.move_vertical(buffer, cursors, false);
                self.outcome(Some(EditorCommand::MoveUp), None)
            }
            Key::Char('0') | Key::Home => {
                set_caret(cursors, line_start(buffer, position));
                self.outcome(Some(EditorCommand::MoveHome), None)
            }
            Key::Char('$') | Key::End => {
                set_caret(cursors, line_end(buffer, position));
                self.outcome(Some(EditorCommand::MoveEnd), None)
            }
            Key::Char('w') => {
                set_caret(cursors, word_forward(buffer, position));
                self.outcome(Some(EditorCommand::Noop), None)
            }
            Key::Char('b') => {
                set_caret(cursors, word_back(buffer, position));
                self.outcome(Some(EditorCommand::Noop), None)
            }
            Key::Char('x') | Key::Delete => {
                self.delete_char(buffer, cursors);
                self.outcome(Some(EditorCommand::Noop), None)
            }
            Key::Char(prefix @ ('d' | 'y' | 'g')) => {
                self.pending = Some(prefix);
                self.outcome(Some(EditorCommand::Noop), Some(prefix.to_string()))
            }
            Key::Char('p') => {
                self.paste(buffer, cursors);
                self.outcome(Some(EditorCommand::Noop), None)
            }
            Key::Char('u') => {
                let changed = buffer.undo();
                self.outcome(
                    Some(EditorCommand::Noop),
                    Some(if changed { "undo" } else { "nothing to undo" }.to_string()),
                )
            }
            Key::Ctrl('r') => {
                let changed = buffer.redo();
                self.outcome(
                    Some(EditorCommand::Noop),
                    Some(if changed { "redo" } else { "nothing to redo" }.to_string()),
                )
            }
            Key::Char('v') => self.outcome(
                Some(EditorCommand::Noop),
                Some("visual mode is not implemented".to_string()),
            ),
            _ => self.outcome(Some(EditorCommand::Noop), None),
        }
    }

    fn handle_colon(&mut self, key: Key) -> VimOutcome {
        let mut command = self.colon.take().unwrap_or_default();
        match key {
            Key::Char(ch) => {
                command.push(ch);
                let status = format!(":{command}");
                self.colon = Some(command);
                self.outcome(None, Some(status))
            }
            Key::Backspace => {
                command.pop();
                if command.is_empty() {
                    self.outcome(None, None)
                } else {
                    let status = format!(":{command}");
                    self.colon = Some(command);
                    self.outcome(None, Some(status))
                }
            }
            Key::Enter => match command.as_str() {
                "w" => self.outcome(Some(EditorCommand::Save), Some("written".to_string())),
                "wq" => self.outcome(
                    Some(EditorCommand::Save),
                    Some("written, quit is not supported by the core".to_string()),
                ),
                "q" => self.outcome(
                    None,
                    Some(":q is not supported by the core; the caller closes tabs".into()),
                ),
                "" => self.outcome(None, None),
                other => self.outcome(None, Some(format!(":{other} is not supported"))),
            },
            _ => {
                let status = format!(":{command}");
                self.colon = Some(command);
                self.outcome(None, Some(status))
            }
        }
    }

    fn handle_search(&mut self, key: Key) -> VimOutcome {
        let mut query = self.search.take().unwrap_or_default();
        match key {
            Key::Char(ch) => {
                query.push(ch);
                self.search = Some(query.clone());
                self.outcome(None, Some(format!("/{query}")))
            }
            Key::Backspace => {
                query.pop();
                if query.is_empty() {
                    self.outcome(None, None)
                } else {
                    self.search = Some(query.clone());
                    self.outcome(None, Some(format!("/{query}")))
                }
            }
            Key::Enter => self.outcome(
                None,
                Some(format!("/{query} (search query stored, not executed)")),
            ),
            _ => {
                self.search = Some(query.clone());
                self.outcome(None, Some(format!("/{query}")))
            }
        }
    }

    fn move_vertical(&mut self, buffer: &Buffer, cursors: &mut CursorSet, down: bool) {
        let position = cursors.primary().head;
        let (line, column) = buffer.char_to_line_col(position);
        let last_line = buffer.line_count().saturating_sub(1);
        let target = if down {
            (line + 1).min(last_line)
        } else {
            line.saturating_sub(1)
        };
        set_caret(cursors, buffer.line_col_to_char(target, column));
    }

    fn delete_char(&mut self, buffer: &mut Buffer, cursors: &mut CursorSet) {
        let position = cursors.primary().head;
        if position < line_end(buffer, position) {
            buffer.delete(position..position + 1);
        }
        set_caret(cursors, position.min(buffer.len_chars()));
    }

    fn delete_line(&mut self, buffer: &mut Buffer, cursors: &mut CursorSet) {
        let position = cursors.primary().head;
        let (line, _) = buffer.char_to_line_col(position);
        if let Some(range) = buffer.line_range(line) {
            buffer.delete(range);
        }
        let target_line = line.min(buffer.line_count().saturating_sub(1));
        set_caret(cursors, buffer.line_col_to_char(target_line, 0));
    }

    fn paste(&mut self, buffer: &mut Buffer, cursors: &mut CursorSet) {
        if self.register.is_empty() {
            return;
        }
        let text = self.register.clone();
        let position = cursors.primary().head;
        if text.ends_with('\n') {
            let (line, _) = buffer.char_to_line_col(position);
            let insert_at = buffer
                .line_range(line)
                .map_or_else(|| buffer.len_chars(), |range| range.end);
            buffer.insert(insert_at, &text);
            let target_line = (line + 1).min(buffer.line_count().saturating_sub(1));
            set_caret(cursors, buffer.line_col_to_char(target_line, 0));
        } else {
            let insert_at = (position + 1).min(buffer.len_chars());
            buffer.insert(insert_at, &text);
            set_caret(cursors, insert_at + text.chars().count());
        }
    }

    fn outcome(&self, command: Option<EditorCommand>, status: Option<String>) -> VimOutcome {
        VimOutcome {
            command,
            status,
            mode: self.mode,
        }
    }
}

fn set_caret(cursors: &mut CursorSet, position: usize) {
    *cursors.primary_mut() = Selection::caret(position);
}

fn line_start(buffer: &Buffer, position: usize) -> usize {
    let (line, _) = buffer.char_to_line_col(position);
    buffer.line_col_to_char(line, 0)
}

fn line_end(buffer: &Buffer, position: usize) -> usize {
    let (line, _) = buffer.char_to_line_col(position);
    buffer.line_col_to_char(line, usize::MAX)
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn word_forward(buffer: &Buffer, position: usize) -> usize {
    let length = buffer.len_chars();
    let mut index = position.min(length);
    while index < length && buffer.char_at(index).is_some_and(is_word_char) {
        index += 1;
    }
    while index < length && !buffer.char_at(index).is_some_and(is_word_char) {
        index += 1;
    }
    index
}

fn word_back(buffer: &Buffer, position: usize) -> usize {
    if position == 0 {
        return 0;
    }
    let mut index = (position - 1).min(buffer.len_chars().saturating_sub(1));
    while index > 0 && !buffer.char_at(index).is_some_and(is_word_char) {
        index -= 1;
    }
    while index > 0 && buffer.char_at(index - 1).is_some_and(is_word_char) {
        index -= 1;
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(text: &str, caret: usize) -> (Buffer, CursorSet) {
        (Buffer::from_str(text), CursorSet::single(caret))
    }

    fn press(
        vim: &mut VimEditor,
        keys: &[Key],
        buffer: &mut Buffer,
        cursors: &mut CursorSet,
    ) -> VimOutcome {
        let mut last = None;
        for key in keys {
            last = Some(vim.handle(*key, buffer, cursors));
        }
        last.expect("at least one key")
    }

    #[test]
    fn mode_transitions() {
        let (mut buffer, mut cursors) = setup("abc", 1);
        let mut vim = VimEditor::new();
        assert_eq!(vim.mode, VimMode::Normal);

        let outcome = press(&mut vim, &[Key::Char('i')], &mut buffer, &mut cursors);
        assert_eq!(outcome.mode, VimMode::Insert);
        assert_eq!(outcome.command, Some(EditorCommand::Noop));

        let outcome = press(&mut vim, &[Key::Char('x')], &mut buffer, &mut cursors);
        assert_eq!(outcome.command, Some(EditorCommand::Insert('x')));
        assert_eq!(buffer.text(), "abc", "insert mode delegates to the caller");

        let outcome = press(&mut vim, &[Key::Esc], &mut buffer, &mut cursors);
        assert_eq!(outcome.mode, VimMode::Normal);
        assert_eq!(outcome.command, Some(EditorCommand::Escape));
    }

    #[test]
    fn append_moves_after_caret() {
        let (mut buffer, mut cursors) = setup("abc\ndef", 0);
        let mut vim = VimEditor::new();
        press(&mut vim, &[Key::Char('a')], &mut buffer, &mut cursors);
        assert_eq!(vim.mode, VimMode::Insert);
        assert_eq!(cursors.primary().head, 1);

        // `a` never crosses the line break.
        let (mut buffer, mut cursors) = setup("abc\ndef", 2);
        let mut vim = VimEditor::new();
        press(&mut vim, &[Key::Char('a')], &mut buffer, &mut cursors);
        assert_eq!(cursors.primary().head, 3);

        let (mut buffer, mut cursors) = setup("abc\ndef", 5);
        let mut vim = VimEditor::new();
        press(&mut vim, &[Key::Char('I')], &mut buffer, &mut cursors);
        assert_eq!(cursors.primary().head, 4);
        press(
            &mut vim,
            &[Key::Esc, Key::Char('A')],
            &mut buffer,
            &mut cursors,
        );
        assert_eq!(cursors.primary().head, 7);
    }

    #[test]
    fn motions_move_within_lines() {
        let (mut buffer, mut cursors) = setup("one two\nthree", 0);
        let mut vim = VimEditor::new();

        press(&mut vim, &[Key::Char('w')], &mut buffer, &mut cursors);
        assert_eq!(cursors.primary().head, 4);
        press(&mut vim, &[Key::Char('b')], &mut buffer, &mut cursors);
        assert_eq!(cursors.primary().head, 0);

        press(&mut vim, &[Key::Char('$')], &mut buffer, &mut cursors);
        assert_eq!(cursors.primary().head, 7);
        press(&mut vim, &[Key::Char('0')], &mut buffer, &mut cursors);
        assert_eq!(cursors.primary().head, 0);

        press(&mut vim, &[Key::Char('j')], &mut buffer, &mut cursors);
        assert_eq!(cursors.primary().head, 8);
        press(&mut vim, &[Key::Char('j')], &mut buffer, &mut cursors);
        assert_eq!(cursors.primary().head, 8, "j stops at the last line");
        press(&mut vim, &[Key::Char('k')], &mut buffer, &mut cursors);
        assert_eq!(cursors.primary().head, 0);

        // `l` and `h` stop at line boundaries.
        let (mut buffer, mut cursors) = setup("ab\ncd", 0);
        let mut vim = VimEditor::new();
        press(
            &mut vim,
            &[Key::Char('l'), Key::Char('l')],
            &mut buffer,
            &mut cursors,
        );
        assert_eq!(cursors.primary().head, 2);
        press(
            &mut vim,
            &[Key::Char('h'), Key::Char('h')],
            &mut buffer,
            &mut cursors,
        );
        assert_eq!(cursors.primary().head, 0);
        press(&mut vim, &[Key::Char('h')], &mut buffer, &mut cursors);
        assert_eq!(cursors.primary().head, 0);
    }

    #[test]
    fn x_deletes_and_undo_restores() {
        let (mut buffer, mut cursors) = setup("abc", 0);
        let mut vim = VimEditor::new();

        press(&mut vim, &[Key::Char('x')], &mut buffer, &mut cursors);
        assert_eq!(buffer.text(), "bc");
        assert_eq!(cursors.primary().head, 0);

        let outcome = press(&mut vim, &[Key::Char('u')], &mut buffer, &mut cursors);
        assert_eq!(buffer.text(), "abc");
        assert_eq!(outcome.status.as_deref(), Some("undo"));

        let outcome = press(&mut vim, &[Key::Ctrl('r')], &mut buffer, &mut cursors);
        assert_eq!(buffer.text(), "bc");
        assert_eq!(outcome.status.as_deref(), Some("redo"));

        // `x` at the end of a line does nothing.
        let (mut buffer, mut cursors) = setup("ab\ncd", 2);
        let mut vim = VimEditor::new();
        press(&mut vim, &[Key::Char('x')], &mut buffer, &mut cursors);
        assert_eq!(buffer.text(), "ab\ncd");
    }

    #[test]
    fn dd_deletes_a_line() {
        let (mut buffer, mut cursors) = setup("one\ntwo\nthree\n", 0);
        let mut vim = VimEditor::new();

        press(&mut vim, &[Key::Char('d')], &mut buffer, &mut cursors);
        assert_eq!(vim.pending(), Some('d'));
        let outcome = press(&mut vim, &[Key::Char('d')], &mut buffer, &mut cursors);
        assert_eq!(buffer.text(), "two\nthree\n");
        assert_eq!(cursors.primary().head, 0);
        assert!(outcome.status.is_some());

        // `dd` on the last line leaves an empty document without panicking.
        let (mut buffer, mut cursors) = setup("only\n", 0);
        let mut vim = VimEditor::new();
        press(
            &mut vim,
            &[Key::Char('d'), Key::Char('d')],
            &mut buffer,
            &mut cursors,
        );
        assert_eq!(buffer.text(), "");
    }

    #[test]
    fn yy_and_p_round_trip() {
        let (mut buffer, mut cursors) = setup("one\ntwo\n", 0);
        let mut vim = VimEditor::new();
        press(
            &mut vim,
            &[Key::Char('y'), Key::Char('y')],
            &mut buffer,
            &mut cursors,
        );
        assert_eq!(vim.register(), "one\n");

        press(&mut vim, &[Key::Char('p')], &mut buffer, &mut cursors);
        assert_eq!(buffer.text(), "one\none\ntwo\n");
        assert_eq!(cursors.primary().head, 4);
    }

    #[test]
    fn colon_write_sets_status_and_save_command() {
        let (mut buffer, mut cursors) = setup("x", 0);
        let mut vim = VimEditor::new();

        let outcome = press(&mut vim, &[Key::Char(':')], &mut buffer, &mut cursors);
        assert_eq!(outcome.status.as_deref(), Some(":"));

        let outcome = press(
            &mut vim,
            &[Key::Char('w'), Key::Enter],
            &mut buffer,
            &mut cursors,
        );
        assert_eq!(outcome.command, Some(EditorCommand::Save));
        assert_eq!(outcome.status.as_deref(), Some("written"));

        // `:wq` saves and reports that quitting is the caller's job.
        let outcome = press(
            &mut vim,
            &[Key::Char(':'), Key::Char('w'), Key::Char('q'), Key::Enter],
            &mut buffer,
            &mut cursors,
        );
        assert_eq!(vim.mode, VimMode::Normal);
        assert_eq!(outcome.command, Some(EditorCommand::Save));
        assert!(
            outcome
                .status
                .as_deref()
                .unwrap_or_default()
                .contains("quit")
        );

        // `:q` alone leaves closing to the caller.
        let outcome = press(
            &mut vim,
            &[Key::Char(':'), Key::Char('q'), Key::Enter],
            &mut buffer,
            &mut cursors,
        );
        assert_eq!(outcome.command, None);
        assert!(
            outcome
                .status
                .as_deref()
                .unwrap_or_default()
                .contains("closes tabs")
        );

        // Command-line editing and unknown commands stay on the prompt.
        let outcome = press(
            &mut vim,
            &[Key::Char(':'), Key::Char('e'), Key::Char('x')],
            &mut buffer,
            &mut cursors,
        );
        assert_eq!(outcome.status.as_deref(), Some(":ex"));
        let outcome = press(&mut vim, &[Key::Backspace], &mut buffer, &mut cursors);
        assert_eq!(outcome.status.as_deref(), Some(":e"));
        let outcome = press(&mut vim, &[Key::Enter], &mut buffer, &mut cursors);
        assert!(
            outcome
                .status
                .as_deref()
                .unwrap_or_default()
                .contains("not supported")
        );
    }

    #[test]
    fn slash_collects_a_query_without_executing_it() {
        let (mut buffer, mut cursors) = setup("x", 0);
        let mut vim = VimEditor::new();

        press(&mut vim, &[Key::Char('/')], &mut buffer, &mut cursors);
        press(
            &mut vim,
            &[Key::Char('f'), Key::Char('o'), Key::Char('o')],
            &mut buffer,
            &mut cursors,
        );
        let outcome = press(&mut vim, &[Key::Enter], &mut buffer, &mut cursors);
        let status = outcome.status.as_deref().unwrap_or_default();
        assert!(status.contains("/foo"), "status: {status}");
        assert!(status.contains("not executed"));
        assert_eq!(buffer.text(), "x", "search never edits or moves");
        assert_eq!(cursors.primary().head, 0);
    }

    #[test]
    fn unknown_keys_are_consumed_without_panic() {
        let (mut buffer, mut cursors) = setup("abc", 0);
        let mut vim = VimEditor::new();
        let keys = [
            Key::Char('Z'),
            Key::Char('Q'),
            Key::Char(';'),
            Key::Tab,
            Key::ShiftTab,
            Key::Ctrl('z'),
            Key::Ctrl('q'),
            Key::Enter,
            Key::Home,
            Key::End,
            Key::Delete,
            Key::Backspace,
            Key::Left,
            Key::Right,
            Key::Up,
            Key::Down,
        ];
        for key in keys {
            let outcome = vim.handle(key, &mut buffer, &mut cursors);
            assert!(
                matches!(
                    outcome.command,
                    Some(
                        EditorCommand::Noop
                            | EditorCommand::MoveLeft
                            | EditorCommand::MoveRight
                            | EditorCommand::MoveUp
                            | EditorCommand::MoveDown
                            | EditorCommand::MoveHome
                            | EditorCommand::MoveEnd
                    )
                ),
                "unexpected command for {key:?}: {outcome:?}"
            );
        }
        assert_eq!(buffer.text(), "abc");
    }
}
