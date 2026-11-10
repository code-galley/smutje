// SPDX-License-Identifier: AGPL-3.0-or-later
//! Selections and multi-cursor sets.
//!
//! A selection is a pair of character offsets. `anchor` is the fixed end and
//! `head` is the end that moves, which is what an editor needs to render a
//! caret and to grow or shrink a selection while dragging.

use std::ops::Range;

/// A single selection, stored as character offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Selection {
    /// Fixed end of the selection.
    pub anchor: usize,
    /// Moving end of the selection (drawn as the caret).
    pub head: usize,
}

impl Selection {
    /// Creates a collapsed selection (a caret) at `pos`.
    pub fn caret(pos: usize) -> Self {
        Self {
            anchor: pos,
            head: pos,
        }
    }

    /// Creates a selection from `anchor` to `head`, in either direction.
    pub fn new(anchor: usize, head: usize) -> Self {
        Self { anchor, head }
    }

    /// Returns the selected range, normalized so start <= end.
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    /// Returns whether the selection is collapsed.
    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }
}

/// A set of selections with one primary selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorSet {
    selections: Vec<Selection>,
    primary: usize,
}

impl Default for CursorSet {
    fn default() -> Self {
        Self::single(0)
    }
}

impl CursorSet {
    /// Creates a set with one caret at `pos`.
    pub fn single(pos: usize) -> Self {
        Self {
            selections: vec![Selection::caret(pos)],
            primary: 0,
        }
    }

    /// Creates a set from an explicit list of selections.
    ///
    /// An empty list becomes a single caret at offset zero so that callers can
    /// never end up with a cursor set that renders nothing.
    pub fn from_selections(selections: Vec<Selection>) -> Self {
        if selections.is_empty() {
            return Self::single(0);
        }
        Self {
            selections,
            primary: 0,
        }
    }

    /// Returns all selections.
    pub fn selections(&self) -> &[Selection] {
        &self.selections
    }

    /// Returns all selections mutably.
    pub fn selections_mut(&mut self) -> &mut [Selection] {
        &mut self.selections
    }

    /// Returns the primary selection.
    pub fn primary(&self) -> Selection {
        self.selections[self.primary]
    }

    /// Returns the primary selection mutably.
    pub fn primary_mut(&mut self) -> &mut Selection {
        &mut self.selections[self.primary]
    }

    /// Returns the primary selection's index.
    pub fn primary_index(&self) -> usize {
        self.primary
    }

    /// Adds a selection and makes it primary.
    pub fn add(&mut self, selection: Selection) {
        self.selections.push(selection);
        self.primary = self.selections.len() - 1;
    }

    /// Keeps only the primary selection.
    pub fn collapse_to_primary(&mut self) {
        let primary = self.selections[self.primary];
        self.selections.clear();
        self.selections.push(primary);
        self.primary = 0;
    }

    /// Adjusts every selection after `inserted` characters were inserted at
    /// `delta_before`.
    ///
    /// A position at the insertion point moves to the end of the inserted text,
    /// which is what a caret does while typing.
    pub fn apply_insert(&mut self, delta_before: usize, inserted: usize) {
        for selection in &mut self.selections {
            if selection.anchor >= delta_before {
                selection.anchor += inserted;
            }
            if selection.head >= delta_before {
                selection.head += inserted;
            }
        }
    }

    /// Adjusts every selection after `removed` characters were deleted at
    /// `start`.
    pub fn apply_delete(&mut self, start: usize, removed: usize) {
        let end = start + removed;
        for selection in &mut self.selections {
            selection.anchor = map_deleted(selection.anchor, start, end);
            selection.head = map_deleted(selection.head, start, end);
        }
    }

    /// Adjusts every selection after `range` was replaced by `inserted` chars.
    pub fn apply_replace(&mut self, range: Range<usize>, inserted: usize) {
        let start = range.start.min(range.end);
        let end = range.end.max(range.start);
        let removed = end - start;
        for selection in &mut self.selections {
            selection.anchor = map_replaced(selection.anchor, start, end, removed, inserted);
            selection.head = map_replaced(selection.head, start, end, removed, inserted);
        }
    }

    /// Removes duplicate selections.
    ///
    /// Without ordering guarantees two selections can end up on the same
    /// position after an edit; the editor then draws two carets on one spot.
    pub fn dedup(&mut self) {
        let primary = self.selections[self.primary];
        let mut unique: Vec<Selection> = Vec::with_capacity(self.selections.len());
        for selection in &self.selections {
            if !unique.contains(selection) {
                unique.push(*selection);
            }
        }
        self.selections = unique;
        self.primary = self
            .selections
            .iter()
            .position(|selection| *selection == primary)
            .unwrap_or(0);
    }
}

fn map_deleted(pos: usize, start: usize, end: usize) -> usize {
    if pos <= start {
        pos
    } else if pos >= end {
        pos - (end - start)
    } else {
        start
    }
}

fn map_replaced(pos: usize, start: usize, end: usize, removed: usize, inserted: usize) -> usize {
    if pos <= start {
        pos
    } else if pos >= end {
        pos - removed + inserted
    } else {
        start + inserted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_range_and_empty() {
        let caret = Selection::caret(4);
        assert!(caret.is_empty());
        assert_eq!(caret.range(), 4..4);

        let forward = Selection::new(2, 6);
        assert!(!forward.is_empty());
        assert_eq!(forward.range(), 2..6);

        let backward = Selection::new(6, 2);
        assert_eq!(backward.range(), 2..6);
    }

    #[test]
    fn cursor_set_add_and_collapse() {
        let mut cursors = CursorSet::single(1);
        assert_eq!(cursors.selections().len(), 1);
        assert_eq!(cursors.primary(), Selection::caret(1));

        cursors.add(Selection::new(3, 5));
        assert_eq!(cursors.selections().len(), 2);
        assert_eq!(cursors.primary(), Selection::new(3, 5));

        cursors.collapse_to_primary();
        assert_eq!(cursors.selections(), &[Selection::new(3, 5)]);
        assert_eq!(cursors.primary_index(), 0);
    }

    #[test]
    fn apply_insert_shifts_positions() {
        let mut cursors = CursorSet::from_selections(vec![
            Selection::caret(0),
            Selection::caret(3),
            Selection::new(5, 8),
        ]);
        cursors.apply_insert(3, 2);
        assert_eq!(
            cursors.selections(),
            &[
                Selection::caret(0),
                Selection::caret(5),
                Selection::new(7, 10),
            ]
        );

        // Typing at a caret moves it past the inserted text.
        let mut typing = CursorSet::single(4);
        typing.apply_insert(4, 1);
        assert_eq!(typing.primary(), Selection::caret(5));
    }

    #[test]
    fn apply_delete_and_replace_clamp() {
        let mut cursors = CursorSet::from_selections(vec![
            Selection::caret(1),
            Selection::caret(4),
            Selection::caret(6),
        ]);
        cursors.apply_delete(3, 3);
        assert_eq!(
            cursors.selections(),
            &[
                Selection::caret(1),
                Selection::caret(3),
                Selection::caret(3)
            ]
        );

        let mut replaced = CursorSet::from_selections(vec![
            Selection::caret(1),
            Selection::caret(5),
            Selection::new(0, 9),
        ]);
        replaced.apply_replace(2..8, 1);
        assert_eq!(
            replaced.selections(),
            &[
                Selection::caret(1),
                Selection::caret(3),
                Selection::new(0, 4),
            ]
        );
    }

    #[test]
    fn dedup_keeps_primary() {
        let mut cursors = CursorSet::from_selections(vec![
            Selection::caret(2),
            Selection::caret(2),
            Selection::caret(7),
        ]);
        cursors.add(Selection::caret(2));
        cursors.dedup();
        assert_eq!(
            cursors.selections(),
            &[Selection::caret(2), Selection::caret(7)]
        );
        assert_eq!(cursors.primary(), Selection::caret(2));
    }

    #[test]
    fn empty_input_still_has_a_caret() {
        let cursors = CursorSet::from_selections(Vec::new());
        assert_eq!(cursors.selections(), &[Selection::caret(0)]);
    }
}
