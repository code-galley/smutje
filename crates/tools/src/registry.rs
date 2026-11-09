// SPDX-License-Identifier: AGPL-3.0-or-later
//! Tool registry.

use std::{collections::BTreeMap, sync::Arc};

use crate::{
    BashTool, EditTool, GlobTool, GrepTool, ListTool, MultiEditTool, PatchTool, ReadTool, TaskTool,
    TodoReadTool, TodoWriteTool, Tool, ToolDefinition, WebFetchTool, WriteTool,
};

/// Ordered collection of tools available to an agent.
#[derive(Default)]
pub struct ToolRegistry {
    tools: BTreeMap<String, Arc<dyn Tool>>,
}

impl ToolRegistry {
    /// Creates an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a registry containing every built-in tool.
    #[must_use]
    pub fn builtin() -> Self {
        let mut registry = Self::new();
        registry.register(Arc::new(ReadTool));
        registry.register(Arc::new(WriteTool));
        registry.register(Arc::new(EditTool));
        registry.register(Arc::new(MultiEditTool));
        registry.register(Arc::new(PatchTool));
        registry.register(Arc::new(ListTool));
        registry.register(Arc::new(GlobTool));
        registry.register(Arc::new(GrepTool));
        registry.register(Arc::new(BashTool));
        registry.register(Arc::new(WebFetchTool));
        registry.register(Arc::new(TodoWriteTool));
        registry.register(Arc::new(TodoReadTool));
        registry.register(Arc::new(TaskTool));
        registry
    }

    /// Adds or replaces a tool by name.
    pub fn register(&mut self, tool: Arc<dyn Tool>) {
        self.tools.insert(tool.name().to_owned(), tool);
    }

    /// Looks up a tool by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<Arc<dyn Tool>> {
        self.tools.get(name).cloned()
    }

    /// Names of all registered tools, sorted.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.tools.keys().cloned().collect()
    }

    /// JSON-schema definitions for every registered tool.
    #[must_use]
    pub fn definitions(&self) -> Vec<ToolDefinition> {
        self.tools
            .values()
            .map(|tool| ToolDefinition {
                name: tool.name().to_owned(),
                description: tool.description().to_owned(),
                input_schema: tool.input_schema(),
            })
            .collect()
    }
}
