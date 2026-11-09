// SPDX-License-Identifier: AGPL-3.0-or-later
//! `patch` tool: apply a unified diff.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Tool, ToolContext, ToolError, ToolOutput, parse_input, paths::resolve_path};

/// Applies a unified diff to an existing file.
pub struct PatchTool;

#[derive(Deserialize)]
struct PatchInput {
    path: String,
    patch: String,
}

#[async_trait::async_trait]
impl Tool for PatchTool {
    fn name(&self) -> &str {
        "patch"
    }

    fn description(&self) -> &str {
        "Apply a unified diff to a file."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "File path relative to the project root." },
                "patch": { "type": "string", "description": "Unified diff to apply." }
            },
            "required": ["path", "patch"]
        })
    }

    async fn execute(&self, ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let input: PatchInput = parse_input(input)?;
        let resolved = resolve_path(&ctx.root, &input.path)?;
        let original = tokio::fs::read_to_string(&resolved).await?;

        let patch = diffy::Patch::from_str(&input.patch)
            .map_err(|error| ToolError::InvalidInput(format!("invalid patch: {error}")))?;
        let updated = diffy::apply(&original, &patch)
            .map_err(|error| ToolError::InvalidInput(format!("failed to apply patch: {error}")))?;

        tokio::fs::write(&resolved, updated.as_bytes()).await?;

        let (added, removed) = patch_counts(&input.patch);
        Ok(ToolOutput {
            output: format!("Applied patch to {}: +{added} -{removed}", input.path),
            is_error: false,
            metadata: Some(json!({
                "path": input.path,
                "added": added,
                "removed": removed,
            })),
        })
    }
}

fn patch_counts(patch: &str) -> (usize, usize) {
    let mut added = 0;
    let mut removed = 0;
    for line in patch.lines() {
        if line.starts_with("+++") || line.starts_with("---") {
            continue;
        }
        if line.starts_with('+') {
            added += 1;
        } else if line.starts_with('-') {
            removed += 1;
        }
    }
    (added, removed)
}
