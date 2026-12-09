// SPDX-License-Identifier: AGPL-3.0-or-later
//! Server-side Jujutsu sync service.
//!
//! Each project owns a bare Git repository under `data_dir/repos/<id>.git` that
//! acts as the authoritative remote, plus one jj working copy per executor. The
//! server executor's working copy lives in `data_dir/projects/<id>`.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use smutje_protocol::{
    SyncChange, SyncChangeStatus, SyncCheckpointResponse, SyncConflict, SyncDiffResponse,
    SyncFileDiff, SyncLargeFile, SyncStatus,
};
use smutje_sync::{ChangeInfo, ChangeStatus, JjRepo, SyncConfig, init_bare_remote, is_available};

use crate::config::Settings;

/// Sync operations for projects hosted by this server.
#[derive(Clone)]
pub struct SyncService {
    config: SyncConfig,
    data_dir: PathBuf,
}

impl SyncService {
    /// Builds the service from server settings.
    #[must_use]
    pub fn new(settings: &Settings) -> Self {
        Self {
            config: SyncConfig {
                jj_binary: settings.jj_binary.clone(),
                git_binary: settings.git_binary.clone(),
                max_file_bytes: settings.max_file_bytes,
                ..SyncConfig::default()
            },
            data_dir: settings.data_dir.clone(),
        }
    }

    /// Checks whether the configured `jj` binary can run.
    pub async fn available(&self) -> bool {
        is_available(&self.config.jj_binary).await
    }

    /// Path of the authoritative bare repository for a project.
    #[must_use]
    pub fn remote_path(&self, project_id: smutje_protocol::ProjectId) -> PathBuf {
        self.data_dir
            .join("repos")
            .join(format!("{project_id}.git"))
    }

    /// Initialises the bare remote and the working copy when needed.
    pub async fn ensure_project(
        &self,
        project_id: smutje_protocol::ProjectId,
        workspace: &Path,
    ) -> Result<()> {
        let remote = self.remote_path(project_id);
        if !remote.exists() {
            if let Some(parent) = remote.parent() {
                tokio::fs::create_dir_all(parent)
                    .await
                    .with_context(|| format!("creating {}", parent.display()))?;
            }
            init_bare_remote(&remote, &self.config.git_binary, &self.config.bookmark)
                .await
                .with_context(|| format!("creating bare remote {}", remote.display()))?;
            tracing::info!(project = %project_id, remote = %remote.display(), "created project sync remote");
        }

        if !workspace.join(".jj").exists() {
            let url = remote
                .to_str()
                .ok_or_else(|| anyhow!("remote path is not valid UTF-8"))?;
            JjRepo::init_with_remote(workspace.to_path_buf(), url, self.config.clone())
                .await
                .with_context(|| format!("initialising jj workspace {}", workspace.display()))?;
            tracing::info!(project = %project_id, "initialised jj working copy");
        }
        Ok(())
    }

    /// Clones an external Git repository into an empty project workspace and
    /// points the project's sync remote at the authoritative bare repository.
    pub async fn import_git(
        &self,
        project_id: smutje_protocol::ProjectId,
        workspace: &Path,
        git_url: &str,
    ) -> Result<()> {
        let git_url = git_url.trim();
        if git_url.is_empty() {
            return Err(anyhow!("git_url must not be empty"));
        }
        if workspace.join(".jj").exists() {
            return Err(anyhow!("project already has a working copy"));
        }
        if workspace.exists() {
            let mut entries = tokio::fs::read_dir(workspace).await?;
            if entries.next_entry().await?.is_some() {
                return Err(anyhow!("project workspace is not empty"));
            }
            tokio::fs::remove_dir(workspace).await?;
        }

        let remote = self.remote_path(project_id);
        if !remote.exists() {
            if let Some(parent) = remote.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            init_bare_remote(&remote, &self.config.git_binary, &self.config.bookmark)
                .await
                .with_context(|| format!("creating bare remote {}", remote.display()))?;
        }

        let repo = JjRepo::clone(git_url, workspace, self.config.clone())
            .await
            .with_context(|| format!("cloning {git_url}"))?;
        let remote_url = remote
            .to_str()
            .ok_or_else(|| anyhow!("remote path is not valid UTF-8"))?;

        // Seed the authoritative repository with the imported bookmark before
        // repointing `origin`; fetching an empty remote would drop the only
        // reference to the cloned history.
        repo.ensure_remote("smutje-import", remote_url)
            .await
            .context("adding the server remote")?;
        repo.push_remote("smutje-import")
            .await
            .context("seeding the server repository")?;
        repo.set_remote_url(&self.config.remote, remote_url)
            .await
            .context("pointing the project remote at the server repository")?;
        repo.fetch()
            .await
            .context("refreshing the project remote")?;
        // The fetch from the repointed remote brings `main@origin` in
        // untracked; the import checkpoint's push needs it tracked.
        repo.track_remote_bookmark()
            .await
            .context("tracking the project bookmark")?;
        repo.checkpoint(&format!("Import from {git_url}"))
            .await
            .context("pushing the imported repository")?;
        Ok(())
    }

    /// Opens the project's working copy.
    pub async fn repo(&self, workspace: &Path) -> Result<JjRepo> {
        JjRepo::open(workspace.to_path_buf(), self.config.clone())
            .await
            .map_err(Into::into)
    }

    /// Returns the project's sync state.
    pub async fn status(
        &self,
        project_id: smutje_protocol::ProjectId,
        workspace: &Path,
    ) -> Result<SyncStatus> {
        let remote = self.remote_path(project_id);
        if !workspace.join(".jj").exists() {
            return Ok(SyncStatus {
                initialized: false,
                workspace: Some(workspace.display().to_string()),
                remote: Some(remote.display().to_string()),
                bookmark: self.config.bookmark.clone(),
                head: None,
                changes: Vec::new(),
                conflicts: Vec::new(),
                large_files: Vec::new(),
            });
        }

        let repo = self.repo(workspace).await?;
        let snapshot = repo.snapshot().await?;
        let changes = repo.list_changes(Some(50)).await?;
        let large_files = repo.large_files().await?;
        Ok(SyncStatus {
            initialized: true,
            workspace: Some(workspace.display().to_string()),
            remote: Some(remote.display().to_string()),
            bookmark: self.config.bookmark.clone(),
            head: Some(change_to_wire(snapshot.change)),
            changes: changes.into_iter().map(change_to_wire).collect(),
            conflicts: snapshot
                .conflicts
                .into_iter()
                .map(conflict_to_wire)
                .collect(),
            large_files: large_files
                .into_iter()
                .map(|file| SyncLargeFile {
                    path: file.path,
                    bytes: file.bytes,
                })
                .collect(),
        })
    }

    /// Snapshots only, without moving the bookmark or pushing.
    pub async fn snapshot(
        &self,
        project_id: smutje_protocol::ProjectId,
        workspace: &Path,
    ) -> Result<SyncCheckpointResponse> {
        self.require_initialized(project_id, workspace).await?;
        let repo = self.repo(workspace).await?;
        let snapshot = repo.snapshot().await?;
        Ok(SyncCheckpointResponse {
            change: change_to_wire(snapshot.change),
            conflicts: snapshot
                .conflicts
                .into_iter()
                .map(conflict_to_wire)
                .collect(),
            pushed: false,
        })
    }

    /// Checkpoints the working copy and pushes it to the authoritative remote.
    pub async fn checkpoint(
        &self,
        project_id: smutje_protocol::ProjectId,
        workspace: &Path,
        message: &str,
    ) -> Result<SyncCheckpointResponse> {
        self.require_initialized(project_id, workspace).await?;
        let repo = self.repo(workspace).await?;
        let checkpoint = repo.checkpoint(message).await?;
        Ok(SyncCheckpointResponse {
            change: change_to_wire(checkpoint.change),
            conflicts: checkpoint
                .conflicts
                .into_iter()
                .map(conflict_to_wire)
                .collect(),
            pushed: checkpoint.pushed,
        })
    }

    /// Fetches the remote and rebases the working copy onto it.
    pub async fn fetch(
        &self,
        project_id: smutje_protocol::ProjectId,
        workspace: &Path,
    ) -> Result<()> {
        self.require_initialized(project_id, workspace).await?;
        let repo = self.repo(workspace).await?;
        repo.fetch().await?;
        repo.rebase_onto_remote().await?;
        Ok(())
    }

    /// Undoes the last jj operation in the working copy.
    pub async fn undo(
        &self,
        project_id: smutje_protocol::ProjectId,
        workspace: &Path,
    ) -> Result<()> {
        self.require_initialized(project_id, workspace).await?;
        let repo = self.repo(workspace).await?;
        repo.undo().await.map_err(Into::into)
    }

    /// Working-copy diff.
    pub async fn diff(
        &self,
        project_id: smutje_protocol::ProjectId,
        workspace: &Path,
    ) -> Result<SyncDiffResponse> {
        self.require_initialized(project_id, workspace).await?;
        let repo = self.repo(workspace).await?;
        let files = repo.diff().await?;
        Ok(SyncDiffResponse {
            files: files.into_iter().map(diff_to_wire).collect(),
        })
    }

    async fn require_initialized(
        &self,
        project_id: smutje_protocol::ProjectId,
        workspace: &Path,
    ) -> Result<()> {
        if workspace.join(".jj").exists() {
            return Ok(());
        }
        self.ensure_project(project_id, workspace).await
    }
}

fn change_to_wire(change: ChangeInfo) -> SyncChange {
    SyncChange {
        change_id: change.change_id,
        commit_id: change.commit_id,
        description: change.description,
        author_name: change.author_name,
        author_email: change.author_email,
        timestamp: change.timestamp,
        bookmarks: change.bookmarks,
        conflicted: change.conflicted,
    }
}

fn conflict_to_wire(conflict: smutje_sync::Conflict) -> SyncConflict {
    SyncConflict {
        path: conflict.path,
        detail: conflict.detail,
    }
}

fn status_to_wire(status: ChangeStatus) -> SyncChangeStatus {
    match status {
        ChangeStatus::Added => SyncChangeStatus::Added,
        ChangeStatus::Modified => SyncChangeStatus::Modified,
        ChangeStatus::Deleted => SyncChangeStatus::Deleted,
        ChangeStatus::Renamed => SyncChangeStatus::Renamed,
        ChangeStatus::Copied => SyncChangeStatus::Copied,
        ChangeStatus::Unknown => SyncChangeStatus::Unknown,
    }
}

fn diff_to_wire(diff: smutje_sync::FileDiff) -> SyncFileDiff {
    SyncFileDiff {
        path: diff.path,
        status: status_to_wire(diff.status),
        patch: diff.patch,
        additions: diff.additions,
        deletions: diff.deletions,
        binary: diff.binary,
    }
}
