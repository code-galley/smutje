// SPDX-License-Identifier: AGPL-3.0-or-later
//! The executor background task.
//!
//! One task owns the whole role: it registers, heartbeats on a timer, and
//! starts a turn for every session the server says this device owns. The
//! server is the only authority on assignment — this side never claims work
//! for itself, which is what keeps "exactly one active executor" true.

use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex as SyncMutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use smutje_agent::Cancellation;
use smutje_protocol::{
    DeviceCapabilities, ExecutorHeartbeatRequest, RegisterExecutorRequest, SessionId,
};
use tokio::sync::Mutex;

use crate::api::Api;

/// Cancellation tokens for the turns this executor is running, keyed by session.
///
/// A `std::sync::Mutex` because [`ExecutorHandle::cancel`] runs on the UI
/// thread and must not become async: the critical section is a map lookup and
/// a flag store, never held across an `await`.
pub type CancellationRegistry = Arc<SyncMutex<HashMap<SessionId, Arc<Cancellation>>>>;

/// What the UI shows about this device's executor role.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExecutorStatusSnapshot {
    /// Whether the role is switched on.
    pub enabled: bool,
    /// Whether the last registration or heartbeat succeeded.
    pub registered: bool,
    /// Sessions currently running here.
    pub running: Vec<SessionId>,
    /// Why the role is not working, when it is not.
    pub error: Option<String>,
}

/// Handle to the running executor task.
#[derive(Clone)]
pub struct ExecutorHandle {
    status: Arc<Mutex<ExecutorStatusSnapshot>>,
    stop: Arc<AtomicBool>,
    cancellations: CancellationRegistry,
}

impl ExecutorHandle {
    /// Starts the executor role on the shared runtime.
    ///
    /// `runtime` describes this machine for the switcher: the sandbox and VCS
    /// tools it found, so a user choosing where to run a session can see what
    /// each option actually has.
    #[must_use]
    pub fn start(api: Api, runtime: Vec<String>, max_sessions: u32) -> Option<Self> {
        let status = Arc::new(Mutex::new(ExecutorStatusSnapshot {
            enabled: true,
            ..ExecutorStatusSnapshot::default()
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let cancellations: CancellationRegistry = Arc::default();
        let handle = Self {
            status: Arc::clone(&status),
            stop: Arc::clone(&stop),
            cancellations: Arc::clone(&cancellations),
        };

        let task_status = Arc::clone(&status);
        let task_stop = Arc::clone(&stop);
        // The promise is deliberately dropped: this task runs for the life of
        // the role and reports through `status`, not through a return value.
        let started = crate::task::spawn(async move {
            run(
                api,
                runtime,
                max_sessions,
                task_status,
                task_stop,
                cancellations,
            )
            .await;
        });
        drop(started?);
        Some(handle)
    }

    /// Asks the task to stop after its current tick.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Signals the local turn for `session_id`, if this executor is running one.
    ///
    /// Returns whether a token existed. A device-executed turn never reaches
    /// the server's `active_turns`, so its cancel route answers `409`; this is
    /// the in-process stop that actually reaches it.
    #[must_use]
    pub fn cancel(&self, session_id: SessionId) -> bool {
        let token = self
            .cancellations
            .lock()
            .ok()
            .and_then(|registry| registry.get(&session_id).cloned());
        match token {
            Some(token) => {
                token.cancel();
                true
            }
            None => false,
        }
    }

    /// The latest status, for the settings screen.
    #[must_use]
    pub fn snapshot(&self) -> ExecutorStatusSnapshot {
        self.status
            .try_lock()
            .map(|status| status.clone())
            .unwrap_or_default()
    }

    /// A handle over a bare registry, for tests that need to signal a token
    /// without starting the background task.
    #[cfg(test)]
    pub(crate) fn for_test(cancellations: CancellationRegistry) -> Self {
        Self {
            status: Arc::new(Mutex::new(ExecutorStatusSnapshot::default())),
            stop: Arc::new(AtomicBool::new(false)),
            cancellations,
        }
    }
}

/// Registers, then heartbeats until asked to stop.
async fn run(
    api: Api,
    runtime: Vec<String>,
    max_sessions: u32,
    status: Arc<Mutex<ExecutorStatusSnapshot>>,
    stop: Arc<AtomicBool>,
    cancellations: CancellationRegistry,
) {
    let request = RegisterExecutorRequest {
        capabilities: DeviceCapabilities::desktop_executor(),
        runtime,
        max_sessions,
    };

    // The server tells us how long we may stay silent; until it does, assume a
    // conservative interval.
    let mut interval = Duration::from_secs(10);
    let mut registered = false;
    let running: Arc<Mutex<HashSet<SessionId>>> = Arc::new(Mutex::new(HashSet::new()));

    while !stop.load(Ordering::Relaxed) {
        let outcome = if registered {
            let sessions: Vec<SessionId> = running.lock().await.iter().copied().collect();
            api.executor_heartbeat(&ExecutorHeartbeatRequest {
                load: None,
                sessions,
            })
            .await
        } else {
            api.register_executor(&request).await
        };

        match outcome {
            Ok(response) => {
                registered = true;
                // Heartbeat at a third of the timeout so a single lost request
                // never retires this executor.
                interval = Duration::from_secs(response.timeout_seconds.max(3) / 3);
                {
                    let mut status = status.lock().await;
                    status.registered = true;
                    status.error = None;
                    status.running = response.sessions.clone();
                }
                claim_assignments(&api, &response.sessions, &running, &cancellations).await;
            }
            Err(error) => {
                // A refused heartbeat usually means the server forgot us, so
                // the next tick registers again from scratch.
                registered = false;
                let mut status = status.lock().await;
                status.registered = false;
                status.error = Some(error.to_string());
            }
        }

        tokio::time::sleep(interval).await;
    }

    let mut status = status.lock().await;
    status.enabled = false;
    status.registered = false;
    status.running.clear();
}

/// Starts a turn for every newly assigned session.
///
/// Sessions already running here are left alone, and sessions the server has
/// taken away are forgotten; the assignment list is the whole truth.
async fn claim_assignments(
    api: &Api,
    assigned: &[SessionId],
    running: &Arc<Mutex<HashSet<SessionId>>>,
    cancellations: &CancellationRegistry,
) {
    let assigned: HashSet<SessionId> = assigned.iter().copied().collect();
    let mut current = running.lock().await;
    current.retain(|session| assigned.contains(session));

    for session in assigned {
        if current.contains(&session) {
            continue;
        }
        current.insert(session);
        let cancellation = Arc::new(Cancellation::new());
        if let Ok(mut registry) = cancellations.lock() {
            registry.insert(session, Arc::clone(&cancellation));
        }
        let api = api.clone();
        let running = Arc::clone(running);
        let task_cancellations = Arc::clone(cancellations);
        let spawned = crate::task::spawn(async move {
            if let Err(error) = super::turn::run_turn(api, session, cancellation).await {
                eprintln!("smutje executor: session {session} failed: {error}");
            }
            // The token must leave the registry with the task, or a later
            // Stop on the same session would signal a turn that is already
            // over and never post the server route.
            if let Ok(mut registry) = task_cancellations.lock() {
                registry.remove(&session);
            }
            running.lock().await.remove(&session);
        });
        match spawned {
            Some(promise) => drop(promise),
            None => {
                current.remove(&session);
                if let Ok(mut registry) = cancellations.lock() {
                    registry.remove(&session);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_snapshot_reports_nothing_running() {
        let snapshot = ExecutorStatusSnapshot::default();
        assert!(!snapshot.enabled);
        assert!(!snapshot.registered);
        assert!(snapshot.running.is_empty());
        assert_eq!(snapshot.error, None);
    }

    /// The heartbeat must be comfortably inside the server's timeout.
    #[test]
    fn the_heartbeat_interval_leaves_room_for_a_lost_request() {
        for timeout in [5_u64, 30, 45, 120] {
            let interval = timeout.max(3) / 3;
            assert!(
                interval * 2 < timeout.max(3),
                "a single missed heartbeat at {timeout}s must not retire the executor"
            );
        }
    }

    /// A device-executed turn is cancelled through this registry, not through
    /// the server route; the token must flip while it is registered and the
    /// handle must stop claiming it once the task removes it.
    #[test]
    fn a_registered_turn_can_be_cancelled_and_a_finished_one_cannot() {
        let session = SessionId::from_uuid(uuid::Uuid::from_u128(9));
        let registry: CancellationRegistry = Arc::default();
        let token = Arc::new(Cancellation::new());
        registry
            .lock()
            .expect("a fresh registry is not poisoned")
            .insert(session, Arc::clone(&token));
        let handle = ExecutorHandle::for_test(Arc::clone(&registry));

        assert!(!token.is_cancelled());
        assert!(
            handle.cancel(session),
            "a registered session must report a signalled token"
        );
        assert!(
            token.is_cancelled(),
            "cancelling must flip the shared turn token"
        );

        registry
            .lock()
            .expect("the registry is not poisoned")
            .remove(&session);
        assert!(
            !handle.cancel(session),
            "a session whose task ended must not claim a local turn"
        );
    }
}
