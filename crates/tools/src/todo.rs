// SPDX-License-Identifier: AGPL-3.0-or-later
//! `todowrite` and `todoread` tools.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    Todo, TodoPriority, TodoStatus, Tool, ToolContext, ToolError, ToolOutput, parse_input,
};

/// Replaces the session's todo list.
pub struct TodoWriteTool;

/// Returns the session's todo list.
pub struct TodoReadTool;

#[derive(Deserialize)]
struct TodoWriteInput {
    todos: Vec<Todo>,
}

#[async_trait::async_trait]
impl Tool for TodoWriteTool {
    fn name(&self) -> &str {
        "todowrite"
    }

    fn description(&self) -> &str {
        "Replace the session todo list with the given items."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "todos": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "id": { "type": "string" },
                            "content": { "type": "string" },
                            "status": { "type": "string", "enum": ["pending", "in_progress", "completed", "cancelled"] },
                            "priority": { "type": "string", "enum": ["low", "medium", "high"] }
                        },
                        "required": ["id", "content", "status", "priority"]
                    }
                }
            },
            "required": ["todos"]
        })
    }

    async fn execute(&self, ctx: &ToolContext, input: Value) -> Result<ToolOutput, ToolError> {
        let input: TodoWriteInput = parse_input(input)?;
        ctx.todos.write(ctx.session_id, input.todos.clone());
        Ok(ToolOutput {
            output: format!(
                "Updated {} todo(s)\n{}",
                input.todos.len(),
                format_todos(&input.todos)
            ),
            is_error: false,
            metadata: Some(json!({ "count": input.todos.len() })),
        })
    }
}

#[async_trait::async_trait]
impl Tool for TodoReadTool {
    fn name(&self) -> &str {
        "todoread"
    }

    fn description(&self) -> &str {
        "Read the session todo list."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {}
        })
    }

    async fn execute(&self, ctx: &ToolContext, _input: Value) -> Result<ToolOutput, ToolError> {
        let todos = ctx.todos.read(ctx.session_id);
        Ok(ToolOutput {
            output: format_todos(&todos),
            is_error: false,
            metadata: Some(json!({ "count": todos.len() })),
        })
    }
}

fn format_todos(todos: &[Todo]) -> String {
    if todos.is_empty() {
        return "No todos.".to_owned();
    }
    todos
        .iter()
        .map(|todo| {
            format!(
                "[{}] ({}) {}: {}",
                status_label(todo.status),
                priority_label(todo.priority),
                todo.id,
                todo.content
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn status_label(status: TodoStatus) -> &'static str {
    match status {
        TodoStatus::Pending => "pending",
        TodoStatus::InProgress => "in_progress",
        TodoStatus::Completed => "completed",
        TodoStatus::Cancelled => "cancelled",
    }
}

fn priority_label(priority: TodoPriority) -> &'static str {
    match priority {
        TodoPriority::Low => "low",
        TodoPriority::Medium => "medium",
        TodoPriority::High => "high",
    }
}
