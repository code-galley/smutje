// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shared protocol types for Smutje.
//!
//! This crate is the single source of truth for everything that crosses a
//! process or machine boundary: REST DTOs, WebSocket frames, the session and
//! message model, and the protocol version.
//!
//! It must always compile for `wasm32-unknown-unknown`, so it may not depend on
//! tokio, the filesystem, or any other native-only crate.

#![forbid(unsafe_code)]

pub mod api;
pub mod auth;
pub mod editor;
pub mod event;
pub mod executor;
pub mod ids;
pub mod mcp;
pub mod model;
pub mod provider;
pub mod sync;
pub mod terminal;
pub mod wire;

pub use api::*;
pub use auth::*;
pub use editor::*;
pub use event::{Event, EventPayload, PermissionDecision, PermissionPrompt};
pub use executor::*;
pub use ids::{DeviceId, EventId, MessageId, PartId, ProjectId, SessionId, TerminalId, UserId};
pub use mcp::*;
pub use model::*;
pub use provider::*;
pub use sync::*;
pub use terminal::*;
pub use wire::*;

/// Version of the wire protocol implemented by this crate.
///
/// Bump this whenever a change is not fully backward compatible. New optional
/// fields and new event types alone do not require a bump.
pub const PROTOCOL_VERSION: u32 = 1;

/// Oldest protocol version this build can still talk to.
pub const MIN_SUPPORTED_PROTOCOL_VERSION: u32 = 1;
