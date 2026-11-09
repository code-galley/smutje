// SPDX-License-Identifier: AGPL-3.0-or-later
//! `list` tool: directory entries, respecting ignore rules.

use std::path::Path;

use ignore::WalkBuilder;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Tool, ToolContext, ToolError, ToolOutput, parse_input, paths::resolve_path};

/// Lists a directory, one entry per line.
pub struct ListTool;

#[derive(Deserialize)]
struct ListInput {
    path: Option<String>,
}

const LIMIT: usize = 500;

#[async_trait::async_trait]
impl Tool for ListTool {
    fn name(&self) -> &str {
        "list"
    }

    fn description(&self) -> &str {
        "List directory entries, respecting .gitignore."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "path": { "type": "string", "description": "Directory path relative to the project root. Defaults to the root." }
            }
        })
    }

    async fn execute(&self, ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let input: ListInput = parse_input(input)?;
        let path = input.path.unwrap_or_else(|| ".".to_owned());
        let resolved = resolve_path(&ctx.root, &path)?;

        let metadata = tokio::fs::metadata(&resolved).await.map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                ToolError::NotFound(format!("directory not found: {path}"))
            } else {
                ToolError::Io(error)
            }
        })?;
        if !metadata.is_dir() {
            return Err(ToolError::NotFound(format!("not a directory: {path}")));
        }

        let base = resolved.clone();
        let mut entries = tokio::task::spawn_blocking(move || collect_entries(&base))
            .await
            .map_err(|error| ToolError::Other(error.to_string()))?;
        entries.sort_by(|left, right| left.0.cmp(&right.0));

        let truncated = entries.len() > LIMIT;
        entries.truncate(LIMIT);

        let output = entries
            .iter()
            .map(|(name, is_dir)| format!("{} {name}", if *is_dir { "dir" } else { "file" }))
            .collect::<Vec<_>>()
            .join("\n");

        Ok(ToolOutput {
            output,
            is_error: false,
            metadata: Some(json!({
                "path": path,
                "count": entries.len(),
                "truncated": truncated,
            })),
        })
    }
}

fn collect_entries(base: &Path) -> Vec<(String, bool)> {
    let mut entries = Vec::new();
    let walker = WalkBuilder::new(base)
        .max_depth(Some(1))
        .hidden(false)
        .require_git(false)
        .filter_entry(|entry| !matches!(entry.file_name().to_str(), Some(".jj" | ".git")))
        .build();

    for result in walker {
        let Ok(entry) = result else {
            continue;
        };
        if entry.depth() == 0 {
            continue;
        }
        let Some(name) = entry.path().file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name == ".git" {
            continue;
        }
        let is_dir = entry
            .file_type()
            .is_some_and(|file_type| file_type.is_dir());
        entries.push((name.to_owned(), is_dir));
    }

    entries
}
