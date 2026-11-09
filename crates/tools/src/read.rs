// SPDX-License-Identifier: AGPL-3.0-or-later
//! `read` tool: numbered file contents.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Tool, ToolContext, ToolError, ToolOutput, parse_input, paths::resolve_path};

/// Reads a text file with line numbers.
pub struct ReadTool;

#[derive(Deserialize)]
struct ReadInput {
    path: String,
    offset: Option<usize>,
    limit: Option<usize>,
}

const DEFAULT_LIMIT: usize = 2000;

#[async_trait::async_trait]
impl Tool for ReadTool {
    fn name(&self) -> &str {
        "read"
    }

    fn description(&self) -> &str {
        "Read a text file from the project, returning numbered lines."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "File path relative to the project root." },
                "offset": { "type": "integer", "minimum": 1, "description": "First line to return (1-based). Defaults to 1." },
                "limit": { "type": "integer", "minimum": 1, "description": "Maximum lines to return. Defaults to 2000." }
            },
            "required": ["path"]
        })
    }

    async fn execute(&self, ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let input: ReadInput = parse_input(input)?;
        let resolved = resolve_path(&ctx.root, &input.path)?;

        let metadata = tokio::fs::metadata(&resolved).await.map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                ToolError::NotFound(format!("file not found: {}", input.path))
            } else {
                ToolError::Io(error)
            }
        })?;
        if !metadata.is_file() {
            return Err(ToolError::NotFound(format!("not a file: {}", input.path)));
        }

        let bytes = tokio::fs::read(&resolved).await?;
        if bytes.contains(&0) {
            return Err(ToolError::InvalidInput(format!(
                "cannot read binary file: {}",
                input.path
            )));
        }
        let content = String::from_utf8_lossy(&bytes);

        let offset = input.offset.unwrap_or(1).max(1);
        let start = offset - 1;
        let limit = input.limit.unwrap_or(DEFAULT_LIMIT);
        let all_lines: Vec<&str> = content.lines().collect();
        let selected: Vec<&str> = all_lines.iter().skip(start).take(limit).copied().collect();
        let truncated = start + selected.len() < all_lines.len();

        let output = selected
            .iter()
            .enumerate()
            .map(|(index, line)| format!("{}\t{line}", start + index + 1))
            .collect::<Vec<_>>()
            .join("\n");

        Ok(ToolOutput {
            output,
            is_error: false,
            metadata: Some(json!({
                "path": input.path,
                "lines": selected.len(),
                "total_lines": all_lines.len(),
                "truncated": truncated,
            })),
        })
    }
}
