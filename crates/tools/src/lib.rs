// SPDX-License-Identifier: AGPL-3.0-or-later
//! Built-in agent tools and their registry.
//!
//! Tools take a [`ToolContext`] (workspace root, sandbox, session state) and a
//! JSON input value. File paths are always resolved relative to the context
//! root and may never escape it, including through symlinks.

mod bash;
mod diagnostics;
mod edit;
mod glob_tool;
mod grep;
mod list;
mod multiedit;
mod patch;
mod paths;
mod read;
mod registry;
mod task;
mod todo;
mod webfetch;
mod write;

use std::{
    collections::HashMap,
    future::Future,
    path::PathBuf,
    pin::Pin,
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Serialize};
use smutje_protocol::SessionId;

pub use bash::BashTool;
pub use diagnostics::{DiagnosticSeverity, DiagnosticsProvider, FileDiagnostic};
pub use edit::EditTool;
pub use glob_tool::GlobTool;
pub use grep::GrepTool;
pub use list::ListTool;
pub use multiedit::MultiEditTool;
pub use patch::PatchTool;
pub use read::ReadTool;
pub use registry::ToolRegistry;
pub use task::TaskTool;
pub use todo::{TodoReadTool, TodoWriteTool};
pub use webfetch::WebFetchTool;
pub use write::WriteTool;

/// One item on a session's todo list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Todo {
    /// Stable identifier chosen by the model.
    pub id: String,
    /// Human-readable description of the task.
    pub content: String,
    /// Current state of the task.
    pub status: TodoStatus,
    /// Relative importance of the task.
    pub priority: TodoPriority,
}

/// Lifecycle state of a [`Todo`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoStatus {
    /// Not started yet.
    Pending,
    /// Currently being worked on.
    InProgress,
    /// Finished successfully.
    Completed,
    /// Abandoned without completing.
    Cancelled,
}

/// Priority of a [`Todo`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoPriority {
    /// Nice to have.
    Low,
    /// Normal priority.
    Medium,
    /// Blocks other work.
    High,
}

/// Session-scoped storage for todo lists.
pub trait TodoStore: Send + Sync {
    /// Returns the current todo list for `session`.
    fn read(&self, session: SessionId) -> Vec<Todo>;

    /// Replaces the todo list for `session`.
    fn write(&self, session: SessionId, todos: Vec<Todo>);
}

/// In-memory [`TodoStore`] used until durable storage is wired in.
#[derive(Debug, Default)]
pub struct MemoryTodoStore {
    todos: Mutex<HashMap<SessionId, Vec<Todo>>>,
}

impl TodoStore for MemoryTodoStore {
    fn read(&self, session: SessionId) -> Vec<Todo> {
        self.todos
            .lock()
            .map(|todos| todos.get(&session).cloned().unwrap_or_default())
            .unwrap_or_default()
    }

    fn write(&self, session: SessionId, todos: Vec<Todo>) {
        if let Ok(mut guard) = self.todos.lock() {
            guard.insert(session, todos);
        }
    }
}

/// Runs a subagent for the `task` tool.
pub trait SubagentRunner: Send + Sync {
    /// Runs `prompt` with the named agent and returns its final text.
    fn run<'a>(
        &'a self,
        agent: &'a str,
        prompt: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<String, ToolError>> + Send + 'a>>;
}

/// Everything a tool needs to do its work.
#[derive(Clone)]
pub struct ToolContext {
    /// Workspace root that all file paths are resolved against.
    pub root: PathBuf,
    /// Sandbox used by the `bash` tool.
    pub sandbox: Arc<dyn smutje_sandbox::Sandbox>,
    /// Session whose todo list and permissions apply.
    pub session_id: SessionId,
    /// Todo storage for this session.
    pub todos: Arc<dyn TodoStore>,
    /// Runner used by the `task` tool, when subagents are available.
    pub subagent: Option<Arc<dyn SubagentRunner>>,
}

/// Result of executing a tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutput {
    /// Text shown to the model.
    pub output: String,
    /// Whether the output represents a tool-level failure.
    pub is_error: bool,
    /// Optional structured details for controllers.
    pub metadata: Option<serde_json::Value>,
}

impl ToolOutput {
    /// Creates a successful output.
    #[must_use]
    pub fn ok(output: impl Into<String>) -> Self {
        Self {
            output: output.into(),
            is_error: false,
            metadata: None,
        }
    }

    /// Creates an error output. This is still a successful tool call.
    #[must_use]
    pub fn error(output: impl Into<String>) -> Self {
        Self {
            output: output.into(),
            is_error: true,
            metadata: None,
        }
    }
}

/// A JSON-schema-described tool the model can call.
#[async_trait::async_trait]
pub trait Tool: Send + Sync {
    /// Name used in tool calls.
    fn name(&self) -> &str;

    /// Description shown to the model.
    fn description(&self) -> &str;

    /// JSON schema of the input object.
    fn input_schema(&self) -> serde_json::Value;

    /// Executes the tool with `input`.
    async fn execute(
        &self,
        ctx: &ToolContext,
        input: serde_json::Value,
    ) -> Result<ToolOutput, ToolError>;
}

/// Provider-independent tool definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolDefinition {
    /// Tool name.
    pub name: String,
    /// Tool description.
    pub description: String,
    /// JSON schema of the input object.
    pub input_schema: serde_json::Value,
}

/// Errors raised by tool execution.
#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    /// The model supplied malformed or unsafe input.
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// A requested file or resource does not exist.
    #[error("not found: {0}")]
    NotFound(String),

    /// A filesystem operation failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),

    /// The sandbox failed to run a command.
    #[error(transparent)]
    Sandbox(#[from] smutje_sandbox::SandboxError),

    /// An HTTP request failed.
    #[error("http error: {0}")]
    Http(String),

    /// Any other failure.
    #[error("{0}")]
    Other(String),
}

pub(crate) fn parse_input<T>(value: serde_json::Value) -> Result<T, ToolError>
where
    T: serde::de::DeserializeOwned,
{
    serde_json::from_value(value)
        .map_err(|error| ToolError::InvalidInput(format!("invalid input: {error}")))
}

/// Counts added and removed lines between two versions of a text.
pub(crate) fn diff_counts(before: &str, after: &str) -> (usize, usize) {
    let patch = diffy::create_patch(before, after).to_string();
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

#[cfg(test)]
mod tests {
    use std::{future::Future, path::Path, pin::Pin, sync::Arc};

    use serde_json::{Value, json};
    use smutje_protocol::SessionId;
    use smutje_sandbox::LocalSandbox;

    use crate::*;

    fn context(root: &Path) -> ToolContext {
        ToolContext {
            root: root.to_path_buf(),
            sandbox: Arc::new(LocalSandbox::new(root)),
            session_id: "00000000-0000-0000-0000-000000000001".parse().unwrap(),
            todos: Arc::new(MemoryTodoStore::default()),
            subagent: None,
        }
    }

    async fn call(
        tool: &dyn Tool,
        ctx: &ToolContext,
        input: Value,
    ) -> Result<ToolOutput, ToolError> {
        tool.execute(ctx, input).await
    }

    #[tokio::test]
    async fn write_and_read_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = context(dir.path());

        let written = call(
            &WriteTool,
            &ctx,
            json!({"path": "a/b.txt", "content": "hello\nworld\n"}),
        )
        .await
        .unwrap();
        assert!(!written.is_error);
        assert_eq!(written.metadata.unwrap()["bytes"], 12);

        let read = call(&ReadTool, &ctx, json!({"path": "a/b.txt"}))
            .await
            .unwrap();
        assert_eq!(read.output, "1\thello\n2\tworld");
        assert_eq!(read.metadata.unwrap()["truncated"], false);

        let limited = call(
            &ReadTool,
            &ctx,
            json!({"path": "a/b.txt", "offset": 2, "limit": 1}),
        )
        .await
        .unwrap();
        assert_eq!(limited.output, "2\tworld");
        assert_eq!(limited.metadata.unwrap()["truncated"], false);
    }

    #[tokio::test]
    async fn read_rejects_binary_files() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = context(dir.path());
        std::fs::write(dir.path().join("bin.dat"), [0_u8, 1, 2]).unwrap();

        let error = call(&ReadTool, &ctx, json!({"path": "bin.dat"}))
            .await
            .unwrap_err();
        assert!(matches!(error, ToolError::InvalidInput(_)));
    }

    #[tokio::test]
    async fn edit_requires_a_unique_match() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = context(dir.path());
        std::fs::write(dir.path().join("file.txt"), "x x\n").unwrap();

        let error = call(
            &EditTool,
            &ctx,
            json!({"path": "file.txt", "old_string": "x", "new_string": "y"}),
        )
        .await
        .unwrap_err();
        assert!(matches!(error, ToolError::InvalidInput(_)));

        let error = call(
            &EditTool,
            &ctx,
            json!({"path": "file.txt", "old_string": "missing", "new_string": "y"}),
        )
        .await
        .unwrap_err();
        assert!(matches!(error, ToolError::NotFound(_)));

        let output = call(
            &EditTool,
            &ctx,
            json!({"path": "file.txt", "old_string": "x", "new_string": "y", "replace_all": true}),
        )
        .await
        .unwrap();
        assert!(output.output.contains("2 occurrence"));
        assert_eq!(
            std::fs::read_to_string(dir.path().join("file.txt")).unwrap(),
            "y y\n"
        );
    }

    #[tokio::test]
    async fn multiedit_applies_sequentially() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = context(dir.path());
        std::fs::write(dir.path().join("file.txt"), "one two three\n").unwrap();

        let output = call(
            &MultiEditTool,
            &ctx,
            json!({
                "filePath": "file.txt",
                "edits": [
                    {"old_string": "one", "new_string": "1"},
                    {"old_string": "two", "new_string": "2"}
                ]
            }),
        )
        .await
        .unwrap();
        assert_eq!(output.metadata.unwrap()["edits"], 2);
        assert_eq!(
            std::fs::read_to_string(dir.path().join("file.txt")).unwrap(),
            "1 2 three\n"
        );

        let error = call(
            &MultiEditTool,
            &ctx,
            json!({
                "path": "file.txt",
                "edits": [{"old_string": "three", "new_string": "3"}]
            }),
        )
        .await;
        assert!(error.is_ok(), "the `path` alias must be accepted");
    }

    #[tokio::test]
    async fn patch_applies_a_unified_diff() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = context(dir.path());
        let original = "hello\nworld\n";
        std::fs::write(dir.path().join("file.txt"), original).unwrap();
        let patch = diffy::create_patch(original, "hello\nrust\n").to_string();

        let output = call(
            &PatchTool,
            &ctx,
            json!({"path": "file.txt", "patch": patch}),
        )
        .await
        .unwrap();
        assert!(output.output.contains("+1 -1"));
        assert_eq!(
            std::fs::read_to_string(dir.path().join("file.txt")).unwrap(),
            "hello\nrust\n"
        );
    }

    #[tokio::test]
    async fn rejects_path_escapes() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = context(dir.path());

        for path in ["/etc/passwd", "../secret", "a/../../secret"] {
            let error = call(&ReadTool, &ctx, json!({ "path": path }))
                .await
                .unwrap_err();
            assert!(
                matches!(error, ToolError::InvalidInput(_)),
                "{path} was not rejected"
            );
        }

        let error = call(
            &WriteTool,
            &ctx,
            json!({"path": "../escape.txt", "content": "x"}),
        )
        .await
        .unwrap_err();
        assert!(matches!(error, ToolError::InvalidInput(_)));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn rejects_symlink_escape() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret.txt"), "secret").unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("link")).unwrap();
        let ctx = context(root.path());

        let error = call(&ReadTool, &ctx, json!({"path": "link/secret.txt"}))
            .await
            .unwrap_err();
        assert!(matches!(error, ToolError::InvalidInput(_)));
    }

    #[tokio::test]
    async fn list_glob_and_grep_respect_gitignore() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = context(dir.path());
        std::fs::write(dir.path().join(".gitignore"), "ignored.txt\n").unwrap();
        std::fs::write(dir.path().join("ignored.txt"), "needle\n").unwrap();
        std::fs::write(dir.path().join("kept.txt"), "needle\n").unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        std::fs::write(dir.path().join("src/kept.rs"), "needle\n").unwrap();

        let glob = call(&GlobTool, &ctx, json!({"pattern": "*.txt"}))
            .await
            .unwrap();
        assert!(glob.output.contains("kept.txt"));
        assert!(!glob.output.contains("ignored.txt"));

        let grep = call(&GrepTool, &ctx, json!({"pattern": "needle"}))
            .await
            .unwrap();
        assert!(grep.output.contains("kept.txt:1:"));
        assert!(grep.output.contains("src/kept.rs:1:"));
        assert!(!grep.output.contains("ignored.txt"));

        let grep = call(
            &GrepTool,
            &ctx,
            json!({"pattern": "needle", "include": "*.rs"}),
        )
        .await
        .unwrap();
        assert_eq!(grep.output, "src/kept.rs:1: needle");

        let list = call(&ListTool, &ctx, json!({"path": "."})).await.unwrap();
        assert!(list.output.contains("dir src"));
        assert!(list.output.contains("file kept.txt"));
        assert!(!list.output.contains("ignored.txt"));
    }

    #[tokio::test]
    async fn bash_reports_success_failure_and_timeout() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = context(dir.path());

        let success = call(&BashTool, &ctx, json!({"command": "printf hi"}))
            .await
            .unwrap();
        assert!(!success.is_error);
        assert!(success.output.starts_with("hi"));
        assert!(success.output.ends_with("[exit code: 0]"));

        let failure = call(&BashTool, &ctx, json!({"command": "exit 3"}))
            .await
            .unwrap();
        assert!(failure.is_error);
        assert!(failure.output.ends_with("[exit code: 3]"));

        let timeout = call(
            &BashTool,
            &ctx,
            json!({"command": "sleep 5", "timeout_seconds": 1}),
        )
        .await
        .unwrap();
        assert!(timeout.is_error);
        assert!(timeout.output.contains("[timed out]"));
        assert_eq!(timeout.metadata.unwrap()["timed_out"], true);
    }

    #[tokio::test]
    async fn todos_persist_per_session() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = context(dir.path());

        let written = call(
            &TodoWriteTool,
            &ctx,
            json!({
                "todos": [{
                    "id": "1",
                    "content": "do the thing",
                    "status": "in_progress",
                    "priority": "high"
                }]
            }),
        )
        .await
        .unwrap();
        assert!(written.output.contains("do the thing"));

        let read = call(&TodoReadTool, &ctx, json!({})).await.unwrap();
        assert_eq!(read.output, "[in_progress] (high) 1: do the thing");
        assert_eq!(ctx.todos.read(ctx.session_id).len(), 1);

        let store = MemoryTodoStore::default();
        let session: SessionId = "00000000-0000-0000-0000-000000000002".parse().unwrap();
        let todo = Todo {
            id: "2".to_owned(),
            content: "other".to_owned(),
            status: TodoStatus::Pending,
            priority: TodoPriority::Low,
        };
        store.write(session, vec![todo.clone()]);
        assert_eq!(store.read(session), vec![todo]);
        assert!(store.read(ctx.session_id).is_empty());
    }

    struct FakeRunner;

    impl SubagentRunner for FakeRunner {
        fn run<'a>(
            &'a self,
            agent: &'a str,
            prompt: &'a str,
        ) -> Pin<Box<dyn Future<Output = Result<String, ToolError>> + Send + 'a>> {
            Box::pin(async move { Ok(format!("{agent}: {prompt}")) })
        }
    }

    #[tokio::test]
    async fn task_uses_the_subagent_runner() {
        let dir = tempfile::tempdir().unwrap();
        let mut ctx = context(dir.path());

        let missing = call(&TaskTool, &ctx, json!({"description": "d", "prompt": "p"}))
            .await
            .unwrap_err();
        assert!(matches!(missing, ToolError::Other(_)));

        ctx.subagent = Some(Arc::new(FakeRunner));
        let output = call(
            &TaskTool,
            &ctx,
            json!({"description": "d", "prompt": "hello", "subagent_type": "review"}),
        )
        .await
        .unwrap();
        assert_eq!(output.output, "review: hello");
    }

    #[test]
    fn builtin_registry_has_expected_tools_and_object_schemas() {
        let registry = ToolRegistry::builtin();
        assert_eq!(
            registry.names(),
            vec![
                "bash",
                "edit",
                "glob",
                "grep",
                "list",
                "multiedit",
                "patch",
                "read",
                "task",
                "todoread",
                "todowrite",
                "webfetch",
                "write",
            ]
        );

        let definitions = registry.definitions();
        assert_eq!(definitions.len(), 13);
        for definition in &definitions {
            assert_eq!(
                definition.input_schema.get("type").and_then(Value::as_str),
                Some("object"),
                "{} must have an object schema",
                definition.name
            );
            assert!(!definition.description.is_empty());
        }

        assert!(registry.get("read").is_some());
        assert!(registry.get("missing").is_none());
    }
}
