// SPDX-License-Identifier: AGPL-3.0-or-later
//! `multiedit` tool: several exact replacements in one call.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Tool, ToolContext, ToolError, ToolOutput, parse_input, paths::resolve_path};

/// Applies multiple edits to one file sequentially.
pub struct MultiEditTool;

#[derive(Deserialize)]
struct MultiEditInput {
    #[serde(rename = "filePath", alias = "path", alias = "file_path")]
    file_path: String,
    edits: Vec<EditOperation>,
}

#[derive(Deserialize)]
struct EditOperation {
    old_string: String,
    new_string: String,
}

#[async_trait::async_trait]
impl Tool for MultiEditTool {
    fn name(&self) -> &str {
        "multiedit"
    }

    fn description(&self) -> &str {
        "Apply several exact string replacements to one file, in order."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "filePath": { "type": "string", "description": "File path relative to the project root." },
                "edits": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "old_string": { "type": "string" },
                            "new_string": { "type": "string" }
                        },
                        "required": ["old_string", "new_string"]
                    }
                }
            },
            "required": ["filePath", "edits"]
        })
    }

    async fn execute(&self, ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let input: MultiEditInput = parse_input(input)?;
        let resolved = resolve_path(&ctx.root, &input.file_path)?;
        let mut content = tokio::fs::read_to_string(&resolved).await?;

        for (index, edit) in input.edits.iter().enumerate() {
            if edit.old_string.is_empty() {
                return Err(ToolError::InvalidInput(format!(
                    "edit {} has an empty old_string",
                    index + 1
                )));
            }
            let matches = content.matches(&edit.old_string).count();
            if matches != 1 {
                return Err(ToolError::InvalidInput(format!(
                    "edit {} matched {matches} times in {}; each edit must match exactly once",
                    index + 1,
                    input.file_path
                )));
            }
            content = content.replacen(&edit.old_string, &edit.new_string, 1);
        }

        tokio::fs::write(&resolved, content.as_bytes()).await?;

        let count = input.edits.len();
        Ok(ToolOutput {
            output: format!("Applied {count} edit(s) to {}", input.file_path),
            is_error: false,
            metadata: Some(json!({
                "path": input.file_path,
                "edits": count,
            })),
        })
    }
}
