// SPDX-License-Identifier: AGPL-3.0-or-later
//! Open documents (editor tabs).
//!
//! The store owns buffers, languages, and cursor sets for the open tabs. It does
//! not touch the filesystem: open with text the caller loaded, and save by
//! asking the active buffer for its text.

use std::path::{Path, PathBuf};

use crate::buffer::Buffer;
use crate::cursor::CursorSet;
use crate::language::Language;

/// One open document.
#[derive(Debug)]
pub struct OpenDocument {
    /// The text buffer.
    pub buffer: Buffer,
    /// Detected language, used for highlighting and language servers.
    pub language: Language,
    /// Selections for this document.
    pub selections: CursorSet,
}

impl OpenDocument {
    /// Creates an open document from `path` and `text`.
    pub fn new(path: impl Into<PathBuf>, text: &str) -> Self {
        let buffer = Buffer::open(path, text);
        let language = buffer.path().map_or(Language::Other, Language::from_path);
        Self {
            buffer,
            language,
            selections: CursorSet::default(),
        }
    }
}

/// All open documents and the active tab.
#[derive(Debug)]
pub struct EditorStore {
    documents: Vec<OpenDocument>,
    active: usize,
}

impl Default for EditorStore {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorStore {
    /// Creates an empty store.
    pub fn new() -> Self {
        Self {
            documents: Vec::new(),
            active: 0,
        }
    }

    /// Opens `path`, or focuses it when it is already open.
    ///
    /// Returns the document's index. Opening an already-open path does not
    /// reload it; use [`EditorStore::reload`] for that.
    pub fn open(&mut self, path: impl Into<PathBuf>, text: &str) -> usize {
        let path = path.into();
        if let Some(index) = self.index_of(&path) {
            self.active = index;
            return index;
        }
        self.documents.push(OpenDocument::new(path, text));
        self.active = self.documents.len() - 1;
        self.active
    }

    /// Closes the document for `path`. Returns whether it was open.
    pub fn close(&mut self, path: &Path) -> bool {
        let Some(index) = self.index_of(path) else {
            return false;
        };
        self.documents.remove(index);
        if self.documents.is_empty() {
            self.active = 0;
        } else if index < self.active {
            self.active -= 1;
        } else if index == self.active {
            self.active = self.active.min(self.documents.len() - 1);
        }
        true
    }

    /// Returns the active document.
    pub fn active(&self) -> Option<&OpenDocument> {
        self.documents.get(self.active)
    }

    /// Returns the active document mutably.
    pub fn active_mut(&mut self) -> Option<&mut OpenDocument> {
        self.documents.get_mut(self.active)
    }

    /// Returns the index of the active document.
    pub fn active_index(&self) -> usize {
        self.active
    }

    /// Returns the paths of all open documents, in tab order.
    pub fn paths(&self) -> Vec<&Path> {
        self.documents
            .iter()
            .filter_map(|document| document.buffer.path())
            .collect()
    }

    /// Focuses the document for `path`. Returns whether it was open.
    pub fn set_active(&mut self, path: &Path) -> bool {
        match self.index_of(path) {
            Some(index) => {
                self.active = index;
                true
            }
            None => false,
        }
    }

    /// Replaces the text of an open document from an external source.
    ///
    /// Returns whether the text actually changed; an unchanged reload keeps the
    /// buffer's undo history, cursors, and version untouched.
    pub fn reload(&mut self, path: &Path, text: &str) -> bool {
        let Some(index) = self.index_of(path) else {
            return false;
        };
        let buffer = &mut self.documents[index].buffer;
        if buffer.text() == text {
            return false;
        }
        buffer.set_text(text);
        true
    }

    /// Returns the document for `path`.
    pub fn get(&self, path: &Path) -> Option<&OpenDocument> {
        self.index_of(path)
            .and_then(|index| self.documents.get(index))
    }

    /// Returns the document for `path` mutably.
    pub fn get_mut(&mut self, path: &Path) -> Option<&mut OpenDocument> {
        self.index_of(path)
            .and_then(|index| self.documents.get_mut(index))
    }

    /// Number of open documents.
    pub fn len(&self) -> usize {
        self.documents.len()
    }

    /// Whether no document is open.
    pub fn is_empty(&self) -> bool {
        self.documents.is_empty()
    }

    fn index_of(&self, path: &Path) -> Option<usize> {
        self.documents
            .iter()
            .position(|document| document.buffer.path() == Some(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_and_focuses_documents() {
        let mut store = EditorStore::new();
        assert!(store.is_empty());
        assert!(store.active().is_none());

        let first = store.open("src/main.rs", "fn main() {}\n");
        assert_eq!(first, 0);
        assert_eq!(store.len(), 1);
        assert_eq!(store.active_index(), 0);
        assert_eq!(store.active().map(|doc| doc.language), Some(Language::Rust));
        assert_eq!(
            store.active().and_then(|doc| doc.buffer.path()),
            Some(Path::new("src/main.rs"))
        );

        let second = store.open("notes.txt", "hello\n");
        assert_eq!(second, 1);
        assert_eq!(store.active_index(), 1);
        assert_eq!(
            store.active().map(|doc| doc.language),
            Some(Language::Other)
        );

        // Opening again focuses instead of duplicating.
        assert_eq!(store.open("src/main.rs", "ignored"), 0);
        assert_eq!(store.len(), 2);
        assert_eq!(store.active_index(), 0);
        assert_eq!(
            store.active().map(|doc| doc.buffer.text()),
            Some("fn main() {}\n".to_string())
        );

        assert_eq!(
            store.paths(),
            vec![Path::new("src/main.rs"), Path::new("notes.txt")]
        );
    }

    #[test]
    fn closes_and_keeps_active_in_range() {
        let mut store = EditorStore::new();
        store.open("a.rs", "");
        store.open("b.rs", "");
        store.open("c.rs", "");
        assert_eq!(store.active_index(), 2);

        assert!(store.close(Path::new("c.rs")));
        assert_eq!(store.len(), 2);
        assert_eq!(store.active_index(), 1);

        assert!(store.close(Path::new("a.rs")));
        assert_eq!(store.active_index(), 0);
        assert_eq!(
            store.active().and_then(|doc| doc.buffer.path()),
            Some(Path::new("b.rs"))
        );

        assert!(!store.close(Path::new("missing.rs")));
        assert!(store.close(Path::new("b.rs")));
        assert!(store.is_empty());
        assert_eq!(store.active_index(), 0);
    }

    #[test]
    fn set_active_and_reload() {
        let mut store = EditorStore::new();
        store.open("a.rs", "a");
        store.open("b.rs", "b");

        assert!(store.set_active(Path::new("a.rs")));
        assert_eq!(store.active_index(), 0);
        assert!(!store.set_active(Path::new("nope.rs")));
        assert_eq!(store.active_index(), 0);

        assert!(store.reload(Path::new("a.rs"), "changed"));
        assert_eq!(
            store.get(Path::new("a.rs")).map(|doc| doc.buffer.text()),
            Some("changed".to_string())
        );
        assert!(!store.reload(Path::new("a.rs"), "changed"));
        assert!(!store.reload(Path::new("nope.rs"), "x"));
    }

    #[test]
    fn reload_clears_dirty_state() {
        let mut store = EditorStore::new();
        store.open("a.rs", "original");
        if let Some(document) = store.active_mut() {
            document.buffer.insert(0, "dirty ");
            assert!(document.buffer.is_dirty());
        }
        assert!(store.reload(Path::new("a.rs"), "reloaded"));
        assert!(!store.active().is_some_and(|doc| doc.buffer.is_dirty()));

        // Cursors stay put across a reload only if the caller revalidates; the
        // store itself never edits them.
        assert!(store.active().is_some());
    }

    #[test]
    fn tempfile_paths_work() {
        let directory = tempfile::tempdir().expect("temp dir");
        let path = directory.path().join("main.rs");
        let mut store = EditorStore::new();
        store.open(path.clone(), "fn main() {}");
        assert_eq!(store.active().map(|doc| doc.language), Some(Language::Rust));
        assert_eq!(store.paths(), vec![path.as_path()]);
    }
}
