// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shared application state and the live event hub.

use std::sync::Arc;

use smutje_protocol::{Event, User};
use smutje_storage::{PgStore, UserRepository};
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::config::Settings;

/// Deterministic id of the Phase 1 development user.
///
/// Phase 5 replaces this with real authenticated identities; the fixed id keeps
/// the dev data stable across restarts and container recreations.
pub const DEV_USER_ID: Uuid = Uuid::from_bytes([
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
]);

/// State shared by every request handler.
#[derive(Clone)]
pub struct AppState {
    /// Persistence layer.
    pub store: Arc<PgStore>,
    /// Live session event broadcast hub.
    pub hub: Arc<EventHub>,
    /// Server configuration.
    pub settings: Arc<Settings>,
    /// The user that Phase 1 development auth maps to.
    pub dev_user: Arc<User>,
}

impl AppState {
    /// Connects to the database, runs migrations, ensures the dev user exists,
    /// and returns the shared state.
    pub async fn init(settings: Settings) -> anyhow::Result<Self> {
        let store = PgStore::connect(&settings.database_url).await?;
        store.migrate().await?;
        let dev_user = store
            .upsert_user(
                smutje_protocol::UserId::from_uuid(DEV_USER_ID),
                &settings.dev_user,
            )
            .await?;
        let hub = EventHub::new(settings.event_buffer);
        Ok(Self {
            store: Arc::new(store),
            hub: Arc::new(hub),
            settings: Arc::new(settings),
            dev_user: Arc::new(dev_user),
        })
    }

    /// Builds state around an existing store; used by tests and embedding.
    pub async fn from_store(store: PgStore, settings: Settings) -> anyhow::Result<Self> {
        store.migrate().await?;
        let dev_user = store
            .upsert_user(
                smutje_protocol::UserId::from_uuid(DEV_USER_ID),
                &settings.dev_user,
            )
            .await?;
        let hub = EventHub::new(settings.event_buffer);
        Ok(Self {
            store: Arc::new(store),
            hub: Arc::new(hub),
            settings: Arc::new(settings),
            dev_user: Arc::new(dev_user),
        })
    }
}

/// Fan-out point for live session events.
///
/// Every WebSocket subscriber receives every event and filters by session id.
/// Phase 1 runs one server process, so a process-local broadcast is enough; the
/// database event log provides durability and replay.
#[derive(Debug)]
pub struct EventHub {
    sender: broadcast::Sender<Event>,
}

impl EventHub {
    /// Creates a hub with the given buffer capacity.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let (sender, _) = broadcast::channel(capacity.max(1));
        Self { sender }
    }

    /// Subscribes to live events.
    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.sender.subscribe()
    }

    /// Publishes an event to all subscribers. Returns the number of receivers
    /// that were reached; zero is fine when no controller is connected.
    pub fn publish(&self, event: Event) -> usize {
        self.sender.send(event).unwrap_or(0)
    }

    /// Number of currently connected subscribers.
    #[must_use]
    pub fn subscriber_count(&self) -> usize {
        self.sender.receiver_count()
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use smutje_protocol::{EventId, EventPayload, SessionId};

    use super::*;

    #[tokio::test]
    async fn hub_fans_out_events() {
        let hub = EventHub::new(8);
        let mut first = hub.subscribe();
        let mut second = hub.subscribe();
        assert_eq!(hub.subscriber_count(), 2);

        let session_id = SessionId::from_uuid(Uuid::new_v4());
        let event = Event {
            id: EventId::new(1),
            session_id,
            created_at: Utc::now(),
            payload: EventPayload::PartDelta {
                message_id: smutje_protocol::MessageId::from_uuid(Uuid::new_v4()),
                part_id: smutje_protocol::PartId::from_uuid(Uuid::new_v4()),
                delta: "x".into(),
            },
        };
        assert_eq!(hub.publish(event.clone()), 2);
        assert_eq!(first.recv().await.unwrap(), event);
        assert_eq!(second.recv().await.unwrap(), event);
    }
}
