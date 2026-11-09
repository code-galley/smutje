// SPDX-License-Identifier: AGPL-3.0-or-later
//! `grep` tool: regex search over project files.

use std::path::{Path, PathBuf};

use globset::{Glob, GlobMatcher};
use ignore::WalkBuilder;
use regex::Regex;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Tool, ToolContext, ToolError, ToolOutput, parse_input, paths::resolve_path};

/// Searches file contents with a regular expression.
pub struct GrepTool;

#[derive(Deserialize)]
struct GrepInput {
    pattern: String,
    path: Option<String>,
    include: Option<String>,
}

const LIMIT: usize = 200;
const BINARY_SNIFF_BYTES: usize = 8192;

#[async_trait::async_trait]
impl Tool for GrepTool {
    fn name(&self) -> &str {
        "grep"
    }

    fn description(&self) -> &str {
        "Search file contents with a regular expression, respecting .gitignore."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "pattern": { "type": "string", "description": "Regular expression to search for." },
                "path": { "type": "string", "description": "File or directory to search relative to the project root. Defaults to the root." },
                "include": { "type": "string", "description": "Only search files matching this glob, e.g. *.rs." }
            },
            "required": ["pattern"]
        })
    }

    async fn execute(&self, ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let input: GrepInput = parse_input(input)?;
        let regex = Regex::new(&input.pattern)
            .map_err(|error| ToolError::InvalidInput(format!("invalid regex: {error}")))?;
        let path = input.path.unwrap_or_else(|| ".".to_owned());
        let base = resolve_path(&ctx.root, &path)?;
        let include = input
            .include
            .as_deref()
            .map(|pattern| {
                Glob::new(pattern)
                    .map(|glob| glob.compile_matcher())
                    .map_err(|error| {
                        ToolError::InvalidInput(format!("invalid include glob: {error}"))
                    })
            })
            .transpose()?;

        let root = ctx.root.clone();
        let matches =
            tokio::task::spawn_blocking(move || search(&base, &root, &regex, include.as_ref()))
                .await
                .map_err(|error| ToolError::Other(error.to_string()))??;

        let truncated = matches.len() >= LIMIT;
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

fn search(
    base: &Path,
    root: &Path,
    regex: &Regex,
    include: Option<&GlobMatcher>,
) -> Result<Vec<String>, ToolError> {
    let mut results = Vec::new();

    'files: for file in collect_files(base)? {
        let display = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        if let Some(include) = include {
            let name = file
                .file_name()
                .map(|name| name.to_string_lossy())
                .unwrap_or_default();
            if !include.is_match(display.as_str()) && !include.is_match(name.as_ref()) {
                continue;
            }
        }

        let Ok(bytes) = std::fs::read(&file) else {
            continue;
        };
        if bytes.iter().take(BINARY_SNIFF_BYTES).any(|byte| *byte == 0) {
            continue;
        }
        let content = String::from_utf8_lossy(&bytes);

        for (index, line) in content.lines().enumerate() {
            if regex.is_match(line) {
                results.push(format!("{display}:{}: {line}", index + 1));
                if results.len() >= LIMIT {
                    break 'files;
                }
            }
        }
    }

    Ok(results)
}

fn collect_files(base: &Path) -> Result<Vec<PathBuf>, ToolError> {
    let metadata = std::fs::metadata(base)?;
    if metadata.is_file() {
        return Ok(vec![base.to_path_buf()]);
    }
    if !metadata.is_dir() {
        return Err(ToolError::NotFound(format!(
            "not a file or directory: {}",
            base.display()
        )));
    }

    let mut files = Vec::new();
    let walker = WalkBuilder::new(base)
        .hidden(true)
        .require_git(false)
        .build();
    for result in walker {
        let Ok(entry) = result else {
            continue;
        };
        if entry
            .file_type()
            .is_some_and(|file_type| file_type.is_file())
        {
            files.push(entry.path().to_path_buf());
        }
    }
    Ok(files)
}
