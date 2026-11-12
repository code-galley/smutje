// SPDX-License-Identifier: AGPL-3.0-or-later
//! Executor registration and liveness (spec Phase 9).
//!
//! Registration is in-memory on purpose: an executor is live only while it is
//! connected, so a server restart correctly forgets every device and falls
//! back to running sessions itself. What has to survive a restart —the device
//! itself, when it was last seen, and which executor a session is assigned
//! to — already lives in the database.
//!
//! An executor is considered gone when it misses heartbeats for longer than
//! [`Settings::executor_timeout`](crate::config::Settings). The reaper then
//! marks it offline and, when fallback is enabled, moves its sessions back to
//! the server so a disappearing laptop does not strand a running task.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use chrono::{DateTime, Utc};
use smutje_protocol::{
    DeviceCapabilities, DeviceId, ExecutorInfo, ExecutorState, Platform, SessionId,
};
use tokio::sync::RwLock;

/// One executor that has announced itself and is still checking in.
#[derive(Debug, Clone)]
struct LiveExecutor {
    capabilities: DeviceCapabilities,
    runtime: Vec<String>,
    max_sessions: u32,
    load: Option<f32>,
    /// Sessions the executor last reported running.
    sessions: HashSet<SessionId>,
    last_seen_at: DateTime<Utc>,
}

impl LiveExecutor {
    fn state(&self, timeout: Duration) -> ExecutorState {
        if self.is_stale(timeout) {
            ExecutorState::Offline
        } else if self.sessions.len() as u32 >= self.max_sessions.max(1) {
            ExecutorState::Busy
        } else {
            ExecutorState::Online
        }
    }

    fn is_stale(&self, timeout: Duration) -> bool {
        let elapsed = Utc::now().signed_duration_since(self.last_seen_at);
        elapsed.to_std().is_ok_and(|elapsed| elapsed > timeout)
    }
}

/// Live executors, keyed by device.
#[derive(Debug)]
pub struct ExecutorRegistry {
    executors: RwLock<HashMap<DeviceId, LiveExecutor>>,
    timeout: Duration,
}

impl ExecutorRegistry {
    /// Creates a registry whose executors go offline after `timeout` of
    /// silence.
    #[must_use]
    pub fn new(timeout: Duration) -> Self {
        Self {
            executors: RwLock::new(HashMap::new()),
            timeout,
        }
    }

    /// How long an executor may stay silent.
    #[must_use]
    pub const fn timeout(&self) -> Duration {
        self.timeout
    }

    /// Records a registration, replacing any previous one for the device.
    pub async fn register(
        &self,
        device: DeviceId,
        capabilities: DeviceCapabilities,
        runtime: Vec<String>,
        max_sessions: u32,
    ) {
        self.executors.write().await.insert(
            device,
            LiveExecutor {
                capabilities,
                runtime,
                max_sessions: max_sessions.max(1),
                load: None,
                sessions: HashSet::new(),
                last_seen_at: Utc::now(),
            },
        );
    }

    /// Records a heartbeat. Returns false when the device never registered,
    /// which tells the executor to register again.
    pub async fn heartbeat(
        &self,
        device: DeviceId,
        load: Option<f32>,
        sessions: &[SessionId],
    ) -> bool {
        let mut executors = self.executors.write().await;
        let Some(executor) = executors.get_mut(&device) else {
            return false;
        };
        executor.last_seen_at = Utc::now();
        executor.load = load.map(|load| load.clamp(0.0, 1.0));
        executor.sessions = sessions.iter().copied().collect();
        true
    }

    /// Removes an executor, e.g. when it signs off or its device is revoked.
    pub async fn remove(&self, device: DeviceId) {
        self.executors.write().await.remove(&device);
    }

    /// Whether this device is registered and still checking in.
    pub async fn is_online(&self, device: DeviceId) -> bool {
        self.executors
            .read()
            .await
            .get(&device)
            .is_some_and(|executor| !executor.is_stale(self.timeout))
    }

    /// Whether this device can be given a session right now.
    pub async fn can_execute(&self, device: DeviceId) -> bool {
        self.executors
            .read()
            .await
            .get(&device)
            .is_some_and(|e| e.capabilities.can_execute && !e.is_stale(self.timeout))
    }

    /// Devices that have gone quiet for longer than the timeout.
    pub async fn stale_devices(&self) -> Vec<DeviceId> {
        self.executors
            .read()
            .await
            .iter()
            .filter(|(_, executor)| executor.is_stale(self.timeout))
            .map(|(device, _)| *device)
            .collect()
    }

    /// Builds the listing entry for every registered device.
    ///
    /// `names` supplies the device name and platform, which live in the
    /// database rather than in the registration.
    pub async fn infos(
        &self,
        names: &HashMap<DeviceId, (String, Platform, Option<DateTime<Utc>>)>,
    ) -> Vec<ExecutorInfo> {
        let executors = self.executors.read().await;
        let mut infos: Vec<ExecutorInfo> = executors
            .iter()
            .map(|(device, executor)| {
                let (name, platform, _) = names
                    .get(device)
                    .cloned()
                    .unwrap_or_else(|| ("unknown device".to_owned(), Platform::Unknown, None));
                ExecutorInfo {
                    device_id: Some(*device),
                    name,
                    platform,
                    capabilities: executor.capabilities,
                    state: executor.state(self.timeout),
                    last_seen_at: Some(executor.last_seen_at),
                    load: executor.load,
                    runtime: executor.runtime.clone(),
                    sessions: executor.sessions.len() as u32,
                }
            })
            .collect();
        infos.sort_by_key(|info| std::cmp::Reverse(info.last_seen_at));
        infos
    }

    /// Devices known to the registry.
    pub async fn devices(&self) -> Vec<DeviceId> {
        self.executors.read().await.keys().copied().collect()
    }
}

/// The always-present server executor.
///
/// It is not a device: it is the process holding the database, so it is online
/// whenever anything can answer at all.
#[must_use]
pub fn server_executor(sessions: u32) -> ExecutorInfo {
    ExecutorInfo {
        device_id: None,
        name: "Server".to_owned(),
        platform: Platform::Server,
        capabilities: DeviceCapabilities::desktop_executor(),
        state: ExecutorState::Online,
        last_seen_at: Some(Utc::now()),
        load: None,
        runtime: vec!["built-in".to_owned()],
        sessions,
    }
}

/// Starts the background task that retires silent executors.
///
/// Returns immediately; the task runs for the life of the process.
pub fn spawn_reaper(state: crate::state::AppState) {
    let interval = state.executors.timeout().max(Duration::from_secs(1)) / 2;
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(interval);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            let stale = state.executors.stale_devices().await;
            for device in stale {
                tracing::warn!(%device, "executor missed its heartbeats; retiring it");
                state.executors.remove(device).await;
                if let Err(error) = crate::handoff::reclaim_sessions(&state, device).await {
                    tracing::error!(%device, %error, "could not reclaim sessions");
                }
            }
        }
    });
}

/// Shared handle used by the routes.
pub type SharedExecutors = Arc<ExecutorRegistry>;

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn device(n: u128) -> DeviceId {
        DeviceId::from_uuid(Uuid::from_u128(n))
    }

    #[tokio::test]
    async fn an_unregistered_device_cannot_heartbeat() {
        let registry = ExecutorRegistry::new(Duration::from_secs(30));
        assert!(!registry.heartbeat(device(1), None, &[]).await);
        registry
            .register(device(1), DeviceCapabilities::desktop_executor(), vec![], 1)
            .await;
        assert!(registry.heartbeat(device(1), None, &[]).await);
    }

    #[tokio::test]
    async fn an_executor_at_its_session_limit_reports_busy() {
        let registry = ExecutorRegistry::new(Duration::from_secs(30));
        registry
            .register(device(1), DeviceCapabilities::desktop_executor(), vec![], 1)
            .await;
        let names = HashMap::new();
        assert_eq!(registry.infos(&names).await[0].state, ExecutorState::Online);

        let session = SessionId::from_uuid(Uuid::from_u128(9));
        registry.heartbeat(device(1), Some(0.5), &[session]).await;
        let infos = registry.infos(&names).await;
        assert_eq!(infos[0].state, ExecutorState::Busy);
        assert_eq!(infos[0].sessions, 1);
        assert_eq!(infos[0].load, Some(0.5));
    }

    #[tokio::test]
    async fn silence_past_the_timeout_makes_an_executor_stale() {
        let registry = ExecutorRegistry::new(Duration::from_millis(1));
        registry
            .register(device(1), DeviceCapabilities::desktop_executor(), vec![], 1)
            .await;
        assert!(registry.is_online(device(1)).await);
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(!registry.is_online(device(1)).await);
        assert_eq!(registry.stale_devices().await, vec![device(1)]);
        assert_eq!(
            registry.infos(&HashMap::new()).await[0].state,
            ExecutorState::Offline
        );
    }

    #[tokio::test]
    async fn a_controller_only_device_is_never_given_work() {
        let registry = ExecutorRegistry::new(Duration::from_secs(30));
        let mut capabilities = DeviceCapabilities::desktop_executor();
        capabilities.can_execute = false;
        registry.register(device(1), capabilities, vec![], 1).await;
        assert!(registry.is_online(device(1)).await);
        assert!(!registry.can_execute(device(1)).await);
    }

    #[tokio::test]
    async fn load_is_clamped_to_the_documented_range() {
        let registry = ExecutorRegistry::new(Duration::from_secs(30));
        registry
            .register(device(1), DeviceCapabilities::desktop_executor(), vec![], 4)
            .await;
        registry.heartbeat(device(1), Some(9.0), &[]).await;
        assert_eq!(registry.infos(&HashMap::new()).await[0].load, Some(1.0));
        registry.heartbeat(device(1), Some(-2.0), &[]).await;
        assert_eq!(registry.infos(&HashMap::new()).await[0].load, Some(0.0));
    }
}
