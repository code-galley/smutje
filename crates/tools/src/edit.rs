// SPDX-License-Identifier: AGPL-3.0-or-later
//! `edit` tool: exact string replacement.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Tool, ToolContext, ToolError, ToolOutput, parse_input, paths::resolve_path};

/// Replaces a unique string in a file.
pub struct EditTool;

#[derive(Deserialize)]
struct EditInput {
    path: String,
    old_string: String,
    new_string: String,
    #[serde(default)]
    replace_all: bool,
}

#[async_trait::async_trait]
impl Tool for EditTool {
    fn name(&self) -> &str {
        "edit"
    }

    fn description(&self) -> &str {
        "Replace an exact string in a file. The string must occur exactly once unless replace_all is set."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "File path relative to the project root." },
                "old_string": { "type": "string", "description": "Exact text to replace." },
                "new_string": { "type": "string", "description": "Replacement text." },
                "replace_all": { "type": "boolean", "description": "Replace every occurrence instead of requiring a single match." }
            },
            "required": ["path", "old_string", "new_string"]
        })
    }

    async fn execute(&self, ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let input: EditInput = parse_input(input)?;
        if input.old_string.is_empty() {
            return Err(ToolError::InvalidInput(
                "old_string must not be empty".to_owned(),
            ));
        }

        let resolved = resolve_path(&ctx.root, &input.path)?;
        let original = tokio::fs::read_to_string(&resolved).await?;
        let count = original.matches(&input.old_string).count();

        if count == 0 {
            return Err(ToolError::NotFound(format!(
                "old_string not found in {}",
                input.path
            )));
        }
        if !input.replace_all && count != 1 {
            return Err(ToolError::InvalidInput(format!(
                "old_string matched {count} times in {}; pass replace_all or provide more context",
                input.path
            )));
        }

        let before_bytes = original.len();
        let updated = if input.replace_all {
            original
                .clone()
                .replace(&input.old_string, &input.new_string)
        } else {
            original
                .clone()
                .replacen(&input.old_string, &input.new_string, 1)
        };
        tokio::fs::write(&resolved, updated.as_bytes()).await?;

        let after_bytes = updated.len();
        let (added, removed) = crate::diff_counts(&original, &updated);
        Ok(ToolOutput {
            output: format!(
                "Replaced {count} occurrence(s) in {} (+{added} -{removed})",
                input.path
            ),
            is_error: false,
            metadata: Some(json!({
                "path": input.path,
                "replacements": count,
                "before_bytes": before_bytes,
                "after_bytes": after_bytes,
                "added": added,
                "removed": removed,
            })),
        })
    }
}
