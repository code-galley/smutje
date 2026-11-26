// SPDX-License-Identifier: AGPL-3.0-or-later
//! Server-side implementations of the agent crate's persistence and permission
//! boundaries.

use std::{collections::HashMap, sync::Arc, time::Duration};

use async_trait::async_trait;
use smutje_agent::{AgentError, AgentStore, NewAgentMessage, PermissionBroker, PermissionRequest};
use smutje_protocol::{
    Event, EventPayload, Message, MessageId, Part, Session, SessionId, SessionStatus,
    event::{PermissionDecision, PermissionPrompt},
};
use smutje_storage::{
    EventRepository, MessageRepository, NewMessage, PgStore, SessionRepository, StorageError,
};
use tokio::sync::{Mutex, oneshot};
use uuid::Uuid;

use crate::state::EventHub;

/// Persists agent output and fans events out to connected controllers.
#[derive(Clone)]
pub struct ServerAgentStore {
    store: Arc<PgStore>,
    hub: Arc<EventHub>,
}

impl ServerAgentStore {
    /// Builds a store around the server database and event hub.
    #[must_use]
    pub fn new(store: Arc<PgStore>, hub: Arc<EventHub>) -> Self {
        Self { store, hub }
    }

    /// Sets or clears the session's model and announces the new row.
    ///
    /// This is an inherent method, not part of the [`AgentStore`] trait: only
    /// the HTTP layer chooses a model, and keeping it off the trait leaves the
    /// agent crate's test doubles untouched. It goes through this type rather
    /// than `PgStore` directly so the row write, the `SessionUpdated` append
    /// and the hub publish stay together — a bare store write would leave
    /// every other controller's event feed stale.
    pub async fn set_session_model(
        &self,
        session_id: SessionId,
        model: Option<String>,
    ) -> Result<Session, StorageError> {
        let session = self.store.set_session_model(session_id, model).await?;
        self.announce_session_update(&session).await;
        Ok(session)
    }

    /// Appends `SessionUpdated` for `session` and publishes it.
    ///
    /// The row is authoritative; the event is only how other controllers hear
    /// about it, so a failed append is warned rather than returned.
    async fn announce_session_update(&self, session: &Session) {
        match self
            .store
            .append_event(
                session.id,
                EventPayload::SessionUpdated {
                    session: session.clone(),
                },
            )
            .await
        {
            Ok(event) => {
                self.hub.publish(event);
            }
            Err(error) => tracing::warn!(%error, "failed to append session_updated event"),
        }
    }
}

#[async_trait]
impl AgentStore for ServerAgentStore {
    async fn load_messages(&self, session_id: SessionId) -> Result<Vec<Message>, AgentError> {
        self.store
            .list_messages(session_id, Some(smutje_storage::MAX_LIST_LIMIT))
            .await
            .map_err(|error| AgentError::Store(error.to_string()))
    }

    async fn append_message(
        &self,
        session_id: SessionId,
        message: NewAgentMessage,
    ) -> Result<(Message, Event), AgentError> {
        let (stored, event) = self
            .store
            .append_message_with_event(
                session_id,
                NewMessage {
                    role: message.role,
                    parts: message.parts,
                    author: message.author,
                },
            )
            .await
            .map_err(|error| AgentError::Store(error.to_string()))?;
        self.hub.publish(event.clone());
        Ok((stored, event))
    }

    async fn update_message(&self, id: MessageId, parts: Vec<Part>) -> Result<Message, AgentError> {
        self.store
            .update_message_parts(id, parts)
            .await
            .map_err(|error| AgentError::Store(error.to_string()))
    }

    async fn append_event(
        &self,
        session_id: SessionId,
        payload: EventPayload,
    ) -> Result<Event, AgentError> {
        let event = self
            .store
            .append_event(session_id, payload)
            .await
            .map_err(|error| AgentError::Store(error.to_string()))?;
        self.hub.publish(event.clone());
        Ok(event)
    }

    async fn set_session_status(
        &self,
        session_id: SessionId,
        status: SessionStatus,
    ) -> Result<Session, AgentError> {
        let session = self
            .store
            .set_session_status(session_id, status)
            .await
            .map_err(|error| AgentError::Store(error.to_string()))?;
        self.announce_session_update(&session).await;
        Ok(session)
    }
}

struct PendingPermission {
    session_id: SessionId,
    sender: oneshot::Sender<PermissionAnswer>,
}

/// What an answered prompt tells the waiting `ask` to do.
struct PermissionAnswer {
    decision: PermissionDecision,
    /// The resolver already appended `PermissionResolved` (the cancel path).
    /// `ask` must not append a second one.
    logged: bool,
}

/// Routes permission prompts to controllers and waits for the first answer.
pub struct ServerPermissionBroker {
    store: Arc<PgStore>,
    hub: Arc<EventHub>,
    pending: Mutex<HashMap<String, PendingPermission>>,
    timeout: Duration,
    auto_approve: bool,
}

impl std::fmt::Debug for ServerPermissionBroker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerPermissionBroker")
            .field("timeout", &self.timeout)
            .field("auto_approve", &self.auto_approve)
            .finish_non_exhaustive()
    }
}

impl ServerPermissionBroker {
    /// Builds a broker. A zero timeout waits forever.
    #[must_use]
    pub fn new(
        store: Arc<PgStore>,
        hub: Arc<EventHub>,
        timeout: Duration,
        auto_approve: bool,
    ) -> Self {
        Self {
            store,
            hub,
            pending: Mutex::new(HashMap::new()),
            timeout,
            auto_approve,
        }
    }

    /// Answers a pending prompt. Returns `false` when the request is unknown,
    /// already answered, or belongs to another session.
    pub async fn resolve(
        &self,
        session_id: SessionId,
        request_id: &str,
        decision: PermissionDecision,
    ) -> bool {
        let pending = self.pending.lock().await.remove(request_id);
        match pending {
            Some(PendingPermission {
                session_id: expected,
                sender,
            }) if expected == session_id => sender
                .send(PermissionAnswer {
                    decision,
                    logged: false,
                })
                .is_ok(),
            Some(other) => {
                // Put it back if the session does not match.
                self.pending.lock().await.insert(
                    request_id.to_string(),
                    PendingPermission {
                        session_id: other.session_id,
                        sender: other.sender,
                    },
                );
                false
            }
            None => false,
        }
    }

    /// Resolves every pending prompt of `session_id` with `decision`.
    ///
    /// Cancelling a turn signals its token, but a turn parked in [`ask`] only
    /// sees that after the prompt is answered. This removes the session's
    /// prompts, appends and publishes a `PermissionResolved` for each, then
    /// wakes the waiting asks. Returns how many prompts were closed.
    pub async fn deny_pending(&self, session_id: SessionId, decision: PermissionDecision) -> usize {
        let removed: Vec<(String, PendingPermission)> = {
            let mut pending = self.pending.lock().await;
            let ids: Vec<String> = pending
                .iter()
                .filter(|(_, prompt)| prompt.session_id == session_id)
                .map(|(request_id, _)| request_id.clone())
                .collect();
            ids.into_iter()
                .filter_map(|request_id| {
                    pending
                        .remove(&request_id)
                        .map(|prompt| (request_id, prompt))
                })
                .collect()
        };

        let removed_count = removed.len();
        for (request_id, PendingPermission { sender, .. }) in removed {
            if let Ok(event) = self
                .store
                .append_event(
                    session_id,
                    EventPayload::PermissionResolved {
                        request_id,
                        decision,
                        decided_by: None,
                    },
                )
                .await
            {
                self.hub.publish(event);
            }
            // A closed receiver means the ask was already abandoned; the log
            // entry above is still what a replayed client needs.
            let _ = sender.send(PermissionAnswer {
                decision,
                logged: true,
            });
        }
        removed_count
    }

    /// Number of prompts waiting for an answer.
    pub async fn pending_count(&self) -> usize {
        self.pending.lock().await.len()
    }

    async fn set_status(&self, session_id: SessionId, status: SessionStatus) {
        match self.store.set_session_status(session_id, status).await {
            Ok(session) => {
                if let Ok(event) = self
                    .store
                    .append_event(
                        session_id,
                        EventPayload::SessionUpdated {
                            session: session.clone(),
                        },
                    )
                    .await
                {
                    self.hub.publish(event);
                }
            }
            Err(error) => tracing::warn!(%error, "failed to update session status"),
        }
    }
}

#[async_trait]
impl PermissionBroker for ServerPermissionBroker {
    async fn ask(&self, request: PermissionRequest) -> PermissionDecision {
        if self.auto_approve {
            tracing::warn!(
                tool = %request.tool,
                "auto-approving permission prompt (development mode)"
            );
            return PermissionDecision::AllowOnce;
        }

        let request_id = Uuid::new_v4().to_string();
        let (sender, receiver) = oneshot::channel();
        self.pending.lock().await.insert(
            request_id.clone(),
            PendingPermission {
                session_id: request.session_id,
                sender,
            },
        );

        let prompt = PermissionPrompt {
            request_id: request_id.clone(),
            tool: request.tool.clone(),
            description: request.description.clone(),
            choices: vec![
                PermissionDecision::AllowOnce,
                PermissionDecision::AllowSession,
                PermissionDecision::DenyOnce,
                PermissionDecision::DenySession,
            ],
            any_editor: true,
        };

        self.set_status(request.session_id, SessionStatus::WaitingForPermission)
            .await;
        if let Ok(event) = self
            .store
            .append_event(request.session_id, EventPayload::PermissionAsked { prompt })
            .await
        {
            self.hub.publish(event);
        }

        let answer = if self.timeout.is_zero() {
            receiver.await.unwrap_or(PermissionAnswer {
                decision: PermissionDecision::DenyOnce,
                logged: false,
            })
        } else {
            match tokio::time::timeout(self.timeout, receiver).await {
                Ok(Ok(answer)) => answer,
                Ok(Err(_)) => PermissionAnswer {
                    decision: PermissionDecision::DenyOnce,
                    logged: false,
                },
                Err(_) => {
                    tracing::warn!(%request_id, "permission prompt timed out");
                    self.pending.lock().await.remove(&request_id);
                    PermissionAnswer {
                        decision: PermissionDecision::DenyOnce,
                        logged: false,
                    }
                }
            }
        };

        // The cancel path (`deny_pending`) already logged this resolution; the
        // ordinary answer path logs it here, where the decision is final.
        if !answer.logged
            && let Ok(event) = self
                .store
                .append_event(
                    request.session_id,
                    EventPayload::PermissionResolved {
                        request_id: request_id.clone(),
                        decision: answer.decision,
                        decided_by: None,
                    },
                )
                .await
        {
            self.hub.publish(event);
        }
        self.set_status(request.session_id, SessionStatus::Active)
            .await;
        answer.decision
    }
}
