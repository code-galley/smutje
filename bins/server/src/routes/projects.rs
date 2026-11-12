// SPDX-License-Identifier: AGPL-3.0-or-later
//! Project endpoints.

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};
use smutje_protocol::{CreateProjectRequest, Project, ProjectId, ProjectList};
use smutje_storage::{NewProject, ProjectRepository};

use crate::{auth_service::AuthContext, error::ApiError, state::AppState};

const MAX_NAME_LENGTH: usize = 200;

/// `POST /api/v1/projects`
pub async fn create(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Json(request): Json<CreateProjectRequest>,
) -> Result<(StatusCode, Json<Project>), ApiError> {
    let name = request.name.trim();
    if name.is_empty() {
        return Err(ApiError::BadRequest(
            "project name must not be empty".into(),
        ));
    }
    if request.git_url.is_some() && state.sync.is_none() {
        return Err(ApiError::BadRequest(
            "importing a Git repository requires project sync".into(),
        ));
    }
    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(ApiError::BadRequest(format!(
            "project name must be at most {MAX_NAME_LENGTH} characters"
        )));
    }

    let project = state
        .store
        .create_project(
            context.user.id,
            NewProject {
                name: name.to_string(),
                description: request.description,
                sandbox_image: request.sandbox_image,
            },
        )
        .await?;

    if let Some(git_url) = request.git_url {
        let Some(sync) = &state.sync else {
            return Err(ApiError::BadRequest(
                "importing a Git repository requires project sync".into(),
            ));
        };
        let workspace = state
            .ensure_workspace(project.id)
            .map_err(ApiError::internal)?;
        sync.import_git(project.id, &workspace, &git_url)
            .await
            .map_err(|error| ApiError::BadRequest(format!("Git import failed: {error:#}")))?;
    } else if let Some(sync) = &state.sync {
        match state.ensure_workspace(project.id) {
            Ok(workspace) => {
                if let Err(error) = sync.ensure_project(project.id, &workspace).await {
                    tracing::warn!(project = %project.id, %error, "project sync setup failed");
                }
            }
            Err(error) => {
                tracing::warn!(project = %project.id, %error, "project workspace setup failed");
            }
        }
    }

    Ok((StatusCode::CREATED, Json(project)))
}

/// `GET /api/v1/projects`
pub async fn list(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
) -> Result<Json<ProjectList>, ApiError> {
    let items = state.store.list_projects(context.user.id).await?;
    Ok(Json(ProjectList { items }))
}

/// Loads a project, treating one owned by somebody else as missing.
///
/// Reporting "not found" rather than "forbidden" keeps the endpoint from
/// confirming that a project id exists to a caller who cannot see it.
pub async fn load_owned_project(
    state: &AppState,
    project_id: ProjectId,
    user: smutje_protocol::UserId,
) -> Result<Project, ApiError> {
    let project = state
        .store
        .get_project(project_id)
        .await?
        .ok_or(ApiError::NotFound("project"))?;
    if project.owner_id != user {
        return Err(ApiError::NotFound("project"));
    }
    Ok(project)
}

/// `GET /api/v1/projects/{project_id}`
pub async fn get(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(project_id): Path<ProjectId>,
) -> Result<Json<Project>, ApiError> {
    Ok(Json(
        load_owned_project(&state, project_id, context.user.id).await?,
    ))
}
