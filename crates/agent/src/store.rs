// SPDX-License-Identifier: AGPL-3.0-or-later
//! Persistence boundary used by the agent loop.
//!
//! The server implements this trait on top of `smutje-storage` and the
//! WebSocket hub; unit tests use an in-memory implementation.

use async_trait::async_trait;
use smutje_protocol::{
    Author, Event, EventPayload, Message, MessageId, MessageRole, Part, Session, SessionId,
    SessionStatus,
};

use crate::error::Result;

/// Fields for a message appended by the agent.
#[derive(Debug, Clone)]
pub struct NewAgentMessage {
    /// Message role.
    pub role: MessageRole,
    /// Message parts.
    pub parts: Vec<Part>,
    /// Optional author.
    pub author: Option<Author>,
}

impl NewAgentMessage {
    /// Creates a message with no author.
    #[must_use]
    pub fn new(role: MessageRole, parts: Vec<Part>) -> Self {
        Self {
            role,
            parts,
            author: None,
        }
    }
}

/// Persistence operations the agent loop needs.
#[async_trait]
pub trait AgentStore: Send + Sync {
    /// Loads the full conversation, oldest first.
    async fn load_messages(&self, session_id: SessionId) -> Result<Vec<Message>>;

    /// Appends a message and its `message_created` event atomically.
    async fn append_message(
        &self,
        session_id: SessionId,
        message: NewAgentMessage,
    ) -> Result<(Message, Event)>;

    /// Replaces the parts of an existing message (used when a streamed
    /// assistant message finishes).
    async fn update_message(&self, id: MessageId, parts: Vec<Part>) -> Result<Message>;

    /// Appends an arbitrary event to the session log.
    async fn append_event(&self, session_id: SessionId, payload: EventPayload) -> Result<Event>;

    /// Updates the session status.
    async fn set_session_status(
        &self,
        session_id: SessionId,
        status: SessionStatus,
    ) -> Result<Session>;
}
