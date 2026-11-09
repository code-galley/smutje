// SPDX-License-Identifier: AGPL-3.0-or-later
//! System prompt assembly.

use std::path::Path;

use smutje_config::{AgentDefinition, InstructionFile};

/// Fallback prompt used when an agent definition does not provide one.
pub const DEFAULT_SYSTEM_PROMPT: &str = "\
You are Smutje, a coding agent working inside a project workspace.

Use the available tools to inspect and change files, run commands, and verify \
your work. Prefer small, focused changes. Read a file before editing it, match \
existing style, and run the project's tests or build when practical. Report \
what you changed plainly and mention anything you could not verify.

Rules:
- Never invent file contents; read them first.
- Keep tool output relevant and avoid dumping huge files.
- Ask before destructive commands or anything outside the project.
- When a task is done, stop and summarise the result.";

/// Inputs for system prompt assembly.
pub struct PromptParts<'a> {
    /// Selected agent.
    pub agent: &'a AgentDefinition,
    /// Instruction files (AGENTS.md and configured globs).
    pub instructions: &'a [InstructionFile],
    /// Project display name.
    pub project_name: &'a str,
    /// Project workspace root.
    pub workspace: &'a Path,
    /// Qualified model id.
    pub model: &'a str,
    /// Whether this is a subagent invocation.
    pub subagent: bool,
}

/// Assembles the system prompt for a turn.
#[must_use]
pub fn build_system_prompt(parts: &PromptParts<'_>) -> String {
    let mut prompt = String::new();
    if parts.agent.prompt.trim().is_empty() {
        prompt.push_str(DEFAULT_SYSTEM_PROMPT);
    } else {
        prompt.push_str(parts.agent.prompt.trim());
    }

    prompt.push_str("\n\n# Environment\n\n");
    prompt.push_str(&format!("Project: {}\n", parts.project_name));
    prompt.push_str(&format!("Workspace: {}\n", parts.workspace.display()));
    prompt.push_str(&format!("Model: {}\n", parts.model));
    prompt.push_str(&format!("Agent: {}\n", parts.agent.name));
    if parts.subagent {
        prompt.push_str(
            "You are a subagent. Focus only on the delegated task and return a concise result.\n",
        );
    }

    for file in parts.instructions {
        if file.content.trim().is_empty() {
            continue;
        }
        prompt.push_str("\n\n# Instructions from ");
        prompt.push_str(&file.path.display().to_string());
        prompt.push_str("\n\n");
        prompt.push_str(file.content.trim());
    }

    prompt
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, path::PathBuf};

    use smutje_config::{AgentDefinition, AgentMode};

    use super::*;

    fn agent(prompt: &str) -> AgentDefinition {
        AgentDefinition {
            name: "build".into(),
            description: None,
            mode: AgentMode::Primary,
            model: None,
            temperature: None,
            prompt: prompt.into(),
            tools: None,
            permission: None,
        }
    }

    #[test]
    fn default_prompt_is_used_when_agent_is_empty() {
        let agent = agent("");
        let prompt = build_system_prompt(&PromptParts {
            agent: &agent,
            instructions: &[],
            project_name: "demo",
            workspace: &PathBuf::from("/tmp/demo"),
            model: "mock/model",
            subagent: false,
        });
        assert!(prompt.contains("You are Smutje"));
        assert!(prompt.contains("Project: demo"));
        assert!(prompt.contains("Model: mock/model"));
    }

    #[test]
    fn custom_prompt_and_instructions_are_included() {
        let agent = agent("You are a reviewer.");
        let instructions = vec![InstructionFile {
            path: PathBuf::from("/tmp/demo/AGENTS.md"),
            content: "Use tabs.".into(),
        }];
        let prompt = build_system_prompt(&PromptParts {
            agent: &agent,
            instructions: &instructions,
            project_name: "demo",
            workspace: &PathBuf::from("/tmp/demo"),
            model: "mock/model",
            subagent: true,
        });
        assert!(prompt.starts_with("You are a reviewer."));
        assert!(prompt.contains("Instructions from /tmp/demo/AGENTS.md"));
        assert!(prompt.contains("Use tabs."));
        assert!(prompt.contains("You are a subagent"));
        let _ = BTreeMap::<String, bool>::new();
    }
}
