// SPDX-License-Identifier: AGPL-3.0-or-later
//! The agent loop's persistence and permission adapters, over HTTP.
//!
//! The in-process server turn talks to Postgres through `ServerAgentStore`; a
//! remote executor talks to the same database through the executor ingest API
//! instead. Everything the loop writes therefore still lands in the one event
//! log, so controllers see a remote turn exactly as they see a local one.

use async_trait::async_trait;
use smutje_agent::{
    AgentError, AgentStore, NewAgentMessage, PermissionBroker, PermissionRequest, Result,
};
use smutje_protocol::{
    Event, EventPayload, ExecutorAppendEventRequest, ExecutorAppendMessageRequest,
    ExecutorPermissionRequest, ExecutorSetStatusRequest, ExecutorUpdateMessageRequest, Message,
    MessageId, PermissionDecision, Session, SessionId, SessionStatus,
};

use crate::api::Api;

/// Writes the agent loop's output back through the executor ingest API.
#[derive(Clone)]
pub struct HttpAgentStore {
    api: Api,
}

impl HttpAgentStore {
    /// Creates a store bound to the authenticated executor's API client.
    #[must_use]
    pub const fn new(api: Api) -> Self {
        Self { api }
    }
}

/// Maps a transport failure onto the loop's error type.
///
/// The loop treats a store error as fatal for the turn, which is the right
/// behaviour here: if the executor cannot write, continuing would produce work
/// nobody can see.
fn store_error(error: impl std::fmt::Display) -> AgentError {
    AgentError::Store(error.to_string())
}

#[async_trait]
impl AgentStore for HttpAgentStore {
    async fn load_messages(&self, session_id: SessionId) -> Result<Vec<Message>> {
        // The loop wants the whole conversation; the server caps the page at
        // its own maximum, which is well above a session's message count.
        self.api
            .messages(session_id, u32::MAX)
            .await
            .map_err(store_error)
    }

    async fn append_message(
        &self,
        session_id: SessionId,
        message: NewAgentMessage,
    ) -> Result<(Message, Event)> {
        let created = self
            .api
            .executor_append_message(
                session_id,
                &ExecutorAppendMessageRequest {
                    role: message.role,
                    parts: message.parts,
                    author: message.author,
                },
            )
            .await
            .map_err(store_error)?;
        // The server appended and broadcast the `message_created` event; the
        // loop only needs an event value back, so echo the created message.
        let event = Event {
            id: smutje_protocol::EventId::new(0),
            session_id,
            created_at: created.created_at,
            payload: EventPayload::MessageCreated {
                message: created.clone(),
            },
        };
        Ok((created, event))
    }

    async fn update_message(
        &self,
        id: MessageId,
        parts: Vec<smutje_protocol::Part>,
    ) -> Result<Message> {
        self.api
            .executor_update_message(id, &ExecutorUpdateMessageRequest { parts })
            .await
            .map_err(store_error)
    }

    async fn append_event(&self, session_id: SessionId, payload: EventPayload) -> Result<Event> {
        self.api
            .executor_append_event(session_id, &ExecutorAppendEventRequest { payload })
            .await
            .map_err(store_error)
    }

    async fn set_session_status(
        &self,
        session_id: SessionId,
        status: SessionStatus,
    ) -> Result<Session> {
        self.api
            .executor_set_status(session_id, &ExecutorSetStatusRequest { status })
            .await
            .map_err(store_error)
    }
}

/// Routes permission prompts through the server to every controller.
///
/// The server owns the prompt: it broadcasts the card, collects the first
/// answer, and replies here. A remote tool call therefore waits exactly like a
/// local one, and the "first answer wins" rule stays in one place.
#[derive(Clone)]
pub struct HttpPermissionBroker {
    api: Api,
}

impl HttpPermissionBroker {
    /// Creates a broker bound to the authenticated executor's API client.
    #[must_use]
    pub const fn new(api: Api) -> Self {
        Self { api }
    }
}

#[async_trait]
impl PermissionBroker for HttpPermissionBroker {
    async fn ask(&self, request: PermissionRequest) -> PermissionDecision {
        let session_id = request.session_id;
        let answer = self
            .api
            .executor_permission(
                session_id,
                &ExecutorPermissionRequest {
                    tool: request.tool,
                    patterns: request.patterns,
                    description: request.description,
                },
            )
            .await;
        match answer {
            Ok(response) => response.decision,
            Err(error) => {
                // A prompt that cannot reach a controller must not become an
                // implicit yes.
                tracing_deny(&error);
                PermissionDecision::DenyOnce
            }
        }
    }
}

fn tracing_deny(error: &crate::api::ApiError) {
    eprintln!("smutje executor: denying a tool because the prompt failed: {error}");
}
