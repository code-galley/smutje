// SPDX-License-Identifier: AGPL-3.0-or-later
//! `task` tool: delegate work to a subagent.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Tool, ToolContext, ToolError, ToolOutput, parse_input};

/// Runs a subagent through the configured [`crate::SubagentRunner`].
pub struct TaskTool;

#[derive(Deserialize)]
struct TaskInput {
    description: String,
    prompt: String,
    subagent_type: Option<String>,
}

#[async_trait::async_trait]
impl Tool for TaskTool {
    fn name(&self) -> &str {
        "task"
    }

    fn description(&self) -> &str {
        "Delegate a self-contained task to a subagent and return its result."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "description": { "type": "string", "description": "Short description of the task." },
                "prompt": { "type": "string", "description": "Full instructions for the subagent." },
                "subagent_type": { "type": "string", "description": "Agent to run. Defaults to the general agent." }
            },
            "required": ["description", "prompt"]
        })
    }

    async fn execute(&self, ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let input: TaskInput = parse_input(input)?;
        let runner = ctx.subagent.as_ref().ok_or_else(|| {
            ToolError::Other("no subagent runner is configured for this session".to_owned())
        })?;
        let agent = input.subagent_type.as_deref().unwrap_or("general");

        let result = runner.run(agent, &input.prompt).await?;

        Ok(ToolOutput {
            output: result,
            is_error: false,
            metadata: Some(json!({
                "description": input.description,
                "agent": agent,
            })),
        })
    }
}
