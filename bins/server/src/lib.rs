// SPDX-License-Identifier: AGPL-3.0-or-later
//! Smutje server library.
//!
//! The binary in `main.rs` is a thin wrapper around [`build_app`]; keeping the
//! server as a library lets integration tests exercise the real router.

#![forbid(unsafe_code)]

pub mod agent_support;
pub mod app;
pub mod auth;
pub mod auth_service;
pub mod commands;
pub mod config;
pub mod error;
pub mod executors;
pub mod handoff;
pub mod mock;
pub mod providers_setup;
pub mod routes;
pub mod sandbox_setup;
pub mod state;
pub mod sync_service;
pub mod terminals;
pub mod tooling;
pub mod turn;
pub mod web;

pub use app::build_app;
pub use config::Settings;
pub use state::AppState;
