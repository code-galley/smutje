// SPDX-License-Identifier: AGPL-3.0-or-later
//! Key mapping from UI keys to editor commands.
//!
//! The keymap is only a translation table. In insert mode (or when Vim mode is
//! off) the client applies the returned [`EditorCommand`] itself; in Vim normal
//! and visual modes [`crate::VimEditor`] owns the keys and the keymap reports
//! [`EditorCommand::Noop`] except for `Esc`.

/// A key press, independent of the UI toolkit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// A printable character.
    Char(char),
    /// Return / Enter.
    Enter,
    /// Backspace.
    Backspace,
    /// Forward delete.
    Delete,
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
    /// Home (also `Ctrl+A` on some platforms).
    Home,
    /// End.
    End,
    /// Tab.
    Tab,
    /// Escape.
    Esc,
    /// A control chord, for example `Ctrl('s')`.
    Ctrl(char),
    /// Shift+Tab (outdent).
    ShiftTab,
}

/// A command the editor should perform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorCommand {
    /// Insert a character at every caret.
    Insert(char),
    /// Insert a line break.
    Newline,
    /// Delete backwards (or the selection).
    Backspace,
    /// Delete forwards.
    DeleteForward,
    /// Move left.
    MoveLeft,
    /// Move right.
    MoveRight,
    /// Move up one line.
    MoveUp,
    /// Move down one line.
    MoveDown,
    /// Move to the start of the line.
    MoveHome,
    /// Move to the end of the line.
    MoveEnd,
    /// Undo.
    Undo,
    /// Redo.
    Redo,
    /// Save the active buffer.
    Save,
    /// Leave insert or Vim mode.
    Escape,
    /// Indent the selection or caret line.
    Indent,
    /// Outdent the selection or caret line.
    Outdent,
    /// Nothing to do.
    Noop,
}

/// Vim editing mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VimMode {
    /// Normal (command) mode.
    #[default]
    Normal,
    /// Insert mode.
    Insert,
    /// Visual mode.
    ///
    /// The core does not implement visual selections yet; the variant exists so
    /// the client can render the mode indicator and future work can fill it in.
    Visual,
}

/// Stateless key map.
pub struct Keymap;

impl Keymap {
    /// Maps a key to an editor command.
    ///
    /// With `vim` enabled, normal and visual mode delegate everything except
    /// `Esc` to [`crate::VimEditor`], so the keymap returns `Noop` there.
    pub fn map(key: Key, vim: bool, mode: VimMode) -> EditorCommand {
        if vim && mode != VimMode::Insert {
            return match key {
                Key::Esc => EditorCommand::Escape,
                _ => EditorCommand::Noop,
            };
        }

        match key {
            Key::Char(c) => EditorCommand::Insert(c),
            Key::Enter => EditorCommand::Newline,
            Key::Backspace => EditorCommand::Backspace,
            Key::Delete => EditorCommand::DeleteForward,
            Key::Left => EditorCommand::MoveLeft,
            Key::Right => EditorCommand::MoveRight,
            Key::Up => EditorCommand::MoveUp,
            Key::Down => EditorCommand::MoveDown,
            Key::Home => EditorCommand::MoveHome,
            Key::End => EditorCommand::MoveEnd,
            Key::Tab => EditorCommand::Indent,
            Key::ShiftTab => EditorCommand::Outdent,
            Key::Esc => EditorCommand::Escape,
            Key::Ctrl('z') => EditorCommand::Undo,
            Key::Ctrl('y' | 'r') => EditorCommand::Redo,
            Key::Ctrl('s') => EditorCommand::Save,
            Key::Ctrl(_) => EditorCommand::Noop,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_keys() {
        assert_eq!(
            Keymap::map(Key::Char('a'), false, VimMode::Normal),
            EditorCommand::Insert('a')
        );
        assert_eq!(
            Keymap::map(Key::Enter, false, VimMode::Normal),
            EditorCommand::Newline
        );
        assert_eq!(
            Keymap::map(Key::ShiftTab, false, VimMode::Normal),
            EditorCommand::Outdent
        );
        assert_eq!(
            Keymap::map(Key::Ctrl('s'), false, VimMode::Normal),
            EditorCommand::Save
        );
        assert_eq!(
            Keymap::map(Key::Ctrl('z'), false, VimMode::Normal),
            EditorCommand::Undo
        );
        assert_eq!(
            Keymap::map(Key::Ctrl('y'), false, VimMode::Normal),
            EditorCommand::Redo
        );
        assert_eq!(
            Keymap::map(Key::Ctrl('q'), false, VimMode::Normal),
            EditorCommand::Noop
        );
    }

    #[test]
    fn vim_normal_mode_defers_to_vim() {
        assert_eq!(
            Keymap::map(Key::Char('i'), true, VimMode::Normal),
            EditorCommand::Noop
        );
        assert_eq!(
            Keymap::map(Key::Esc, true, VimMode::Normal),
            EditorCommand::Escape
        );
        assert_eq!(
            Keymap::map(Key::Char('x'), true, VimMode::Insert),
            EditorCommand::Insert('x')
        );
    }
}
