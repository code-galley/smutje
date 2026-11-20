// SPDX-License-Identifier: AGPL-3.0-or-later
//! REST request/response DTOs.

use serde::{Deserialize, Deserializer, Serialize};

use crate::{
    PROTOCOL_VERSION,
    event::{Event, PermissionDecision},
    ids::{EventId, ProjectId, SessionId},
    model::{Author, Message, MessageRole, Project, Session},
};

/// Request body for `POST /api/v1/projects`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateProjectRequest {
    /// Project name.
    pub name: String,
    /// Optional Git URL to clone into the project workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_url: Option<String>,
    /// Optional description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Container image used for the project sandbox.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox_image: Option<String>,
}

/// Request body for `POST /api/v1/sessions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateSessionRequest {
    /// Project the session belongs to.
    pub project_id: ProjectId,
    /// Optional title; the server picks a default when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Agent/mode name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// Model identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// Request body for `POST /api/v1/sessions/{id}/messages`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostMessageRequest {
    /// Message text.
    pub text: String,
    /// Role to store; defaults to `user`.
    #[serde(default)]
    pub role: MessageRole,
    /// Optional author override (normally filled in by the server).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<Author>,
}

/// Response body for a posted message: the stored message plus its event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PostMessageResponse {
    /// The stored message.
    pub message: Message,
    /// The event appended to the session log.
    pub event: Event,
}

/// Request body for `PATCH /api/v1/sessions/{id}`.
///
/// `model` is double-optional on purpose: an absent field leaves the value
/// alone, JSON `null` clears it back to the server default, and a string sets
/// it. A bare `Option<String>` cannot tell "absent" from "null", and clearing a
/// session back to `SMUTJE_MODEL` is a real choice in the composer's picker.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateSessionRequest {
    /// Model identifier in `provider/model` form; `null` clears it.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "double_option"
    )]
    pub model: Option<Option<String>>,
}

/// Distinguishes an absent field from an explicit `null`.
fn double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

/// Query parameters for `GET /api/v1/sessions`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListSessionsQuery {
    /// Restrict the result to one project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<ProjectId>,
}

/// Query parameters for `GET /api/v1/sessions/{id}/messages`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListMessagesQuery {
    /// Maximum number of messages to return, newest last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// Query parameters for `GET /api/v1/sessions/{id}/events`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListEventsQuery {
    /// Return only events with an id greater than this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<EventId>,
    /// Maximum number of events to return.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// Response of `GET /api/v1/meta`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetaResponse {
    /// Service name.
    pub name: String,
    /// Server package version.
    pub version: String,
    /// Protocol version spoken by this server.
    pub protocol_version: u32,
    /// Oldest protocol version the server still accepts.
    pub min_supported_protocol_version: u32,
}

impl MetaResponse {
    /// Builds the metadata response for this build.
    #[must_use]
    pub fn current() -> Self {
        Self {
            name: "smutje".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            protocol_version: PROTOCOL_VERSION,
            min_supported_protocol_version: crate::MIN_SUPPORTED_PROTOCOL_VERSION,
        }
    }
}

/// Response of `GET /healthz` and `GET /readyz`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthResponse {
    /// `ok` when healthy.
    pub status: String,
    /// Whether the database answered a probe. Omitted by the liveness probe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub database: Option<bool>,
}

impl HealthResponse {
    /// Healthy liveness response.
    #[must_use]
    pub fn ok() -> Self {
        Self {
            status: "ok".to_string(),
            database: None,
        }
    }

    /// Readiness response including the database probe result.
    #[must_use]
    pub fn ready(database: bool) -> Self {
        Self {
            status: if database { "ok" } else { "degraded" }.to_string(),
            database: Some(database),
        }
    }
}

/// Machine-readable error body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorResponse {
    /// Stable error code, for example `not_found`.
    pub code: String,
    /// Human readable explanation.
    pub message: String,
}

impl ErrorResponse {
    /// Builds an error body.
    #[must_use]
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// Wrapper for endpoints that return project or session lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectList {
    /// Projects visible to the caller.
    pub items: Vec<Project>,
}

/// Wrapper for provider lists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderList {
    /// Providers known to the server.
    pub items: Vec<crate::provider::ProviderSummary>,
}

/// Wrapper for model lists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelList {
    /// Models across all configured providers.
    pub items: Vec<crate::provider::ModelInfo>,
}

/// Wrapper for session lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionList {
    /// Sessions visible to the caller.
    pub items: Vec<Session>,
}

/// Wrapper for message lists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MessageList {
    /// Messages ordered oldest first.
    pub items: Vec<Message>,
}

/// Wrapper for event lists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventList {
    /// Events ordered by ascending id.
    pub items: Vec<Event>,
}

/// Request body for answering a permission prompt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionResponseRequest {
    /// Decision chosen by the user.
    pub decision: PermissionDecision,
}

/// Request body for the development file-seed endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteFileRequest {
    /// Full file contents.
    pub content: String,
}

/// Response of the development file-seed endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteFileResponse {
    /// Project-relative path that was written.
    pub path: String,
    /// Number of bytes written.
    pub bytes: u64,
}

/// Response of the development file-read endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadFileResponse {
    /// Project-relative path.
    pub path: String,
    /// Full file contents.
    pub content: String,
}

/// One entry in a project file tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    /// Project-relative path.
    pub path: String,
    /// File or directory name.
    pub name: String,
    /// Whether this is a directory.
    pub is_dir: bool,
    /// Size in bytes (0 for directories).
    #[serde(default)]
    pub size: u64,
}

/// Response of `GET /api/v1/projects/{id}/tree`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTree {
    /// Directory that was listed (empty for the root).
    pub path: String,
    /// Entries sorted directories first.
    #[serde(default)]
    pub entries: Vec<FileEntry>,
}

/// Path helper kept here so client and server agree on the session route.
#[must_use]
pub fn session_events_path(session_id: SessionId) -> String {
    format!("/api/v1/sessions/{session_id}/events")
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use uuid::Uuid;

    use super::*;
    use crate::{
        ids::{MessageId, PartId},
        model::{MessageRole, Part},
    };

    #[test]
    fn create_project_request_ignores_unknown_fields_and_fills_defaults() {
        let req: CreateProjectRequest = serde_json::from_str(r#"{"name":"demo"}"#).unwrap();
        assert_eq!(req.name, "demo");
        assert_eq!(req.description, None);
    }

    #[test]
    fn update_session_request_distinguishes_absent_null_and_value() {
        let absent: UpdateSessionRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.model, None, "an absent field must not clear");

        let cleared: UpdateSessionRequest = serde_json::from_str(r#"{"model":null}"#).unwrap();
        assert_eq!(cleared.model, Some(None), "null must clear to the default");

        let set: UpdateSessionRequest =
            serde_json::from_str(r#"{"model":"openai/gpt-5"}"#).unwrap();
        assert_eq!(set.model, Some(Some("openai/gpt-5".to_owned())));

        assert_eq!(serde_json::to_string(&absent).unwrap(), "{}");
        assert_eq!(
            serde_json::to_string(&cleared).unwrap(),
            r#"{"model":null}"#
        );
        assert_eq!(
            serde_json::to_string(&set).unwrap(),
            r#"{"model":"openai/gpt-5"}"#
        );
    }

    #[test]
    fn message_list_round_trips() {
        let list = MessageList {
            items: vec![Message {
                id: MessageId::from_uuid(Uuid::from_u128(9)),
                session_id: SessionId::from_uuid(Uuid::from_u128(10)),
                role: MessageRole::User,
                parts: vec![Part::Text {
                    id: PartId::from_uuid(Uuid::from_u128(11)),
                    text: "hello".into(),
                }],
                author: None,
                created_at: chrono::Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            }],
        };
        let json = serde_json::to_string(&list).unwrap();
        let back: MessageList = serde_json::from_str(&json).unwrap();
        assert_eq!(back, list);
    }

    #[test]
    fn meta_reports_protocol_version() {
        let meta = MetaResponse::current();
        assert_eq!(meta.protocol_version, PROTOCOL_VERSION);
        assert!(meta.min_supported_protocol_version <= meta.protocol_version);
    }
}
