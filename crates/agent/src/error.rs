// SPDX-License-Identifier: AGPL-3.0-or-later
//! Agent loop errors.

use thiserror::Error;

/// Errors raised while running an agent turn.
#[derive(Debug, Error)]
pub enum AgentError {
    /// A model provider failed.
    #[error("provider error: {0}")]
    Provider(#[from] smutje_providers::ProviderError),

    /// A tool failed before producing a tool result.
    #[error("tool error: {0}")]
    Tool(#[from] smutje_tools::ToolError),

    /// The sandbox failed.
    #[error("sandbox error: {0}")]
    Sandbox(#[from] smutje_sandbox::SandboxError),

    /// The persistence layer failed.
    #[error("store error: {0}")]
    Store(String),

    /// No model is configured for the session or the server.
    #[error("no model configured; set a session model or SMUTJE_MODEL")]
    NoModel,

    /// The requested agent does not exist.
    #[error("unknown agent `{0}`")]
    UnknownAgent(String),

    /// The requested model could not be resolved to a provider.
    #[error("cannot resolve model `{0}`")]
    UnknownModel(String),

    /// The turn exceeded the configured step limit.
    #[error("step limit reached after {0} steps")]
    StepLimit(usize),

    /// The turn was cancelled.
    #[error("cancelled")]
    Cancelled,

    /// The conversation is malformed for the requested operation.
    #[error("invalid conversation: {0}")]
    Invalid(String),

    /// A configuration problem.
    #[error("config error: {0}")]
    Config(String),
}

/// Convenience alias for agent results.
pub type Result<T> = std::result::Result<T, AgentError>;
