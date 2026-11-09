// SPDX-License-Identifier: AGPL-3.0-or-later
//! Optional agent tools exposing hover, go-to-definition and references.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use serde::Deserialize;
use serde_json::{Value, json};

use smutje_tools::{Tool, ToolContext, ToolError, ToolOutput};

use crate::{Location, LspError, LspManager};

/// Creates the `lsp_hover`, `lsp_definition` and `lsp_references` tools.
#[must_use]
pub fn language_tools(manager: Arc<LspManager>) -> Vec<Arc<dyn Tool>> {
    vec![
        Arc::new(LspHoverTool {
            manager: Arc::clone(&manager),
        }),
        Arc::new(LspDefinitionTool {
            manager: Arc::clone(&manager),
        }),
        Arc::new(LspReferencesTool { manager }),
    ]
}

struct LspHoverTool {
    manager: Arc<LspManager>,
}

struct LspDefinitionTool {
    manager: Arc<LspManager>,
}

struct LspReferencesTool {
    manager: Arc<LspManager>,
}

#[derive(Deserialize)]
struct PositionInput {
    path: String,
    line: u32,
    character: u32,
}

#[async_trait::async_trait]
impl Tool for LspHoverTool {
    fn name(&self) -> &str {
        "lsp_hover"
    }

    fn description(&self) -> &str {
        "Show type and documentation information at a file position using the language server."
    }

    fn input_schema(&self) -> Value {
        position_schema()
    }

    async fn execute(&self, ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let (path, line, character) = parse_position(&ctx.root, input)?;
        let text = self
            .manager
            .hover(&path, line, character)
            .await
            .map_err(tool_error)?;
        Ok(ToolOutput::ok(text))
    }
}

#[async_trait::async_trait]
impl Tool for LspDefinitionTool {
    fn name(&self) -> &str {
        "lsp_definition"
    }

    fn description(&self) -> &str {
        "Find the definition of the symbol at a file position using the language server."
    }

    fn input_schema(&self) -> Value {
        position_schema()
    }

    async fn execute(&self, ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let (path, line, character) = parse_position(&ctx.root, input)?;
        let locations = self
            .manager
            .definition(&path, line, character)
            .await
            .map_err(tool_error)?;
        Ok(ToolOutput::ok(format_locations(&locations)))
    }
}

#[async_trait::async_trait]
impl Tool for LspReferencesTool {
    fn name(&self) -> &str {
        "lsp_references"
    }

    fn description(&self) -> &str {
        "Find references to the symbol at a file position using the language server."
    }

    fn input_schema(&self) -> Value {
        position_schema()
    }

    async fn execute(&self, ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let (path, line, character) = parse_position(&ctx.root, input)?;
        let locations = self
            .manager
            .references(&path, line, character)
            .await
            .map_err(tool_error)?;
        Ok(ToolOutput::ok(format_locations(&locations)))
    }
}

fn position_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "path": {
                "type": "string",
                "description": "File path relative to the project root."
            },
            "line": {
                "type": "integer",
                "minimum": 1,
                "description": "Line number (1-based)."
            },
            "character": {
                "type": "integer",
                "minimum": 1,
                "description": "Character offset on the line (1-based)."
            }
        },
        "required": ["path", "line", "character"]
    })
}

fn parse_position(root: &Path, input: Value) -> Result<(PathBuf, u32, u32), ToolError> {
    let input: PositionInput = serde_json::from_value(input)
        .map_err(|error| ToolError::InvalidInput(format!("invalid input: {error}")))?;
    if input.line == 0 || input.character == 0 {
        return Err(ToolError::InvalidInput(
            "line and character are 1-based and must be at least 1".to_owned(),
        ));
    }

    let path = resolve_tool_path(root, &input.path)?;
    Ok((path, input.line, input.character))
}

fn resolve_tool_path(root: &Path, path: &str) -> Result<PathBuf, ToolError> {
    let canonical_root = root.canonicalize()?;
    let requested = Path::new(path);
    let candidate = if requested.is_absolute() {
        requested.to_path_buf()
    } else {
        canonical_root.join(requested)
    };

    let canonical = candidate.canonicalize().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            ToolError::NotFound(format!("file not found: {path}"))
        } else {
            ToolError::Io(error)
        }
    })?;

    if !canonical.starts_with(&canonical_root) {
        return Err(ToolError::InvalidInput(format!(
            "path escapes the project root: {path}"
        )));
    }

    Ok(canonical)
}

fn format_locations(locations: &[Location]) -> String {
    locations
        .iter()
        .map(|location| {
            format!(
                "{}:{}:{}",
                location.path.display(),
                location.line,
                location.column
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn tool_error(error: LspError) -> ToolError {
    ToolError::Other(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_tools_have_stable_names_and_schemas() {
        let manager = LspManager::new("/tmp", Vec::new());
        let tools = language_tools(manager);
        let names: Vec<String> = tools.iter().map(|tool| tool.name().to_owned()).collect();

        assert_eq!(names, vec!["lsp_hover", "lsp_definition", "lsp_references"]);

        for tool in &tools {
            assert!(!tool.description().is_empty());
            let schema = tool.input_schema();
            assert_eq!(schema["type"], "object");
            assert_eq!(schema["required"], json!(["path", "line", "character"]));
            assert_eq!(schema["properties"]["line"]["minimum"], 1);
        }
    }

    #[test]
    fn formats_locations_one_per_line() {
        let locations = vec![
            Location {
                path: PathBuf::from("/tmp/a.rs"),
                line: 3,
                column: 5,
            },
            Location {
                path: PathBuf::from("/tmp/b.rs"),
                line: 1,
                column: 1,
            },
        ];

        assert_eq!(format_locations(&locations), "/tmp/a.rs:3:5\n/tmp/b.rs:1:1");
        assert_eq!(format_locations(&[]), "");
    }
}
