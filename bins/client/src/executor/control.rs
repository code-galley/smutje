// SPDX-License-Identifier: AGPL-3.0-or-later
//! Starting and stopping the executor role from the UI.
//!
//! Kept apart from the runtime so the settings screen never touches task
//! plumbing, and so the "what can this machine do" probe lives in one place.

use crate::{app::ClientApp, executor::ExecutorHandle};

impl ClientApp {
    /// Starts or stops the executor role to match the saved preference.
    ///
    /// Called every frame; it only acts when the preference and the running
    /// state disagree, so it is cheap to call unconditionally.
    pub fn sync_executor_role(&mut self) {
        let wanted = self.persisted.act_as_executor && !self.api.token.is_empty();
        match (wanted, self.executor.is_some()) {
            (true, false) => {
                let handle = ExecutorHandle::start(self.api.clone(), probe_runtime(), 1);
                if handle.is_none() {
                    self.toast_error("Could not start the executor: no async runtime");
                    self.persisted.act_as_executor = false;
                    self.dirty_persist = true;
                }
                self.executor = handle;
            }
            (false, true) => {
                if let Some(handle) = self.executor.take() {
                    handle.stop();
                }
            }
            _ => {}
        }
    }
}

/// Runtime facts worth showing in the switcher.
///
/// These are probes, not promises: a user picking where to run a session wants
/// to know whether this machine actually has a container runtime and a VCS,
/// because a session that needs them will fail without.
#[must_use]
pub fn probe_runtime() -> Vec<String> {
    let mut found = Vec::new();
    for tool in ["podman", "docker", "jj", "git"] {
        if which(tool) {
            found.push(tool.to_owned());
        }
    }
    if found.is_empty() {
        found.push("local shell".to_owned());
    }
    found
}

/// Whether `tool` is on `PATH`.
///
/// A plain `PATH` walk rather than spawning the tool: probing must not block
/// the UI thread or start processes the user did not ask for.
fn which(tool: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| {
        let candidate = dir.join(tool);
        std::fs::metadata(&candidate).is_ok_and(|meta| meta.is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_probe_always_reports_something() {
        // Even a machine with no container runtime can run a local shell, so
        // the switcher never shows a blank detail line.
        assert!(!probe_runtime().is_empty());
    }

    #[test]
    fn a_missing_tool_is_not_reported() {
        assert!(!which("definitely-not-a-real-binary-xyzzy"));
    }

    #[test]
    fn a_present_tool_is_found() {
        // `sh` exists on every platform this client builds for.
        assert!(which("sh") || which("sh.exe"));
    }
}
