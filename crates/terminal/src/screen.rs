// SPDX-License-Identifier: AGPL-3.0-or-later
//! WASM-safe VT screen model built on `vt100`.

use std::num::NonZeroU16;

use vt100::Color;

/// Style and character of a single terminal cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellStyle {
    /// The cell's character (a space for an empty cell).
    pub ch: char,
    /// Foreground colour as RGB, or `None` for the terminal default.
    pub fg: Option<(u8, u8, u8)>,
    /// Background colour as RGB, or `None` for the terminal default.
    pub bg: Option<(u8, u8, u8)>,
    /// Bold attribute.
    pub bold: bool,
    /// Italic attribute.
    pub italic: bool,
    /// Underline attribute.
    pub underline: bool,
    /// Inverse attribute.
    pub inverse: bool,
}

/// Callback state collecting window-title escape sequences.
#[derive(Debug, Default)]
struct TitleCallbacks {
    title: Option<String>,
}

impl vt100::Callbacks for TitleCallbacks {
    fn set_window_title(&mut self, _screen: &mut vt100::Screen, title: &[u8]) {
        self.title = Some(String::from_utf8_lossy(title).into_owned());
    }
}

/// A VT screen that can be fed raw output and inspected cell by cell.
pub struct TerminalScreen {
    parser: vt100::Parser<TitleCallbacks>,
    dirty: bool,
}

impl TerminalScreen {
    /// Creates a screen with `cols` columns, `rows` rows, and `scrollback`
    /// history lines.
    #[must_use]
    pub fn new(cols: u16, rows: u16, scrollback: usize) -> Self {
        Self {
            parser: vt100::Parser::new_with_callbacks(
                non_zero(rows),
                non_zero(cols),
                scrollback,
                TitleCallbacks::default(),
            ),
            dirty: false,
        }
    }

    /// Feeds raw terminal bytes into the parser.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.parser.process(bytes);
        self.dirty = true;
    }

    /// Resizes the screen.
    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.parser
            .screen_mut()
            .set_size(non_zero(rows), non_zero(cols));
        self.dirty = true;
    }

    /// Number of columns.
    #[must_use]
    pub fn cols(&self) -> u16 {
        self.parser.screen().size().1.get()
    }

    /// Number of rows.
    #[must_use]
    pub fn rows(&self) -> u16 {
        self.parser.screen().size().0.get()
    }

    /// Cursor position as `(row, col)` in the visible viewport.
    #[must_use]
    pub fn cursor(&self) -> (u16, u16) {
        self.parser.screen().cursor_position()
    }

    /// Returns the cell at `(row, col)`, if it is inside the viewport.
    #[must_use]
    pub fn cell(&self, row: u16, col: u16) -> Option<CellStyle> {
        let cell = self.parser.screen().cell(row, col)?;
        Some(CellStyle {
            ch: cell.contents().chars().next().unwrap_or(' '),
            fg: map_color(cell.fgcolor()),
            bg: map_color(cell.bgcolor()),
            bold: cell.bold(),
            italic: cell.italic(),
            underline: cell.underline(),
            inverse: cell.inverse(),
        })
    }

    /// Returns the text of one row with trailing spaces removed.
    #[must_use]
    pub fn line_text(&self, row: u16) -> String {
        let mut line = String::new();
        for col in 0..self.cols() {
            let ch = self
                .parser
                .screen()
                .cell(row, col)
                .and_then(|cell| cell.contents().chars().next())
                .unwrap_or(' ');
            line.push(ch);
        }
        line.trim_end_matches(' ').to_owned()
    }

    /// Returns the visible viewport as newline-separated, space-trimmed text.
    #[must_use]
    pub fn contents(&self) -> String {
        (0..self.rows())
            .map(|row| self.line_text(row))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Returns the most recent window title set with an OSC sequence.
    #[must_use]
    pub fn title(&self) -> Option<String> {
        self.parser.callbacks().title.clone()
    }

    /// Returns whether the screen changed since the last call, clearing the
    /// flag.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// Number of lines currently held in scrollback.
    #[must_use]
    pub fn scrollback_len(&self) -> usize {
        self.parser.screen().scrollback_len()
    }
}

fn non_zero(value: u16) -> NonZeroU16 {
    NonZeroU16::new(value.max(1)).unwrap_or(NonZeroU16::MIN)
}

fn map_color(color: Color) -> Option<(u8, u8, u8)> {
    match color {
        Color::Default => None,
        Color::Idx(index) => Some(indexed_color(index)),
        Color::Rgb(r, g, b) => Some((r, g, b)),
    }
}

/// Maps an xterm 256-colour index to RGB.
fn indexed_color(index: u8) -> (u8, u8, u8) {
    const ANSI: [(u8, u8, u8); 16] = [
        (0, 0, 0),
        (128, 0, 0),
        (0, 128, 0),
        (128, 128, 0),
        (0, 0, 128),
        (128, 0, 128),
        (0, 128, 128),
        (192, 192, 192),
        (128, 128, 128),
        (255, 0, 0),
        (0, 255, 0),
        (255, 255, 0),
        (0, 0, 255),
        (255, 0, 255),
        (0, 255, 255),
        (255, 255, 255),
    ];
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];

    match index {
        0..=15 => ANSI[usize::from(index)],
        16..=231 => {
            let n = index - 16;
            let r = LEVELS[usize::from(n / 36)];
            let g = LEVELS[usize::from((n / 6) % 6)];
            let b = LEVELS[usize::from(n % 6)];
            (r, g, b)
        }
        232..=255 => {
            let level = 8 + 10 * (index - 232);
            (level, level, level)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_color_and_attributes() {
        let mut screen = TerminalScreen::new(20, 3, 0);
        screen.feed(b"\x1b[31mred\x1b[0m normal");

        let cell = screen.cell(0, 0).unwrap();
        assert_eq!(cell.ch, 'r');
        assert_eq!(cell.fg, Some((128, 0, 0)));
        assert!(!cell.bold);

        let reset = screen.cell(0, 3).unwrap();
        assert_eq!(reset.ch, ' ');
        assert_eq!(reset.fg, None);

        assert_eq!(screen.line_text(0), "red normal");
    }

    #[test]
    fn parses_truecolor_and_attributes() {
        let mut screen = TerminalScreen::new(10, 2, 0);
        screen.feed(b"\x1b[1;3;4;38;2;1;2;3;48;5;196mX");

        let cell = screen.cell(0, 0).unwrap();
        assert_eq!(cell.ch, 'X');
        assert_eq!(cell.fg, Some((1, 2, 3)));
        assert_eq!(cell.bg, Some((255, 0, 0)));
        assert!(cell.bold);
        assert!(cell.italic);
        assert!(cell.underline);
        assert!(!cell.inverse);
    }

    #[test]
    fn tracks_cursor_movement() {
        let mut screen = TerminalScreen::new(20, 5, 0);
        screen.feed(b"abc");
        assert_eq!(screen.cursor(), (0, 3));

        screen.feed(b"\x1b[2;3H");
        assert_eq!(screen.cursor(), (1, 2));
    }

    #[test]
    fn resizes_viewport() {
        let mut screen = TerminalScreen::new(20, 5, 0);
        assert_eq!((screen.cols(), screen.rows()), (20, 5));
        screen.resize(10, 4);
        assert_eq!((screen.cols(), screen.rows()), (10, 4));
    }

    #[test]
    fn captures_window_title() {
        let mut screen = TerminalScreen::new(20, 2, 0);
        screen.feed(b"\x1b]2;smutje terminal\x07");
        assert_eq!(screen.title().as_deref(), Some("smutje terminal"));
    }

    #[test]
    fn keeps_scrollback_history() {
        let mut screen = TerminalScreen::new(10, 3, 16);
        screen.feed(b"one\r\ntwo\r\nthree\r\nfour\r\nfive\r\n");
        assert!(screen.scrollback_len() >= 2);
        assert_eq!(screen.line_text(1), "five");
    }

    #[test]
    fn dirty_flag_clears_once() {
        let mut screen = TerminalScreen::new(10, 2, 0);
        assert!(!screen.take_dirty());
        screen.feed(b"x");
        assert!(screen.take_dirty());
        assert!(!screen.take_dirty());
    }

    #[test]
    fn indexed_palette_matches_xterm() {
        assert_eq!(indexed_color(0), (0, 0, 0));
        assert_eq!(indexed_color(9), (255, 0, 0));
        assert_eq!(indexed_color(16), (0, 0, 0));
        assert_eq!(indexed_color(196), (255, 0, 0));
        assert_eq!(indexed_color(232), (8, 8, 8));
        assert_eq!(indexed_color(255), (238, 238, 238));
    }
}
