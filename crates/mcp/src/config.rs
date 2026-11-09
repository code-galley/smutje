// SPDX-License-Identifier: AGPL-3.0-or-later
//! OpenCode-compatible `mcp` configuration parsing.

use std::{collections::BTreeMap, path::PathBuf, time::Duration};

use serde_json::{Map, Value};
use smutje_config::LoadedConfig;

use crate::error::McpError;

/// Default timeout for ordinary requests, matching OpenCode's generous default.
pub const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Default timeout for start-up (the `initialize` handshake).
pub const DEFAULT_STARTUP_TIMEOUT: Duration = Duration::from_secs(20);

/// One MCP server entry from `opencode.json`'s `mcp` object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerConfig {
    /// Name used to namespace tools and identify the server in logs.
    pub name: String,
    /// Whether [`crate::connect_all`] should start this server.
    pub enabled: bool,
    /// How to reach the server.
    pub transport: McpTransportConfig,
    /// Timeout applied to ordinary requests such as `tools/list` and `tools/call`.
    pub request_timeout: Duration,
    /// Timeout applied to the `initialize` handshake while connecting.
    pub startup_timeout: Duration,
}

/// Transport configuration for an MCP server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpTransportConfig {
    /// A child process speaking newline-delimited JSON-RPC over stdio.
    Local {
        /// Executable followed by its arguments.
        command: Vec<String>,
        /// Extra environment variables layered over the inherited environment.
        environment: BTreeMap<String, String>,
        /// Working directory for the child process.
        cwd: Option<PathBuf>,
    },
    /// A streamable HTTP endpoint.
    ///
    /// Authentication uses the configured headers or a static bearer token.
    /// OAuth discovery is intentionally not implemented: deployments that need
    /// OAuth must inject a valid token into `headers`.
    Remote {
        /// Endpoint URL.
        url: String,
        /// Extra headers sent with every request.
        headers: BTreeMap<String, String>,
    },
}

impl McpServerConfig {
    /// Reads the `mcp` section from a loaded OpenCode configuration.
    ///
    /// Invalid entries are logged with [`tracing::warn`] and skipped so that one
    /// broken server cannot prevent the others from starting.
    #[must_use]
    pub fn from_loaded_config(config: &LoadedConfig) -> Vec<Self> {
        let Some(value) = config.config.extra.get("mcp") else {
            return Vec::new();
        };
        let Some(entries) = value.as_object() else {
            tracing::warn!("`mcp` config is not an object; ignoring it");
            return Vec::new();
        };

        entries
            .iter()
            .filter_map(|(name, value)| match Self::parse(name, value) {
                Ok(config) => Some(config),
                Err(error) => {
                    tracing::warn!(server = %name, %error, "skipping invalid MCP server config");
                    None
                }
            })
            .collect()
    }

    /// Parses one named `mcp` entry.
    pub fn parse(name: &str, value: &Value) -> Result<Self, McpError> {
        let object = value
            .as_object()
            .ok_or_else(|| config_error(name, "server entry must be a JSON object"))?;

        let enabled = match object.get("enabled") {
            Some(Value::Bool(enabled)) => *enabled,
            Some(_) => return Err(config_error(name, "`enabled` must be a boolean")),
            None => true,
        };

        let request_timeout = duration_field(object, "timeout", DEFAULT_REQUEST_TIMEOUT, name);
        let startup_timeout =
            duration_field(object, "startupTimeout", DEFAULT_STARTUP_TIMEOUT, name);

        let transport = Self::parse_transport(name, object)?;

        Ok(Self {
            name: name.to_owned(),
            enabled,
            transport,
            request_timeout,
            startup_timeout,
        })
    }

    fn parse_transport(
        name: &str,
        object: &Map<String, Value>,
    ) -> Result<McpTransportConfig, McpError> {
        let kind = match object.get("type") {
            Some(Value::String(kind)) => kind.as_str(),
            Some(_) => return Err(config_error(name, "`type` must be a string")),
            None if object.contains_key("command") => "local",
            None if object.contains_key("url") => "remote",
            None => {
                return Err(config_error(
                    name,
                    "missing `type` (expected \"local\" or \"remote\")",
                ));
            }
        };

        match kind {
            "local" => Ok(McpTransportConfig::Local {
                command: parse_command(name, object.get("command"))?,
                environment: string_map(name, "environment", object.get("environment"))?,
                cwd: parse_cwd(name, object.get("cwd"))?,
            }),
            "remote" => {
                let url = object
                    .get("url")
                    .and_then(Value::as_str)
                    .filter(|url| !url.is_empty())
                    .ok_or_else(|| {
                        config_error(name, "remote servers require a non-empty `url` string")
                    })?;
                Ok(McpTransportConfig::Remote {
                    url: url.to_owned(),
                    headers: string_map(name, "headers", object.get("headers"))?,
                })
            }
            other => Err(config_error(
                name,
                format!("unknown transport type `{other}`"),
            )),
        }
    }
}

fn config_error(server: &str, message: impl Into<String>) -> McpError {
    McpError::Config {
        server: server.to_owned(),
        message: message.into(),
    }
}

fn duration_field(
    object: &Map<String, Value>,
    key: &str,
    default: Duration,
    name: &str,
) -> Duration {
    match object.get(key) {
        None => default,
        Some(value) => match value.as_u64() {
            Some(seconds) => Duration::from_secs(seconds),
            None => {
                tracing::warn!(
                    server = %name,
                    field = key,
                    "MCP timeout must be an integer number of seconds; using the default"
                );
                default
            }
        },
    }
}

fn parse_command(name: &str, value: Option<&Value>) -> Result<Vec<String>, McpError> {
    match value {
        Some(Value::Array(items)) => {
            let mut command = Vec::with_capacity(items.len());
            for item in items {
                let arg = item
                    .as_str()
                    .ok_or_else(|| config_error(name, "`command` array entries must be strings"))?;
                command.push(arg.to_owned());
            }
            if command.is_empty() {
                return Err(config_error(name, "`command` must not be empty"));
            }
            Ok(command)
        }
        Some(Value::String(program)) => {
            tracing::warn!(
                server = %name,
                "MCP `command` must be an array; treating the string as the executable"
            );
            Ok(vec![program.clone()])
        }
        Some(_) => Err(config_error(name, "`command` must be an array of strings")),
        None => Err(config_error(name, "local servers require a `command`")),
    }
}

fn parse_cwd(name: &str, value: Option<&Value>) -> Result<Option<PathBuf>, McpError> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(path)) => Ok(Some(PathBuf::from(path))),
        Some(_) => Err(config_error(name, "`cwd` must be a string")),
    }
}

fn string_map(
    name: &str,
    field: &str,
    value: Option<&Value>,
) -> Result<BTreeMap<String, String>, McpError> {
    match value {
        None | Some(Value::Null) => Ok(BTreeMap::new()),
        Some(Value::Object(map)) => {
            let mut out = BTreeMap::new();
            for (key, value) in map {
                let value = value.as_str().ok_or_else(|| {
                    config_error(name, format!("`{field}` values must be strings"))
                })?;
                out.insert(key.clone(), value.to_owned());
            }
            Ok(out)
        }
        Some(_) => Err(config_error(name, format!("`{field}` must be an object"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use smutje_config::ConfigLoader;

    #[test]
    fn parses_local_server() {
        let config = McpServerConfig::parse(
            "files",
            &json!({
                "type": "local",
                "command": ["npx", "-y", "server-files"],
                "environment": {"TOKEN": "abc"},
                "cwd": "/tmp/project",
                "timeout": 5
            }),
        )
        .unwrap();

        assert_eq!(config.name, "files");
        assert!(config.enabled);
        assert_eq!(config.request_timeout, Duration::from_secs(5));
        assert_eq!(config.startup_timeout, DEFAULT_STARTUP_TIMEOUT);
        assert_eq!(
            config.transport,
            McpTransportConfig::Local {
                command: vec!["npx".into(), "-y".into(), "server-files".into()],
                environment: [("TOKEN".to_owned(), "abc".to_owned())]
                    .into_iter()
                    .collect(),
                cwd: Some(PathBuf::from("/tmp/project")),
            }
        );
    }

    #[test]
    fn string_command_is_treated_as_executable() {
        let config =
            McpServerConfig::parse("solo", &json!({"type": "local", "command": "my-server"}))
                .unwrap();
        assert_eq!(
            config.transport,
            McpTransportConfig::Local {
                command: vec!["my-server".into()],
                environment: BTreeMap::new(),
                cwd: None,
            }
        );
    }

    #[test]
    fn parses_remote_server_and_disabled_flag() {
        let config = McpServerConfig::parse(
            "web",
            &json!({
                "type": "remote",
                "url": "https://mcp.example.test/mcp",
                "headers": {"Authorization": "Bearer x"},
                "enabled": false,
                "startupTimeout": 3
            }),
        )
        .unwrap();

        assert!(!config.enabled);
        assert_eq!(config.startup_timeout, Duration::from_secs(3));
        assert_eq!(
            config.transport,
            McpTransportConfig::Remote {
                url: "https://mcp.example.test/mcp".into(),
                headers: [("Authorization".to_owned(), "Bearer x".to_owned())]
                    .into_iter()
                    .collect(),
            }
        );
    }

    #[test]
    fn infers_transport_without_type() {
        let local = McpServerConfig::parse("a", &json!({"command": ["x"]})).unwrap();
        assert!(matches!(local.transport, McpTransportConfig::Local { .. }));

        let remote = McpServerConfig::parse("b", &json!({"url": "https://example.test"})).unwrap();
        assert!(matches!(
            remote.transport,
            McpTransportConfig::Remote { .. }
        ));
    }

    #[test]
    fn rejects_invalid_shapes() {
        for value in [
            json!("not-an-object"),
            json!({"type": "local"}),
            json!({"type": "local", "command": []}),
            json!({"type": "local", "command": [1, 2]}),
            json!({"type": "remote"}),
            json!({"type": "remote", "url": ""}),
            json!({"type": "carrier-pigeon"}),
            json!({"type": "local", "command": ["x"], "enabled": "yes"}),
            json!({"type": "local", "command": ["x"], "environment": {"K": 1}}),
        ] {
            assert!(
                McpServerConfig::parse("bad", &value).is_err(),
                "expected {value} to be rejected"
            );
        }
    }

    #[test]
    fn defaults_are_applied() {
        let config =
            McpServerConfig::parse("x", &json!({"type": "local", "command": ["x"]})).unwrap();
        assert!(config.enabled);
        assert_eq!(config.request_timeout, DEFAULT_REQUEST_TIMEOUT);
        assert_eq!(config.startup_timeout, DEFAULT_STARTUP_TIMEOUT);
    }

    #[test]
    fn from_loaded_config_reads_mcp_section_and_skips_invalid() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let project = dir.path().join("project");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            project.join("opencode.json"),
            r#"{
                "mcp": {
                    "local-one": {"type": "local", "command": ["echo", "hi"]},
                    "remote-one": {"type": "remote", "url": "https://example.test", "enabled": false},
                    "broken": {"type": "nonsense"}
                }
            }"#,
        )
        .unwrap();

        let loaded = ConfigLoader::new(&project)
            .with_home(home)
            .load()
            .expect("config loads");
        let configs = McpServerConfig::from_loaded_config(&loaded);

        assert_eq!(configs.len(), 2);
        assert!(configs.iter().any(|config| config.name == "local-one"));
        let remote = configs
            .iter()
            .find(|config| config.name == "remote-one")
            .expect("remote entry");
        assert!(!remote.enabled);
    }

    #[test]
    fn from_loaded_config_without_section_is_empty() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        let loaded = ConfigLoader::new(dir.path())
            .with_home(home)
            .load()
            .expect("config loads");
        assert!(McpServerConfig::from_loaded_config(&loaded).is_empty());
    }
}
