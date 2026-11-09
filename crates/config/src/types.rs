// SPDX-License-Identifier: AGPL-3.0-or-later
//! Configuration data types shared with the rest of the workspace.
//!
//! These types mirror OpenCode's configuration shape closely enough that
//! existing OpenCode config files, agent markdown files and command files can
//! be consumed without translation.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Default prompt used for agents whose markdown body (or config prompt) is
/// empty.
pub const DEFAULT_AGENT_PROMPT: &str = "You are Smutje, a helpful coding agent.";

/// Whether a tool call is permitted, needs confirmation, or is rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionAction {
    Allow,
    #[default]
    Ask,
    Deny,
}

/// A single permission entry.
///
/// Either a blanket action for the tool, or a map from patterns (for example
/// bash command prefixes or path globs) to actions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PermissionRule {
    Action(PermissionAction),
    Patterns(BTreeMap<String, PermissionAction>),
}

/// Tool name (or `default`) to permission rule.
///
/// This is a newtype rather than a bare `BTreeMap` alias so that the
/// [`PermissionConfig::default_action`] helper can be an inherent method; it
/// dereferences to the underlying map and implements the usual collection
/// conversions, so it behaves like the map it wraps.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PermissionConfig(pub BTreeMap<String, PermissionRule>);

impl PermissionConfig {
    /// Create an empty permission configuration.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The action that applies to tools without an explicit rule.
    ///
    /// OpenCode uses the `default` key for this and falls back to `ask`.
    #[must_use]
    pub fn default_action(&self) -> PermissionAction {
        match self.0.get("default") {
            Some(PermissionRule::Action(action)) => *action,
            _ => PermissionAction::Ask,
        }
    }

    /// Borrow the wrapped map.
    #[must_use]
    pub fn as_map(&self) -> &BTreeMap<String, PermissionRule> {
        &self.0
    }
}

impl std::ops::Deref for PermissionConfig {
    type Target = BTreeMap<String, PermissionRule>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for PermissionConfig {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl From<BTreeMap<String, PermissionRule>> for PermissionConfig {
    fn from(map: BTreeMap<String, PermissionRule>) -> Self {
        Self(map)
    }
}

impl From<PermissionConfig> for BTreeMap<String, PermissionRule> {
    fn from(config: PermissionConfig) -> Self {
        config.0
    }
}

impl FromIterator<(String, PermissionRule)> for PermissionConfig {
    fn from_iter<T: IntoIterator<Item = (String, PermissionRule)>>(iter: T) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl Extend<(String, PermissionRule)> for PermissionConfig {
    fn extend<T: IntoIterator<Item = (String, PermissionRule)>>(&mut self, iter: T) {
        self.0.extend(iter);
    }
}

impl<'a> IntoIterator for &'a PermissionConfig {
    type Item = (&'a String, &'a PermissionRule);
    type IntoIter = std::collections::btree_map::Iter<'a, String, PermissionRule>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl IntoIterator for PermissionConfig {
    type Item = (String, PermissionRule);
    type IntoIter = std::collections::btree_map::IntoIter<String, PermissionRule>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

/// How an agent can be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentMode {
    #[default]
    Primary,
    Subagent,
    All,
}

/// An agent, whether defined in JSON config or a markdown file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentDefinition {
    pub name: String,
    pub description: Option<String>,
    pub mode: AgentMode,
    pub model: Option<String>,
    pub temperature: Option<f32>,
    /// Markdown body, or a default prompt when empty.
    pub prompt: String,
    pub tools: Option<BTreeMap<String, bool>>,
    pub permission: Option<PermissionConfig>,
}

/// A custom slash command.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CommandDefinition {
    pub name: String,
    pub description: Option<String>,
    /// Markdown body, with `$ARGUMENTS` expanded at invocation time.
    pub template: String,
    pub agent: Option<String>,
    pub model: Option<String>,
    pub subtask: bool,
}

/// A project instruction file that was loaded successfully.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstructionFile {
    pub path: std::path::PathBuf,
    pub content: String,
}

/// Model pricing in USD per million tokens.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelCost {
    pub input: f64,
    pub output: f64,
}

/// A single model entry below a provider.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModelConfig {
    pub name: Option<String>,
    pub context: Option<u64>,
    pub output: Option<u64>,
    pub tool_call: Option<bool>,
    pub reasoning: Option<bool>,
    pub cost: Option<ModelCost>,
    /// Unknown keys are preserved so newer OpenCode fields survive a round trip.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Options accepted by a provider adapter.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderOptions {
    pub api_key: Option<String>,
    pub base_url: Option<String>,
    pub headers: BTreeMap<String, String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A provider entry from config.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProviderConfig {
    pub name: Option<String>,
    pub api: Option<String>,
    pub options: ProviderOptions,
    pub models: BTreeMap<String, ModelConfig>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The merged JSON configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub model: Option<String>,
    pub small_model: Option<String>,
    pub provider: BTreeMap<String, ProviderConfig>,
    /// Agents defined directly in JSON config.
    ///
    /// Markdown agent definitions are merged into [`LoadedConfig::agents`]
    /// separately.
    pub agent: BTreeMap<String, AgentDefinition>,
    pub command: BTreeMap<String, CommandDefinition>,
    pub permission: PermissionConfig,
    pub instructions: Vec<String>,
    /// Unknown top-level keys, preserved for forward compatibility.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Everything a caller needs after loading config and project assets.
#[derive(Debug, Clone, Default)]
pub struct LoadedConfig {
    pub config: Config,
    /// Builtins (`build`, `plan`), config agents, then markdown agents.
    pub agents: BTreeMap<String, AgentDefinition>,
    /// Config commands plus markdown commands.
    pub commands: BTreeMap<String, CommandDefinition>,
    pub instructions: Vec<InstructionFile>,
    /// Config files and asset directories that were actually read.
    pub sources: Vec<std::path::PathBuf>,
}

impl LoadedConfig {
    /// The agent used when the caller does not name one.
    #[must_use]
    pub fn default_agent(&self) -> &str {
        "build"
    }
}
