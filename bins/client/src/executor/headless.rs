// SPDX-License-Identifier: AGPL-3.0-or-later
//! Headless executor mode.
//!
//! `smutje-client --executor` runs the executor role without opening a window.
//! It is the same [`ExecutorHandle`](super::ExecutorHandle) the settings switch
//! starts, so a machine with no display can serve sessions and the
//! cross-machine acceptance test can drive the real client binary instead of
//! re-implementing the protocol in a script.
//!
//! Configuration comes from the environment rather than the command line so an
//! access token never shows up in a process listing:
//!
//! | variable | meaning |
//! |---|---|
//! | `SMUTJE_SERVER` | base URL of the server (required) |
//! | `SMUTJE_TOKEN` | device-bound access token (required) |
//! | `SMUTJE_EXECUTOR_MAX_SESSIONS` | concurrent sessions, default 1 |
//! | `SMUTJE_DATA_DIR` | base for this device's working copies |

use std::time::Duration;

/// What the headless role needs to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutorSettings {
    /// Server base URL.
    pub server: String,
    /// Device-bound access token.
    pub token: String,
    /// How many sessions this device accepts at once.
    pub max_sessions: u32,
}

impl ExecutorSettings {
    /// Reads the settings from a lookup function.
    ///
    /// Taking the lookup as an argument keeps this testable: the process
    /// environment is global, and mutating it in tests is racy.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let server = lookup("SMUTJE_SERVER").unwrap_or_default();
        let token = lookup("SMUTJE_TOKEN").unwrap_or_default();
        if server.trim().is_empty() {
            return Err("SMUTJE_SERVER is required".to_owned());
        }
        if token.trim().is_empty() {
            return Err("SMUTJE_TOKEN is required".to_owned());
        }
        let max_sessions = lookup("SMUTJE_EXECUTOR_MAX_SESSIONS")
            .and_then(|value| value.parse().ok())
            .unwrap_or(1)
            .max(1);
        Ok(Self {
            server,
            token,
            max_sessions,
        })
    }

    /// Reads the settings from the process environment.
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }
}

/// Runs the executor role until the process is stopped.
///
/// Never returns: without a window there is no event loop to hand control
/// back to, and the role is stopped by ending the process.
pub fn run(settings: ExecutorSettings) -> ! {
    if let Err(error) = crate::task::init() {
        eprintln!("smutje executor: {error}");
        std::process::exit(1);
    }
    let api = crate::api::Api::new(&settings.server, &settings.token);
    let handle =
        super::ExecutorHandle::start(api, super::control::probe_runtime(), settings.max_sessions);
    let Some(handle) = handle else {
        eprintln!("smutje executor: no async runtime");
        std::process::exit(1);
    };
    eprintln!(
        "smutje executor: started against {} (max {} sessions)",
        settings.server, settings.max_sessions
    );

    let mut last = None;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let snapshot = handle.snapshot();
        if last.as_ref() == Some(&snapshot) {
            continue;
        }
        if snapshot.registered {
            eprintln!(
                "smutje executor: registered; running {} session(s)",
                snapshot.running.len()
            );
        } else if let Some(error) = &snapshot.error {
            eprintln!("smutje executor: {error}");
        }
        last = Some(snapshot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let owned: Vec<(String, String)> = pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        move |name| {
            owned
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        }
    }

    #[test]
    fn a_missing_server_is_refused() {
        let error =
            ExecutorSettings::from_lookup(lookup(&[("SMUTJE_TOKEN", "t")])).expect_err("no server");
        assert!(error.contains("SMUTJE_SERVER"), "{error}");
    }

    #[test]
    fn a_missing_token_is_refused() {
        let error = ExecutorSettings::from_lookup(lookup(&[("SMUTJE_SERVER", "http://x")]))
            .expect_err("no token");
        assert!(error.contains("SMUTJE_TOKEN"), "{error}");
    }

    #[test]
    fn the_default_is_one_session() {
        let settings = ExecutorSettings::from_lookup(lookup(&[
            ("SMUTJE_SERVER", "http://x"),
            ("SMUTJE_TOKEN", "t"),
        ]))
        .expect("settings");
        assert_eq!(settings.max_sessions, 1);
    }

    #[test]
    fn a_bad_maximum_falls_back_to_one() {
        for value in ["0", "many", ""] {
            let settings = ExecutorSettings::from_lookup(lookup(&[
                ("SMUTJE_SERVER", "http://x"),
                ("SMUTJE_TOKEN", "t"),
                ("SMUTJE_EXECUTOR_MAX_SESSIONS", value),
            ]))
            .expect("settings");
            assert_eq!(settings.max_sessions, 1, "value {value:?}");
        }
    }
}
