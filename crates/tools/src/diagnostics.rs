// SPDX-License-Identifier: AGPL-3.0-or-later
//! Diagnostics reported by language servers.
//!
//! The trait lives in `smutje-tools` so the agent can consume diagnostics
//! without depending on the LSP crate (and the LSP crate can depend on tools to
//! expose language-server tools).

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// Severity of a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticSeverity {
    /// Compilation or type error.
    Error,
    /// Warning.
    Warning,
    /// Informational message.
    Information,
    /// Hint or suggestion.
    Hint,
}

impl DiagnosticSeverity {
    /// Parses the numeric LSP severity (1=error .. 4=hint).
    #[must_use]
    pub const fn from_lsp(value: i64) -> Self {
        match value {
            1 => Self::Error,
            2 => Self::Warning,
            3 => Self::Information,
            _ => Self::Hint,
        }
    }
}

impl std::fmt::Display for DiagnosticSeverity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let label = match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Information => "info",
            Self::Hint => "hint",
        };
        f.write_str(label)
    }
}

/// One diagnostic for a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDiagnostic {
    /// Absolute path.
    pub path: PathBuf,
    /// 1-based line.
    pub line: u32,
    /// 1-based column.
    pub column: u32,
    /// Severity.
    pub severity: DiagnosticSeverity,
    /// Message text.
    pub message: String,
    /// Reporting server or tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Diagnostic code, when the server provides one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

impl FileDiagnostic {
    /// Whether this is an error.
    #[must_use]
    pub const fn is_error(&self) -> bool {
        matches!(self.severity, DiagnosticSeverity::Error)
    }
}

impl std::fmt::Display for FileDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}:{}: {}: {}",
            self.path.display(),
            self.line,
            self.column,
            self.severity,
            self.message
        )?;
        if let Some(source) = &self.source {
            write!(f, " [{source}")?;
            if let Some(code) = &self.code {
                write!(f, " {code}")?;
            }
            f.write_str("]")?;
        }
        Ok(())
    }
}

/// Provides diagnostics for a file after it changes.
#[async_trait]
pub trait DiagnosticsProvider: Send + Sync {
    /// Returns diagnostics for `path` with the given content. Implementations
    /// may return an empty list when no language server is available or still
    /// warming up.
    async fn diagnostics_for(&self, path: &Path, content: &str) -> Vec<FileDiagnostic>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_mapping_and_display() {
        assert_eq!(DiagnosticSeverity::from_lsp(1), DiagnosticSeverity::Error);
        assert_eq!(DiagnosticSeverity::from_lsp(4), DiagnosticSeverity::Hint);
        let diagnostic = FileDiagnostic {
            path: PathBuf::from("/tmp/a.rs"),
            line: 3,
            column: 9,
            severity: DiagnosticSeverity::Error,
            message: "mismatched types".into(),
            source: Some("rust-analyzer".into()),
            code: Some("E0308".into()),
        };
        assert!(diagnostic.is_error());
        assert_eq!(
            diagnostic.to_string(),
            "/tmp/a.rs:3:9: error: mismatched types [rust-analyzer E0308]"
        );
    }
}
