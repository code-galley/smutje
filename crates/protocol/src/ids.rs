// SPDX-License-Identifier: AGPL-3.0-or-later
//! Strongly typed identifiers shared by every layer.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! uuid_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl $name {
            /// Wraps a raw UUID.
            #[must_use]
            pub const fn from_uuid(id: Uuid) -> Self {
                Self(id)
            }

            /// Returns the wrapped UUID.
            #[must_use]
            pub const fn as_uuid(self) -> Uuid {
                self.0
            }

            /// The nil UUID, useful as a placeholder.
            #[must_use]
            pub const fn nil() -> Self {
                Self(Uuid::nil())
            }
        }

        impl From<Uuid> for $name {
            fn from(value: Uuid) -> Self {
                Self(value)
            }
        }

        impl From<$name> for Uuid {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", stringify!($name), self.0)
            }
        }

        impl FromStr for $name {
            type Err = uuid::Error;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Uuid::parse_str(value).map(Self)
            }
        }
    };
}

uuid_id! {
    /// Identifier of a user account.
    UserId
}
uuid_id! {
    /// Identifier of a registered device.
    DeviceId
}
uuid_id! {
    /// Identifier of a project.
    ProjectId
}
uuid_id! {
    /// Identifier of a session.
    SessionId
}
uuid_id! {
    /// Identifier of a message.
    MessageId
}
uuid_id! {
    /// Identifier of a single message part.
    PartId
}
uuid_id! {
    /// Identifier of an interactive terminal session.
    TerminalId
}

/// Monotonically increasing identifier of an entry in the server event log.
///
/// Event ids are assigned by the server and are only comparable within one
/// server deployment.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EventId(i64);

impl EventId {
    /// Wraps a raw event-log sequence number.
    #[must_use]
    pub const fn new(value: i64) -> Self {
        Self(value)
    }

    /// Returns the raw event-log sequence number.
    #[must_use]
    pub const fn get(self) -> i64 {
        self.0
    }
}

impl fmt::Debug for EventId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "EventId({})", self.0)
    }
}

impl fmt::Display for EventId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl From<i64> for EventId {
    fn from(value: i64) -> Self {
        Self(value)
    }
}

impl From<EventId> for i64 {
    fn from(value: EventId) -> Self {
        value.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_ids_round_trip_through_json() {
        let raw = Uuid::parse_str("01890000-0000-7000-8000-000000000001").unwrap();
        let id = ProjectId::from_uuid(raw);
        let encoded = serde_json::to_string(&id).unwrap();
        assert_eq!(encoded, "\"01890000-0000-7000-8000-000000000001\"");
        let decoded: ProjectId = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, id);
        assert_eq!(decoded.to_string(), raw.to_string());
        assert_eq!(raw.to_string().parse::<ProjectId>().unwrap(), id);
    }

    #[test]
    fn event_ids_serialize_as_integers() {
        let id = EventId::new(42);
        assert_eq!(serde_json::to_string(&id).unwrap(), "42");
        let decoded: EventId = serde_json::from_str("42").unwrap();
        assert_eq!(decoded, id);
        assert_eq!(decoded.get(), 42);
    }
}
