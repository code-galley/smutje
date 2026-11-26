// SPDX-License-Identifier: AGPL-3.0-or-later
//! Smutje's agent runtime: streaming loop, permission engine, context
//! management, and subagents.
//!
//! The crate is deliberately independent of HTTP, sqlx, and the WebSocket hub;
//! the server implements [`AgentStore`] and [`PermissionBroker`] on top of its
//! storage and event infrastructure.

#![forbid(unsafe_code)]

pub mod cancellation;
pub mod context;
pub mod error;
pub mod permissions;
pub mod prompt;
pub mod run;
pub mod store;

pub use cancellation::Cancellation;
pub use context::{ContextBudget, estimate_messages_tokens, estimate_system_tokens};
pub use error::{AgentError, Result};
pub use permissions::{
    AllowAllBroker, DenyAllBroker, PermissionBroker, PermissionEngine, PermissionRequest,
};
pub use prompt::{DEFAULT_SYSTEM_PROMPT, PromptParts, build_system_prompt};
pub use run::{AgentLoop, AgentRuntime, LoopSettings, TurnResult};
pub use store::{AgentStore, NewAgentMessage};
