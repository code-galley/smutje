// SPDX-License-Identifier: AGPL-3.0-or-later
//! Executor registration, heartbeats, listing, and handoff (spec Phase 9).
//!
//! Registration is bound to the authenticated device: a token issued to a
//! device is what proves an executor is allowed to claim work, so there is no
//! separate executor credential. The development bearer token has no device
//! and therefore cannot register one.

use axum::{
    Extension, Json,
    extract::{Path, State},
};
use smutje_protocol::{
    DeviceId, EventPayload, ExecutorHeartbeatRequest, ExecutorHeartbeatResponse, ExecutorList,
    RegisterExecutorRequest, Session, SetSessionExecutorRequest,
};
use smutje_storage::{
    DeviceRepository, EventRepository, MessageRepository, ProviderCredentialRepository,
    SessionRepository,
};
use std::collections::HashMap;

use crate::{auth_service::AuthContext, error::ApiError, executors, handoff, state::AppState};

/// `POST /api/v1/executors/register`
///
/// Announces this device as able to run sessions.
pub async fn register(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Json(request): Json<RegisterExecutorRequest>,
) -> Result<Json<ExecutorHeartbeatResponse>, ApiError> {
    let device = require_device(&context)?;
    if !request.capabilities.can_execute {
        return Err(ApiError::BadRequest(
            "an executor must report can_execute".to_owned(),
        ));
    }

    state
        .executors
        .register(
            device,
            request.capabilities,
            request.runtime,
            request.max_sessions,
        )
        .await;
    state
        .store
        .touch_device(device)
        .await
        .map_err(ApiError::internal)?;
    tracing::info!(%device, "executor registered");

    assignments(&state, device).await
}

/// `POST /api/v1/executors/heartbeat`
pub async fn heartbeat(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Json(request): Json<ExecutorHeartbeatRequest>,
) -> Result<Json<ExecutorHeartbeatResponse>, ApiError> {
    let device = require_device(&context)?;
    if !state
        .executors
        .heartbeat(device, request.load, &request.sessions)
        .await
    {
        // Telling the executor to register again is better than inventing a
        // registration from a heartbeat: the server never learned what this
        // device can do.
        return Err(ApiError::Conflict(
            "register before sending heartbeats".to_owned(),
        ));
    }
    state
        .store
        .touch_device(device)
        .await
        .map_err(ApiError::internal)?;

    assignments(&state, device).await
}

/// `GET /api/v1/executors`
///
/// The server executor first, then every registered device.
pub async fn list(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
) -> Result<Json<ExecutorList>, ApiError> {
    let devices = state
        .store
        .list_devices(context.user.id)
        .await
        .map_err(ApiError::internal)?;
    let names: HashMap<DeviceId, (String, smutje_protocol::Platform, _)> = devices
        .iter()
        .map(|device| {
            (
                device.id,
                (device.name.clone(), device.platform, device.last_seen_at),
            )
        })
        .collect();

    let server_sessions = state
        .active_sessions
        .lock()
        .map(|active| active.len() as u32)
        .unwrap_or(0);
    let mut items = vec![executors::server_executor(server_sessions)];
    let live = state.executors.infos(&names).await;
    let registered: std::collections::HashSet<DeviceId> =
        live.iter().filter_map(|info| info.device_id).collect();
    items.extend(live);

    // Devices that are known but not currently registered are listed offline
    // with their last-seen time, so the switcher can grey them out instead of
    // hiding a laptop that is merely asleep.
    for device in devices {
        if registered.contains(&device.id) || !device.capabilities.can_execute {
            continue;
        }
        items.push(smutje_protocol::ExecutorInfo {
            device_id: Some(device.id),
            name: device.name,
            platform: device.platform,
            capabilities: device.capabilities,
            state: smutje_protocol::ExecutorState::Offline,
            last_seen_at: device.last_seen_at,
            load: None,
            runtime: Vec::new(),
            sessions: 0,
        });
    }

    Ok(Json(ExecutorList { items }))
}

/// `GET /api/v1/executors/secrets`
///
/// Provider credentials for the account, for an executor that has to call a
/// model API itself. Restricted to a registered executor's device token: the
/// spec requires secrets to travel only over an authenticated channel, and an
/// ordinary controller never needs them.
///
/// The executor holds these in memory. Nothing here is logged.
pub async fn secrets(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
) -> Result<Json<smutje_protocol::ExecutorSecrets>, ApiError> {
    let device = require_device(&context)?;
    if !state.executors.can_execute(device).await {
        return Err(ApiError::Conflict(
            "register as an executor before asking for secrets".to_owned(),
        ));
    }

    let summaries = state
        .store
        .list_provider_credentials(context.user.id)
        .await
        .map_err(ApiError::internal)?;
    let mut providers = Vec::new();
    for summary in summaries {
        let Some(credential) = state
            .store
            .get_provider_credential(context.user.id, &summary.provider_id, &state.cipher)
            .await
            .map_err(ApiError::internal)?
        else {
            continue;
        };
        providers.push(smutje_protocol::ProviderSecret {
            provider_id: summary.provider_id,
            api_key: credential.api_key,
            base_url: credential.base_url,
        });
    }
    tracing::info!(%device, count = providers.len(), "delivered provider secrets to an executor");
    Ok(Json(smutje_protocol::ExecutorSecrets { providers }))
}

/// `POST /api/v1/sessions/{session_id}/executor`
///
/// Moves the session to another executor.
pub async fn set_session_executor(
    State(state): State<AppState>,
    Extension(_context): Extension<AuthContext>,
    Path(session_id): Path<smutje_protocol::SessionId>,
    Json(request): Json<SetSessionExecutorRequest>,
) -> Result<Json<Session>, ApiError> {
    handoff::move_session(&state, session_id, request.target)
        .await
        .map_err(|error| ApiError::BadRequest(error.to_string()))?;
    let session = state
        .store
        .get_session(session_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or(ApiError::NotFound("session"))?;
    Ok(Json(session))
}

/// `POST /api/v1/executors/sessions/{session_id}/messages`
pub async fn append_message(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(session_id): Path<smutje_protocol::SessionId>,
    Json(request): Json<smutje_protocol::ExecutorAppendMessageRequest>,
) -> Result<Json<smutje_protocol::Message>, ApiError> {
    claim(&state, &context, session_id).await?;
    let (message, event) = state
        .store
        .append_message_with_event(
            session_id,
            smutje_storage::NewMessage {
                role: request.role,
                parts: request.parts,
                author: request.author,
            },
        )
        .await?;
    state.hub.publish(event);
    Ok(Json(message))
}

/// `PATCH /api/v1/executors/messages/{message_id}`
pub async fn update_message(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(message_id): Path<smutje_protocol::MessageId>,
    Json(request): Json<smutje_protocol::ExecutorUpdateMessageRequest>,
) -> Result<Json<smutje_protocol::Message>, ApiError> {
    // The message carries its session, so the claim is checked after loading.
    let message = state
        .store
        .update_message_parts(message_id, request.parts)
        .await?;
    claim(&state, &context, message.session_id).await?;
    Ok(Json(message))
}

/// `POST /api/v1/executors/sessions/{session_id}/events`
pub async fn append_event(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(session_id): Path<smutje_protocol::SessionId>,
    Json(request): Json<smutje_protocol::ExecutorAppendEventRequest>,
) -> Result<Json<smutje_protocol::Event>, ApiError> {
    claim(&state, &context, session_id).await?;
    let event = state
        .store
        .append_event(session_id, request.payload)
        .await?;
    state.hub.publish(event.clone());
    Ok(Json(event))
}

/// `PATCH /api/v1/executors/sessions/{session_id}/status`
pub async fn set_status(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(session_id): Path<smutje_protocol::SessionId>,
    Json(request): Json<smutje_protocol::ExecutorSetStatusRequest>,
) -> Result<Json<Session>, ApiError> {
    claim(&state, &context, session_id).await?;
    let session = state
        .store
        .set_session_status(session_id, request.status)
        .await?;
    // Controllers read status from the event stream, never from this response.
    // A device-executed turn's Active -> Idle was stored but never announced,
    // so every controller kept showing the session as running after the turn
    // ended and queued the next message. Mirror the server turn's status
    // writer: append, then publish.
    if let Ok(event) = state
        .store
        .append_event(
            session_id,
            EventPayload::SessionUpdated {
                session: session.clone(),
            },
        )
        .await
    {
        state.hub.publish(event);
    }
    Ok(Json(session))
}

/// `POST /api/v1/executors/sessions/{session_id}/permission`
///
/// Blocks until a controller answers, so a remote tool call waits exactly like
/// an in-process one. The prompt itself is broadcast by the shared broker, so
/// every controller sees the same card.
pub async fn permission(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(session_id): Path<smutje_protocol::SessionId>,
    Json(request): Json<smutje_protocol::ExecutorPermissionRequest>,
) -> Result<Json<smutje_protocol::ExecutorPermissionResponse>, ApiError> {
    claim(&state, &context, session_id).await?;
    let decision = smutje_agent::PermissionBroker::ask(
        state.broker.as_ref(),
        smutje_agent::PermissionRequest::new(
            session_id,
            request.tool,
            request.patterns,
            request.description,
        ),
    )
    .await;
    Ok(Json(smutje_protocol::ExecutorPermissionResponse {
        decision,
    }))
}

/// Checks that this device is a registered executor and owns the session.
///
/// This is the authorisation boundary for everything an executor writes: a
/// device may only touch sessions the server actually assigned to it, so a
/// revoked or reassigned executor cannot keep writing.
async fn claim(
    state: &AppState,
    context: &AuthContext,
    session_id: smutje_protocol::SessionId,
) -> Result<(), ApiError> {
    let device = require_device(context)?;
    if !state.executors.can_execute(device).await {
        return Err(ApiError::Conflict(
            "register as an executor before claiming work".to_owned(),
        ));
    }
    let session = state
        .store
        .get_session(session_id)
        .await?
        .ok_or(ApiError::NotFound("session"))?;
    if session.executor_device_id != Some(device) {
        return Err(ApiError::Conflict(
            "this session is assigned to another executor".to_owned(),
        ));
    }
    Ok(())
}

/// Whether `device` is a registered executor that owns `session_id`.
///
/// Exposed so the authorisation rule can be tested directly: the routes it
/// guards need a device-bound token, which the test harness cannot mint.
pub async fn owns_session_for_test(
    state: &AppState,
    device: DeviceId,
    session_id: smutje_protocol::SessionId,
) -> bool {
    if !state.executors.can_execute(device).await {
        return false;
    }
    state
        .store
        .get_session(session_id)
        .await
        .ok()
        .flatten()
        .is_some_and(|session| session.executor_device_id == Some(device))
}

/// The sessions this device should be running, plus the liveness contract.
async fn assignments(
    state: &AppState,
    device: DeviceId,
) -> Result<Json<ExecutorHeartbeatResponse>, ApiError> {
    // Only sessions with an unanswered user message are work. Returning every
    // assigned session made the executor answer the same message again on each
    // heartbeat, because a finished turn is still "assigned".
    let sessions = state
        .store
        .list_sessions_awaiting_turn(device)
        .await
        .map_err(ApiError::internal)?
        .into_iter()
        .map(|session| session.id)
        .collect();
    Ok(Json(ExecutorHeartbeatResponse {
        sessions,
        timeout_seconds: state.executors.timeout().as_secs(),
    }))
}

/// Executors act as a device, so a device-less token cannot be one.
fn require_device(context: &AuthContext) -> Result<DeviceId, ApiError> {
    context
        .device
        .as_ref()
        .map(|device| device.id)
        .ok_or_else(|| {
            ApiError::BadRequest(
                "executor registration needs a device-bound token; sign in on this device first"
                    .to_owned(),
            )
        })
}
