// SPDX-License-Identifier: AGPL-3.0-or-later
//! `bash` tool: run a command inside the sandbox.

use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use smutje_sandbox::ExecRequest;

use crate::{Tool, ToolContext, ToolError, ToolOutput, parse_input};

/// Runs a shell command in the session's sandbox.
pub struct BashTool;

#[derive(Deserialize)]
struct BashInput {
    command: String,
    timeout_seconds: Option<u64>,
}

#[async_trait::async_trait]
impl Tool for BashTool {
    fn name(&self) -> &str {
        "bash"
    }

    fn description(&self) -> &str {
        "Run a shell command inside the project sandbox and return its output."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "command": { "type": "string", "description": "Shell command to run." },
                "timeout_seconds": { "type": "integer", "minimum": 1, "description": "Optional timeout in seconds (default 120)." }
            },
            "required": ["command"]
        })
    }

    async fn execute(&self, ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let input: BashInput = parse_input(input)?;
        let mut request = ExecRequest::new(input.command);
        if let Some(seconds) = input.timeout_seconds {
            request.timeout = Duration::from_secs(seconds.max(1));
        }

        let output = ctx.sandbox.exec(request).await?;

        let mut text = String::new();
        if !output.stdout.is_empty() {
            text.push_str(&output.stdout);
            if !output.stdout.ends_with('\n') {
                text.push('\n');
            }
        }
        if !output.stderr.is_empty() {
            text.push_str(&output.stderr);
            if !output.stderr.ends_with('\n') {
                text.push('\n');
            }
        }
        if output.timed_out {
            text.push_str("[timed out]\n");
        }
        let exit_line = match output.exit_code {
            Some(code) => format!("[exit code: {code}]"),
            None => "[exit code: none]".to_owned(),
        };
        text.push_str(&exit_line);

        Ok(ToolOutput {
            output: text,
            is_error: output.timed_out || output.exit_code != Some(0),
            metadata: Some(json!({
                "exit_code": output.exit_code,
                "timed_out": output.timed_out,
                "truncated": output.truncated,
            })),
        })
    }
}
