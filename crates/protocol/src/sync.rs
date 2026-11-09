// SPDX-License-Identifier: AGPL-3.0-or-later
//! Wire types for Jujutsu project sync.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Status of a changed file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncChangeStatus {
    /// File added.
    Added,
    /// File modified.
    Modified,
    /// File deleted.
    Deleted,
    /// File renamed.
    Renamed,
    /// File copied.
    Copied,
    /// Change this build does not classify.
    Unknown,
}

/// One entry in the project's jj change log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncChange {
    /// Stable jj change id.
    pub change_id: String,
    /// Commit id at the time of reading.
    pub commit_id: String,
    /// Commit description.
    pub description: String,
    /// Author name.
    pub author_name: String,
    /// Author email.
    pub author_email: String,
    /// Author timestamp.
    pub timestamp: DateTime<Utc>,
    /// Bookmarks pointing at this commit.
    #[serde(default)]
    pub bookmarks: Vec<String>,
    /// Whether the commit contains unresolved conflicts.
    #[serde(default)]
    pub conflicted: bool,
}

/// A conflict reported by jj.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncConflict {
    /// Project-relative path.
    pub path: String,
    /// Human readable detail from `jj resolve --list`.
    pub detail: String,
}

/// A file that exceeds the configured size limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncLargeFile {
    /// Project-relative path.
    pub path: String,
    /// Size in bytes.
    pub bytes: u64,
}

/// One file's diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncFileDiff {
    /// Project-relative path.
    pub path: String,
    /// Change status.
    pub status: SyncChangeStatus,
    /// Unified diff.
    pub patch: String,
    /// Added lines.
    #[serde(default)]
    pub additions: u32,
    /// Removed lines.
    #[serde(default)]
    pub deletions: u32,
    /// Whether the file is binary.
    #[serde(default)]
    pub binary: bool,
}

/// Sync state of a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncStatus {
    /// Whether the project has a jj repository yet.
    pub initialized: bool,
    /// Host path of the executor's working copy (development aid).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
    /// Remote URL of the authoritative repository (development aid).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    /// Bookmark that tracks agent work.
    pub bookmark: String,
    /// Current working-copy change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<SyncChange>,
    /// Recent changes, newest first.
    #[serde(default)]
    pub changes: Vec<SyncChange>,
    /// Unresolved conflicts.
    #[serde(default)]
    pub conflicts: Vec<SyncConflict>,
    /// Files above the configured size limit.
    #[serde(default)]
    pub large_files: Vec<SyncLargeFile>,
}

/// Request body for a manual checkpoint.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncCheckpointRequest {
    /// Checkpoint description. Omitted means a generated message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Result of a checkpoint or snapshot operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncCheckpointResponse {
    /// The checkpointed change.
    pub change: SyncChange,
    /// Conflicts present after the snapshot.
    #[serde(default)]
    pub conflicts: Vec<SyncConflict>,
    /// Whether the change was pushed to the authoritative remote.
    pub pushed: bool,
}

/// Response of `GET /api/v1/projects/{id}/sync/diff`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncDiffResponse {
    /// Current working-copy diff.
    #[serde(default)]
    pub files: Vec<SyncFileDiff>,
}
