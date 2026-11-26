// SPDX-License-Identifier: AGPL-3.0-or-later
//! Discovery, parsing and merging of OpenCode-compatible configuration.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use globset::{Glob, GlobSetBuilder};
use serde_json::{Map, Value};

use crate::builtin_agents;
use crate::markdown::{load_agents_from_dir, load_commands_from_dir};
use crate::types::{
    AgentDefinition, CommandDefinition, Config, DEFAULT_AGENT_PROMPT, InstructionFile, LoadedConfig,
};

/// Errors raised while loading configuration.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse {path}: {message}")]
    Parse { path: PathBuf, message: String },
    #[error("failed to parse frontmatter in {path}: {message}")]
    Frontmatter { path: PathBuf, message: String },
    #[error("invalid configuration: {message}")]
    Invalid { message: String },
}

/// Resolve the base directory that holds the global `opencode` directory.
///
/// OpenCode uses the XDG layout (`$XDG_CONFIG_HOME` or `$HOME/.config`) on
/// every platform, so `dirs::config_dir()` alone is wrong: on macOS it would
/// yield `~/Library/Application Support`, where no `opencode` directory lives.
fn default_config_dir() -> Option<PathBuf> {
    resolve_config_dir(
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
        dirs::home_dir(),
        dirs::config_dir(),
    )
}

/// Pure resolution used by [`default_config_dir`], kept separate for tests.
///
/// A relative `XDG_CONFIG_HOME` is ignored per the XDG specification.
fn resolve_config_dir(
    xdg_config_home: Option<PathBuf>,
    home: Option<PathBuf>,
    fallback: Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(dir) = xdg_config_home
        && dir.is_absolute()
    {
        return Some(dir);
    }
    home.map(|dir| dir.join(".config")).or(fallback)
}

/// Loads configuration from global, project and environment layers.
#[derive(Debug, Clone)]
pub struct ConfigLoader {
    cwd: PathBuf,
    config_dir: Option<PathBuf>,
    env: Option<BTreeMap<String, String>>,
}

impl ConfigLoader {
    /// Create a loader rooted at `cwd`, using the real home/config directory
    /// and process environment.
    #[must_use]
    pub fn new(cwd: impl Into<PathBuf>) -> Self {
        Self {
            cwd: cwd.into(),
            config_dir: default_config_dir(),
            env: None,
        }
    }

    /// Override the global config directory for tests: `home/.config`.
    #[must_use]
    pub fn with_home(mut self, home: PathBuf) -> Self {
        self.config_dir = Some(home.join(".config"));
        self
    }

    /// Override the environment used for `{env:VAR}` substitution.
    #[must_use]
    pub fn with_env(mut self, env: BTreeMap<String, String>) -> Self {
        self.env = Some(env);
        self
    }

    /// Discover, parse and merge all configuration layers.
    pub fn load(&self) -> Result<LoadedConfig, ConfigError> {
        let cwd = absolutize(&self.cwd);
        let env = self
            .env
            .clone()
            .unwrap_or_else(|| std::env::vars().collect());
        let project = discover_project(&cwd);
        let project_root = project.root;

        let global_dir = self.config_dir.as_ref().map(|dir| dir.join("opencode"));

        let mut merged = Value::Object(Map::new());
        let mut sources = Vec::new();

        if let Some(dir) = &global_dir {
            for name in ["opencode.json", "opencode.jsonc"] {
                let path = dir.join(name);
                if path.is_file() {
                    load_into(&path, &env, &mut merged, &mut sources)?;
                }
            }
        }

        for path in &project.files {
            load_into(path, &env, &mut merged, &mut sources)?;
        }

        let mut config: Config =
            serde_json::from_value(merged).map_err(|error| ConfigError::Invalid {
                message: error.to_string(),
            })?;
        normalize_config(&mut config);

        let mut markdown_agents: BTreeMap<String, AgentDefinition> = BTreeMap::new();
        let mut markdown_commands: BTreeMap<String, CommandDefinition> = BTreeMap::new();

        if let Some(dir) = &global_dir {
            collect_agents(&dir.join("agent"), &mut markdown_agents, &mut sources)?;
            collect_commands(&dir.join("command"), &mut markdown_commands, &mut sources)?;
        }
        let project_assets = project_root.join(".opencode");
        collect_agents(
            &project_assets.join("agent"),
            &mut markdown_agents,
            &mut sources,
        )?;
        collect_commands(
            &project_assets.join("command"),
            &mut markdown_commands,
            &mut sources,
        )?;

        let mut agents = builtin_agents();
        for (name, agent) in &config.agent {
            agents.insert(name.clone(), agent.clone());
        }
        for (name, agent) in markdown_agents {
            agents.insert(name, agent);
        }

        let mut commands = config.command.clone();
        commands.extend(markdown_commands);

        let instructions = load_instructions(&project_root, &config.instructions)?;

        dedupe(&mut sources);
        tracing::debug!(sources = sources.len(), "loaded configuration");

        Ok(LoadedConfig {
            config,
            agents,
            commands,
            instructions,
            sources,
        })
    }
}

fn absolutize(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

#[derive(Debug)]
struct ProjectConfigs {
    root: PathBuf,
    files: Vec<PathBuf>,
}

/// Walk from `cwd` to the filesystem root, collecting config files in
/// root-to-cwd order so that nearer files win when merged.
fn discover_project(cwd: &Path) -> ProjectConfigs {
    let mut levels: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    let mut dir = Some(cwd);

    while let Some(current) = dir {
        let mut files = Vec::new();
        for name in ["opencode.json", "opencode.jsonc"] {
            let path = current.join(name);
            if path.is_file() {
                files.push(path);
            }
        }
        let nested = current.join(".opencode");
        for name in ["opencode.json", "opencode.jsonc"] {
            let path = nested.join(name);
            if path.is_file() {
                files.push(path);
            }
        }
        if !files.is_empty() {
            levels.push((current.to_path_buf(), files));
        }
        dir = current.parent();
    }

    let root = levels
        .first()
        .map_or_else(|| cwd.to_path_buf(), |(dir, _)| dir.clone());
    levels.reverse();

    let files = levels.into_iter().flat_map(|(_, files)| files).collect();
    ProjectConfigs { root, files }
}

fn load_into(
    path: &Path,
    env: &BTreeMap<String, String>,
    merged: &mut Value,
    sources: &mut Vec<PathBuf>,
) -> Result<(), ConfigError> {
    let text = fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;

    sources.push(path.to_path_buf());

    if text.trim().is_empty() {
        return Ok(());
    }

    let mut value: Value = json5::from_str(&text).map_err(|error| ConfigError::Parse {
        path: path.to_path_buf(),
        message: error.to_string(),
    })?;

    let base = path.parent().unwrap_or_else(|| Path::new("."));
    substitute_value(&mut value, base, env)?;
    merge_values(merged, value);
    Ok(())
}

/// Recursively substitute `{env:VAR}` and `{file:path}` in string values.
///
/// Object keys are left untouched.
fn substitute_value(
    value: &mut Value,
    base: &Path,
    env: &BTreeMap<String, String>,
) -> Result<(), ConfigError> {
    match value {
        Value::String(text) => {
            *text = substitute_string(text, base, env)?;
        }
        Value::Array(items) => {
            for item in items {
                substitute_value(item, base, env)?;
            }
        }
        Value::Object(map) => {
            for item in map.values_mut() {
                substitute_value(item, base, env)?;
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
    Ok(())
}

fn substitute_string(
    input: &str,
    base: &Path,
    env: &BTreeMap<String, String>,
) -> Result<String, ConfigError> {
    let mut output = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(start) = rest.find('{') {
        output.push_str(&rest[..start]);
        let candidate = &rest[start..];

        let Some(end) = candidate.find('}') else {
            output.push_str(candidate);
            return Ok(output);
        };

        let token = &candidate[1..end];
        if let Some(name) = token.strip_prefix("env:") {
            if let Some(value) = env.get(name) {
                output.push_str(value);
            }
        } else if let Some(relative) = token.strip_prefix("file:") {
            let path = base.join(relative);
            let content = fs::read_to_string(&path).map_err(|source| ConfigError::Io {
                path: path.clone(),
                source,
            })?;
            output.push_str(trim_trailing_newline(&content));
        } else {
            output.push_str(&candidate[..=end]);
        }

        rest = &candidate[end + 1..];
    }

    output.push_str(rest);
    Ok(output)
}

fn trim_trailing_newline(text: &str) -> &str {
    if let Some(stripped) = text.strip_suffix("\r\n") {
        stripped
    } else if let Some(stripped) = text.strip_suffix('\n') {
        stripped
    } else if let Some(stripped) = text.strip_suffix('\r') {
        stripped
    } else {
        text
    }
}

/// Deep-merge `over` into `base`; maps merge recursively, everything else is
/// replaced by the higher-priority value.
fn merge_values(base: &mut Value, over: Value) {
    match (base, over) {
        (Value::Object(base), Value::Object(over)) => {
            for (key, value) in over {
                match base.get_mut(&key) {
                    Some(existing) => merge_values(existing, value),
                    None => {
                        base.insert(key, value);
                    }
                }
            }
        }
        (base, over) => *base = over,
    }
}

fn normalize_config(config: &mut Config) {
    let mut agents = BTreeMap::new();
    for (name, mut agent) in std::mem::take(&mut config.agent) {
        if agent.name.is_empty() {
            agent.name.clone_from(&name);
        }
        if agent.prompt.is_empty() {
            agent.prompt = DEFAULT_AGENT_PROMPT.to_owned();
        }
        agents.insert(name, agent);
    }
    config.agent = agents;

    let mut commands = BTreeMap::new();
    for (name, mut command) in std::mem::take(&mut config.command) {
        if command.name.is_empty() {
            command.name.clone_from(&name);
        }
        commands.insert(name, command);
    }
    config.command = commands;
}

fn collect_agents(
    dir: &Path,
    out: &mut BTreeMap<String, AgentDefinition>,
    sources: &mut Vec<PathBuf>,
) -> Result<(), ConfigError> {
    if !dir.is_dir() {
        return Ok(());
    }
    sources.push(dir.to_path_buf());
    for agent in load_agents_from_dir(dir)? {
        out.insert(agent.name.clone(), agent);
    }
    Ok(())
}

fn collect_commands(
    dir: &Path,
    out: &mut BTreeMap<String, CommandDefinition>,
    sources: &mut Vec<PathBuf>,
) -> Result<(), ConfigError> {
    if !dir.is_dir() {
        return Ok(());
    }
    sources.push(dir.to_path_buf());
    for command in load_commands_from_dir(dir)? {
        out.insert(command.name.clone(), command);
    }
    Ok(())
}

fn load_instructions(
    root: &Path,
    patterns: &[String],
) -> Result<Vec<InstructionFile>, ConfigError> {
    if patterns.is_empty() {
        let path = root.join("AGENTS.md");
        if !path.is_file() {
            return Ok(Vec::new());
        }
        return Ok(vec![read_instruction(&path)?]);
    }

    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = Glob::new(pattern).map_err(|error| ConfigError::Invalid {
            message: format!("invalid instructions glob {pattern:?}: {error}"),
        })?;
        builder.add(glob);
    }
    let set = builder.build().map_err(|error| ConfigError::Invalid {
        message: error.to_string(),
    })?;

    let mut matches = BTreeSet::new();
    walk_matching(root, root, &set, &mut matches)?;

    let mut instructions = Vec::with_capacity(matches.len());
    for path in matches {
        instructions.push(read_instruction(&path)?);
    }
    Ok(instructions)
}

fn walk_matching(
    root: &Path,
    dir: &Path,
    set: &globset::GlobSet,
    out: &mut BTreeSet<PathBuf>,
) -> Result<(), ConfigError> {
    let entries = fs::read_dir(dir).map_err(|source| ConfigError::Io {
        path: dir.to_path_buf(),
        source,
    })?;

    for entry in entries {
        let entry = entry.map_err(|source| ConfigError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(|source| ConfigError::Io {
            path: path.clone(),
            source,
        })?;

        if file_type.is_dir() {
            if entry.file_name() == ".git" {
                continue;
            }
            walk_matching(root, &path, set, out)?;
        } else if file_type.is_file()
            && let Ok(relative) = path.strip_prefix(root)
            && set.is_match(relative)
        {
            out.insert(path);
        }
    }
    Ok(())
}

fn read_instruction(path: &Path) -> Result<InstructionFile, ConfigError> {
    let content = fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(InstructionFile {
        path: path.to_path_buf(),
        content,
    })
}

fn dedupe(paths: &mut Vec<PathBuf>) {
    let mut seen = BTreeSet::new();
    paths.retain(|path| seen.insert(path.clone()));
}

#[cfg(test)]
mod tests {
    use super::resolve_config_dir;
    use std::path::PathBuf;

    #[test]
    fn xdg_config_home_wins_when_absolute() {
        assert_eq!(
            resolve_config_dir(
                Some(PathBuf::from("/xdg")),
                Some(PathBuf::from("/home/u")),
                Some(PathBuf::from("/Library/Application Support")),
            ),
            Some(PathBuf::from("/xdg"))
        );
    }

    #[test]
    fn relative_xdg_config_home_is_ignored() {
        assert_eq!(
            resolve_config_dir(
                Some(PathBuf::from("relative/path")),
                Some(PathBuf::from("/home/u")),
                None,
            ),
            Some(PathBuf::from("/home/u/.config"))
        );
    }

    /// On macOS `dirs::config_dir` yields `~/Library/Application Support`,
    /// but OpenCode keeps its global config in `~/.config/opencode`.
    #[test]
    fn home_dot_config_beats_platform_fallback() {
        assert_eq!(
            resolve_config_dir(
                None,
                Some(PathBuf::from("/Users/u")),
                Some(PathBuf::from("/Users/u/Library/Application Support")),
            ),
            Some(PathBuf::from("/Users/u/.config"))
        );
    }

    #[test]
    fn falls_back_to_platform_dir_without_home() {
        assert_eq!(
            resolve_config_dir(None, None, Some(PathBuf::from("/fallback"))),
            Some(PathBuf::from("/fallback"))
        );
    }
}
