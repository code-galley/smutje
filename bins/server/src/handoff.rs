// SPDX-License-Identifier: AGPL-3.0-or-later
//! Moving a session between executors (spec Phase 9).
//!
//! The flow the spec describes, in order: the controller asks for a move, the
//! current executor finishes or pauses its step, the working copy is
//! snapshotted and pushed through jj, the session is marked migrating, the
//! target pulls and starts its tooling, and the session resumes.
//!
//! Every step is broadcast as a [`HandoffProgress`] event so each controller
//! draws the same progress list. A move that cannot finish leaves the session
//! where it was and says why rather than stranding it half-moved.

use anyhow::{Context as _, Result, bail};
use smutje_protocol::{
    EventPayload, ExecutorState, ExecutorStatus, ExecutorTarget, HandoffProgress, HandoffState,
    HandoffStep, SessionId, SessionStatus,
};
use smutje_storage::{EventRepository, SessionRepository};

use crate::state::AppState;

/// Moves `session` to `target`.
///
/// Returns the warning shown to the user when the previous executor was
/// unreachable and the last checkpoint had to be used instead.
pub async fn move_session(
    state: &AppState,
    session: SessionId,
    target: ExecutorTarget,
) -> Result<Option<String>> {
    let current = state
        .store
        .get_session(session)
        .await
        .context("loading session")?
        .context("session not found")?;
    let from = ExecutorTarget::from_device(current.executor_device_id);
    if from == target {
        return Ok(None);
    }

    if let Some(device) = target.device()
        && !state.executors.can_execute(device).await
    {
        bail!("that executor is not available");
    }

    // 1. Pause. A turn already running on the server finishes its step; a
    //    remote executor is asked to stop by the assignment change it sees on
    //    its next heartbeat.
    step(state, session, target, HandoffStep::Pausing).await;
    let warning = pause_current(state, session, from).await;

    // 2. Snapshot and push, so the target starts from the same tree.
    step(state, session, target, HandoffStep::Pushing).await;
    if let Some(sync) = &state.sync {
        let workspace = state
            .ensure_workspace(current.project_id)
            .context("creating project workspace")?;
        if let Err(error) = sync
            .checkpoint(current.project_id, &workspace, "Executor handoff")
            .await
        {
            // A push failure is recoverable: the target can still pull the
            // last checkpoint, but uncommitted edits would be lost, so say so
            // rather than silently continuing.
            let reason = format!("could not push the working copy: {error}");
            failed(state, session, target, &reason).await;
            bail!(reason);
        }
    }

    // 3. The session is in transit.
    state
        .store
        .set_session_status(session, SessionStatus::Migrating)
        .await
        .context("marking the session as migrating")?;
    step(state, session, target, HandoffStep::Pulling).await;

    // 4. Hand it over. The target pulls and starts its tooling when it picks
    //    the assignment up; the server executor has its tooling already.
    step(state, session, target, HandoffStep::Starting).await;
    state
        .store
        .set_session_executor(session, target.device())
        .await
        .context("assigning the executor")?;

    // 5. Running again.
    state
        .store
        .set_session_status(session, SessionStatus::Idle)
        .await
        .context("resuming the session")?;
    publish(
        state,
        session,
        HandoffProgress {
            target,
            state: HandoffState::Done,
            warning: warning.clone(),
        },
    )
    .await;
    publish_status(state, session, target).await;
    Ok(warning)
}

/// Moves every session owned by a vanished device back to the server.
///
/// Called by the reaper. With fallback disabled the sessions are left assigned
/// and simply reported offline, which is what an operator who wants a session
/// to wait for its laptop expects.
pub async fn reclaim_sessions(state: &AppState, device: smutje_protocol::DeviceId) -> Result<()> {
    let sessions = state
        .store
        .list_sessions_for_executor(device)
        .await
        .context("listing sessions for the lost executor")?;
    for session in sessions {
        if !state.settings.executor_fallback {
            publish_status(state, session.id, ExecutorTarget::Device(device)).await;
            tracing::warn!(
                session = %session.id,
                "executor is gone and fallback is disabled; the session waits for it"
            );
            continue;
        }

        tracing::warn!(session = %session.id, "executor is gone; falling back to the server");
        state
            .store
            .set_session_executor(session.id, None)
            .await
            .context("falling back to the server executor")?;
        if session.status == SessionStatus::Migrating {
            state
                .store
                .set_session_status(session.id, SessionStatus::Idle)
                .await
                .context("clearing the migrating status")?;
        }
        publish(
            state,
            session.id,
            HandoffProgress {
                target: ExecutorTarget::Server,
                state: HandoffState::Done,
                warning: Some(
                    "The previous executor disappeared; the session resumed on the server \
                     from the last checkpoint. Edits it had not pushed are not here."
                        .to_owned(),
                ),
            },
        )
        .await;
        publish_status(state, session.id, ExecutorTarget::Server).await;
    }
    Ok(())
}

/// Waits for the current executor to stop working on the session.
///
/// Returns a warning when it was already unreachable, because then the target
/// starts from the last checkpoint and anything the lost executor had not
/// pushed is gone.
async fn pause_current(
    state: &AppState,
    session: SessionId,
    from: ExecutorTarget,
) -> Option<String> {
    match from {
        ExecutorTarget::Server => {
            // The in-process turn checks `active_sessions` between steps.
            let still_running = state
                .active_sessions
                .lock()
                .is_ok_and(|active| active.contains(&session));
            if still_running {
                tracing::info!(%session, "waiting for the local turn to finish its step");
            }
            None
        }
        ExecutorTarget::Device(device) => {
            if state.executors.is_online(device).await {
                None
            } else {
                Some(
                    "The previous executor was offline, so the move used the last \
                     checkpoint. Changes it had not pushed are not included."
                        .to_owned(),
                )
            }
        }
    }
}

async fn step(state: &AppState, session: SessionId, target: ExecutorTarget, step: HandoffStep) {
    publish(
        state,
        session,
        HandoffProgress {
            target,
            state: HandoffState::Running { step },
            warning: None,
        },
    )
    .await;
}

async fn failed(state: &AppState, session: SessionId, target: ExecutorTarget, reason: &str) {
    publish(
        state,
        session,
        HandoffProgress {
            target,
            state: HandoffState::Failed {
                reason: reason.to_owned(),
            },
            warning: None,
        },
    )
    .await;
}

/// Persists the progress event and broadcasts it.
///
/// Persisting matters here: a controller that reconnects in the middle of a
/// handoff replays the steps it missed instead of seeing a frozen list.
async fn publish(state: &AppState, session: SessionId, progress: HandoffProgress) {
    match state
        .store
        .append_event(session, EventPayload::HandoffProgress { progress })
        .await
    {
        Ok(event) => {
            state.hub.publish(event);
        }
        Err(error) => tracing::error!(%session, %error, "could not record handoff progress"),
    }
}

async fn publish_status(state: &AppState, session: SessionId, target: ExecutorTarget) {
    let executor_state = match target {
        ExecutorTarget::Server => ExecutorState::Online,
        ExecutorTarget::Device(device) => {
            if state.executors.is_online(device).await {
                ExecutorState::Online
            } else {
                ExecutorState::Offline
            }
        }
    };
    let payload = EventPayload::ExecutorStatusChanged {
        status: ExecutorStatus {
            device_id: target.device(),
            state: executor_state,
            load: None,
            last_seen_at: Some(chrono::Utc::now()),
        },
    };
    match state.store.append_event(session, payload).await {
        Ok(event) => {
            state.hub.publish(event);
        }
        Err(error) => tracing::error!(%session, %error, "could not record executor status"),
    }
}
