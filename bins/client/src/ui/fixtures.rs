// SPDX-License-Identifier: AGPL-3.0-or-later
//! The representative states every frame test names (D-36).
//!
//! One module beside the harness, so "representative state" means the same
//! thing in every phase that reuses it: a screen test names a fixture and the
//! fixture seeds plain data, never the terminal (its glyphs paint through a
//! callback the harness cannot read).
//!
//! `empty`, `settings` and `projects` are the settled states; `mid_stream` and
//! `permission_pending` are the same project and session mid-turn, so a failure
//! message's session title means the same thing in every case.
#![allow(dead_code)]

use chrono::{Duration, Utc};
use smutje_protocol::{
    MeResponse, Message, MessageId, MessageRole, Part, PartId, PermissionDecision,
    PermissionPrompt, Project, ProjectId, Session, SessionId, SessionStatus, User, UserId,
};

/// One hunk with a context line, one deletion and two additions, so the diff
/// rows a running session paints are real parsed rows rather than a placeholder.
const SAMPLE_PATCH_TEXT: &str = "\
@@ -10,2 +10,3 @@
 fn push() {
-    send()?;
+    retry(|| send())?;
+    Ok(())
";

use crate::{
    app::ClientApp,
    state::{Persisted, SettingsCategory},
};

/// A named state a screen test can render.
pub struct Fixture {
    /// The fixture's name, used in failure messages.
    pub name: &'static str,
    /// Seeds one `ClientApp` with this state.
    seed: fn(&mut ClientApp),
}

impl Fixture {
    /// A whole shell seeded with this state.
    pub fn app(&self) -> ClientApp {
        let mut app = ClientApp::from_persisted(Persisted::default());
        (self.seed)(&mut app);
        app
    }
}

/// An authed shell with nothing selected.
pub fn empty() -> Fixture {
    Fixture {
        name: "empty",
        seed: seed_empty,
    }
}

/// Settings open on the Account category.
pub fn settings() -> Fixture {
    Fixture {
        name: "settings",
        seed: seed_settings,
    }
}

/// One project selected with one active session in the list.
pub fn projects() -> Fixture {
    Fixture {
        name: "projects",
        seed: seed_projects,
    }
}

/// The selected session mid-turn: a user message, a reply with a tool call, and
/// a file diff, in ascending creation order.
pub fn mid_stream() -> Fixture {
    Fixture {
        name: "mid_stream",
        seed: seed_mid_stream,
    }
}

/// [`mid_stream`] plus one unanswered permission prompt and a waiting session.
pub fn permission_pending() -> Fixture {
    Fixture {
        name: "permission_pending",
        seed: seed_permission_pending,
    }
}

/// Seeds an authed account with no project or session selected.
fn seed_empty(app: &mut ClientApp) {
    app.persisted.token = "fixture".to_owned();
    app.persisted.server_url = "http://localhost:8080".to_owned();
    app.persisted.font_size = 14.0;
    app.me = Some(MeResponse {
        user: User {
            id: UserId::from_uuid(uuid::Uuid::from_u128(1)),
            display_name: "Jonas".to_owned(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        },
        identities: Vec::new(),
        devices: Vec::new(),
    });
}

/// Seeds [`seed_empty`] plus a freshly opened Settings screen.
fn seed_settings(app: &mut ClientApp) {
    seed_empty(app);
    app.settings_data.category = SettingsCategory::Account;
    app.settings_data.search.clear();
}

/// Seeds [`seed_empty`] plus one project and one session.
fn seed_projects(app: &mut ClientApp) {
    seed_empty(app);
    let project_id = ProjectId::from_uuid(uuid::Uuid::from_u128(2));
    app.projects = vec![Project {
        id: project_id,
        owner_id: UserId::from_uuid(uuid::Uuid::from_u128(1)),
        name: "code-galley".to_owned(),
        description: None,
        sandbox_image: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }];
    app.selected_project = Some(project_id);
    app.sessions = vec![Session {
        id: SessionId::from_uuid(uuid::Uuid::from_u128(3)),
        project_id,
        title: "Fix sync push retries".to_owned(),
        status: SessionStatus::Active,
        executor_device_id: None,
        agent: None,
        model: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }];
}

/// Seeds [`seed_projects`] plus an open session mid-turn.
///
/// The session id and title are the ones [`seed_projects`] seeded, so a failure
/// message's session title is the same string in every state.
fn seed_mid_stream(app: &mut ClientApp) {
    seed_projects(app);
    let session_id = SessionId::from_uuid(uuid::Uuid::from_u128(3));
    let session = app
        .sessions
        .iter()
        .find(|session| session.id == session_id)
        .cloned()
        .expect("seed_projects seeds exactly one session");

    let part = |n: u128| PartId::from_uuid(uuid::Uuid::from_u128(n));
    let base = Utc::now();
    let at = |seconds: i64| base + Duration::seconds(seconds);

    app.selected_session = Some(session_id);
    app.session.session = Some(session);
    app.session.messages = vec![
        Message {
            id: MessageId::from_uuid(uuid::Uuid::from_u128(10)),
            session_id,
            role: MessageRole::User,
            parts: vec![Part::Text {
                id: part(1),
                text: "Add retries to the push path.".to_owned(),
            }],
            author: None,
            created_at: at(0),
        },
        Message {
            id: MessageId::from_uuid(uuid::Uuid::from_u128(11)),
            session_id,
            role: MessageRole::Assistant,
            parts: vec![
                Part::Text {
                    id: part(2),
                    text: "I'll wrap push() in a retry with exponential backoff.".to_owned(),
                },
                Part::ToolCall {
                    id: part(3),
                    call_id: "call-1".to_owned(),
                    tool: "read".to_owned(),
                    input: serde_json::json!({ "path": "crates/sync/src/push.rs" }),
                },
            ],
            author: None,
            created_at: at(1),
        },
        Message {
            id: MessageId::from_uuid(uuid::Uuid::from_u128(12)),
            session_id,
            role: MessageRole::Assistant,
            parts: vec![Part::FileDiff {
                id: part(4),
                path: "crates/sync/src/push.rs".to_owned(),
                patch: SAMPLE_PATCH_TEXT.to_owned(),
                additions: 4,
                deletions: 1,
            }],
            author: None,
            created_at: at(2),
        },
    ];
}

/// Seeds [`seed_mid_stream`] plus one unanswered permission prompt.
fn seed_permission_pending(app: &mut ClientApp) {
    seed_mid_stream(app);
    app.session.permissions = vec![PermissionPrompt {
        request_id: "perm-1".to_owned(),
        tool: "bash".to_owned(),
        description: "Run the test suite?".to_owned(),
        choices: vec![PermissionDecision::AllowOnce, PermissionDecision::DenyOnce],
        any_editor: true,
    }];
    if let Some(session) = app.session.session.as_mut() {
        session.status = SessionStatus::WaitingForPermission;
    }
}

#[cfg(test)]
mod tests {
    use super::{empty, mid_stream, permission_pending, projects, settings};

    /// Every fixture builds a shell the app believes is signed in, so no screen
    /// test can pass against the login form by accident.
    #[test]
    fn every_fixture_is_authed() {
        for fixture in [
            empty(),
            settings(),
            projects(),
            mid_stream(),
            permission_pending(),
        ] {
            assert!(
                fixture.app().is_authed(),
                "fixture {} must build an authed shell",
                fixture.name
            );
        }
    }

    /// The running fixtures carry both halves a session screen needs: a selected
    /// session and messages to paint.
    #[test]
    fn the_running_fixtures_have_a_session() {
        for fixture in [mid_stream(), permission_pending()] {
            let app = fixture.app();
            assert!(
                app.selected_session.is_some(),
                "{} must select its session",
                fixture.name
            );
            assert!(
                !app.session.messages.is_empty(),
                "{} must carry messages",
                fixture.name
            );
        }
    }
}
