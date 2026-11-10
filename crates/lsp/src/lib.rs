// SPDX-License-Identifier: AGPL-3.0-or-later
//! Language Server Protocol client manager and diagnostics feed.
//!
//! The manager speaks LSP over stdio, starts configured language servers
//! lazily, and exposes diagnostics as a [`smutje_tools::DiagnosticsProvider`]
//! plus optional hover, definition and reference tools for the agent.

mod config;
mod manager;
mod protocol;
mod tools;
mod uri;

pub use config::LspServerConfig;
pub use manager::{Location, LspCompletion, LspError, LspManager, LspTextEdit};
pub use tools::language_tools;
pub use uri::{path_to_uri, uri_to_path};
