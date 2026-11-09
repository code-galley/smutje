// SPDX-License-Identifier: AGPL-3.0-or-later
//! `write` tool: create or overwrite a file.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Tool, ToolContext, ToolError, ToolOutput, parse_input, paths::resolve_path};

/// Writes a file, creating parent directories as needed.
pub struct WriteTool;

#[derive(Deserialize)]
struct WriteInput {
    path: String,
    content: String,
}

#[async_trait::async_trait]
impl Tool for WriteTool {
    fn name(&self) -> &str {
        "write"
    }

    fn description(&self) -> &str {
        "Create or overwrite a file with the given contents."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "File path relative to the project root." },
                "content": { "type": "string", "description": "Full contents to write." }
            },
            "required": ["path", "content"]
        })
    }

    async fn execute(&self, ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let input: WriteInput = parse_input(input)?;
        let resolved = resolve_path(&ctx.root, &input.path)?;

        if let Some(parent) = resolved.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(&resolved, input.content.as_bytes()).await?;

        let bytes = input.content.len();
        Ok(ToolOutput {
            output: format!("Wrote {bytes} bytes to {}", input.path),
            is_error: false,
            metadata: Some(json!({
                "path": input.path,
                "bytes": bytes,
            })),
        })
    }
}
