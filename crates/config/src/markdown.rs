// SPDX-License-Identifier: AGPL-3.0-or-later
//! Parsing for OpenCode markdown agent and command files.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::loader::ConfigError;
use crate::types::{
    AgentDefinition, AgentMode, CommandDefinition, DEFAULT_AGENT_PROMPT, PermissionConfig,
};

#[derive(Debug, Default, Deserialize)]
struct AgentFrontmatter {
    description: Option<String>,
    mode: Option<AgentMode>,
    model: Option<String>,
    temperature: Option<f32>,
    tools: Option<BTreeMap<String, bool>>,
    permission: Option<PermissionConfig>,
}

#[derive(Debug, Default, Deserialize)]
struct CommandFrontmatter {
    description: Option<String>,
    agent: Option<String>,
    model: Option<String>,
    subtask: Option<bool>,
}

/// Load every `*.md` file in `dir` as an agent definition.
///
/// The caller is responsible for checking that the directory exists.
pub(crate) fn load_agents_from_dir(dir: &Path) -> Result<Vec<AgentDefinition>, ConfigError> {
    let mut agents = Vec::new();
    for path in markdown_files(dir)? {
        agents.push(parse_agent_file(&path)?);
    }
    Ok(agents)
}

/// Load every `*.md` file in `dir` as a command definition.
///
/// The caller is responsible for checking that the directory exists.
pub(crate) fn load_commands_from_dir(dir: &Path) -> Result<Vec<CommandDefinition>, ConfigError> {
    let mut commands = Vec::new();
    for path in markdown_files(dir)? {
        commands.push(parse_command_file(&path)?);
    }
    Ok(commands)
}

fn markdown_files(dir: &Path) -> Result<Vec<PathBuf>, ConfigError> {
    let entries = fs::read_dir(dir).map_err(|source| ConfigError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| ConfigError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if path.is_file() && path.extension().is_some_and(|ext| ext == "md") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn parse_agent_file(path: &Path) -> Result<AgentDefinition, ConfigError> {
    let text = read(path)?;
    let (frontmatter, body) =
        match split_frontmatter(&text).map_err(|message| ConfigError::Frontmatter {
            path: path.to_path_buf(),
            message: message.to_owned(),
        })? {
            Some((frontmatter, body)) => (Some(frontmatter), body),
            None => (None, text.as_str()),
        };

    let mut agent = AgentDefinition {
        name: file_stem(path),
        ..AgentDefinition::default()
    };

    if let Some(frontmatter) = frontmatter
        && !frontmatter.trim().is_empty()
    {
        let parsed: AgentFrontmatter =
            serde_yaml_ng::from_str(frontmatter).map_err(|error| ConfigError::Frontmatter {
                path: path.to_path_buf(),
                message: error.to_string(),
            })?;
        agent.description = parsed.description;
        agent.mode = parsed.mode.unwrap_or_default();
        agent.model = parsed.model;
        agent.temperature = parsed.temperature;
        agent.tools = parsed.tools;
        agent.permission = parsed.permission;
    }

    agent.prompt = if body.trim().is_empty() {
        DEFAULT_AGENT_PROMPT.to_owned()
    } else {
        body.trim().to_owned()
    };

    Ok(agent)
}

fn parse_command_file(path: &Path) -> Result<CommandDefinition, ConfigError> {
    let text = read(path)?;
    let (frontmatter, body) =
        match split_frontmatter(&text).map_err(|message| ConfigError::Frontmatter {
            path: path.to_path_buf(),
            message: message.to_owned(),
        })? {
            Some((frontmatter, body)) => (Some(frontmatter), body),
            None => (None, text.as_str()),
        };

    let mut command = CommandDefinition {
        name: file_stem(path),
        ..CommandDefinition::default()
    };

    if let Some(frontmatter) = frontmatter
        && !frontmatter.trim().is_empty()
    {
        let parsed: CommandFrontmatter =
            serde_yaml_ng::from_str(frontmatter).map_err(|error| ConfigError::Frontmatter {
                path: path.to_path_buf(),
                message: error.to_string(),
            })?;
        command.description = parsed.description;
        command.agent = parsed.agent;
        command.model = parsed.model;
        command.subtask = parsed.subtask.unwrap_or(false);
    }

    command.template = body.trim().to_owned();
    Ok(command)
}

fn read(path: &Path) -> Result<String, ConfigError> {
    fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// Split optional `---` delimited YAML frontmatter from the markdown body.
///
/// Returns `Ok(None)` when the file does not start with a delimiter and
/// `Err` when it starts one but never closes it.
fn split_frontmatter(text: &str) -> Result<Option<(&str, &str)>, &'static str> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.split_inclusive('\n');
    let Some(first) = lines.next() else {
        return Ok(None);
    };

    if first.trim_end_matches(['\r', '\n']).trim() != "---" {
        return Ok(None);
    }

    let after_first = &text[first.len()..];
    let mut consumed = 0usize;
    for line in after_first.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']).trim() == "---" {
            let frontmatter = &after_first[..consumed];
            let body_start = first.len() + consumed + line.len();
            return Ok(Some((frontmatter, &text[body_start..])));
        }
        consumed += line.len();
    }

    Err("opening `---` frontmatter delimiter has no closing `---`")
}
