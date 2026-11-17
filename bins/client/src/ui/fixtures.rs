// SPDX-License-Identifier: AGPL-3.0-or-later
//! The representative states every frame test names (D-36).
//!
//! One module beside the harness, so "representative state" means the same
//! thing in every phase that reuses it: a screen test names a fixture and the
//! fixture seeds plain data, never the terminal (its glyphs paint through a
//! callback the harness cannot read).
//!
//! `empty`, `settings` and `projects` land here; the running states
//! (`mid_stream`, `permission_pending`) arrive with the screen that first needs
//! them.
#![allow(dead_code)]

use chrono::Utc;
use smutje_protocol::{
    MeResponse, Project, ProjectId, Session, SessionId, SessionStatus, User, UserId,
};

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
