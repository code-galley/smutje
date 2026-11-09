// SPDX-License-Identifier: AGPL-3.0-or-later
//! Language-server configuration defaults and OpenCode-compatible overrides.

use std::{collections::BTreeMap, time::Duration};

use serde::Deserialize;
use serde_json::Value;
use smutje_config::LoadedConfig;

const DEFAULT_DIAGNOSTICS_TIMEOUT: Duration = Duration::from_secs(8);

/// Configuration for one language server.
#[derive(Debug, Clone)]
pub struct LspServerConfig {
    /// Stable identifier used as the config key and in logs.
    pub id: String,
    /// Executable followed by arguments, for example `["rust-analyzer"]`.
    pub command: Vec<String>,
    /// File extensions handled by this server, including the leading dot.
    pub extensions: Vec<String>,
    /// Extra environment variables for the server process.
    pub environment: BTreeMap<String, String>,
    /// Whether this server may be started.
    pub enabled: bool,
    /// Value for the LSP `initializationOptions` field.
    pub initialization_options: Option<Value>,
    /// How long to wait for diagnostics after a document change.
    pub diagnostics_timeout: Duration,
}

impl LspServerConfig {
    /// The built-in language-server list.
    #[must_use]
    pub fn defaults() -> Vec<Self> {
        vec![
            builtin("rust-analyzer", &["rust-analyzer"], &[".rs"]),
            builtin(
                "typescript",
                &["typescript-language-server", "--stdio"],
                &[".ts", ".tsx", ".js", ".jsx"],
            ),
            builtin("pyright", &["pyright-langserver", "--stdio"], &[".py"]),
            builtin("gopls", &["gopls"], &[".go"]),
            builtin("clangd", &["clangd"], &[".c", ".h", ".cc", ".cpp", ".hpp"]),
        ]
    }

    /// Merges built-in defaults with the `lsp` section of a loaded config.
    ///
    /// Entries are keyed by server id. An entry with `enabled: false` removes a
    /// built-in server; an unknown id adds a new one when it has a command.
    #[must_use]
    pub fn from_loaded_config(config: &LoadedConfig) -> Vec<Self> {
        let mut servers = Self::defaults();
        let Some(value) = config.config.extra.get("lsp") else {
            return servers;
        };
        let Some(entries) = value.as_object() else {
            tracing::warn!("`lsp` config must be an object; using built-in defaults");
            return servers;
        };

        for (id, raw) in entries {
            if raw.is_null() || raw.as_bool() == Some(false) {
                servers.retain(|server| server.id != *id);
                continue;
            }

            let parsed: LspOverride = match serde_json::from_value(raw.clone()) {
                Ok(parsed) => parsed,
                Err(error) => {
                    tracing::warn!(server = %id, %error, "ignoring invalid lsp server config");
                    continue;
                }
            };

            if parsed.enabled == Some(false) {
                servers.retain(|server| server.id != *id);
                continue;
            }

            if let Some(server) = servers.iter_mut().find(|server| server.id == *id) {
                server.apply_override(id, parsed);
            } else if let Some(server) = Self::from_override(id, parsed) {
                servers.push(server);
            }
        }

        servers
    }

    fn apply_override(&mut self, id: &str, parsed: LspOverride) {
        if let Some(command) = parsed.command {
            let command = command.into_vec(id);
            if !command.is_empty() {
                self.command = command;
            }
        }
        if let Some(extensions) = parsed.extensions {
            self.extensions = normalize_extensions(extensions);
        }
        if let Some(environment) = parsed.environment {
            self.environment = environment;
        }
        if let Some(options) = parsed.initialization_options {
            self.initialization_options = Some(options);
        }
        if let Some(milliseconds) = parsed.diagnostics_timeout_ms {
            self.diagnostics_timeout = Duration::from_millis(milliseconds);
        }
    }

    fn from_override(id: &str, parsed: LspOverride) -> Option<Self> {
        let command = parsed.command?.into_vec(id);
        if command.is_empty() {
            tracing::warn!(server = %id, "ignoring lsp server with an empty command");
            return None;
        }

        Some(Self {
            id: id.to_owned(),
            command,
            extensions: normalize_extensions(parsed.extensions.unwrap_or_default()),
            environment: parsed.environment.unwrap_or_default(),
            enabled: true,
            initialization_options: parsed.initialization_options,
            diagnostics_timeout: parsed
                .diagnostics_timeout_ms
                .map_or(DEFAULT_DIAGNOSTICS_TIMEOUT, Duration::from_millis),
        })
    }
}

fn builtin(id: &str, command: &[&str], extensions: &[&str]) -> LspServerConfig {
    LspServerConfig {
        id: id.to_owned(),
        command: command.iter().map(|part| (*part).to_owned()).collect(),
        extensions: extensions
            .iter()
            .map(|extension| (*extension).to_owned())
            .collect(),
        environment: BTreeMap::new(),
        enabled: true,
        initialization_options: None,
        diagnostics_timeout: DEFAULT_DIAGNOSTICS_TIMEOUT,
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LspOverride {
    command: Option<CommandSpec>,
    extensions: Option<Vec<String>>,
    environment: Option<BTreeMap<String, String>>,
    enabled: Option<bool>,
    initialization_options: Option<Value>,
    diagnostics_timeout_ms: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum CommandSpec {
    List(Vec<String>),
    Single(String),
}

impl CommandSpec {
    fn into_vec(self, id: &str) -> Vec<String> {
        match self {
            Self::List(command) => command,
            Self::Single(command) => {
                tracing::warn!(
                    server = %id,
                    "lsp `command` was a string; splitting on whitespace"
                );
                command.split_whitespace().map(str::to_owned).collect()
            }
        }
    }
}

pub(crate) fn normalize_extension(extension: &str) -> String {
    let trimmed = extension.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        String::new()
    } else if trimmed.starts_with('.') {
        trimmed
    } else {
        format!(".{trimmed}")
    }
}

fn normalize_extensions(extensions: Vec<String>) -> Vec<String> {
    extensions
        .into_iter()
        .map(|extension| normalize_extension(&extension))
        .filter(|extension| !extension.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::json;
    use smutje_config::ConfigLoader;

    use super::*;

    fn load(dir: &Path, value: Value) -> LoadedConfig {
        fs::write(
            dir.join("opencode.json"),
            serde_json::to_string(&value).unwrap(),
        )
        .unwrap();
        ConfigLoader::new(dir)
            .with_home(dir.join("home"))
            .load()
            .unwrap()
    }

    #[test]
    fn builtin_defaults_are_complete() {
        let defaults = LspServerConfig::defaults();
        assert_eq!(defaults.len(), 5);

        let rust = defaults
            .iter()
            .find(|server| server.id == "rust-analyzer")
            .unwrap();
        assert_eq!(rust.command, vec!["rust-analyzer"]);
        assert_eq!(rust.extensions, vec![".rs"]);
        assert!(rust.enabled);
        assert_eq!(rust.diagnostics_timeout, Duration::from_secs(8));
    }

    #[test]
    fn merges_overrides_and_removes_disabled_servers() {
        let dir = tempfile::tempdir().unwrap();
        let loaded = load(
            dir.path(),
            json!({
                "lsp": {
                    "rust-analyzer": {
                        "command": ["ra", "--stdio"],
                        "extensions": ["rs"],
                        "environment": { "RUST_LOG": "debug" },
                        "initializationOptions": { "checkOnSave": true },
                        "diagnosticsTimeoutMs": 1234
                    },
                    "pyright": { "enabled": false }
                }
            }),
        );

        let configs = LspServerConfig::from_loaded_config(&loaded);

        let rust = configs
            .iter()
            .find(|server| server.id == "rust-analyzer")
            .unwrap();
        assert_eq!(rust.command, vec!["ra", "--stdio"]);
        assert_eq!(rust.extensions, vec![".rs"]);
        assert_eq!(
            rust.environment.get("RUST_LOG").map(String::as_str),
            Some("debug")
        );
        assert_eq!(
            rust.initialization_options,
            Some(json!({ "checkOnSave": true }))
        );
        assert_eq!(rust.diagnostics_timeout, Duration::from_millis(1234));

        assert!(configs.iter().all(|server| server.id != "pyright"));
    }

    #[test]
    fn adds_unknown_servers_and_splits_string_commands() {
        let dir = tempfile::tempdir().unwrap();
        let loaded = load(
            dir.path(),
            json!({
                "lsp": {
                    "my-lsp": {
                        "command": "my-lsp --stdio",
                        "extensions": ["my"],
                        "environment": { "MY_FLAG": "1" }
                    }
                }
            }),
        );

        let configs = LspServerConfig::from_loaded_config(&loaded);
        let custom = configs.iter().find(|server| server.id == "my-lsp").unwrap();

        assert_eq!(custom.command, vec!["my-lsp", "--stdio"]);
        assert_eq!(custom.extensions, vec![".my"]);
        assert_eq!(
            custom.environment.get("MY_FLAG").map(String::as_str),
            Some("1")
        );
        assert!(custom.enabled);
        assert_eq!(custom.diagnostics_timeout, Duration::from_secs(8));
    }
}
