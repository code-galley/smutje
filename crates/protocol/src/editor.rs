// SPDX-License-Identifier: AGPL-3.0-or-later
//! Editor and language-service wire types.
//!
//! Positions are 0-based lines and UTF-16-free character offsets as used by
//! LSP; the client converts to its 1-based display coordinates.

use serde::{Deserialize, Serialize};

/// A position in a text document.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextPosition {
    /// Zero-based line.
    pub line: u32,
    /// Zero-based character offset within the line.
    pub character: u32,
}

/// A range in a text document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextRange {
    /// Start.
    pub start: TextPosition,
    /// End.
    pub end: TextPosition,
}

/// A text edit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextEdit {
    /// File the edit applies to; empty for single-file responses.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub path: String,
    /// Range replaced by `new_text`.
    pub range: TextRange,
    /// Replacement text.
    pub new_text: String,
}

/// A location in the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeLocation {
    /// Project-relative path.
    pub path: String,
    /// Zero-based position.
    pub position: TextPosition,
    /// Optional preview line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
}

/// Request body for completion, hover, definition, and references.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LspPositionRequest {
    /// Project-relative path.
    pub path: String,
    /// Current editor contents. When omitted the server reads the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Zero-based position.
    pub position: TextPosition,
}

/// One completion candidate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletionItem {
    /// Display label.
    pub label: String,
    /// LSP completion kind number, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<u32>,
    /// Short detail (type/signature).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Markdown/plain documentation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub documentation: Option<String>,
    /// Text inserted by the client.
    pub insert_text: String,
}

/// Severity of an editor diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditorSeverity {
    /// Error.
    Error,
    /// Warning.
    Warning,
    /// Information.
    Information,
    /// Hint.
    Hint,
}

/// One diagnostic for an open file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditorDiagnostic {
    /// Project-relative path.
    pub path: String,
    /// Range in the document.
    pub range: TextRange,
    /// Severity.
    pub severity: EditorSeverity,
    /// Message.
    pub message: String,
    /// Source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

/// Request body for diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticsRequest {
    /// Project-relative path.
    pub path: String,
    /// Current contents; omitted means read the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
}

/// Diagnostics response.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticsResponse {
    /// Diagnostics.
    pub items: Vec<EditorDiagnostic>,
}

/// Completion response.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletionResponse {
    /// Candidates.
    pub items: Vec<CompletionItem>,
    /// Whether the list is incomplete.
    #[serde(default)]
    pub is_incomplete: bool,
}

/// Hover response.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoverResponse {
    /// Rendered hover text.
    pub contents: String,
}

/// Definition/references response.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocationsResponse {
    /// Locations.
    pub locations: Vec<CodeLocation>,
}

/// Request body for rename.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenameRequest {
    /// Project-relative path.
    pub path: String,
    /// Current editor contents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Position of the symbol.
    pub position: TextPosition,
    /// New name.
    pub new_name: String,
}

/// Workspace edit response.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceEditResponse {
    /// Edits grouped by file.
    pub edits: Vec<TextEdit>,
}

/// Request body for formatting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatRequest {
    /// Project-relative path.
    pub path: String,
    /// Current editor contents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Tab size.
    #[serde(default = "default_tab_size")]
    pub tab_size: u32,
    /// Use spaces instead of tabs.
    #[serde(default = "default_true")]
    pub insert_spaces: bool,
}

fn default_tab_size() -> u32 {
    4
}

fn default_true() -> bool {
    true
}

impl Default for FormatRequest {
    fn default() -> Self {
        Self {
            path: String::new(),
            content: None,
            tab_size: default_tab_size(),
            insert_spaces: true,
        }
    }
}

/// Response to a format request.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatResponse {
    /// Edits to apply.
    pub edits: Vec<TextEdit>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_and_edits_round_trip() {
        let edit = TextEdit {
            path: "src/lib.rs".into(),
            range: TextRange {
                start: TextPosition {
                    line: 1,
                    character: 2,
                },
                end: TextPosition {
                    line: 1,
                    character: 5,
                },
            },
            new_text: "x".into(),
        };
        let json = serde_json::to_string(&edit).unwrap();
        let back: TextEdit = serde_json::from_str(&json).unwrap();
        assert_eq!(back, edit);
    }

    #[test]
    fn completion_defaults() {
        let response: CompletionResponse = serde_json::from_str(r#"{"items":[]}"#).unwrap();
        assert!(!response.is_incomplete);
    }
}
