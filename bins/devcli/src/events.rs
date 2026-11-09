// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pure helpers for inspecting and filtering session events.

use smutje_protocol::{Event, EventId, EventPayload, Message};

/// Returns the message carried by a `message_created` event, if any.
#[must_use]
pub fn message_created(event: &Event) -> Option<&Message> {
    match &event.payload {
        EventPayload::MessageCreated { message } => Some(message),
        _ => None,
    }
}

/// Returns every event whose id is at or below `resume_point`.
///
/// A stream resumed at `resume_point` must never deliver any of these.
#[must_use]
pub fn events_at_or_before(events: &[Event], resume_point: EventId) -> Vec<&Event> {
    events
        .iter()
        .filter(|event| event.id <= resume_point)
        .collect()
}

/// Finds the first `message_created` event whose text equals `text`.
#[must_use]
pub fn find_message_event<'a>(events: &'a [Event], text: &str) -> Option<&'a Event> {
    events
        .iter()
        .find(|event| message_created(event).is_some_and(|message| message.text() == text))
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use smutje_protocol::{
        EventId, Message, MessageId, MessageRole, Part, PartId, SessionId, event::EventPayload,
    };
    use uuid::Uuid;

    use super::*;

    fn event(id: i64, payload: EventPayload) -> Event {
        Event {
            id: EventId::new(id),
            session_id: SessionId::from_uuid(Uuid::from_u128(1)),
            created_at: Utc::now(),
            payload,
        }
    }

    fn message_event(id: i64, text: &str) -> Event {
        let session_id = SessionId::from_uuid(Uuid::from_u128(2));
        event(
            id,
            EventPayload::MessageCreated {
                message: Message {
                    id: MessageId::from_uuid(Uuid::from_u128(3)),
                    session_id,
                    role: MessageRole::User,
                    parts: vec![Part::Text {
                        id: PartId::from_uuid(Uuid::from_u128(4)),
                        text: text.to_owned(),
                    }],
                    author: None,
                    created_at: Utc::now(),
                },
            },
        )
    }

    fn delta_event(id: i64) -> Event {
        event(
            id,
            EventPayload::PartDelta {
                message_id: MessageId::from_uuid(Uuid::from_u128(5)),
                part_id: PartId::from_uuid(Uuid::from_u128(6)),
                delta: "chunk".to_owned(),
            },
        )
    }

    #[test]
    fn events_at_or_before_includes_the_resume_point() {
        let events = vec![delta_event(1), message_event(2, "two"), delta_event(3)];
        let stale = events_at_or_before(&events, EventId::new(2));
        assert_eq!(
            stale.iter().map(|event| event.id.get()).collect::<Vec<_>>(),
            vec![1, 2]
        );
        assert!(events_at_or_before(&events, EventId::new(0)).is_empty());
    }

    #[test]
    fn find_message_event_matches_exact_text() {
        let events = vec![
            delta_event(1),
            message_event(2, "first"),
            message_event(3, "second"),
        ];

        assert_eq!(
            find_message_event(&events, "second").map(|event| event.id.get()),
            Some(3)
        );
        assert!(find_message_event(&events, "fir").is_none());
        assert!(find_message_event(&events, "missing").is_none());
    }

    #[test]
    fn message_created_only_matches_message_payloads() {
        assert!(message_created(&message_event(1, "hi")).is_some());
        assert!(message_created(&delta_event(2)).is_none());
    }
}
