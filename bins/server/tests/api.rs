// SPDX-License-Identifier: AGPL-3.0-or-later
//! HTTP integration tests.
//!
//! Like the storage tests these use `TEST_DATABASE_URL` when present and
//! otherwise start a throwaway Postgres container, skipping when Docker is not
//! available.

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use smutje_agent::{Cancellation, PermissionBroker, PermissionRequest};
use smutje_protocol::{
    DeviceCapabilities, Event, EventPayload, MessageRole, PermissionDecision, PermissionPrompt,
    Platform, ProjectId, ProviderApi, SessionId, SessionStatus, UserId,
};
use smutje_server::{Settings, build_app, state::AppState, turn};
use smutje_storage::{
    DeviceRepository, EventRepository, MessageRepository, NewDevice, NewProject,
    NewProviderDefinition, NewSession, PgStore, ProjectRepository, ProviderDefinitionRepository,
    SessionRepository, UserRepository,
};
use std::{sync::Arc, time::Duration};
use testcontainers::ContainerAsync;
use testcontainers::runners::AsyncRunner;
use testcontainers_modules::postgres::Postgres;
use tower::ServiceExt;

const TOKEN: &str = "test-token";

/// A database of this test's own on the shared `TEST_DATABASE_URL` server.
///
/// CI points every test at one Postgres service. The server's boot repair is
/// database-wide by design (one server per database), so tests sharing a
/// database heal each other's in-flight sessions. Each harness gets a fresh,
/// empty database instead.
async fn isolated_database(shared_url: &str) -> Option<String> {
    let admin = match PgStore::connect(shared_url).await {
        Ok(store) => store,
        Err(error) => {
            eprintln!("skipping: cannot connect to TEST_DATABASE_URL: {error}");
            return None;
        }
    };
    let name = format!("smutje_test_{}", uuid::Uuid::new_v4().simple());
    if let Err(error) = sqlx::query(&format!("CREATE DATABASE {name}"))
        .execute(admin.pool())
        .await
    {
        eprintln!("skipping: cannot create a test database: {error}");
        return None;
    }
    let base = shared_url
        .rsplit_once('/')
        .map_or(shared_url, |(base, _)| base);
    Some(format!("{base}/{name}"))
}

struct Harness {
    app: Router,
    state: AppState,
    store: PgStore,
    /// The database behind `store`, so a test can build a second `AppState`
    /// over the same rows — that second construction is a process restart.
    database_url: String,
    _container: Option<ContainerAsync<Postgres>>,
}

async fn harness() -> Option<Harness> {
    harness_with_settings(None, |_| {}).await
}

async fn harness_with_web(web_dir: Option<std::path::PathBuf>) -> Option<Harness> {
    harness_with_settings(web_dir, |_| {}).await
}

/// Every harness hook the tests need: `web_dir` and a settings override.
async fn harness_with_settings(
    web_dir: Option<std::path::PathBuf>,
    configure: impl FnOnce(&mut Settings),
) -> Option<Harness> {
    let (url, container) = match std::env::var("TEST_DATABASE_URL") {
        Ok(url) => (isolated_database(&url).await?, None),
        Err(_) => match Postgres::default().start().await {
            Ok(container) => {
                let Ok(port) = container.get_host_port_ipv4(5432).await else {
                    eprintln!("skipping server tests: cannot read container port");
                    return None;
                };
                (
                    format!("postgres://postgres:postgres@127.0.0.1:{port}/postgres"),
                    Some(container),
                )
            }
            Err(error) => {
                eprintln!("skipping server tests: cannot start container: {error}");
                return None;
            }
        },
    };

    let store = match PgStore::connect(&url).await {
        Ok(store) => store,
        Err(error) => {
            eprintln!("skipping server tests: cannot connect: {error}");
            return None;
        }
    };
    let mut settings = Settings::for_tests(url.clone(), TOKEN);
    settings.web_dir = web_dir;
    configure(&mut settings);
    let state = match AppState::from_store(store.clone(), settings).await {
        Ok(state) => state,
        Err(error) => {
            eprintln!("skipping server tests: cannot initialize state: {error}");
            return None;
        }
    };
    Some(Harness {
        app: build_app(state.clone()),
        state,
        store,
        database_url: url,
        _container: container,
    })
}

async fn call(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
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

#[tokio::test]
async fn health_and_metadata_are_public() {
    let Some(harness) = harness().await else {
        return;
    };
    let (status, body) = call(&harness.app, Method::GET, "/healthz", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");

    let (status, body) = call(&harness.app, Method::GET, "/readyz", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["database"], true);

    let (status, body) = call(&harness.app, Method::GET, "/api/v1/meta", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["protocol_version"], 1);
    assert_eq!(body["min_supported_protocol_version"], 1);
}

#[tokio::test]
async fn api_requires_the_dev_token() {
    let Some(harness) = harness().await else {
        return;
    };
    let (status, body) = call(&harness.app, Method::GET, "/api/v1/projects", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], "unauthorized");

    let (status, _) = call(
        &harness.app,
        Method::GET,
        "/api/v1/projects",
        Some("wrong-token"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, body) = call(
        &harness.app,
        Method::GET,
        "/api/v1/projects",
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["items"].is_array());
}

#[tokio::test]
async fn project_session_message_flow() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;

    let (status, project) = call(
        app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "demo", "description": "integration" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{project}");
    let project_id = project["id"].as_str().unwrap().to_string();
    assert_eq!(project["name"], "demo");

    let (status, list) = call(app, Method::GET, "/api/v1/projects", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        list["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|candidate| candidate["id"] == project_id.as_str())
    );

    let (status, session) = call(
        app,
        Method::POST,
        "/api/v1/sessions",
        Some(TOKEN),
        Some(json!({ "project_id": project_id, "title": "first" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{session}");
    let session_id = session["id"].as_str().unwrap().to_string();
    assert_eq!(
        session["status"], "idle",
        "a new session has never run a turn"
    );

    let uri = format!("/api/v1/sessions/{session_id}/messages");
    let (status, posted) = call(
        app,
        Method::POST,
        &uri,
        Some(TOKEN),
        Some(json!({ "text": "hello agent" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{posted}");
    assert_eq!(posted["message"]["parts"][0]["type"], "text");
    assert_eq!(posted["message"]["parts"][0]["text"], "hello agent");
    assert_eq!(posted["event"]["payload"]["type"], "message_created");
    let event_id = posted["event"]["id"].as_i64().unwrap();

    let (status, messages) = call(app, Method::GET, &uri, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(messages["items"].as_array().unwrap().len(), 1);

    // 04-UAT.md test 13: this harness configures no model, so `maybe_start`
    // returns at `bins/server/src/turn.rs:21` and the POST starts no turn. The
    // session must still read idle, because the client queues on anything else.
    let (status, reloaded) = call(
        app,
        Method::GET,
        &format!("/api/v1/sessions/{session_id}"),
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        reloaded["status"], "idle",
        "a turnless POST must not make the session look busy"
    );

    let events_uri = format!("/api/v1/sessions/{session_id}/events");
    let (status, events) = call(app, Method::GET, &events_uri, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(events["items"].as_array().unwrap().len(), 1);
    assert_eq!(events["items"][0]["id"].as_i64().unwrap(), event_id);

    let after_uri = format!("/api/v1/sessions/{session_id}/events?after={event_id}");
    let (status, replay) = call(app, Method::GET, &after_uri, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(replay["items"].as_array().unwrap().is_empty());

    let query_token = format!("/api/v1/sessions?project_id={project_id}&token={TOKEN}");
    let (status, sessions) = call(app, Method::GET, &query_token, None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(sessions["items"].as_array().unwrap().len(), 1);
}

/// `maybe_start` marks an accepted turn `active` before it spawns.
///
/// Without this write, `run_turn`'s config, provider, tooling, sync and
/// sandbox setup runs while the session still reads `idle`, and a client that
/// sends in that window has its message refused by `active_sessions` and
/// never re-read (`bins/server/src/turn.rs:42-45`) — `04-UAT.md` test 13.
///
/// The hub is read with `try_recv` and nothing is awaited after
/// `maybe_start` returns: on the current-thread runtime the spawned turn has
/// not been polled once, so this asserts the ordering, not a timing.
#[tokio::test]
async fn an_accepted_turn_is_marked_active_before_it_runs() {
    let Some(harness) = harness_with_settings(None, |settings| {
        settings.default_model = Some("mock/mock-model".into());
    })
    .await
    else {
        return;
    };

    let (status, project) = call(
        &harness.app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "setup-window" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{project}");
    let project_id = project["id"].as_str().unwrap().to_string();

    let (status, created) = call(
        &harness.app,
        Method::POST,
        "/api/v1/sessions",
        Some(TOKEN),
        Some(json!({ "project_id": project_id, "title": "turn acceptance" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let session_id: SessionId = created["id"].as_str().unwrap().parse().unwrap();

    let session = harness
        .store
        .get_session(session_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        session.status,
        SessionStatus::Idle,
        "the test starts from a session that has never run"
    );

    let mut events = harness.state.hub.subscribe();
    turn::maybe_start(&harness.state, &session).await;

    let event = events
        .try_recv()
        .expect("an accepted turn must publish SessionUpdated before it spawns");
    match event.payload {
        EventPayload::SessionUpdated { session } => assert_eq!(
            session.status,
            SessionStatus::Active,
            "the published status must be active, not idle"
        ),
        other => panic!("expected session_updated, got {other:?}"),
    }
}

/// The loop a real client depends on: the status that makes it queue and the
/// status that releases the queue, both arriving over the wire.
///
/// The event log is durable, so the poll is race-free; the deadline is only a
/// liveness bound, not a timing assertion.
#[tokio::test]
async fn a_turn_moves_the_session_from_idle_to_active_and_back() {
    // The model id pins every call to the mock provider below, so no test path
    // can reach a real API.
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("one-turn.json");
    std::fs::write(
        &script,
        r#"{"models":[{"id":"mock-model"}],"turns":[[{"type":"text","text":"Done."}]]}"#,
    )
    .unwrap();

    let Some(harness) = harness_with_settings(None, |settings| {
        settings.mock_script = Some(script.clone());
        settings.default_model = Some("mock/mock-model".into());
    })
    .await
    else {
        return;
    };

    let (status, project) = call(
        &harness.app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "lifecycle" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{project}");
    let project_id = project["id"].as_str().unwrap().to_string();

    let (status, created) = call(
        &harness.app,
        Method::POST,
        "/api/v1/sessions",
        Some(TOKEN),
        Some(json!({ "project_id": project_id, "title": "lifecycle" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["status"], "idle", "a new session has never run");
    let session_id: SessionId = created["id"].as_str().unwrap().parse().unwrap();

    let messages_uri = format!("/api/v1/sessions/{session_id}/messages");
    let (status, posted) = call(
        &harness.app,
        Method::POST,
        &messages_uri,
        Some(TOKEN),
        Some(json!({ "text": "say done" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{posted}");

    let events_uri = format!("/api/v1/sessions/{session_id}/events");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut seen_active = false;
    let mut finished = false;
    while std::time::Instant::now() < deadline {
        let (status, events) =
            call(&harness.app, Method::GET, &events_uri, Some(TOKEN), None).await;
        assert_eq!(status, StatusCode::OK, "{events}");
        for item in events["items"].as_array().unwrap() {
            if item["payload"]["type"] != "session_updated" {
                continue;
            }
            match item["payload"]["session"]["status"].as_str() {
                Some("active") => seen_active = true,
                Some("idle") if seen_active => finished = true,
                _ => {}
            }
        }
        if finished {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }

    assert!(seen_active, "the turn never published an active status");
    assert!(
        finished,
        "the turn never returned the session to idle, so a queued message could never flush"
    );

    // A turn that errored before producing output must not satisfy the status
    // half of this test.
    let (status, messages) =
        call(&harness.app, Method::GET, &messages_uri, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK, "{messages}");
    let answered = messages["items"].as_array().unwrap().iter().any(|message| {
        message["role"] == "assistant"
            && message["parts"].as_array().is_some_and(|parts| {
                parts.iter().any(|part| {
                    part["type"] == "text"
                        && part["text"]
                            .as_str()
                            .is_some_and(|text| text.contains("Done."))
                })
            })
    });
    assert!(
        answered,
        "the turn must answer, not merely return to idle: {messages}"
    );
}

/// A turn cannot survive a restart, so a session the previous process left
/// mid-turn is unreachable — and the client queues on those statuses, which
/// makes its composer silently stop sending (`04-UAT.md` test 13).
///
/// Building a second `AppState` over the same database **is** the restart:
/// `active_sessions` and the broker's pending map start empty, and
/// `AppState::assemble` is where the repair belongs.
#[tokio::test]
async fn a_restart_does_not_leave_a_server_session_busy() {
    let Some(harness) = harness().await else {
        return;
    };

    let (status, project) = call(
        &harness.app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "restart" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{project}");
    let project_id = project["id"].as_str().unwrap().to_string();

    let mut ids = Vec::new();
    for title in ["active", "waiting", "migrating", "on-a-device"] {
        let (status, created) = call(
            &harness.app,
            Method::POST,
            "/api/v1/sessions",
            Some(TOKEN),
            Some(json!({ "project_id": project_id, "title": title })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{created}");
        ids.push(
            created["id"]
                .as_str()
                .unwrap()
                .parse::<SessionId>()
                .unwrap(),
        );
    }
    let (active, waiting, migrating, on_device) = (ids[0], ids[1], ids[2], ids[3]);

    harness
        .store
        .set_session_status(active, SessionStatus::Active)
        .await
        .unwrap();
    harness
        .store
        .set_session_status(waiting, SessionStatus::WaitingForPermission)
        .await
        .unwrap();
    harness
        .store
        .set_session_status(migrating, SessionStatus::Migrating)
        .await
        .unwrap();

    let device = harness
        .store
        .create_device(
            harness.state.dev_user.id,
            NewDevice {
                name: "executor".into(),
                platform: Platform::Macos,
                capabilities: DeviceCapabilities::desktop_executor(),
            },
        )
        .await
        .unwrap();
    harness
        .store
        .set_session_executor(on_device, Some(device.id))
        .await
        .unwrap();
    harness
        .store
        .set_session_status(on_device, SessionStatus::Active)
        .await
        .unwrap();

    // The restart.
    let settings = Settings::for_tests(harness.database_url.clone(), TOKEN);
    let _restarted = AppState::from_store(harness.store.clone(), settings)
        .await
        .expect("the second boot must build state");

    for (id, label) in [
        (active, "active"),
        (waiting, "waiting for permission"),
        (migrating, "migrating"),
    ] {
        let session = harness.store.get_session(id).await.unwrap().unwrap();
        assert_eq!(
            session.status,
            SessionStatus::Idle,
            "a server-executed session left {label} by a restart must be idle"
        );
    }

    let device_session = harness.store.get_session(on_device).await.unwrap().unwrap();
    assert_eq!(
        device_session.status,
        SessionStatus::Active,
        "a device owns its session's status; the server must not rewrite it"
    );

    // The client replays events, not the row: the heal must be in the log, or a
    // controller stays on the dead turn's status and queues every message.
    let events = harness
        .store
        .list_events(active, None, Some(500))
        .await
        .unwrap();
    let last = events
        .last()
        .expect("the boot must record the healed status");
    match &last.payload {
        EventPayload::SessionUpdated { session } => assert_eq!(
            session.status,
            SessionStatus::Idle,
            "the boot's last word on a healed session must be idle"
        ),
        other => panic!("expected the healed session_updated, got {other:?}"),
    }
}

/// A boot that heals a session must also close the permission prompts the dead
/// process left open. The broker's pending map is memory-only, so a client that
/// replays the `PermissionAsked` paints a card that can never be answered — the
/// new process 404s it. The `DenyOnce` resolution is the only event that can
/// settle that card.
#[tokio::test]
async fn a_restart_resolves_permission_prompts_left_open() {
    let Some(harness) = harness().await else {
        return;
    };

    let (status, project) = call(
        &harness.app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "restart-permissions" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{project}");
    let project_id = project["id"].as_str().unwrap().to_string();

    let (status, created) = call(
        &harness.app,
        Method::POST,
        "/api/v1/sessions",
        Some(TOKEN),
        Some(json!({ "project_id": project_id, "title": "waiting" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let session_id = created["id"]
        .as_str()
        .unwrap()
        .parse::<SessionId>()
        .unwrap();

    // Seed what the real ask path leaves behind: the status row, its
    // `SessionUpdated`, then the prompt. No resolution is appended.
    harness
        .store
        .set_session_status(session_id, SessionStatus::WaitingForPermission)
        .await
        .unwrap();
    let session = harness
        .store
        .get_session(session_id)
        .await
        .unwrap()
        .unwrap();
    harness
        .store
        .append_event(
            session_id,
            EventPayload::SessionUpdated {
                session: session.clone(),
            },
        )
        .await
        .unwrap();
    harness
        .store
        .append_event(
            session_id,
            EventPayload::PermissionAsked {
                prompt: PermissionPrompt {
                    request_id: "perm-open".to_owned(),
                    tool: "bash".to_owned(),
                    description: "Run the test suite?".to_owned(),
                    choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
                    any_editor: true,
                },
            },
        )
        .await
        .unwrap();

    let settings = Settings::for_tests(harness.database_url.clone(), TOKEN);
    let _restarted = AppState::from_store(harness.store.clone(), settings)
        .await
        .expect("the second boot must build state");

    let session = harness
        .store
        .get_session(session_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        session.status,
        SessionStatus::Idle,
        "the status reset stays exactly as it was"
    );

    let events = harness
        .store
        .list_events(session_id, None, Some(500))
        .await
        .unwrap();
    assert!(
        events.iter().any(|event| event.payload
            == EventPayload::PermissionResolved {
                request_id: "perm-open".to_owned(),
                decision: PermissionDecision::DenyOnce,
                decided_by: None,
            }),
        "the boot must append a DenyOnce resolution for the open prompt: {events:?}"
    );
    let last = events.last().expect("the log keeps the boot status");
    let EventPayload::SessionUpdated { session: updated } = &last.payload else {
        panic!(
            "the healed log must end with a SessionUpdated: {:?}",
            last.payload
        );
    };
    assert_eq!(
        updated.status,
        SessionStatus::Idle,
        "the replayed status must be the post-reset one, not the stale waiting status"
    );

    // A second boot must not append a second resolution.
    let settings = Settings::for_tests(harness.database_url.clone(), TOKEN);
    let _again = AppState::from_store(harness.store.clone(), settings)
        .await
        .expect("the third boot must build state");
    let after_second_boot = harness
        .store
        .list_events(session_id, None, Some(500))
        .await
        .unwrap();
    assert_eq!(
        after_second_boot.len(),
        events.len(),
        "a second boot must append nothing: {:?}",
        after_second_boot
    );
}

/// An `idle` row can still carry an unresolved ask: legacy state from before
/// the boot repair existed, or any path that idles a session without settling
/// its prompt. `orphaned_session_ids` only sees active/waiting/migrating rows,
/// so these sessions were never healed and a replay kept the card and the stale
/// `waiting_for_permission` status.
///
/// The repair must reach them too, and must end the logged status at the row's
/// true `idle` so the client's `flush_ready` can run instead of queueing every
/// new message forever.
#[tokio::test]
async fn a_restart_heals_an_idle_session_with_a_dangling_permission_ask() {
    let Some(harness) = harness().await else {
        return;
    };

    let (status, project) = call(
        &harness.app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "restart-idle-permission" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{project}");
    let project_id = project["id"].as_str().unwrap().to_string();

    let (status, created) = call(
        &harness.app,
        Method::POST,
        "/api/v1/sessions",
        Some(TOKEN),
        Some(json!({ "project_id": project_id, "title": "legacy-idle" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let session_id = created["id"]
        .as_str()
        .unwrap()
        .parse::<SessionId>()
        .unwrap();

    // Seed the legacy shape: the row ends `idle`, the log ends with an ask, and
    // an older `SessionUpdated(waiting)` is still what a replay would stop at.
    harness
        .store
        .set_session_status(session_id, SessionStatus::WaitingForPermission)
        .await
        .unwrap();
    let waiting = harness
        .store
        .get_session(session_id)
        .await
        .unwrap()
        .unwrap();
    harness
        .store
        .append_event(
            session_id,
            EventPayload::SessionUpdated {
                session: waiting.clone(),
            },
        )
        .await
        .unwrap();
    harness
        .store
        .set_session_status(session_id, SessionStatus::Idle)
        .await
        .unwrap();
    harness
        .store
        .append_event(
            session_id,
            EventPayload::PermissionAsked {
                prompt: PermissionPrompt {
                    request_id: "perm-legacy".to_owned(),
                    tool: "bash".to_owned(),
                    description: "Run the test suite?".to_owned(),
                    choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
                    any_editor: true,
                },
            },
        )
        .await
        .unwrap();

    let idle = harness
        .store
        .get_session(session_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        idle.status,
        SessionStatus::Idle,
        "the legacy session must start idle, or the orphaned-reset path would hide the bug"
    );

    let settings = Settings::for_tests(harness.database_url.clone(), TOKEN);
    let _restarted = AppState::from_store(harness.store.clone(), settings)
        .await
        .expect("the second boot must build state");

    let after = harness
        .store
        .get_session(session_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        after.status,
        SessionStatus::Idle,
        "healing a dangling ask must not move an idle row"
    );

    let events = harness
        .store
        .list_events(session_id, None, Some(500))
        .await
        .unwrap();
    let resolution = events
        .iter()
        .position(|event| {
            event.payload
                == EventPayload::PermissionResolved {
                    request_id: "perm-legacy".to_owned(),
                    decision: PermissionDecision::DenyOnce,
                    decided_by: None,
                }
        })
        .expect("the boot must append a DenyOnce resolution for the dangling ask");
    let last = events.last().expect("the log keeps the boot status");
    assert!(
        events.len() - 1 > resolution,
        "the status event must come after the resolution: {events:?}"
    );
    let EventPayload::SessionUpdated { session: updated } = &last.payload else {
        panic!(
            "the healed log must end with a SessionUpdated, not {:?}",
            last.payload
        );
    };
    assert_eq!(
        updated.status,
        SessionStatus::Idle,
        "the replayed status must be idle so the client stops queueing"
    );

    // A second boot has no dangling ask left, so it appends nothing at all.
    let settings = Settings::for_tests(harness.database_url.clone(), TOKEN);
    let _again = AppState::from_store(harness.store.clone(), settings)
        .await
        .expect("the third boot must build state");
    let after_second_boot = harness
        .store
        .list_events(session_id, None, Some(500))
        .await
        .unwrap();
    assert_eq!(
        after_second_boot.len(),
        events.len(),
        "a second boot must append nothing: {:?}",
        after_second_boot
    );
}

#[tokio::test]
async fn invalid_input_is_rejected() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;

    let (status, body) = call(
        app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "   " })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "bad_request");

    let (status, _) = call(app, Method::GET, "/api/v1/sessions", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let missing = uuid::Uuid::new_v4();
    let (status, body) = call(
        app,
        Method::GET,
        &format!("/api/v1/projects/{missing}"),
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "not_found");
}

/// A model chosen on an existing session is persisted on the row, returned to
/// the caller, announced as `SessionUpdated` on the hub, and kept in the
/// event log so a controller that reconnects sees the same choice.
#[tokio::test]
async fn updating_a_session_model_sets_clears_and_announces_it() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;

    let (status, project) = call(
        app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "model-picker" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{project}");
    let project_id = project["id"].as_str().unwrap().to_string();

    let (status, session) = call(
        app,
        Method::POST,
        "/api/v1/sessions",
        Some(TOKEN),
        Some(json!({ "project_id": project_id, "title": "choose" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{session}");
    let session_id = session["id"].as_str().unwrap().to_string();
    assert_eq!(
        session["model"],
        Value::Null,
        "a new session uses the default until one is chosen"
    );

    let uri = format!("/api/v1/sessions/{session_id}");
    let mut events = harness.state.hub.subscribe();
    let (status, updated) = call(
        app,
        Method::PATCH,
        &uri,
        Some(TOKEN),
        Some(json!({ "model": "  provider/model  " })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["model"], "provider/model", "the handler trims");
    assert_eq!(updated["id"], session_id);

    let event = events
        .try_recv()
        .expect("a model change must publish SessionUpdated");
    match event.payload {
        EventPayload::SessionUpdated { session } => {
            assert_eq!(session.id, session_id.parse::<SessionId>().unwrap());
            assert_eq!(
                session.model.as_deref(),
                Some("provider/model"),
                "the published row must carry the new model, not the old one"
            );
        }
        other => panic!("expected session_updated, got {other:?}"),
    }

    let events_uri = format!("/api/v1/sessions/{session_id}/events");
    let (status, log) = call(app, Method::GET, &events_uri, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK, "{log}");
    assert!(
        log["items"].as_array().unwrap().iter().any(|item| {
            item["payload"]["type"] == "session_updated"
                && item["payload"]["session"]["model"] == "provider/model"
        }),
        "the event log must record the new model for reconnecting controllers: {log}"
    );

    let (status, reloaded) = call(app, Method::GET, &uri, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK, "{reloaded}");
    assert_eq!(reloaded["model"], "provider/model");

    let (status, cleared) = call(
        app,
        Method::PATCH,
        &uri,
        Some(TOKEN),
        Some(json!({ "model": null })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{cleared}");
    assert_eq!(
        cleared["model"],
        Value::Null,
        "an explicit null clears the session choice back to the server default"
    );

    let (status, reloaded) = call(app, Method::GET, &uri, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK, "{reloaded}");
    assert_eq!(reloaded["model"], Value::Null);
}

/// Waits for the next hub event that satisfies `matches`, ignoring the rest.
///
/// This blocks on the broadcast stream rather than polling the database; the
/// timeout is only a liveness bound for a test that would otherwise hang.
async fn next_event(
    events: &mut tokio::sync::broadcast::Receiver<Event>,
    waiting_for: &str,
    mut matches: impl FnMut(&Event) -> bool,
) -> Event {
    loop {
        let event = tokio::time::timeout(Duration::from_secs(60), events.recv())
            .await
            .unwrap_or_else(|_| panic!("timed out waiting for {waiting_for}"))
            .unwrap_or_else(|error| {
                panic!("event stream closed while waiting for {waiting_for}: {error}")
            });
        if matches(&event) {
            return event;
        }
    }
}

/// ROADMAP phase 04 success criterion 6 (plan 04-15): a model chosen for an
/// existing session applies to the next turn, never to a turn already running.
///
/// The first turn is suspended at a permission prompt *between* its two model
/// calls — the prompt is the deterministic rendezvous, not a sleep. While it
/// waits, the session's model is changed from `mock/alpha` to `mock/beta` and
/// the change is persisted and announced. The running turn must finish both
/// calls on `alpha`; a second turn must resolve `beta`.
#[tokio::test]
async fn a_model_changed_mid_turn_applies_to_the_next_turn_not_the_running_one() {
    // Call 1 asks for a tool; the permission prompt before the tool suspends
    // the turn after one model call. Call 2 answers with text.
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("mid-turn-model.json");
    std::fs::write(
        &script,
        r#"{
            "models": [{"id": "alpha"}, {"id": "beta"}],
            "turns": [
                [{"type": "tool_call", "id": "call-1", "name": "read", "input": {"path": "notes.txt"}}],
                [{"type": "text", "text": "first turn done"}],
                [{"type": "text", "text": "second turn done"}]
            ]
        }"#,
    )
    .unwrap();

    let Some(harness) = harness_with_settings(None, |settings| {
        settings.mock_script = Some(script.clone());
        // The prompt must wait for this test to answer it; nobody auto-approves.
        settings.auto_approve = false;
        settings.permission_timeout = Duration::ZERO;
    })
    .await
    else {
        return;
    };
    let app = &harness.app;

    let (status, project) = call(
        app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "mid-turn-model" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{project}");
    let project_id = project["id"].as_str().unwrap().to_string();

    let (status, created) = call(
        app,
        Method::POST,
        "/api/v1/sessions",
        Some(TOKEN),
        Some(json!({ "project_id": project_id, "title": "mid-turn model" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let session_id: SessionId = created["id"].as_str().unwrap().parse().unwrap();
    let uri = format!("/api/v1/sessions/{session_id}");

    let (status, chosen) = call(
        app,
        Method::PATCH,
        &uri,
        Some(TOKEN),
        Some(json!({ "model": "mock/alpha" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{chosen}");
    assert_eq!(chosen["model"], "mock/alpha");

    let mock = harness
        .state
        .mock
        .clone()
        .expect("the scripted mock provider is configured");
    let mut events = harness.state.hub.subscribe();

    let messages_uri = format!("/api/v1/sessions/{session_id}/messages");
    let (status, posted) = call(
        app,
        Method::POST,
        &messages_uri,
        Some(TOKEN),
        Some(json!({ "text": "start the first turn" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{posted}");

    // The turn is now parked after its first model call, waiting for a human.
    let prompted = next_event(&mut events, "the first turn's permission prompt", |event| {
        matches!(&event.payload, EventPayload::PermissionAsked { .. })
    })
    .await;
    let EventPayload::PermissionAsked { prompt } = prompted.payload else {
        unreachable!("the predicate only accepts permission prompts")
    };

    let in_flight = mock.requests();
    assert_eq!(
        in_flight.len(),
        1,
        "the turn must be suspended between its two model calls"
    );
    assert_eq!(
        in_flight[0].model, "alpha",
        "a turn that started on the session's model must use it from the first call"
    );

    // Change the session's model while the turn is in flight.
    let (status, changed) = call(
        app,
        Method::PATCH,
        &uri,
        Some(TOKEN),
        Some(json!({ "model": "mock/beta" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    assert_eq!(changed["model"], "mock/beta", "the choice must persist");

    let announced = next_event(&mut events, "the mid-turn model announcement", |event| {
        matches!(
            &event.payload,
            EventPayload::SessionUpdated { session }
                if session.id == session_id && session.model.as_deref() == Some("mock/beta")
        )
    })
    .await;
    match announced.payload {
        EventPayload::SessionUpdated { session } => {
            assert_eq!(session.model.as_deref(), Some("mock/beta"));
        }
        other => panic!("expected session_updated, got {other:?}"),
    }

    // Let the parked turn continue; it must finish its second call on alpha.
    let permission_uri = format!(
        "/api/v1/sessions/{session_id}/permissions/{}",
        prompt.request_id
    );
    let (status, _) = call(
        app,
        Method::POST,
        &permission_uri,
        Some(TOKEN),
        Some(json!({ "decision": "allow_once" })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    next_event(&mut events, "the first turn to return to idle", |event| {
        matches!(
            &event.payload,
            EventPayload::SessionUpdated { session }
                if session.id == session_id && session.status == SessionStatus::Idle
        )
    })
    .await;

    // The idle event is published from the spawned turn; on the current-thread
    // runtime its cleanup (removing the session from `active_sessions`) runs
    // synchronously right after. A single yield hands the scheduler back so the
    // second turn's acceptance check cannot see a stale marker.
    tokio::task::yield_now().await;
    assert!(
        !harness
            .state
            .active_sessions
            .lock()
            .unwrap()
            .contains(&session_id),
        "the first turn must have released the session before the next one starts"
    );

    let first_turn_calls = mock.requests();
    assert_eq!(
        first_turn_calls.len(),
        2,
        "the first turn makes exactly two model calls"
    );
    assert_eq!(
        first_turn_calls[0].model, "alpha",
        "the first call of the running turn used the model it started with"
    );
    assert_eq!(
        first_turn_calls[1].model, "alpha",
        "changing the session mid-turn must never reach the running turn's later calls"
    );

    // The next turn resolves the model that was chosen mid-flight.
    let (status, posted) = call(
        app,
        Method::POST,
        &messages_uri,
        Some(TOKEN),
        Some(json!({ "text": "start the second turn" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{posted}");

    next_event(&mut events, "the second turn to return to idle", |event| {
        matches!(
            &event.payload,
            EventPayload::SessionUpdated { session }
                if session.id == session_id && session.status == SessionStatus::Idle
        )
    })
    .await;

    let all_calls = mock.requests();
    assert_eq!(
        all_calls.len(),
        3,
        "the second turn must make one model call"
    );
    assert_eq!(
        all_calls[2].model, "beta",
        "the next turn must resolve the model chosen while the previous turn ran"
    );

    let (status, messages) = call(app, Method::GET, &messages_uri, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK, "{messages}");
    assert!(
        messages["items"].as_array().unwrap().iter().any(|message| {
            message["parts"].as_array().is_some_and(|parts| {
                parts.iter().any(|part| {
                    part["text"]
                        .as_str()
                        .is_some_and(|text| text.contains("second turn done"))
                })
            })
        }),
        "the second turn must actually answer: {messages}"
    );

    let (status, reloaded) = call(app, Method::GET, &uri, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK, "{reloaded}");
    assert_eq!(
        reloaded["model"], "mock/beta",
        "the mid-turn choice stays persisted after the turn ends"
    );
}

#[tokio::test]
async fn updating_a_session_rejects_empty_bodies_and_unknown_sessions() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;

    let (status, project) = call(
        app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "model-validation" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{project}");
    let project_id = project["id"].as_str().unwrap().to_string();

    let (status, session) = call(
        app,
        Method::POST,
        "/api/v1/sessions",
        Some(TOKEN),
        Some(json!({ "project_id": project_id })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{session}");
    let uri = format!("/api/v1/sessions/{}", session["id"].as_str().unwrap());

    let (status, body) = call(app, Method::PATCH, &uri, Some(TOKEN), Some(json!({}))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "bad_request");
    assert_eq!(body["message"], "no updatable fields");

    let (status, body) = call(
        app,
        Method::PATCH,
        &uri,
        Some(TOKEN),
        Some(json!({ "model": "   " })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "bad_request");
    assert_eq!(body["message"], "model must not be empty");

    let missing = format!("/api/v1/sessions/{}", uuid::Uuid::new_v4());
    let (status, body) = call(
        app,
        Method::PATCH,
        &missing,
        Some(TOKEN),
        Some(json!({ "model": "provider/model" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "not_found");
}

/// Another user's project must read as absent, never as forbidden, matching
/// `load_owned_session` on the GET route.
#[tokio::test]
async fn updating_a_session_in_another_users_project_is_not_found() {
    let Some(harness) = harness().await else {
        return;
    };

    let other_user = harness
        .store
        .upsert_user(UserId::from_uuid(uuid::Uuid::new_v4()), "other-user")
        .await
        .unwrap();
    let project = harness
        .store
        .create_project(
            other_user.id,
            NewProject {
                name: "theirs".into(),
                description: None,
                sandbox_image: None,
            },
        )
        .await
        .unwrap();
    let session = harness
        .store
        .create_session(NewSession {
            project_id: project.id,
            title: Some("theirs".into()),
            agent: None,
            model: None,
        })
        .await
        .unwrap();

    let (status, body) = call(
        &harness.app,
        Method::PATCH,
        &format!("/api/v1/sessions/{}", session.id),
        Some(TOKEN),
        Some(json!({ "model": "provider/model" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["code"], "not_found");

    let untouched = harness
        .store
        .get_session(session.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        untouched.model, None,
        "a rejected request must not have written the row"
    );
}

#[tokio::test]
async fn file_seed_endpoint_round_trips_and_blocks_escapes() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;
    let (status, project) = call(
        app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "files" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let project_id = project["id"].as_str().unwrap();

    let uri = format!("/api/v1/projects/{project_id}/files?path=src/hello.txt");
    let (status, body) = call(
        app,
        Method::PUT,
        &uri,
        Some(TOKEN),
        Some(json!({ "content": "hello from the test" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["bytes"], 19);

    let (status, body) = call(app, Method::GET, &uri, Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["content"], "hello from the test");

    let escape = format!("/api/v1/projects/{project_id}/files?path=../escape.txt");
    let (status, _) = call(
        app,
        Method::PUT,
        &escape,
        Some(TOKEN),
        Some(json!({ "content": "nope" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn provider_credentials_lifecycle() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;

    let (status, body) = call(
        app,
        Method::PUT,
        "/api/v1/providers/openai/credentials",
        Some(TOKEN),
        Some(json!({ "api_key": "sk-test-credential" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["has_api_key"], true);

    let (status, providers) = call(app, Method::GET, "/api/v1/providers", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        providers["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|provider| provider["id"] == "openai")
    );

    let (status, body) = call(
        app,
        Method::PUT,
        "/api/v1/providers/openai/credentials",
        Some(TOKEN),
        Some(json!({ "base_url": "https://example.invalid/v1" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["has_api_key"], true);
    assert_eq!(body["base_url"], "https://example.invalid/v1");

    let (status, _) = call(
        app,
        Method::DELETE,
        "/api/v1/providers/openai/credentials",
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = call(
        app,
        Method::DELETE,
        "/api/v1/providers/openai/credentials",
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// `POST /api/v1/sessions/{id}/cancel` signals the token `maybe_start` stored
/// for a running turn and answers 204.
#[tokio::test]
async fn cancelling_a_running_turn_signals_its_token() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;

    let (status, project) = call(
        app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "cancel" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{project}");
    let project_id = project["id"].as_str().unwrap().to_string();

    let (status, created) = call(
        app,
        Method::POST,
        "/api/v1/sessions",
        Some(TOKEN),
        Some(json!({ "project_id": project_id, "title": "cancel" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let session_id: SessionId = created["id"].as_str().unwrap().parse().unwrap();

    // The real turn task is not running in this harness; the route only reads
    // the map, so one token inserted directly is the exact input it sees.
    let token = Arc::new(Cancellation::new());
    harness
        .state
        .active_turns
        .lock()
        .unwrap()
        .insert(session_id, token.clone());

    let (status, body) = call(
        app,
        Method::POST,
        &format!("/api/v1/sessions/{session_id}/cancel"),
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert!(
        token.is_cancelled(),
        "the route must signal the token stored for the running turn"
    );
}

/// No running turn is a conflict with a stable machine-readable code, not a
/// silent 204 that would claim a stop happened.
#[tokio::test]
async fn cancelling_without_a_running_turn_is_conflict_with_no_turn_code() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;

    let (status, project) = call(
        app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "cancel-missing" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{project}");
    let project_id = project["id"].as_str().unwrap().to_string();

    let (status, created) = call(
        app,
        Method::POST,
        "/api/v1/sessions",
        Some(TOKEN),
        Some(json!({ "project_id": project_id, "title": "idle" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let session_id = created["id"].as_str().unwrap();

    let (status, body) = call(
        app,
        Method::POST,
        &format!("/api/v1/sessions/{session_id}/cancel"),
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "no_turn");
}

/// A turn parked in the broker only sees its token after the prompt answers,
/// so cancel must also resolve the session's pending prompts. The resolution
/// is logged exactly once (the broker marks it as already logged for `ask`).
#[tokio::test]
async fn deny_pending_unblocks_a_parked_permission_prompt() {
    let Some(harness) = harness_with_settings(None, |settings| {
        settings.auto_approve = false;
        settings.permission_timeout = Duration::ZERO;
    })
    .await
    else {
        return;
    };
    let app = &harness.app;

    let (status, project) = call(
        app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "cancel-prompt" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{project}");
    let project_id = project["id"].as_str().unwrap().to_string();

    let (status, created) = call(
        app,
        Method::POST,
        "/api/v1/sessions",
        Some(TOKEN),
        Some(json!({ "project_id": project_id, "title": "parked" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let session_id: SessionId = created["id"].as_str().unwrap().parse().unwrap();

    let broker = harness.state.broker.clone();
    let ask = tokio::spawn(async move {
        broker
            .ask(PermissionRequest::new(
                session_id,
                "bash",
                vec!["ls".into()],
                "run ls",
            ))
            .await
    });

    let mut registered = false;
    for _ in 0..500 {
        if harness.state.broker.pending_count().await == 1 {
            registered = true;
            break;
        }
        tokio::task::yield_now().await;
    }
    assert!(registered, "the permission prompt was never registered");

    let resolved = harness
        .state
        .broker
        .deny_pending(session_id, PermissionDecision::DenyOnce)
        .await;
    assert_eq!(resolved, 1, "the one pending prompt must be closed");

    let decision = tokio::time::timeout(Duration::from_secs(5), ask)
        .await
        .expect("deny_pending must unblock the parked ask")
        .expect("the ask task panicked");
    assert_eq!(decision, PermissionDecision::DenyOnce);

    assert_eq!(
        harness.state.broker.pending_count().await,
        0,
        "the prompt must leave the pending map"
    );
    let events = harness
        .store
        .list_events(session_id, None, Some(500))
        .await
        .unwrap();
    let resolutions = events
        .iter()
        .filter(|event| {
            matches!(
                &event.payload,
                EventPayload::PermissionResolved {
                    decision: PermissionDecision::DenyOnce,
                    ..
                }
            )
        })
        .count();
    assert_eq!(
        resolutions, 1,
        "the cancel path must append the resolution exactly once: {events:?}"
    );
}

#[tokio::test]
async fn unknown_permission_requests_are_not_found() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;
    let (status, project) = call(
        app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "permissions" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, session) = call(
        app,
        Method::POST,
        "/api/v1/sessions",
        Some(TOKEN),
        Some(json!({ "project_id": project["id"] })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let session_id = session["id"].as_str().unwrap();

    let (status, body) = call(
        app,
        Method::POST,
        &format!("/api/v1/sessions/{session_id}/permissions/missing"),
        Some(TOKEN),
        Some(json!({ "decision": "allow_once" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["code"], "not_found");
}

#[tokio::test]
async fn sync_endpoints_are_unavailable_when_disabled() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;
    let (status, project) = call(
        app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "no-sync" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let project_id = project["id"].as_str().unwrap();

    let (status, body) = call(
        app,
        Method::GET,
        &format!("/api/v1/projects/{project_id}/sync"),
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "unavailable");

    let (status, _) = call(
        app,
        Method::POST,
        &format!("/api/v1/projects/{project_id}/sync/checkpoint"),
        Some(TOKEN),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn file_tree_lists_entries_and_hides_vcs_directories() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;
    let (status, project) = call(
        app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": "tree" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let project_id = project["id"].as_str().unwrap();

    for (path, content) in [("src/lib.rs", "fn main() {}"), ("README.md", "hi")] {
        let uri = format!("/api/v1/projects/{project_id}/files?path={path}");
        let (status, _) = call(
            app,
            Method::PUT,
            &uri,
            Some(TOKEN),
            Some(json!({ "content": content })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    let (status, tree) = call(
        app,
        Method::GET,
        &format!("/api/v1/projects/{project_id}/tree"),
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{tree}");
    let entries = tree["entries"].as_array().unwrap();
    assert!(
        entries
            .iter()
            .any(|entry| entry["name"] == "src" && entry["is_dir"] == true)
    );
    assert!(entries.iter().any(|entry| entry["name"] == "README.md"));
    assert!(!entries.iter().any(|entry| entry["name"] == ".jj"));

    let (status, sub) = call(
        app,
        Method::GET,
        &format!("/api/v1/projects/{project_id}/tree?path=src"),
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        sub["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["name"] == "lib.rs")
    );
}

#[tokio::test]
async fn invalid_login_codes_are_rejected() {
    let Some(harness) = harness().await else {
        return;
    };
    let (status, body) = call(
        &harness.app,
        Method::POST,
        "/api/v1/auth/exchange",
        None,
        Some(json!({ "code": "not-a-code" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "bad_request");
}

#[tokio::test]
async fn static_web_assets_are_served_with_spa_fallback() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("index.html"), "<html>smutje web</html>").unwrap();
    let Some(harness) = harness_with_web(Some(temp.path().to_path_buf())).await else {
        return;
    };
    let (status, body) = call(&harness.app, Method::GET, "/", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, serde_json::Value::Null); // HTML is not JSON; body collector returns Null.
    let response = harness
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    assert!(String::from_utf8_lossy(&bytes).contains("smutje web"));
}

/// Fetches a response without trying to parse its body as JSON.
async fn raw(app: &Router, uri: &str) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(uri)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, headers, bytes.to_vec())
}

/// The embedded bundle always has an index; `GET /` must render it as HTML, not
/// fall through to a 404 or an API error.
#[tokio::test]
async fn embedded_web_serves_the_client_shell_at_root() {
    let Some(harness) = harness().await else {
        return;
    };
    let (status, headers, body) = raw(&harness.app, "/").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers[header::CONTENT_TYPE].to_str().unwrap(),
        "text/html; charset=utf-8",
        "the shell must be served as HTML"
    );
    let html = String::from_utf8_lossy(&body);
    assert!(
        html.contains("<canvas") || html.contains("<title>Smutje</title>"),
        "the embedded index must be the client shell: {html}"
    );
    assert_eq!(
        headers[header::CACHE_CONTROL].to_str().unwrap(),
        "no-cache",
        "the shell names the unhashed bundle and must be revalidated"
    );
}

/// An extension-less route belongs to the client router, so the server answers
/// with the shell and lets the client resolve it.
#[tokio::test]
async fn embedded_web_falls_back_to_the_shell_for_spa_routes() {
    let Some(harness) = harness().await else {
        return;
    };
    let (_, root_headers, root) = raw(&harness.app, "/").await;
    let (status, headers, body) = raw(&harness.app, "/some/spa/path").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers[header::CONTENT_TYPE],
        root_headers[header::CONTENT_TYPE],
        "an SPA route must be served as HTML"
    );
    assert_eq!(
        body, root,
        "an SPA route must return the exact index document"
    );
}

/// The wasm is the largest and most fragile asset: it must be served with the
/// type the browser needs for `WebAssembly.instantiateStreaming` and its
/// leading magic bytes intact, not as opaque bytes.
#[tokio::test]
async fn embedded_web_serves_the_wasm_bundle() {
    let Some(harness) = harness().await else {
        return;
    };
    let (status, headers, body) = raw(&harness.app, "/smutje-client_bg.wasm").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers[header::CONTENT_TYPE].to_str().unwrap(),
        "application/wasm"
    );
    assert_eq!(
        &body[..4],
        b"\0asm",
        "the served wasm must start with the wasm magic bytes"
    );
    assert_eq!(
        headers[header::CACHE_CONTROL].to_str().unwrap(),
        "public, max-age=300"
    );
}

/// A missing path *with* an extension is a missing asset, never the shell: a
/// JS response that is really HTML fails as a syntax error instead of a clean
/// 404.
#[tokio::test]
async fn embedded_web_does_not_turn_a_missing_asset_into_html() {
    let Some(harness) = harness().await else {
        return;
    };
    let (status, headers, body) = raw(&harness.app, "/missing-asset.js").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(
        headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_none_or(|content_type| !content_type.starts_with("text/html")),
        "a missing asset must not be served as HTML"
    );
    assert!(
        !String::from_utf8_lossy(&body).contains("<canvas"),
        "a missing asset must not contain the shell"
    );
}

/// The fallback only runs when no route matched; an API route must still reach
/// its handler instead of being answered with the shell.
#[tokio::test]
async fn embedded_web_fallback_does_not_shadow_api_routes() {
    let Some(harness) = harness().await else {
        return;
    };
    let (status, body) = call(&harness.app, Method::GET, "/api/v1/meta", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["protocol_version"], 1,
        "the API route must still answer JSON, not the web shell: {body}"
    );
}

#[tokio::test]
async fn provider_credentials_accept_an_empty_api_key() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;

    let (status, body) = call(
        app,
        Method::PUT,
        "/api/v1/providers/local/credentials",
        Some(TOKEN),
        Some(json!({ "api_key": "", "base_url": "http://127.0.0.1:11434/v1" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["has_api_key"], false);
    assert_eq!(body["base_url"], "http://127.0.0.1:11434/v1");

    let (status, _) = call(
        app,
        Method::PUT,
        "/api/v1/providers/local2/credentials",
        Some(TOKEN),
        Some(json!({ "api_key": "" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = call(
        app,
        Method::DELETE,
        "/api/v1/providers/local/credentials",
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let _ = call(
        app,
        Method::DELETE,
        "/api/v1/providers/local2/credentials",
        Some(TOKEN),
        None,
    )
    .await;
}

#[tokio::test]
async fn user_provider_lifecycle() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;

    let (status, created) = call(
        app,
        Method::POST,
        "/api/v1/providers",
        Some(TOKEN),
        Some(json!({
            "id": "test-acme",
            "name": "Acme",
            "api": "openai",
            "base_url": "http://127.0.0.1:1/v1",
            "api_key": "sk-acme"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["id"], "test-acme");
    assert_eq!(created["name"], "Acme");
    assert_eq!(created["source"], "user");
    assert_eq!(created["configured"], true);
    assert_eq!(created["api"], "openai");
    assert_eq!(created["base_url"], "http://127.0.0.1:1/v1");
    assert_eq!(created["models"], json!([]));

    let (status, providers) = call(app, Method::GET, "/api/v1/providers", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    let listed = providers["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|provider| provider["id"] == "test-acme")
        .expect("the created provider must be listed");
    assert_eq!(listed["source"], "user");
    assert_eq!(listed["configured"], true);
    assert_eq!(listed["api"], "openai");
    assert_eq!(listed["base_url"], "http://127.0.0.1:1/v1");

    // A second definition of the same id is a conflict.
    let (status, body) = call(
        app,
        Method::POST,
        "/api/v1/providers",
        Some(TOKEN),
        Some(json!({
            "id": "test-acme",
            "name": "Acme again",
            "api": "openai",
            "base_url": "http://127.0.0.1:1/v1"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");

    // Renaming and clearing the key.
    let (status, updated) = call(
        app,
        Method::PATCH,
        "/api/v1/providers/test-acme",
        Some(TOKEN),
        Some(json!({ "name": "Acme Renamed", "api_key": "" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["has_api_key"], false);

    let (status, providers) = call(app, Method::GET, "/api/v1/providers", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    let renamed = providers["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|provider| provider["id"] == "test-acme")
        .expect("the renamed provider must still be listed");
    assert_eq!(renamed["name"], "Acme Renamed");

    // A server-managed preset cannot be edited here.
    let (status, body) = call(
        app,
        Method::PATCH,
        "/api/v1/providers/openai",
        Some(TOKEN),
        Some(json!({ "name": "Hijacked" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body["message"]
            .as_str()
            .is_some_and(|message| message.contains("server-managed")),
        "unexpected error body: {body}"
    );

    let (status, body) = call(
        app,
        Method::DELETE,
        "/api/v1/providers/openai",
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let (status, _) = call(
        app,
        Method::DELETE,
        "/api/v1/providers/test-acme",
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, providers) = call(app, Method::GET, "/api/v1/providers", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        providers["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|provider| provider["id"] != "test-acme"),
        "a deleted definition must disappear: {providers}"
    );
}

#[tokio::test]
async fn user_provider_test_reports_an_unreachable_endpoint() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;

    let (status, created) = call(
        app,
        Method::POST,
        "/api/v1/providers",
        Some(TOKEN),
        Some(json!({
            "id": "test-openrouter",
            "name": "Test OpenRouter",
            "api": "openai",
            "base_url": "http://127.0.0.1:1/v1",
            "api_key": "sk-or-test"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");

    let (status, tested) = call(
        app,
        Method::POST,
        "/api/v1/providers/test-openrouter/test",
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "a provider failure must not be a 500: {tested}"
    );
    assert_eq!(tested["ok"], false, "{tested}");
    assert_eq!(tested["models"], 0);
    assert!(
        tested["error"]
            .as_str()
            .is_some_and(|error| !error.is_empty()),
        "the failure must carry a reason: {tested}"
    );

    let _ = call(
        app,
        Method::DELETE,
        "/api/v1/providers/test-openrouter",
        Some(TOKEN),
        None,
    )
    .await;
}

#[tokio::test]
async fn user_providers_are_scoped_to_their_owner() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;

    let other = harness
        .store
        .upsert_user(UserId::from_uuid(uuid::Uuid::new_v4()), "provider-owner")
        .await
        .unwrap();
    harness
        .store
        .create_user_provider_definition(
            other.id,
            NewProviderDefinition {
                id: "test-other-private".into(),
                name: "Other User Provider".into(),
                api: ProviderApi::Openai,
                base_url: "http://127.0.0.1:1/v1".into(),
            },
            None,
        )
        .await
        .unwrap();

    let (status, providers) = call(app, Method::GET, "/api/v1/providers", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        providers["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|provider| provider["id"] != "test-other-private"),
        "another user's definition must not be visible: {providers}"
    );

    let (status, body) = call(
        app,
        Method::PATCH,
        "/api/v1/providers/test-other-private",
        Some(TOKEN),
        Some(json!({ "name": "Stolen" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "another user's definition must not be editable: {body}"
    );

    let (status, _) = call(
        app,
        Method::DELETE,
        "/api/v1/providers/test-other-private",
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    assert!(
        harness
            .store
            .get_user_provider_definition(other.id, "test-other-private")
            .await
            .unwrap()
            .is_some(),
        "a rejected delete must not remove the owner's definition"
    );

    let (status, created) = call(
        app,
        Method::POST,
        "/api/v1/providers",
        Some(TOKEN),
        Some(json!({
            "id": "test-mine",
            "name": "Mine",
            "api": "openai",
            "base_url": "http://127.0.0.1:1/v1"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let other_definitions = harness
        .store
        .list_user_provider_definitions(other.id)
        .await
        .unwrap();
    assert!(
        other_definitions
            .iter()
            .all(|definition| definition.id != "test-mine"),
        "the dev user's definition must not leak to another user: {other_definitions:?}"
    );

    let _ = call(
        app,
        Method::DELETE,
        "/api/v1/providers/test-mine",
        Some(TOKEN),
        None,
    )
    .await;
}

#[tokio::test]
async fn user_provider_validation_rejects_bad_input() {
    let Some(harness) = harness().await else {
        return;
    };
    let app = &harness.app;

    for id in ["Bad_ID", "-leading", "with space", ""] {
        let (status, body) = call(
            app,
            Method::POST,
            "/api/v1/providers",
            Some(TOKEN),
            Some(json!({
                "id": id,
                "name": "Invalid",
                "api": "openai",
                "base_url": "http://127.0.0.1:1/v1"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "id {id:?}: {body}");
    }

    for base_url in ["", "not a url", "ftp://example.com/v1", "http://"] {
        let (status, body) = call(
            app,
            Method::POST,
            "/api/v1/providers",
            Some(TOKEN),
            Some(json!({
                "id": "test-bad-url",
                "name": "Bad URL",
                "api": "openai",
                "base_url": base_url
            })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "url {base_url:?}: {body}");
    }

    let (status, body) = call(
        app,
        Method::POST,
        "/api/v1/providers",
        Some(TOKEN),
        Some(json!({
            "id": "test-empty-name",
            "name": "   ",
            "api": "openai",
            "base_url": "http://127.0.0.1:1/v1"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
}

/// Creates a project through the API and, when given, writes its
/// `opencode.json` into the workspace the server will read.
async fn create_project_with_config(
    harness: &Harness,
    name: &str,
    config: Option<Value>,
) -> ProjectId {
    let (status, project) = call(
        &harness.app,
        Method::POST,
        "/api/v1/projects",
        Some(TOKEN),
        Some(json!({ "name": name })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{project}");
    let project_id: ProjectId = project["id"].as_str().unwrap().parse().unwrap();
    if let Some(config) = config {
        let workspace = harness
            .state
            .ensure_workspace(project_id)
            .expect("project workspace");
        std::fs::write(
            workspace.join("opencode.json"),
            serde_json::to_vec_pretty(&config).unwrap(),
        )
        .expect("write opencode.json");
    }
    project_id
}

#[tokio::test]
async fn mcp_endpoint_without_config_returns_an_empty_list() {
    let Some(harness) = harness().await else {
        return;
    };
    let project_id = create_project_with_config(&harness, "mcp-empty", None).await;

    let (status, body) = call(
        &harness.app,
        Method::GET,
        &format!("/api/v1/projects/{project_id}/mcp"),
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "items": [] }));
}

#[tokio::test]
async fn mcp_endpoint_reports_a_disabled_server() {
    let Some(harness) = harness().await else {
        return;
    };
    let project_id = create_project_with_config(
        &harness,
        "mcp-disabled",
        Some(json!({
            "mcp": {
                "off": {
                    "type": "local",
                    "command": ["echo"],
                    "enabled": false
                }
            }
        })),
    )
    .await;

    let (status, body) = call(
        &harness.app,
        Method::GET,
        &format!("/api/v1/projects/{project_id}/mcp"),
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let items = body["items"].as_array().expect("items array");
    assert_eq!(items.len(), 1, "{body}");
    assert_eq!(items[0]["name"], "off");
    assert_eq!(items[0]["transport"], "stdio");
    assert_eq!(items[0]["enabled"], false);
    assert_eq!(items[0]["state"], "disabled");
    assert_eq!(items[0]["tools"], 0);
    assert!(
        items[0].get("error").is_none(),
        "a disabled server has no failure: {body}"
    );
}

#[tokio::test]
async fn mcp_endpoint_reports_a_failed_connection() {
    let Some(harness) = harness().await else {
        return;
    };
    let project_id = create_project_with_config(
        &harness,
        "mcp-failed",
        Some(json!({
            "mcp": {
                "doomed": {
                    "type": "local",
                    "command": ["/nonexistent-mcp-binary"]
                }
            }
        })),
    )
    .await;

    let (status, body) = call(
        &harness.app,
        Method::GET,
        &format!("/api/v1/projects/{project_id}/mcp"),
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let items = body["items"].as_array().expect("items array");
    assert_eq!(items.len(), 1, "{body}");
    assert_eq!(items[0]["name"], "doomed");
    assert_eq!(items[0]["enabled"], true);
    assert_eq!(items[0]["state"], "failed");
    assert_eq!(items[0]["tools"], 0);
    let error = items[0]["error"].as_str().expect("failure message");
    assert!(!error.is_empty(), "the failure must say why: {body}");
}

/// A turn builds its provider registry for the **project's owner**.
///
/// The regression this catches: a provider created in Settings belongs to the
/// user who created it, while `run_turn` used to build the registry for the
/// fixed development user. On a server with real accounts that produced
/// "no model providers configured" immediately after a successful setup.
#[tokio::test]
async fn a_turn_builds_its_registry_for_the_project_owner() {
    let Some(harness) = harness().await else {
        return;
    };
    let other = harness
        .store
        .upsert_user(UserId::from_uuid(uuid::Uuid::new_v4()), "turn-owner")
        .await
        .unwrap();
    harness
        .store
        .create_user_provider_definition(
            other.id,
            NewProviderDefinition {
                id: "owner-only".into(),
                name: "Owner only".into(),
                api: ProviderApi::Openai,
                // Nothing listens here: the turn must get past the registry check
                // and fail at the provider call, not at "no model providers".
                base_url: "http://127.0.0.1:1/v1".into(),
            },
            None,
        )
        .await
        .unwrap();
    let project = harness
        .store
        .create_project(other.id, NewProject::named("turn-owner-project"))
        .await
        .unwrap();
    let session = harness
        .store
        .create_session(NewSession {
            project_id: project.id,
            title: Some("turn".into()),
            agent: None,
            model: Some("owner-only/model".into()),
        })
        .await
        .unwrap();

    smutje_server::turn::maybe_start(&harness.state, &session).await;

    let mut reply = None;
    for _ in 0..100 {
        let messages = harness.store.list_messages(session.id, None).await.unwrap();
        if let Some(last) = messages
            .iter()
            .rev()
            .find(|message| message.role != MessageRole::User)
            && !last.parts.is_empty()
        {
            reply = Some(last.clone());
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let reply = reply.expect("the turn must answer, even with a broken provider");
    let text: String = reply
        .parts
        .iter()
        .filter_map(|part| match part {
            smutje_protocol::Part::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        !text.contains("no model providers configured"),
        "the owner's provider must reach the turn's registry: {text}"
    );
    assert!(
        text.contains("Agent error"),
        "the turn should fail at the provider call instead: {text}"
    );
}

#[tokio::test]
async fn mcp_endpoint_for_another_users_project_is_not_found() {
    let Some(harness) = harness().await else {
        return;
    };
    let other_user = harness
        .store
        .upsert_user(UserId::from_uuid(uuid::Uuid::new_v4()), "other-mcp-user")
        .await
        .unwrap();
    let project = harness
        .store
        .create_project(
            other_user.id,
            NewProject {
                name: "theirs-mcp".into(),
                description: None,
                sandbox_image: None,
            },
        )
        .await
        .unwrap();

    let (status, body) = call(
        &harness.app,
        Method::GET,
        &format!("/api/v1/projects/{}/mcp", project.id),
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["code"], "not_found");
}
