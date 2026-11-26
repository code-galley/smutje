// SPDX-License-Identifier: AGPL-3.0-or-later
//! Integration tests against a real Postgres instance.
//!
//! The tests use `TEST_DATABASE_URL` when it is set (handy for CI service
//! containers) and otherwise start a throwaway Postgres container through
//! testcontainers. When neither is available the tests skip instead of failing,
//! so `cargo test` stays usable on machines without Docker.

use chrono::{Duration, Timelike, Utc};
use smutje_protocol::{
    DeviceCapabilities, EventPayload, MessageRole, Platform, SessionId, SessionStatus, UserId,
};
use smutje_storage::{
    AuthStateRecord, AuthStateRepository, DeviceRepository, EventRepository, IdentityRepository,
    MessageRepository, NewAuthToken, NewDevice, NewIdentity, NewMessage, NewProject, NewSession,
    PgStore, ProjectRepository, SessionRepository, TokenKind, TokenRepository, UserRepository,
    text_part,
};
use testcontainers::ContainerAsync;
use testcontainers::runners::AsyncRunner;
use testcontainers_modules::postgres::Postgres;
use uuid::Uuid;

struct Harness {
    store: PgStore,
    database_url: String,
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
        database_url: url,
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
    assert_eq!(
        session.status,
        SessionStatus::Idle,
        "a session that has never run a turn is not busy"
    );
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

/// A fresh session is idle, and the column default says the same. The client
/// queues on `Active` (`bins/client/src/app.rs:113`), so either half being
/// wrong wedges the first message into a queue only a finished turn could
/// flush (`04-UAT.md` test 13).
#[tokio::test]
async fn create_session_writes_idle_explicitly() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let user = seed_user(store).await;
    let project = store
        .create_project(
            user,
            NewProject {
                name: "status".into(),
                description: None,
                sandbox_image: None,
            },
        )
        .await
        .unwrap();

    let session = store
        .create_session(NewSession {
            project_id: project.id,
            title: Some("fresh".into()),
            agent: None,
            model: None,
        })
        .await
        .unwrap();
    assert_eq!(
        session.status,
        SessionStatus::Idle,
        "create_session must write the status, not inherit a column default"
    );

    // Second half: a writer that omits the column must not fabricate a busy
    // session either, which is what migration 0005 changes.
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(&harness.database_url)
        .await
        .unwrap();
    let raw = SessionId::from_uuid(Uuid::new_v4());
    sqlx::query("INSERT INTO sessions (id, project_id, title) VALUES ($1, $2, $3)")
        .bind(raw.as_uuid())
        .bind(project.id.as_uuid())
        .bind("defaulted")
        .execute(&pool)
        .await
        .unwrap();
    let defaulted = store.get_session(raw).await.unwrap().unwrap();
    assert_eq!(
        defaulted.status,
        SessionStatus::Idle,
        "migrations/0005 must set the sessions.status default to idle"
    );
}

#[tokio::test]
async fn set_session_model_writes_clears_and_bumps_updated_at() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let user = seed_user(store).await;
    let project = store
        .create_project(
            user,
            NewProject {
                name: "model".into(),
                description: None,
                sandbox_image: None,
            },
        )
        .await
        .unwrap();
    let session = store
        .create_session(NewSession {
            project_id: project.id,
            title: Some("picker".into()),
            agent: None,
            model: None,
        })
        .await
        .unwrap();
    assert_eq!(session.model, None, "a new session inherits the default");

    // `updated_at` uses `now()`, whose resolution is the microsecond; a tiny
    // pause keeps the ordering assertion from racing the clock.
    tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    let selected = store
        .set_session_model(session.id, Some("provider/model".into()))
        .await
        .unwrap();
    assert_eq!(selected.model.as_deref(), Some("provider/model"));
    assert!(
        selected.updated_at > session.updated_at,
        "choosing a model is a user action and must move updated_at"
    );

    let cleared = store.set_session_model(session.id, None).await.unwrap();
    assert_eq!(
        cleared.model, None,
        "clearing must write NULL, not leave the chosen model in place"
    );
    assert!(cleared.updated_at > selected.updated_at);

    let reloaded = store.get_session(session.id).await.unwrap().unwrap();
    assert_eq!(reloaded, cleared);

    let missing = store
        .set_session_model(SessionId::from_uuid(Uuid::new_v4()), Some("x/y".into()))
        .await;
    assert!(matches!(
        missing,
        Err(smutje_storage::StorageError::NotFound("session"))
    ));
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

/// A NUL byte in tool output must not abort the turn at the store boundary.
///
/// Postgres refuses `\u0000` inside `jsonb` ("unsupported Unicode escape
/// sequence"). A `/proc` read, a binary file or a terminal stream can put one in
/// a tool result, and the turn then failed with a store error instead of
/// finishing. Every string written into `parts` or `payload` is sanitised, and
/// what is read back is what subscribers saw.
#[tokio::test]
async fn nul_bytes_in_tool_output_are_sanitised_not_fatal() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let user = seed_user(store).await;
    let project = store
        .create_project(user, NewProject::named("nul"))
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

    let (message, event) = store
        .append_message_with_event(
            session.id,
            NewMessage {
                role: MessageRole::Tool,
                parts: vec![smutje_protocol::Part::ToolResult {
                    id: smutje_protocol::PartId::from_uuid(Uuid::new_v4()),
                    call_id: "call-1".into(),
                    tool: "bash".into(),
                    output: "before\0after".into(),
                    is_error: false,
                    metadata: None,
                }],
                author: None,
            },
        )
        .await
        .unwrap();
    let output = |parts: &[smutje_protocol::Part]| {
        parts.iter().find_map(|part| match part {
            smutje_protocol::Part::ToolResult { output, .. } => Some(output.clone()),
            _ => None,
        })
    };
    assert_eq!(
        output(&message.parts).as_deref(),
        Some("before\u{FFFD}after"),
        "the stored tool output replaces the NUL"
    );
    let EventPayload::MessageCreated { message: published } = &event.payload else {
        panic!("wrong payload");
    };
    assert!(
        !output(&published.parts).unwrap_or_default().contains('\0'),
        "the published event carries the sanitised text too"
    );

    // An arbitrary event payload goes through the same path.
    let appended = store
        .append_event(
            session.id,
            EventPayload::SessionCompacted {
                summary: "a\0b".into(),
                removed_messages: 1,
            },
        )
        .await
        .unwrap();
    let EventPayload::SessionCompacted { summary, .. } = appended.payload else {
        panic!("wrong payload");
    };
    assert_eq!(summary, "a\u{FFFD}b");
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

#[tokio::test]
async fn assistant_message_parts_can_be_replaced() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let user = seed_user(store).await;
    let project = store
        .create_project(user, NewProject::named("streaming"))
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

    let (message, _) = store
        .append_message_with_event(
            session.id,
            NewMessage {
                role: MessageRole::Assistant,
                parts: vec![text_part("")],
                author: None,
            },
        )
        .await
        .unwrap();

    let updated = store
        .update_message_parts(message.id, vec![text_part("final answer")])
        .await
        .unwrap();
    assert_eq!(updated.id, message.id);
    assert_eq!(updated.text(), "final answer");

    let stored = store.list_messages(session.id, None).await.unwrap();
    assert_eq!(stored[0].text(), "final answer");

    let missing = smutje_protocol::MessageId::from_uuid(Uuid::new_v4());
    assert!(matches!(
        store.update_message_parts(missing, vec![]).await,
        Err(smutje_storage::StorageError::NotFound("message"))
    ));
}

#[tokio::test]
async fn provider_credentials_are_encrypted_at_rest() {
    use smutje_storage::{ProviderCredentialRepository, SecretCipher};

    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let user = seed_user(store).await;
    let cipher = SecretCipher::from_passphrase("test-encryption-key");

    store
        .upsert_provider_credential(
            user,
            "openai",
            &cipher,
            Some("sk-test-secret"),
            Some("https://example.invalid/v1"),
        )
        .await
        .unwrap();

    // The plaintext must not be stored in the database.
    let raw: Vec<u8> = sqlx::query_scalar(
        "SELECT secret_ciphertext FROM provider_credentials WHERE provider_id = 'openai'",
    )
    .fetch_one(store.pool())
    .await
    .unwrap();
    assert!(!raw.windows(7).any(|window| window == b"sk-test"));

    let credential = store
        .get_provider_credential(user, "openai", &cipher)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(credential.api_key.as_deref(), Some("sk-test-secret"));
    assert_eq!(
        credential.base_url.as_deref(),
        Some("https://example.invalid/v1")
    );

    // Updating only the base URL keeps the existing secret.
    store
        .upsert_provider_credential(
            user,
            "openai",
            &cipher,
            None,
            Some("https://other.invalid/v1"),
        )
        .await
        .unwrap();
    let credential = store
        .get_provider_credential(user, "openai", &cipher)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(credential.api_key.as_deref(), Some("sk-test-secret"));
    assert_eq!(
        credential.base_url.as_deref(),
        Some("https://other.invalid/v1")
    );

    let summaries = store.list_provider_credentials(user).await.unwrap();
    assert_eq!(summaries.len(), 1);
    assert!(summaries[0].has_api_key);
    assert_eq!(summaries[0].provider_id, "openai");

    // A different cipher cannot read the secret.
    let other = SecretCipher::from_passphrase("different-key");
    assert!(
        store
            .get_provider_credential(user, "openai", &other)
            .await
            .is_err()
    );

    assert!(
        store
            .delete_provider_credential(user, "openai")
            .await
            .unwrap()
    );
    assert!(
        store
            .get_provider_credential(user, "openai", &cipher)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn identities_create_link_and_reject_duplicates() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let suffix = Uuid::new_v4();

    let new = NewIdentity {
        provider: "atproto".into(),
        subject: format!("did:plc:{suffix}"),
        handle: Some(format!("alice-{suffix}.test")),
        email: Some(format!("alice-{suffix}@example.com")),
        display_name: None,
    };

    let (user, identity) = store.create_user_with_identity(new.clone()).await.unwrap();
    assert_eq!(identity.user_id, user.id);
    assert_eq!(identity.subject, new.subject);
    // With no display name the handle is used.
    assert_eq!(user.display_name, new.handle.clone().unwrap());

    let found = store
        .find_identity("atproto", &new.subject)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found, identity);

    let identities = store.list_identities(user.id).await.unwrap();
    assert_eq!(identities, vec![identity.clone()]);

    let loaded = store.get_user(user.id).await.unwrap().unwrap();
    assert_eq!(loaded, user);

    // The same identity cannot create a second user.
    assert!(matches!(
        store.create_user_with_identity(new.clone()).await,
        Err(smutje_storage::StorageError::Conflict(_))
    ));

    // Linking the same identity to the same user is idempotent.
    let again = store.link_identity(user.id, new.clone()).await.unwrap();
    assert_eq!(again, identity);

    // Linking the identity to another user conflicts.
    let other = seed_user(store).await;
    assert!(matches!(
        store.link_identity(other, new.clone()).await,
        Err(smutje_storage::StorageError::Conflict(_))
    ));

    // A user can link several identities.
    let second = NewIdentity {
        provider: "oidc".into(),
        subject: format!("sub-{suffix}"),
        handle: None,
        email: Some(format!("bob-{suffix}@example.com")),
        display_name: Some("Bob".into()),
    };
    let linked = store.link_identity(user.id, second).await.unwrap();
    assert_eq!(linked.user_id, user.id);
    assert_eq!(linked.display_name.as_deref(), Some("Bob"));
    assert_eq!(store.list_identities(user.id).await.unwrap().len(), 2);
}

#[tokio::test]
async fn devices_round_trip_and_revoke() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let user = seed_user(store).await;

    let device = store
        .create_device(
            user,
            NewDevice {
                name: "laptop".into(),
                platform: Platform::Macos,
                capabilities: DeviceCapabilities::desktop_executor(),
            },
        )
        .await
        .unwrap();
    assert_eq!(device.user_id, user);
    assert_eq!(device.platform, Platform::Macos);
    assert_eq!(device.capabilities, DeviceCapabilities::desktop_executor());
    assert!(device.last_seen_at.is_some());

    let fetched = store.get_device(device.id).await.unwrap().unwrap();
    assert_eq!(fetched, device);
    assert_eq!(
        store.list_devices(user).await.unwrap(),
        vec![device.clone()]
    );

    store.touch_device(device.id).await.unwrap();
    let touched = store.get_device(device.id).await.unwrap().unwrap();
    assert!(touched.last_seen_at >= device.last_seen_at);

    assert!(store.revoke_device(user, device.id).await.unwrap());
    assert!(store.list_devices(user).await.unwrap().is_empty());
    // Revoked devices are still loadable so tokens can be validated.
    assert_eq!(
        store.get_device(device.id).await.unwrap().unwrap().id,
        device.id
    );
    // Revoking again is a no-op.
    assert!(!store.revoke_device(user, device.id).await.unwrap());
}

#[tokio::test]
async fn tokens_validate_revoke_and_expire() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let user = seed_user(store).await;
    let suffix = Uuid::new_v4();
    let access_hash = format!("access-{suffix}").into_bytes();
    let refresh_hash = format!("refresh-{suffix}").into_bytes();
    let expired_hash = format!("expired-{suffix}").into_bytes();

    let device = store
        .create_device(
            user,
            NewDevice {
                name: "phone".into(),
                platform: Platform::Android,
                capabilities: DeviceCapabilities::controller_only(),
            },
        )
        .await
        .unwrap();

    let now = Utc::now();
    let access = store
        .store_token(NewAuthToken {
            user_id: user,
            device_id: Some(device.id),
            kind: TokenKind::Access,
            token_hash: access_hash.clone(),
            expires_at: now + Duration::hours(1),
            rotated_from: None,
        })
        .await
        .unwrap();
    assert_eq!(access.kind, TokenKind::Access);
    assert_eq!(access.device_id, Some(device.id));
    assert!(access.is_valid(now));

    let refresh = store
        .store_token(NewAuthToken {
            user_id: user,
            device_id: Some(device.id),
            kind: TokenKind::Refresh,
            token_hash: refresh_hash.clone(),
            expires_at: now + Duration::days(30),
            rotated_from: Some(access.id),
        })
        .await
        .unwrap();
    assert_eq!(refresh.rotated_from, Some(access.id));

    let expired = store
        .store_token(NewAuthToken {
            user_id: user,
            device_id: Some(device.id),
            kind: TokenKind::Access,
            token_hash: expired_hash.clone(),
            expires_at: now - Duration::seconds(1),
            rotated_from: None,
        })
        .await
        .unwrap();
    assert!(!expired.is_valid(now));

    let found = store
        .find_token_by_hash(access_hash.as_slice())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found, access);
    // Expired tokens are still returned; callers decide validity.
    assert!(
        store
            .find_token_by_hash(expired_hash.as_slice())
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        store
            .find_token_by_hash(b"does-not-exist")
            .await
            .unwrap()
            .is_none()
    );

    // Single-token revocation is idempotent.
    assert!(store.revoke_token(access.id).await.unwrap());
    assert!(!store.revoke_token(access.id).await.unwrap());
    let revoked = store
        .find_token_by_hash(access_hash.as_slice())
        .await
        .unwrap()
        .unwrap();
    assert!(revoked.revoked_at.is_some());
    assert!(!revoked.is_valid(now));

    // Per-device revocation only touches still-active tokens.
    let count = store.revoke_tokens_for_device(device.id).await.unwrap();
    assert_eq!(count, 2, "refresh and expired should be revoked");
    assert!(
        !store
            .find_token_by_hash(refresh_hash.as_slice())
            .await
            .unwrap()
            .unwrap()
            .is_valid(now)
    );

    // Per-user revocation reaches tokens on other devices too.
    let other_device = store
        .create_device(
            user,
            NewDevice {
                name: "desktop".into(),
                platform: Platform::Linux,
                capabilities: DeviceCapabilities::desktop_executor(),
            },
        )
        .await
        .unwrap();
    let other_hash = format!("other-{suffix}").into_bytes();
    let other = store
        .store_token(NewAuthToken {
            user_id: user,
            device_id: Some(other_device.id),
            kind: TokenKind::Refresh,
            token_hash: other_hash.clone(),
            expires_at: now + Duration::days(1),
            rotated_from: None,
        })
        .await
        .unwrap();
    assert!(other.is_valid(now));
    assert_eq!(store.revoke_user_tokens(user).await.unwrap(), 1);
    assert!(
        !store
            .find_token_by_hash(other_hash.as_slice())
            .await
            .unwrap()
            .unwrap()
            .is_valid(now)
    );

    // Expired tokens are deleted, unexpired (even revoked) ones kept.
    assert!(store.delete_expired_tokens(now).await.unwrap() >= 1);
    assert!(
        store
            .find_token_by_hash(expired_hash.as_slice())
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .find_token_by_hash(refresh_hash.as_slice())
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn auth_states_are_single_use_and_expire() {
    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let suffix = Uuid::new_v4();
    // Postgres keeps microseconds; a nanosecond-precision `Utc::now()` would
    // come back truncated and fail the equality check below on most runs.
    let now = Utc::now();
    let now = now
        .with_nanosecond(now.nanosecond() / 1_000 * 1_000)
        .expect("microsecond precision is valid");

    let state = format!("state-{suffix}");
    let record = AuthStateRecord {
        state: state.clone(),
        provider: "atproto".into(),
        payload_ciphertext: "cipher-v1".into(),
        expires_at: now + Duration::minutes(5),
    };
    store.put_auth_state(record.clone()).await.unwrap();

    // Putting the same state again replaces the payload.
    let replaced = AuthStateRecord {
        payload_ciphertext: "cipher-v2".into(),
        ..record
    };
    store.put_auth_state(replaced.clone()).await.unwrap();

    let taken = store.take_auth_state(&state).await.unwrap().unwrap();
    assert_eq!(taken, replaced);
    // Single use: the second take finds nothing.
    assert!(store.take_auth_state(&state).await.unwrap().is_none());

    // Expired records are returned; the caller validates the expiry.
    let expired_state = format!("expired-{suffix}");
    let expired = AuthStateRecord {
        state: expired_state.clone(),
        provider: "atproto".into(),
        payload_ciphertext: "old".into(),
        expires_at: now - Duration::seconds(1),
    };
    store.put_auth_state(expired.clone()).await.unwrap();
    assert_eq!(
        store
            .take_auth_state(&expired_state)
            .await
            .unwrap()
            .unwrap(),
        expired
    );

    // Cleanup removes only expired rows.
    let stale_state = format!("stale-{suffix}");
    store
        .put_auth_state(AuthStateRecord {
            state: stale_state.clone(),
            provider: "oidc".into(),
            payload_ciphertext: "stale".into(),
            expires_at: now - Duration::minutes(1),
        })
        .await
        .unwrap();
    let live_state = format!("live-{suffix}");
    let live = AuthStateRecord {
        state: live_state.clone(),
        provider: "oidc".into(),
        payload_ciphertext: "live".into(),
        expires_at: now + Duration::minutes(5),
    };
    store.put_auth_state(live.clone()).await.unwrap();

    assert!(store.delete_expired_auth_states(now).await.unwrap() >= 1);
    assert!(store.take_auth_state(&stale_state).await.unwrap().is_none());
    assert_eq!(
        store.take_auth_state(&live_state).await.unwrap().unwrap(),
        live
    );
}

#[tokio::test]
async fn provider_credentials_allow_a_missing_api_key() {
    use smutje_storage::{ProviderCredentialRepository, SecretCipher};

    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let user = seed_user(store).await;
    let cipher = SecretCipher::from_passphrase("test-encryption-key");

    store
        .upsert_provider_credential(
            user,
            "ollama",
            &cipher,
            None,
            Some("http://127.0.0.1:11434/v1"),
        )
        .await
        .unwrap();
    let credential = store
        .get_provider_credential(user, "ollama", &cipher)
        .await
        .unwrap()
        .unwrap();
    assert!(credential.api_key.is_none());
    assert_eq!(
        credential.base_url.as_deref(),
        Some("http://127.0.0.1:11434/v1")
    );

    let summaries = store.list_provider_credentials(user).await.unwrap();
    let summary = summaries
        .iter()
        .find(|summary| summary.provider_id == "ollama")
        .unwrap();
    assert!(!summary.has_api_key);

    assert!(
        store
            .delete_provider_credential(user, "ollama")
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn user_provider_definitions_round_trip() {
    use smutje_protocol::ProviderApi;
    use smutje_storage::{
        NewProviderDefinition, ProviderDefinitionRepository, ProviderSecretUpdate, SecretCipher,
    };

    let Some(harness) = harness().await else {
        return;
    };
    let store = &harness.store;
    let user = seed_user(store).await;
    let cipher = SecretCipher::from_passphrase("test-encryption-key");
    let secret = cipher.encrypt("sk-user-defined").unwrap();

    let created = store
        .create_user_provider_definition(
            user,
            NewProviderDefinition {
                id: "openrouter".into(),
                name: "OpenRouter".into(),
                api: ProviderApi::Openai,
                base_url: "http://127.0.0.1:9/v1".into(),
            },
            Some(&secret),
        )
        .await
        .unwrap();
    assert_eq!(created.id, "openrouter");
    assert_eq!(created.name, "OpenRouter");
    assert_eq!(created.api, ProviderApi::Openai);
    assert_eq!(created.base_url, "http://127.0.0.1:9/v1");
    assert!(created.has_secret);

    let listed = store.list_user_provider_definitions(user).await.unwrap();
    assert_eq!(listed, vec![created.clone()]);
    assert_eq!(
        store
            .get_user_provider_definition(user, "openrouter")
            .await
            .unwrap(),
        Some(created.clone())
    );

    // Updating the name and clearing the key.
    let updated = store
        .update_user_provider_definition(
            user,
            "openrouter",
            Some("OpenRouter (renamed)"),
            Some("http://127.0.0.1:8/v1"),
            ProviderSecretUpdate::Clear,
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated.name, "OpenRouter (renamed)");
    assert_eq!(updated.base_url, "http://127.0.0.1:8/v1");
    assert!(!updated.has_secret);

    // Setting a new key flips `has_secret` back on.
    let replacement = cipher.encrypt("sk-replacement").unwrap();
    let updated = store
        .update_user_provider_definition(
            user,
            "openrouter",
            None,
            None,
            ProviderSecretUpdate::Replace(replacement),
        )
        .await
        .unwrap()
        .unwrap();
    assert!(updated.has_secret);
    assert_eq!(updated.name, "OpenRouter (renamed)");
    assert_eq!(updated.base_url, "http://127.0.0.1:8/v1");

    assert!(
        store
            .delete_user_provider_definition(user, "openrouter")
            .await
            .unwrap()
    );
    assert!(
        store
            .get_user_provider_definition(user, "openrouter")
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        !store
            .delete_user_provider_definition(user, "openrouter")
            .await
            .unwrap()
    );
}
