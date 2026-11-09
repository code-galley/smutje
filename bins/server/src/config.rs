// SPDX-License-Identifier: AGPL-3.0-or-later
//! Server runtime configuration.
//!
//! Configuration is read from an optional TOML file (path in
//! `SMUTJE_CONFIG`) and then overridden by environment variables. The file is
//! deliberately small for Phase 1; richer server settings are added alongside
//! the features that need them.

use std::{net::SocketAddr, path::PathBuf};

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

        Ok(Self {
            listen,
            database_url,
            dev_token,
            dev_user,
            event_buffer,
        })
    }

    /// Returns whether the development token is still the well-known default.
    #[must_use]
    pub fn uses_default_dev_token(&self) -> bool {
        self.dev_token == DEFAULT_DEV_TOKEN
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
