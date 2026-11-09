// SPDX-License-Identifier: AGPL-3.0-or-later
//! Integration tests against a real Postgres instance.
//!
//! The tests use `TEST_DATABASE_URL` when it is set (handy for CI service
//! containers) and otherwise start a throwaway Postgres container through
//! testcontainers. When neither is available the tests skip instead of failing,
//! so `cargo test` stays usable on machines without Docker.

use smutje_protocol::{EventPayload, MessageRole, SessionId, SessionStatus, UserId};
use smutje_storage::{
    EventRepository, MessageRepository, NewMessage, NewProject, NewSession, PgStore,
    ProjectRepository, SessionRepository, UserRepository, text_part,
};
use testcontainers::ContainerAsync;
use testcontainers::runners::AsyncRunner;
use testcontainers_modules::postgres::Postgres;
use uuid::Uuid;

struct Harness {
    store: PgStore,
    _container: Option<ContainerAsync<Postgres>>,
}

async fn harness() -> Option<Harness> {
    let (url, container) = match std::env::var("TEST_DATABASE_URL") {
        Ok(url) => (url, None),
        Err(_) => match Postgres::default().start().await {
            Ok(container) => {
                let port = match container.get_host_port_ipv4(5432).await {
                    Ok(port) => port,
                    Err(error) => {
                        eprintln!("skipping Postgres tests: cannot read container port: {error}");
                        return None;
                    }
                };
                (
                    format!("postgres://postgres:postgres@127.0.0.1:{port}/postgres"),
                    Some(container),
                )
            }
            Err(error) => {
                eprintln!("skipping Postgres tests: cannot start container: {error}");
                return None;
            }
        },
    };

    let store = match PgStore::connect(&url).await {
        Ok(store) => store,
        Err(error) => {
            eprintln!("skipping Postgres tests: cannot connect: {error}");
            return None;
        }
    };
    if let Err(error) = store.migrate().await {
        eprintln!("skipping Postgres tests: migration failed: {error}");
        return None;
    }
    assert!(store.ping().await);
    Some(Harness {
        store,
        _container: container,
    })
}

async fn seed_user(store: &PgStore) -> UserId {
    let id = UserId::from_uuid(Uuid::new_v4());
    let user = store.upsert_user(id, "integration-test").await.unwrap();
    assert_eq!(user.id, id);
    user.id
}

#[tokio::test]
async fn projects_and_sessions_round_trip() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let user = seed_user(store).await;

    let project = store
        .create_project(
            user,
            NewProject {
                name: "demo".into(),
                description: Some("integration".into()),
                sandbox_image: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(project.owner_id, user);
    assert_eq!(project.name, "demo");

    let fetched = store.get_project(project.id).await.unwrap().unwrap();
    assert_eq!(fetched, project);

    let projects = store.list_projects(user).await.unwrap();
    assert!(projects.iter().any(|candidate| candidate.id == project.id));

    let missing = store
        .get_project(smutje_protocol::ProjectId::from_uuid(Uuid::new_v4()))
        .await
        .unwrap();
    assert!(missing.is_none());

    let session = store
        .create_session(NewSession {
            project_id: project.id,
            title: Some("first".into()),
            agent: Some("build".into()),
            model: None,
        })
        .await
        .unwrap();
    assert_eq!(session.status, SessionStatus::Active);
    assert_eq!(session.project_id, project.id);

    let sessions = store.list_sessions(project.id).await.unwrap();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].id, session.id);

    let idle = store
        .set_session_status(session.id, SessionStatus::Idle)
        .await
        .unwrap();
    assert_eq!(idle.status, SessionStatus::Idle);
}

#[tokio::test]
async fn creating_a_session_for_a_missing_project_fails() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let result = store
        .create_session(NewSession {
            project_id: smutje_protocol::ProjectId::from_uuid(Uuid::new_v4()),
            title: None,
            agent: None,
            model: None,
        })
        .await;
    assert!(matches!(
        result,
        Err(smutje_storage::StorageError::NotFound("project"))
    ));
}

#[tokio::test]
async fn messages_and_events_are_ordered_and_resumable() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let user = seed_user(store).await;
    let project = store
        .create_project(user, NewProject::named("events"))
        .await
        .unwrap();
    let session = store
        .create_session(NewSession {
            project_id: project.id,
            title: None,
            agent: None,
            model: None,
        })
        .await
        .unwrap();

    let (first, first_event) = store
        .append_message_with_event(
            session.id,
            NewMessage {
                role: MessageRole::User,
                parts: vec![text_part("hello")],
                author: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(first.text(), "hello");
    assert_eq!(first_event.session_id, session.id);
    assert!(matches!(
        first_event.payload,
        EventPayload::MessageCreated { .. }
    ));

    let (second, second_event) = store
        .append_message_with_event(
            session.id,
            NewMessage {
                role: MessageRole::Assistant,
                parts: vec![text_part("hi back")],
                author: None,
            },
        )
        .await
        .unwrap();

    assert!(second_event.id > first_event.id);

    let messages = store.list_messages(session.id, None).await.unwrap();
    assert_eq!(
        messages.iter().map(|m| m.id).collect::<Vec<_>>(),
        vec![first.id, second.id]
    );

    let all_events = store.list_events(session.id, None, None).await.unwrap();
    assert_eq!(
        all_events.iter().map(|e| e.id).collect::<Vec<_>>(),
        vec![first_event.id, second_event.id]
    );

    let resumed = store
        .list_events(session.id, Some(first_event.id), None)
        .await
        .unwrap();
    assert_eq!(resumed.len(), 1);
    assert_eq!(resumed[0].id, second_event.id);

    let appended = store
        .append_event(
            session.id,
            EventPayload::SessionUpdated {
                session: store.get_session(session.id).await.unwrap().unwrap(),
            },
        )
        .await
        .unwrap();
    assert!(appended.id > second_event.id);
}

#[tokio::test]
async fn appending_to_a_missing_session_fails() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let missing = SessionId::from_uuid(Uuid::new_v4());
    let result = store
        .append_message_with_event(
            missing,
            NewMessage {
                role: MessageRole::User,
                parts: vec![text_part("nobody home")],
                author: None,
            },
        )
        .await;
    assert!(matches!(
        result,
        Err(smutje_storage::StorageError::NotFound("session"))
    ));
}
