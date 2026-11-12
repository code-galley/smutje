// SPDX-License-Identifier: AGPL-3.0-or-later
//! Executor registration, heartbeats, and handoff (spec Phase 9).
//!
//! Every session has exactly one active executor: either the server's built-in
//! one or a registered device that has announced itself and keeps a heartbeat
//! alive. These are the wire types for announcing an executor, keeping it
//! alive, listing what a session could move to, and asking for a move.
//!
//! This module is part of the shared protocol and must stay wasm-safe.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    ids::{DeviceId, SessionId},
    model::{DeviceCapabilities, ExecutorState, Platform},
};

/// Where a session runs.
///
/// The server executor has no device: it is the process holding the database,
/// so it is always reachable and is the fallback when a device disappears.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "device_id")]
pub enum ExecutorTarget {
    /// The server's built-in executor.
    #[default]
    Server,
    /// A registered device.
    Device(DeviceId),
}

impl ExecutorTarget {
    /// The device this target names, if any.
    #[must_use]
    pub const fn device(self) -> Option<DeviceId> {
        match self {
            Self::Server => None,
            Self::Device(device) => Some(device),
        }
    }

    /// Builds a target from an optional device id.
    #[must_use]
    pub const fn from_device(device: Option<DeviceId>) -> Self {
        match device {
            Some(device) => Self::Device(device),
            None => Self::Server,
        }
    }
}

/// What an executor reports when it announces itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterExecutorRequest {
    /// What this executor can do.
    pub capabilities: DeviceCapabilities,
    /// Runtime facts worth showing in the switcher, e.g. `podman 5.2`,
    /// `jj 0.34`, `rust-analyzer`.
    #[serde(default)]
    pub runtime: Vec<String>,
    /// How many sessions this executor is willing to run at once.
    #[serde(default = "one")]
    pub max_sessions: u32,
}

const fn one() -> u32 {
    1
}

impl Default for RegisterExecutorRequest {
    fn default() -> Self {
        Self {
            capabilities: DeviceCapabilities::desktop_executor(),
            runtime: Vec::new(),
            max_sessions: 1,
        }
    }
}

/// Periodic liveness report from a registered executor.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ExecutorHeartbeatRequest {
    /// Coarse load in `0.0..=1.0`, when the executor measures it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load: Option<f32>,
    /// Sessions this executor believes it is running.
    #[serde(default)]
    pub sessions: Vec<SessionId>,
}

/// The server's answer to a heartbeat.
///
/// The reply carries the work the executor should be doing, so an executor
/// that missed an assignment event still converges on the server's view.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ExecutorHeartbeatResponse {
    /// Sessions currently assigned to this executor.
    #[serde(default)]
    pub sessions: Vec<SessionId>,
    /// How long the executor may go silent before it is considered offline.
    pub timeout_seconds: u64,
}

/// One executor a session could run on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExecutorInfo {
    /// Device acting as the executor; `None` is the built-in server executor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<DeviceId>,
    /// Display name.
    pub name: String,
    /// Platform it runs on.
    pub platform: Platform,
    /// What it can do.
    pub capabilities: DeviceCapabilities,
    /// Whether it can take work right now.
    pub state: ExecutorState,
    /// When it last checked in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen_at: Option<DateTime<Utc>>,
    /// Coarse load in `0.0..=1.0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load: Option<f32>,
    /// Runtime facts reported at registration.
    #[serde(default)]
    pub runtime: Vec<String>,
    /// Sessions it is currently running.
    #[serde(default)]
    pub sessions: u32,
}

impl ExecutorInfo {
    /// The target that selects this executor.
    #[must_use]
    pub const fn target(&self) -> ExecutorTarget {
        ExecutorTarget::from_device(self.device_id)
    }

    /// Whether a session may be moved here.
    ///
    /// An executor has to be reachable and able to run the loop; a controller
    /// -only device (a phone, a browser tab) is listed but never selectable.
    #[must_use]
    pub const fn selectable(&self) -> bool {
        self.capabilities.can_execute && !matches!(self.state, ExecutorState::Offline)
    }
}

/// Response for `GET /api/v1/executors`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ExecutorList {
    /// The server executor first, then devices, most recently seen first.
    #[serde(default)]
    pub items: Vec<ExecutorInfo>,
}

/// Request body for `POST /api/v1/sessions/{id}/executor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SetSessionExecutorRequest {
    /// Where the session should run.
    pub target: ExecutorTarget,
}

/// One provider's credentials, delivered to an executor.
///
/// These are secrets in transit. The spec requires them to travel only over an
/// authenticated channel and to be held in memory: an executor must never
/// write them to disk or log them.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderSecret {
    /// Provider id, for example `anthropic`.
    pub provider_id: String,
    /// API key, when the provider needs one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    /// Base URL override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
}

impl core::fmt::Debug for ProviderSecret {
    /// Redacts the key so a stray `{:?}` cannot leak it into a log.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ProviderSecret")
            .field("provider_id", &self.provider_id)
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .field("base_url", &self.base_url)
            .finish()
    }
}

/// Response for `GET /api/v1/executors/secrets`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ExecutorSecrets {
    /// Credentials for every provider the account has configured.
    #[serde(default)]
    pub providers: Vec<ProviderSecret>,
}

/// Body of `POST /api/v1/executors/sessions/{id}/messages`.
///
/// A remote executor appends assistant and tool messages the same way the
/// in-process loop does; unlike the controller endpoint this never starts a
/// turn, because the caller *is* the turn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExecutorAppendMessageRequest {
    /// Who the message is from.
    pub role: crate::model::MessageRole,
    /// Ordered message parts.
    pub parts: Vec<crate::model::Part>,
    /// Optional author attribution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<crate::model::Author>,
}

/// Body of `PATCH /api/v1/executors/messages/{id}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExecutorUpdateMessageRequest {
    /// Replacement parts for the message.
    pub parts: Vec<crate::model::Part>,
}

/// Body of `POST /api/v1/executors/sessions/{id}/events`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExecutorAppendEventRequest {
    /// The event to append and broadcast.
    pub payload: crate::event::EventPayload,
}

/// Body of `PATCH /api/v1/executors/sessions/{id}/status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutorSetStatusRequest {
    /// New lifecycle status.
    pub status: crate::model::SessionStatus,
}

/// Body of `POST /api/v1/executors/sessions/{id}/permission`.
///
/// The call blocks until a controller answers or the server's permission
/// timeout expires, so a remote tool call waits exactly like a local one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutorPermissionRequest {
    /// Tool that wants to run.
    pub tool: String,
    /// Values the rules were matched against.
    #[serde(default)]
    pub patterns: Vec<String>,
    /// Human readable description shown to the user.
    pub description: String,
}

/// Answer to [`ExecutorPermissionRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutorPermissionResponse {
    /// What the user (or the rules) decided.
    pub decision: crate::event::PermissionDecision,
}

/// A step of the handoff flow, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandoffStep {
    /// Waiting for the current executor to finish or pause its step.
    Pausing,
    /// Snapshotting and pushing the working copy through jj.
    Pushing,
    /// The target is pulling the change.
    Pulling,
    /// The target is starting its sandbox, LSP, and MCP servers.
    Starting,
    /// The session is running on the target.
    Resumed,
}

impl HandoffStep {
    /// Every step, in the order they run.
    #[must_use]
    pub const fn all() -> [Self; 5] {
        [
            Self::Pausing,
            Self::Pushing,
            Self::Pulling,
            Self::Starting,
            Self::Resumed,
        ]
    }

    /// The line shown next to the step in the UI.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pausing => "Paused after current step",
            Self::Pushing => "jj snapshot pushed",
            Self::Pulling => "Target pulling changes",
            Self::Starting => "Starting sandbox, LSP, MCP",
            Self::Resumed => "Session resumes",
        }
    }

    /// Position in the flow, counting from zero.
    #[must_use]
    pub fn order(self) -> usize {
        Self::all()
            .iter()
            .position(|step| *step == self)
            .unwrap_or(0)
    }
}

/// How a handoff ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "state")]
pub enum HandoffState {
    /// Still working through the steps.
    Running {
        /// The step currently in progress.
        step: HandoffStep,
    },
    /// Finished; the session runs on the target.
    Done,
    /// Abandoned; the session stayed where it was.
    Failed {
        /// Why it could not complete.
        reason: String,
    },
}

/// Progress of a handoff, broadcast to every controller.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HandoffProgress {
    /// Where the session is moving to.
    pub target: ExecutorTarget,
    /// Where it is in the flow.
    #[serde(flatten)]
    pub state: HandoffState,
    /// Set when the previous executor was unreachable and the last checkpoint
    /// was used instead, which may have lost uncommitted edits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn device() -> DeviceId {
        DeviceId::from_uuid(Uuid::from_u128(7))
    }

    #[test]
    fn targets_round_trip_through_an_optional_device() {
        assert_eq!(ExecutorTarget::from_device(None), ExecutorTarget::Server);
        assert_eq!(ExecutorTarget::Server.device(), None);
        let target = ExecutorTarget::from_device(Some(device()));
        assert_eq!(target, ExecutorTarget::Device(device()));
        assert_eq!(target.device(), Some(device()));
    }

    #[test]
    fn targets_serialise_with_a_tag() {
        let json = serde_json::to_string(&ExecutorTarget::Server).expect("server");
        assert_eq!(json, r#"{"kind":"server"}"#);
        let json = serde_json::to_string(&ExecutorTarget::Device(device())).expect("device");
        assert!(json.contains(r#""kind":"device""#), "{json}");
        let parsed: ExecutorTarget = serde_json::from_str(&json).expect("round trip");
        assert_eq!(parsed, ExecutorTarget::Device(device()));
    }

    #[test]
    fn only_reachable_executors_that_can_run_the_loop_are_selectable() {
        let mut info = ExecutorInfo {
            device_id: Some(device()),
            name: "desktop".to_owned(),
            platform: Platform::Macos,
            capabilities: DeviceCapabilities::desktop_executor(),
            state: ExecutorState::Online,
            last_seen_at: None,
            load: None,
            runtime: Vec::new(),
            sessions: 0,
        };
        assert!(info.selectable());

        info.state = ExecutorState::Busy;
        assert!(info.selectable(), "a busy executor can still be chosen");

        info.state = ExecutorState::Offline;
        assert!(!info.selectable());

        info.state = ExecutorState::Online;
        info.capabilities.can_execute = false;
        assert!(!info.selectable(), "controllers cannot run the loop");
    }

    #[test]
    fn provider_secrets_never_debug_print_the_key() {
        let secret = ProviderSecret {
            provider_id: "anthropic".to_owned(),
            api_key: Some("sk-do-not-print".to_owned()),
            base_url: None,
        };
        let rendered = format!("{secret:?}");
        assert!(!rendered.contains("sk-do-not-print"), "{rendered}");
        assert!(rendered.contains("<redacted>"), "{rendered}");
    }

    #[test]
    fn a_secret_without_a_key_serialises_without_the_field() {
        let secret = ProviderSecret {
            provider_id: "ollama".to_owned(),
            api_key: None,
            base_url: Some("http://127.0.0.1:11434/v1".to_owned()),
        };
        let json = serde_json::to_string(&secret).expect("serialise");
        assert!(!json.contains("api_key"), "{json}");
    }

    #[test]
    fn handoff_steps_are_ordered() {
        assert_eq!(HandoffStep::Pausing.order(), 0);
        assert_eq!(HandoffStep::Resumed.order(), 4);
        for (index, step) in HandoffStep::all().into_iter().enumerate() {
            assert_eq!(step.order(), index);
            assert!(!step.label().is_empty());
        }
    }

    #[test]
    fn handoff_progress_flattens_its_state() {
        let progress = HandoffProgress {
            target: ExecutorTarget::Server,
            state: HandoffState::Running {
                step: HandoffStep::Pushing,
            },
            warning: None,
        };
        let json = serde_json::to_string(&progress).expect("serialise");
        assert!(json.contains(r#""state":"running""#), "{json}");
        assert!(json.contains(r#""step":"pushing""#), "{json}");
        let parsed: HandoffProgress = serde_json::from_str(&json).expect("round trip");
        assert_eq!(parsed, progress);
    }
}
