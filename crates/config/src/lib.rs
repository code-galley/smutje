// SPDX-License-Identifier: AGPL-3.0-or-later
//! OpenCode-compatible configuration loading and merging.
//!
//! The crate discovers global and project config files, parses JSON/JSONC and
//! markdown assets, applies environment and file substitutions, and merges the
//! layers into a single [`LoadedConfig`].

#![forbid(unsafe_code)]

mod loader;
mod markdown;
mod types;

use std::collections::BTreeMap;

pub use loader::{ConfigError, ConfigLoader};
pub use types::{
    AgentDefinition, AgentMode, CommandDefinition, Config, DEFAULT_AGENT_PROMPT, InstructionFile,
    LoadedConfig, ModelConfig, ModelCost, PermissionAction, PermissionConfig, PermissionRule,
    ProviderConfig, ProviderOptions,
};

/// Expand `$ARGUMENTS` in a command template.
#[must_use]
pub fn expand_command(template: &str, arguments: &str) -> String {
    template.replace("$ARGUMENTS", arguments)
}

/// The agents that exist even without any user configuration.
///
/// `build` has access to every tool. `plan` is read-only: it disables the file
/// mutation tools.
#[must_use]
pub fn builtin_agents() -> BTreeMap<String, AgentDefinition> {
    let mut agents = BTreeMap::new();

    agents.insert(
        "build".to_owned(),
        AgentDefinition {
            name: "build".to_owned(),
            mode: AgentMode::Primary,
            ..AgentDefinition::default()
        },
    );

    let mut plan_tools = BTreeMap::new();
    for tool in ["write", "edit", "multiedit", "patch"] {
        plan_tools.insert(tool.to_owned(), false);
    }
    agents.insert(
        "plan".to_owned(),
        AgentDefinition {
            name: "plan".to_owned(),
            mode: AgentMode::Primary,
            tools: Some(plan_tools),
            ..AgentDefinition::default()
        },
    );

    agents
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_command_replaces_arguments() {
        assert_eq!(
            expand_command("Review $ARGUMENTS carefully", "src/lib.rs"),
            "Review src/lib.rs carefully"
        );
        assert_eq!(
            expand_command("no placeholder", "ignored"),
            "no placeholder"
        );
    }

    #[test]
    fn builtins_have_expected_modes_and_tools() {
        let agents = builtin_agents();
        assert_eq!(agents["build"].mode, AgentMode::Primary);
        assert!(agents["build"].tools.is_none());
        assert_eq!(agents["plan"].mode, AgentMode::Primary);
        assert_eq!(
            agents["plan"].tools.as_ref().unwrap().get("write"),
            Some(&false)
        );
    }

    #[test]
    fn permission_default_action_defaults_to_ask() {
        assert_eq!(
            PermissionConfig::new().default_action(),
            PermissionAction::Ask
        );
        let allow: PermissionConfig = [(
            "default".to_owned(),
            PermissionRule::Action(PermissionAction::Allow),
        )]
        .into_iter()
        .collect();
        assert_eq!(allow.default_action(), PermissionAction::Allow);
    }
}
