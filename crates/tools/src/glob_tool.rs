// SPDX-License-Identifier: AGPL-3.0-or-later
//! `glob` tool: find files by glob pattern.

use std::path::Path;

use globset::Glob;
use ignore::WalkBuilder;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Tool, ToolContext, ToolError, ToolOutput, parse_input, paths::resolve_path};

/// Finds files matching a glob under a directory.
pub struct GlobTool;

#[derive(Deserialize)]
struct GlobInput {
    pattern: String,
    path: Option<String>,
}

const LIMIT: usize = 200;

#[async_trait::async_trait]
impl Tool for GlobTool {
    fn name(&self) -> &str {
        "glob"
    }

    fn description(&self) -> &str {
        "Find files by glob pattern, respecting .gitignore."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "pattern": { "type": "string", "description": "Glob pattern such as **/*.rs." },
                "path": { "type": "string", "description": "Directory to search relative to the project root. Defaults to the root." }
            },
            "required": ["pattern"]
        })
    }

    async fn execute(&self, ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let input: GlobInput = parse_input(input)?;
        let path = input.path.unwrap_or_else(|| ".".to_owned());
        let base = resolve_path(&ctx.root, &path)?;
        let matcher = Glob::new(&input.pattern)
            .map_err(|error| ToolError::InvalidInput(format!("invalid glob: {error}")))?
            .compile_matcher();

        let root = ctx.root.clone();
        let base_for_walk = base.clone();
        let mut matches =
            tokio::task::spawn_blocking(move || find_matches(&base_for_walk, &root, &matcher))
                .await
                .map_err(|error| ToolError::Other(error.to_string()))?;
        matches.sort();

        let truncated = matches.len() > LIMIT;
        matches.truncate(LIMIT);

        Ok(ToolOutput {
            output: matches.join("\n"),
            is_error: false,
            metadata: Some(json!({
                "pattern": input.pattern,
                "count": matches.len(),
                "truncated": truncated,
            })),
        })
    }
}

fn find_matches(base: &Path, root: &Path, matcher: &globset::GlobMatcher) -> Vec<String> {
    let mut matches = Vec::new();
    let walker = WalkBuilder::new(base)
        .hidden(true)
        .require_git(false)
        .build();

    for result in walker {
        let Ok(entry) = result else {
            continue;
        };
        if !entry
            .file_type()
            .is_some_and(|file_type| file_type.is_file())
        {
            continue;
        }

        let relative_to_base = entry
            .path()
            .strip_prefix(base)
            .unwrap_or_else(|_| entry.path());
        let candidate = relative_to_base.to_string_lossy().replace('\\', "/");
        if !matcher.is_match(candidate.as_str()) {
            continue;
        }

        let display = entry
            .path()
            .strip_prefix(root)
            .unwrap_or_else(|_| entry.path())
            .to_string_lossy()
            .replace('\\', "/");
        matches.push(display);

        if matches.len() > LIMIT {
            break;
        }
    }

    matches
}
