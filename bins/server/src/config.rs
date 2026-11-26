// SPDX-License-Identifier: AGPL-3.0-or-later
//! Server runtime configuration.
//!
//! Configuration is read from an optional TOML file (path in
//! `SMUTJE_CONFIG`) and then overridden by environment variables. The file is
//! deliberately small for Phase 1; richer server settings are added alongside
//! the features that need them.

use std::{net::SocketAddr, path::PathBuf, time::Duration};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

/// Default listen address.
pub const DEFAULT_LISTEN: &str = "0.0.0.0:8080";
/// Default database URL, matching `deploy/docker-compose.yml`.
pub const DEFAULT_DATABASE_URL: &str = "postgres://smutje:smutje@localhost:5432/smutje";
/// Default development bearer token.
pub const DEFAULT_DEV_TOKEN: &str = "dev-token";
/// Default display name of the development user.
pub const DEFAULT_DEV_USER: &str = "dev";
/// Default broadcast buffer size for live events.
pub const DEFAULT_EVENT_BUFFER: usize = 1024;

/// Effective server configuration.
#[derive(Debug, Clone)]
pub struct Settings {
    /// Address the HTTP server binds to.
    pub listen: SocketAddr,
    /// Postgres connection string.
    pub database_url: String,
    /// Static bearer token used by the Phase 1 development auth.
    pub dev_token: String,
    /// Display name of the single development user.
    pub dev_user: String,
    /// Broadcast channel capacity for live session events.
    pub event_buffer: usize,
    /// Directory holding project working copies and caches.
    pub data_dir: PathBuf,
    /// Overrides the home directory used to find the global OpenCode config
    /// (`<config_home>/.config/opencode`). Production leaves this `None` so the
    /// real user configuration applies; tests point it at an empty directory so
    /// a developer's global `mcp` servers never leak into the project view.
    pub config_home: Option<PathBuf>,
    /// Model used when a session names none, in `provider/model` form.
    pub default_model: Option<String>,
    /// Optional JSON script that registers a scripted mock provider.
    pub mock_script: Option<PathBuf>,
    /// Container image for the project sandbox. When unset, the Phase 2
    /// executor runs commands in a local working copy (development only).
    pub sandbox_image: Option<String>,
    /// How long a permission prompt waits for an answer before auto-denying.
    pub permission_timeout: Duration,
    /// How long a registered executor may go silent before it is retired.
    pub executor_timeout: Duration,
    /// Whether sessions fall back to the server when their executor vanishes.
    ///
    /// Disabled, a session stays assigned to its device and waits for it,
    /// which is what an operator pinning work to one machine expects.
    pub executor_fallback: bool,
    /// Whether permission prompts are auto-approved (development and tests).
    pub auto_approve: bool,
    /// Base64-encoded 32-byte key for secrets at rest. Derives from the dev
    /// token when unset, which is development-only.
    pub encryption_key: Option<String>,
    /// Whether Jujutsu project sync is enabled.
    pub sync_enabled: bool,
    /// `jj` binary used for project repositories.
    pub jj_binary: PathBuf,
    /// `git` binary used to create bare server remotes.
    pub git_binary: PathBuf,
    /// Largest file allowed before sync reports it as large.
    pub max_file_bytes: u64,
    /// Path to the TOML authentication provider configuration.
    pub auth_config: Option<PathBuf>,
    /// Public base URL of this server (used for client metadata defaults).
    pub public_url: Option<String>,
    /// Access-token lifetime in seconds.
    pub access_token_ttl: Duration,
    /// Refresh-token lifetime in seconds.
    pub refresh_token_ttl: Duration,
    /// Login-state lifetime in seconds.
    pub auth_state_ttl: Duration,
    /// Directory containing the built web client (`index.html`, `*.js/.wasm`).
    pub web_dir: Option<PathBuf>,
    /// Allowed CORS origins for a separately hosted dev web client.
    pub cors_origins: Vec<String>,
    /// Allowed redirect prefixes for web login codes.
    pub allowed_redirects: Vec<String>,
}

impl Settings {
    /// Loads settings from the optional config file and the environment.
    pub fn load() -> Result<Self> {
        let file = match std::env::var("SMUTJE_CONFIG") {
            Ok(path) => {
                let path = PathBuf::from(path);
                let raw = std::fs::read_to_string(&path)
                    .with_context(|| format!("reading config file {}", path.display()))?;
                toml::from_str::<FileSettings>(&raw)
                    .with_context(|| format!("parsing config file {}", path.display()))?
            }
            Err(_) => FileSettings::default(),
        };

        let listen =
            env_or("SMUTJE_LISTEN", file.listen).unwrap_or_else(|| DEFAULT_LISTEN.to_string());
        let listen: SocketAddr = listen
            .parse()
            .with_context(|| format!("invalid listen address `{listen}`"))?;

        let database_url = env_or("DATABASE_URL", file.database_url)
            .unwrap_or_else(|| DEFAULT_DATABASE_URL.to_string());
        let dev_token =
            env_or("SMUTJE_DEV_TOKEN", file.dev_token).unwrap_or_else(|| DEFAULT_DEV_TOKEN.into());
        let dev_user =
            env_or("SMUTJE_DEV_USER", file.dev_user).unwrap_or_else(|| DEFAULT_DEV_USER.into());
        let event_buffer =
            env_or("SMUTJE_EVENT_BUFFER", file.event_buffer).unwrap_or(DEFAULT_EVENT_BUFFER);

        if dev_token.is_empty() {
            bail!("SMUTJE_DEV_TOKEN must not be empty");
        }
        if dev_user.trim().is_empty() {
            bail!("SMUTJE_DEV_USER must not be empty");
        }
        if event_buffer == 0 {
            bail!("SMUTJE_EVENT_BUFFER must be at least 1");
        }

        let data_dir = env_or("SMUTJE_DATA_DIR", file.data_dir)
            .filter(|value| !value.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(default_data_dir);
        let config_home = env_or("SMUTJE_CONFIG_HOME", file.config_home)
            .filter(|value| !value.trim().is_empty())
            .map(PathBuf::from);
        let default_model = env_or("SMUTJE_MODEL", file.default_model).filter(|m| !m.is_empty());
        let mock_script = env_or("SMUTJE_MOCK_SCRIPT", file.mock_script)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let sandbox_image =
            env_or("SMUTJE_SANDBOX_IMAGE", file.sandbox_image).filter(|value| !value.is_empty());
        let permission_timeout_secs: u64 =
            env_or("SMUTJE_PERMISSION_TIMEOUT", file.permission_timeout_secs).unwrap_or(600);
        let executor_timeout_secs: u64 =
            env_or("SMUTJE_EXECUTOR_TIMEOUT", file.executor_timeout_secs).unwrap_or(45);
        let executor_fallback =
            env_flag("SMUTJE_EXECUTOR_FALLBACK", file.executor_fallback).unwrap_or(true);
        let auto_approve = env_flag("SMUTJE_AUTO_APPROVE", file.auto_approve).unwrap_or(false);
        let encryption_key =
            env_or("SMUTJE_ENCRYPTION_KEY", file.encryption_key).filter(|value| !value.is_empty());
        let sync_enabled = env_flag("SMUTJE_SYNC", file.sync_enabled).unwrap_or(true);
        let jj_binary = env_or("SMUTJE_JJ_BINARY", file.jj_binary)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("jj"));
        let git_binary = env_or("SMUTJE_GIT_BINARY", file.git_binary)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("git"));
        let max_file_bytes: u64 =
            env_or("SMUTJE_MAX_FILE_BYTES", file.max_file_bytes).unwrap_or(10 * 1024 * 1024);
        let auth_config = env_or("SMUTJE_AUTH_CONFIG", file.auth_config)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let public_url =
            env_or("SMUTJE_PUBLIC_URL", file.public_url).filter(|value| !value.is_empty());
        let access_token_ttl: u64 =
            env_or("SMUTJE_ACCESS_TOKEN_TTL", file.access_token_ttl).unwrap_or(3_600);
        let refresh_token_ttl: u64 =
            env_or("SMUTJE_REFRESH_TOKEN_TTL", file.refresh_token_ttl).unwrap_or(30 * 24 * 3_600);
        let auth_state_ttl: u64 =
            env_or("SMUTJE_AUTH_STATE_TTL", file.auth_state_ttl).unwrap_or(600);
        let web_dir = env_or("SMUTJE_WEB_DIR", file.web_dir)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        let cors_origins = env_or("SMUTJE_CORS_ORIGINS", file.cors_origins)
            .map(|value: String| {
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|origin| !origin.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let allowed_redirects = env_or("SMUTJE_ALLOWED_REDIRECTS", file.allowed_redirects)
            .map(|value: String| {
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|origin| !origin.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();

        Ok(Self {
            listen,
            database_url,
            dev_token,
            dev_user,
            event_buffer,
            data_dir,
            config_home,
            default_model,
            mock_script,
            sandbox_image,
            permission_timeout: Duration::from_secs(permission_timeout_secs),
            executor_timeout: Duration::from_secs(executor_timeout_secs.max(5)),
            executor_fallback,
            auto_approve,
            encryption_key,
            sync_enabled,
            jj_binary,
            git_binary,
            max_file_bytes,
            auth_config,
            public_url,
            access_token_ttl: Duration::from_secs(access_token_ttl),
            refresh_token_ttl: Duration::from_secs(refresh_token_ttl),
            auth_state_ttl: Duration::from_secs(auth_state_ttl),
            web_dir,
            cors_origins,
            allowed_redirects,
        })
    }

    /// Returns whether the development token is still the well-known default.
    #[must_use]
    pub fn uses_default_dev_token(&self) -> bool {
        self.dev_token == DEFAULT_DEV_TOKEN
    }

    /// Builds settings for tests and embedding. No agent provider is configured.
    #[must_use]
    pub fn for_tests(database_url: impl Into<String>, dev_token: impl Into<String>) -> Self {
        Self {
            listen: "127.0.0.1:0".parse().expect("valid address"),
            database_url: database_url.into(),
            dev_token: dev_token.into(),
            dev_user: "dev".to_string(),
            event_buffer: 64,
            data_dir: std::env::temp_dir().join("smutje-test-data"),
            // An empty home so the developer's real `~/.config/opencode` cannot
            // add MCP servers (or any other global config) to these tests.
            config_home: Some(std::env::temp_dir().join("smutje-test-home")),
            default_model: None,
            mock_script: None,
            sandbox_image: None,
            permission_timeout: Duration::from_secs(5),
            executor_timeout: Duration::from_secs(5),
            executor_fallback: true,
            auto_approve: true,
            encryption_key: None,
            sync_enabled: false,
            jj_binary: PathBuf::from("jj"),
            git_binary: PathBuf::from("git"),
            max_file_bytes: 10 * 1024 * 1024,
            auth_config: None,
            public_url: None,
            access_token_ttl: Duration::from_secs(3_600),
            refresh_token_ttl: Duration::from_secs(30 * 24 * 3_600),
            auth_state_ttl: Duration::from_secs(600),
            web_dir: None,
            cors_origins: Vec::new(),
            allowed_redirects: Vec::new(),
        }
    }
}

fn default_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .map(|dir| dir.join("smutje"))
        .unwrap_or_else(|| std::env::temp_dir().join("smutje"))
}

fn env_flag(key: &str, fallback: Option<bool>) -> Option<bool> {
    match std::env::var(key) {
        Ok(value) => match value.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => {
                tracing::warn!(%key, %value, "ignoring invalid boolean environment value");
                fallback
            }
        },
        Err(_) => fallback,
    }
}

fn env_or<T>(key: &str, fallback: Option<T>) -> Option<T>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    match std::env::var(key) {
        Ok(value) => match value.parse() {
            Ok(parsed) => Some(parsed),
            Err(error) => {
                tracing::warn!(%key, %error, "ignoring invalid environment value");
                fallback
            }
        },
        Err(_) => fallback,
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileSettings {
    listen: Option<String>,
    database_url: Option<String>,
    dev_token: Option<String>,
    dev_user: Option<String>,
    event_buffer: Option<usize>,
    data_dir: Option<String>,
    config_home: Option<String>,
    default_model: Option<String>,
    mock_script: Option<String>,
    sandbox_image: Option<String>,
    permission_timeout_secs: Option<u64>,
    executor_timeout_secs: Option<u64>,
    executor_fallback: Option<bool>,
    auto_approve: Option<bool>,
    encryption_key: Option<String>,
    sync_enabled: Option<bool>,
    jj_binary: Option<String>,
    git_binary: Option<String>,
    max_file_bytes: Option<u64>,
    auth_config: Option<String>,
    public_url: Option<String>,
    access_token_ttl: Option<u64>,
    refresh_token_ttl: Option<u64>,
    auth_state_ttl: Option<u64>,
    web_dir: Option<String>,
    cors_origins: Option<String>,
    allowed_redirects: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        assert!(DEFAULT_LISTEN.parse::<SocketAddr>().is_ok());
        assert!(!DEFAULT_DEV_TOKEN.is_empty());
    }

    #[test]
    fn file_settings_reject_unknown_keys() {
        let result = toml::from_str::<FileSettings>("nonsense = true");
        assert!(result.is_err());
    }
}
