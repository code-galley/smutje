// SPDX-License-Identifier: AGPL-3.0-or-later
//! The desktop executor role (spec Phase 9).
//!
//! A desktop client can announce itself as an executor, keep a heartbeat
//! alive, and run the agent loop for the sessions the server assigns to it.
//! Everything here is native-only: the loop needs a filesystem, processes, and
//! a sandbox, none of which exist in the wasm build.
//!
//! The runtime owns one background task. It registers, then heartbeats on a
//! timer, and starts a turn for each newly assigned session. The server
//! decides what this executor owns; this side never assigns itself work.

pub mod control;
pub mod headless;
pub mod runtime;
pub mod store;
pub mod turn;

pub use runtime::ExecutorHandle;
