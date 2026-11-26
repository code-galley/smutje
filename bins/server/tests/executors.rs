// SPDX-License-Identifier: AGPL-3.0-or-later
//! Executor registration, listing, and handoff (spec Phase 9).
//!
//! Like the other server tests these use `TEST_DATABASE_URL` when present and
//! otherwise start a throwaway Postgres container, skipping when Docker is not
//! available.

use std::time::Duration;

use axum::{
    Extension, Json, Router,
    body::Body,
    extract::{Path, State},
    http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use smutje_protocol::{
    DeviceCapabilities, EventPayload, ExecutorSetStatusRequest, ExecutorState, ExecutorTarget,
    MessageRole, Part, PartId, Platform, SessionId, SessionStatus,
};
use smutje_server::{Settings, build_app, handoff, state::AppState};
use smutje_storage::{
    DeviceRepository, EventRepository, MessageRepository, NewDevice, NewMessage, NewProject,
    NewSession, PgStore, ProjectRepository, SessionRepository,
};
use testcontainers::ContainerAsync;
use testcontainers::runners::AsyncRunner;
use testcontainers_modules::postgres::Postgres;
use tower::ServiceExt;

const TOKEN: &str = "test-token";

struct Harness {
    app: Router,
    state: AppState,
    _container: Option<ContainerAsync<Postgres>>,
}

async fn harness() -> Option<Harness> {
    let (url, container) = match std::env::var("TEST_DATABASE_URL") {
        Ok(url) => (url, None),
        Err(_) => match Postgres::default().start().await {
            Ok(container) => {
                let Ok(port) = container.get_host_port_ipv4(5432).await else {
                    eprintln!("skipping executor tests: cannot read container port");
                    return None;
                };
                (
                    format!("postgres://postgres:postgres@127.0.0.1:{port}/postgres"),
                    Some(container),
                )
            }
            Err(error) => {
                eprintln!("skipping executor tests: cannot start container: {error}");
                return None;
            }
        },
    };

    let store = match PgStore::connect(&url).await {
        Ok(store) => store,
        Err(error) => {
            eprintln!("skipping executor tests: cannot connect: {error}");
            return None;
        }
    };
    let mut settings = Settings::for_tests(url, TOKEN);
    // Short enough that a test can watch an executor go stale.
    settings.executor_timeout = Duration::from_millis(10);
    let state = match AppState::from_store(store, settings).await {
        Ok(state) => state,
        Err(error) => {
            eprintln!("skipping executor tests: cannot initialize state: {error}");
            return None;
        }
    };
    Some(Harness {
        app: build_app(state.clone()),
        state,
        _container: container,
    })
}

async fn call(app: &Router, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"));
    let body = match body {
        Some(value) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(serde_json::to_vec(&value).unwrap())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, value)
}

/// Creates a project and a session to move around.
async fn session(state: &AppState) -> (smutje_protocol::ProjectId, smutje_protocol::SessionId) {
    let project = state
        .store
        .create_project(state.dev_user.id, NewProject::named("executor-test"))
        .await
        .expect("project");
    let session = state
        .store
        .create_session(NewSession {
            project_id: project.id,
            title: Some("handoff".to_owned()),
            agent: None,
            model: None,
        })
        .await
        .expect("session");
    (project.id, session.id)
}

#[tokio::test]
async fn the_server_executor_is_always_listed_and_selectable() {
    let Some(harness) = harness().await else {
        return;
    };
    let (status, body) = call(&harness.app, Method::GET, "/api/v1/executors", None).await;
    assert_eq!(status, StatusCode::OK);

    let items = body["items"].as_array().expect("items");
    let server = items
        .iter()
        .find(|item| item.get("device_id").is_none())
        .expect("the server executor is listed");
    assert_eq!(server["name"], "Server");
    assert_eq!(server["state"], "online");
    assert_eq!(server["capabilities"]["can_execute"], true);
}

#[tokio::test]
async fn a_device_less_token_cannot_register_an_executor() {
    let Some(harness) = harness().await else {
        return;
    };
    let (status, body) = call(
        &harness.app,
        Method::POST,
        "/api/v1/executors/register",
        Some(json!({ "capabilities": DeviceCapabilities::desktop_executor() })),
    )
    .await;
    // The dev bearer token is not bound to a device, so it cannot claim work.
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        body["message"]
            .as_str()
            .unwrap_or_default()
            .contains("device"),
        "{body}"
    );
}

#[tokio::test]
async fn heartbeats_are_refused_before_registration() {
    let Some(harness) = harness().await else {
        return;
    };
    let (status, _) = call(
        &harness.app,
        Method::POST,
        "/api/v1/executors/heartbeat",
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "no device on this token");
}

#[tokio::test]
async fn moving_to_an_unavailable_executor_is_refused() {
    let Some(harness) = harness().await else {
        return;
    };
    let (_, session_id) = session(&harness.state).await;
    let device = harness
        .state
        .store
        .create_device(
            harness.state.dev_user.id,
            NewDevice {
                name: "laptop".to_owned(),
                platform: Platform::Linux,
                capabilities: DeviceCapabilities::desktop_executor(),
            },
        )
        .await
        .expect("device");

    let (status, body) = call(
        &harness.app,
        Method::POST,
        &format!("/api/v1/sessions/{session_id}/executor"),
        Some(json!({ "target": { "kind": "device", "device_id": device.id } })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        body["message"]
            .as_str()
            .unwrap_or_default()
            .contains("not available"),
        "{body}"
    );

    // The session stayed where it was.
    let session = harness
        .state
        .store
        .get_session(session_id)
        .await
        .expect("load")
        .expect("session");
    assert_eq!(session.executor_device_id, None);
}

#[tokio::test]
async fn moving_to_the_current_executor_changes_nothing() {
    let Some(harness) = harness().await else {
        return;
    };
    let (_, session_id) = session(&harness.state).await;
    let before = harness
        .state
        .store
        .list_events(session_id, None, None)
        .await
        .expect("events")
        .len();

    let (status, _) = call(
        &harness.app,
        Method::POST,
        &format!("/api/v1/sessions/{session_id}/executor"),
        Some(json!({ "target": { "kind": "server" } })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let after = harness
        .state
        .store
        .list_events(session_id, None, None)
        .await
        .expect("events")
        .len();
    assert_eq!(before, after, "a no-op move emits no progress events");
}

#[tokio::test]
async fn a_registered_executor_is_listed_and_can_take_a_session() {
    let Some(harness) = harness().await else {
        return;
    };
    let (_, session_id) = session(&harness.state).await;
    let device = harness
        .state
        .store
        .create_device(
            harness.state.dev_user.id,
            NewDevice {
                name: "desktop".to_owned(),
                platform: Platform::Macos,
                capabilities: DeviceCapabilities::desktop_executor(),
            },
        )
        .await
        .expect("device");

    // Registering through the registry rather than the route, because the test
    // token carries no device.
    harness
        .state
        .executors
        .register(
            device.id,
            DeviceCapabilities::desktop_executor(),
            vec!["podman".to_owned()],
            2,
        )
        .await;

    let (status, body) = call(&harness.app, Method::GET, "/api/v1/executors", None).await;
    assert_eq!(status, StatusCode::OK);
    let items = body["items"].as_array().expect("items");
    let listed = items
        .iter()
        .find(|item| item["device_id"] == json!(device.id))
        .expect("the registered device is listed");
    assert_eq!(listed["state"], "online");
    assert_eq!(listed["name"], "desktop");
    assert_eq!(listed["runtime"][0], "podman");

    let warning = handoff::move_session(
        &harness.state,
        session_id,
        ExecutorTarget::Device(device.id),
    )
    .await
    .expect("the move succeeds");
    assert_eq!(warning, None, "an online executor loses nothing");

    let session = harness
        .state
        .store
        .get_session(session_id)
        .await
        .expect("load")
        .expect("session");
    assert_eq!(session.executor_device_id, Some(device.id));
    assert_eq!(session.status, SessionStatus::Idle);

    // Every step of the flow was recorded, in order, ending in `done`.
    let events = harness
        .state
        .store
        .list_events(session_id, None, None)
        .await
        .expect("events");
    let steps: Vec<String> = events
        .iter()
        .filter_map(|event| match &event.payload {
            EventPayload::HandoffProgress { progress } => {
                Some(serde_json::to_value(&progress.state).unwrap()["state"].to_string())
            }
            _ => None,
        })
        .collect();
    assert_eq!(steps.iter().filter(|s| s.contains("running")).count(), 4);
    assert!(steps.last().unwrap().contains("done"), "{steps:?}");
}

/// A heartbeat is a work list, not a roster: the executor must not be asked to
/// answer the same user message again once it has answered.
#[tokio::test]
async fn only_sessions_with_an_unanswered_message_are_assigned() {
    let Some(harness) = harness().await else {
        return;
    };
    let (_, session_id) = session(&harness.state).await;
    let device = harness
        .state
        .store
        .create_device(
            harness.state.dev_user.id,
            NewDevice {
                name: "desktop".to_owned(),
                platform: Platform::Macos,
                capabilities: DeviceCapabilities::desktop_executor(),
            },
        )
        .await
        .expect("device");
    harness
        .state
        .store
        .set_session_executor(session_id, Some(device.id))
        .await
        .expect("assignment");

    async fn awaiting(state: &AppState, device: smutje_protocol::DeviceId) -> Vec<SessionId> {
        state
            .store
            .list_sessions_awaiting_turn(device)
            .await
            .expect("assignments")
            .into_iter()
            .map(|session| session.id)
            .collect()
    }

    async fn say(state: &AppState, session: SessionId, role: MessageRole, text: &str) {
        state
            .store
            .append_message_with_event(
                session,
                NewMessage {
                    role,
                    parts: vec![Part::Text {
                        id: PartId::from_uuid(uuid::Uuid::new_v4()),
                        text: text.to_owned(),
                    }],
                    author: None,
                },
            )
            .await
            .expect("message");
    }

    assert!(
        awaiting(&harness.state, device.id).await.is_empty(),
        "an empty session has no work to hand out"
    );

    say(&harness.state, session_id, MessageRole::User, "hello").await;
    assert_eq!(awaiting(&harness.state, device.id).await, vec![session_id]);

    say(&harness.state, session_id, MessageRole::Assistant, "ahoy").await;
    assert!(
        awaiting(&harness.state, device.id).await.is_empty(),
        "an answered session must not be handed out again"
    );

    say(&harness.state, session_id, MessageRole::User, "and again").await;
    assert_eq!(
        awaiting(&harness.state, device.id).await,
        vec![session_id],
        "a new user message re-arms the session"
    );

    // The reaper still sees the session in every state above: reclaiming is
    // about ownership, not about pending work.
    assert_eq!(
        harness
            .state
            .store
            .list_sessions_for_executor(device.id)
            .await
            .expect("owned")
            .len(),
        1
    );
}

#[tokio::test]
async fn a_vanished_executor_hands_its_sessions_back_to_the_server() {
    let Some(harness) = harness().await else {
        return;
    };
    let (_, session_id) = session(&harness.state).await;
    let device = harness
        .state
        .store
        .create_device(
            harness.state.dev_user.id,
            NewDevice {
                name: "laptop".to_owned(),
                platform: Platform::Linux,
                capabilities: DeviceCapabilities::desktop_executor(),
            },
        )
        .await
        .expect("device");
    harness
        .state
        .store
        .set_session_executor(session_id, Some(device.id))
        .await
        .expect("assign");
    harness
        .state
        .executors
        .register(device.id, DeviceCapabilities::desktop_executor(), vec![], 1)
        .await;

    // Let the registration go stale, the way the reaper finds it.
    tokio::time::sleep(Duration::from_millis(40)).await;
    assert_eq!(
        harness.state.executors.stale_devices().await,
        vec![device.id]
    );
    assert!(!harness.state.executors.is_online(device.id).await);

    handoff::reclaim_sessions(&harness.state, device.id)
        .await
        .expect("reclaim");

    let session = harness
        .state
        .store
        .get_session(session_id)
        .await
        .expect("load")
        .expect("session");
    assert_eq!(
        session.executor_device_id, None,
        "the session fell back to the server"
    );

    // The user is told that unpushed edits may be missing.
    let events = harness
        .state
        .store
        .list_events(session_id, None, None)
        .await
        .expect("events");
    let warning = events.iter().find_map(|event| match &event.payload {
        EventPayload::HandoffProgress { progress } => progress.warning.clone(),
        _ => None,
    });
    assert!(
        warning.is_some_and(|text| text.contains("checkpoint")),
        "the fallback warns about the lost working copy"
    );
}

#[tokio::test]
async fn fallback_can_be_disabled_so_a_session_waits_for_its_device() {
    let Some(mut harness) = harness().await else {
        return;
    };
    // Rebuild the state with fallback off.
    let mut settings = (*harness.state.settings).clone();
    settings.executor_fallback = false;
    harness.state.settings = std::sync::Arc::new(settings);

    let (_, session_id) = session(&harness.state).await;
    let device = harness
        .state
        .store
        .create_device(
            harness.state.dev_user.id,
            NewDevice {
                name: "pinned".to_owned(),
                platform: Platform::Linux,
                capabilities: DeviceCapabilities::desktop_executor(),
            },
        )
        .await
        .expect("device");
    harness
        .state
        .store
        .set_session_executor(session_id, Some(device.id))
        .await
        .expect("assign");

    handoff::reclaim_sessions(&harness.state, device.id)
        .await
        .expect("reclaim");

    let session = harness
        .state
        .store
        .get_session(session_id)
        .await
        .expect("load")
        .expect("session");
    assert_eq!(
        session.executor_device_id,
        Some(device.id),
        "the session stays pinned to its device"
    );
}

#[tokio::test]
async fn an_offline_device_is_still_listed_with_its_last_seen_time() {
    let Some(harness) = harness().await else {
        return;
    };
    harness
        .state
        .store
        .create_device(
            harness.state.dev_user.id,
            NewDevice {
                name: "asleep".to_owned(),
                platform: Platform::Linux,
                capabilities: DeviceCapabilities::desktop_executor(),
            },
        )
        .await
        .expect("device");

    let (status, body) = call(&harness.app, Method::GET, "/api/v1/executors", None).await;
    assert_eq!(status, StatusCode::OK);
    let items = body["items"].as_array().expect("items");
    let asleep = items
        .iter()
        .find(|item| item["name"] == "asleep")
        .expect("a known device is listed even when it is not registered");
    assert_eq!(asleep["state"], "offline");
}

#[tokio::test]
async fn controller_only_devices_are_not_offered_as_executors() {
    let Some(harness) = harness().await else {
        return;
    };
    harness
        .state
        .store
        .create_device(
            harness.state.dev_user.id,
            NewDevice {
                name: "phone".to_owned(),
                platform: Platform::Android,
                capabilities: DeviceCapabilities {
                    can_execute: false,
                    has_shell: false,
                    has_lsp: false,
                    has_mcp: false,
                },
            },
        )
        .await
        .expect("device");

    let (_, body) = call(&harness.app, Method::GET, "/api/v1/executors", None).await;
    let items = body["items"].as_array().expect("items");
    assert!(
        !items.iter().any(|item| item["name"] == "phone"),
        "a controller-only device is never an executor option"
    );
}

#[tokio::test]
async fn an_executor_state_reflects_its_session_load() {
    let Some(harness) = harness().await else {
        return;
    };
    let (_, session_id) = session(&harness.state).await;
    let device = harness
        .state
        .store
        .create_device(
            harness.state.dev_user.id,
            NewDevice {
                name: "busy".to_owned(),
                platform: Platform::Linux,
                capabilities: DeviceCapabilities::desktop_executor(),
            },
        )
        .await
        .expect("device");
    harness
        .state
        .executors
        .register(device.id, DeviceCapabilities::desktop_executor(), vec![], 1)
        .await;
    harness
        .state
        .executors
        .heartbeat(device.id, Some(0.75), &[session_id])
        .await;

    let infos = harness
        .state
        .executors
        .infos(&std::collections::HashMap::new())
        .await;
    assert_eq!(infos[0].state, ExecutorState::Busy);
    assert_eq!(infos[0].load, Some(0.75));
    assert_eq!(infos[0].sessions, 1);
}

#[tokio::test]
async fn secrets_are_refused_to_anything_that_is_not_a_registered_executor() {
    let Some(harness) = harness().await else {
        return;
    };
    // The dev token carries no device, so it is not an executor.
    let (status, _) = call(&harness.app, Method::GET, "/api/v1/executors/secrets", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_secret_is_never_rendered_in_debug_output() {
    // Guards the redaction on `ProviderSecret`, which is the one type that
    // carries a plaintext key across the wire.
    let secret = smutje_protocol::ProviderSecret {
        provider_id: "anthropic".to_owned(),
        api_key: Some("sk-leak-me".to_owned()),
        base_url: None,
    };
    assert!(!format!("{secret:?}").contains("sk-leak-me"));
}

#[tokio::test]
async fn a_status_write_from_an_executor_is_announced_to_controllers() {
    let Some(harness) = harness().await else {
        return;
    };
    let (_, session_id) = session(&harness.state).await;
    let device = harness
        .state
        .store
        .create_device(
            harness.state.dev_user.id,
            NewDevice {
                name: "announcing".to_owned(),
                platform: Platform::Linux,
                capabilities: DeviceCapabilities::desktop_executor(),
            },
        )
        .await
        .expect("device");
    harness
        .state
        .executors
        .register(
            device.id,
            DeviceCapabilities::desktop_executor(),
            vec!["shell".to_owned()],
            1,
        )
        .await;
    harness
        .state
        .store
        .set_session_executor(session_id, Some(device.id))
        .await
        .expect("assign");

    let mut events = harness.state.hub.subscribe();
    let response = smutje_server::routes::executors::set_status(
        State(harness.state.clone()),
        Extension(smutje_server::auth_service::AuthContext {
            user: harness.state.dev_user.clone(),
            device: Some(device),
            token_id: None,
        }),
        Path(session_id),
        Json(ExecutorSetStatusRequest {
            status: SessionStatus::Idle,
        }),
    )
    .await
    .expect("the executor status write must succeed");

    assert_eq!(response.0.status, SessionStatus::Idle);
    // Controllers learn the status from the event stream: a stored-only write
    // left every controller showing the device-executed turn as running after
    // it ended, so the next message queued forever.
    let announced = events
        .try_recv()
        .expect("a status write from an executor must be announced");
    match announced.payload {
        EventPayload::SessionUpdated { session } => assert_eq!(
            session.status,
            SessionStatus::Idle,
            "the announced status must be the one written"
        ),
        other => panic!("expected session_updated, got {other:?}"),
    }
}

#[tokio::test]
async fn ingest_is_refused_without_a_device_token() {
    let Some(harness) = harness().await else {
        return;
    };
    let (_, session_id) = session(&harness.state).await;
    let stored = harness
        .state
        .store
        .get_session(session_id)
        .await
        .expect("load")
        .expect("session");

    // Every ingest route is behind the same claim check.
    for (method, uri, body) in [
        (
            Method::POST,
            format!("/api/v1/executors/sessions/{session_id}/events"),
            // A payload the event extractor accepts, so the request reaches
            // the handler and is refused there rather than by serde (422).
            json!({ "payload": { "type": "session_updated", "session": stored } }),
        ),
        (
            Method::PATCH,
            format!("/api/v1/executors/sessions/{session_id}/status"),
            json!({ "status": "idle" }),
        ),
        (
            Method::POST,
            format!("/api/v1/executors/sessions/{session_id}/permission"),
            json!({ "tool": "bash", "description": "run tests" }),
        ),
    ] {
        let (status, body) = call(&harness.app, method, &uri, Some(body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}: {body}");
        // Assert on the handler's own words. A status alone cannot tell a
        // registered route that refused the token from a path that is not in
        // the router at all, which is how a missing route once slipped past.
        assert!(
            body["message"]
                .as_str()
                .unwrap_or_default()
                .contains("device-bound token"),
            "{uri} did not reach the executor handler: {body}"
        );
    }
}

#[tokio::test]
async fn an_executor_cannot_write_to_a_session_it_does_not_own() {
    let Some(harness) = harness().await else {
        return;
    };
    let (_, session_id) = session(&harness.state).await;
    let mine = harness
        .state
        .store
        .create_device(
            harness.state.dev_user.id,
            NewDevice {
                name: "mine".to_owned(),
                platform: Platform::Linux,
                capabilities: DeviceCapabilities::desktop_executor(),
            },
        )
        .await
        .expect("device");
    let theirs = harness
        .state
        .store
        .create_device(
            harness.state.dev_user.id,
            NewDevice {
                name: "theirs".to_owned(),
                platform: Platform::Linux,
                capabilities: DeviceCapabilities::desktop_executor(),
            },
        )
        .await
        .expect("device");
    for device in [mine.id, theirs.id] {
        harness
            .state
            .executors
            .register(device, DeviceCapabilities::desktop_executor(), vec![], 4)
            .await;
    }
    // The session belongs to `theirs`.
    harness
        .state
        .store
        .set_session_executor(session_id, Some(theirs.id))
        .await
        .expect("assign");

    // `mine` is a registered executor but does not own this session.
    let claimed = smutje_server::routes::executors::owns_session_for_test(
        &harness.state,
        mine.id,
        session_id,
    )
    .await;
    assert!(
        !claimed,
        "a registered executor may only write to its own sessions"
    );

    let claimed = smutje_server::routes::executors::owns_session_for_test(
        &harness.state,
        theirs.id,
        session_id,
    )
    .await;
    assert!(claimed, "the assigned executor may write");
}
