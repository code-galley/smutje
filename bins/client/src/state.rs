// SPDX-License-Identifier: AGPL-3.0-or-later
//! Serializable preferences and in-memory UI state.

use std::collections::{HashMap, HashSet};

use poll_promise::Promise;
use serde::{Deserialize, Serialize};
use smutje_protocol::{
    AuthSessionResponse, Device, DeviceId, FileTree, LoginProviderInfo, LoginStartResponse,
    ModelInfo, Project, ProjectId, ProviderCredentialStatus, ProviderSummary, ReadFileResponse,
    Session, SessionId, SyncCheckpointResponse, SyncDiffResponse, SyncStatus,
};

use crate::{api::ApiResult, platform, theme::ThemeChoice};

/// Storage key for the small JSON blob persisted by eframe.
pub const STORAGE_KEY: &str = "smutje-client";

/// Preferences and last selection persisted on every platform.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Persisted {
    /// Base URL of the server.
    pub server_url: String,
    /// Access token.
    pub token: String,
    /// Refresh token, kept for a future automatic refresh.
    pub refresh_token: String,
    /// Device name used when registering this client.
    pub device_name: String,
    /// Theme selection.
    pub theme: ThemeChoice,
    /// Body font size.
    pub font_size: f32,
    /// Whether reasoning parts are expanded.
    pub show_reasoning: bool,
    /// Whether unchanged diff context is collapsed.
    pub compact_diffs: bool,
    /// Last selected project.
    pub selected_project: Option<ProjectId>,
    /// Last selected session.
    pub selected_session: Option<SessionId>,
}

impl Default for Persisted {
    fn default() -> Self {
        Self {
            server_url: platform::default_server_url(),
            token: String::new(),
            refresh_token: String::new(),
            device_name: platform::default_device_name(),
            theme: ThemeChoice::Dark,
            font_size: 13.0,
            show_reasoning: true,
            compact_diffs: true,
            selected_project: None,
            selected_session: None,
        }
    }
}

/// Connection state shown in the status bar and login screen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ConnectionState {
    /// Not checked yet.
    #[default]
    Unknown,
    /// A health check or login request is in flight.
    Checking,
    /// The last request succeeded.
    Online,
    /// The last request could not reach the server.
    Offline(String),
}

/// Severity of a toast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    /// Neutral information.
    Info,
    /// Action succeeded.
    Success,
    /// Action failed.
    Error,
}

/// One transient message in the top-right corner.
#[derive(Debug, Clone)]
pub struct Toast {
    /// Message text.
    pub text: String,
    /// Severity.
    pub kind: ToastKind,
    /// Absolute egui time at which the toast disappears.
    pub expires: f64,
}

/// Modal dialog currently open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dialog {
    /// No dialog.
    #[default]
    None,
    /// Create a project.
    CreateProject,
    /// Create a session.
    NewSession,
    /// Settings.
    Settings,
    /// Confirm a jj undo.
    ConfirmUndo,
}

/// Right context panel tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContextTab {
    /// File tree and viewer.
    #[default]
    Files,
    /// Working-copy and live diffs.
    Diff,
    /// jj change log.
    Sync,
}

impl ContextTab {
    /// Tab label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Files => "FILES",
            Self::Diff => "DIFF",
            Self::Sync => "JJ",
        }
    }
}

/// Bottom tab on narrow screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MobileTab {
    /// Projects and sessions.
    Sessions,
    /// Chat.
    #[default]
    Chat,
    /// File tree.
    Files,
    /// Diff view.
    Diff,
    /// jj log.
    Sync,
}

impl MobileTab {
    /// Tab label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sessions => "Sessions",
            Self::Chat => "Chat",
            Self::Files => "Files",
            Self::Diff => "Diff",
            Self::Sync => "jj",
        }
    }
}

/// Login screen state.
pub struct LoginState {
    /// Editable server URL.
    pub server_input: String,
    /// Editable bearer token.
    pub token_input: String,
    /// Whether the token is visible.
    pub show_token: bool,
    /// AT Protocol handle.
    pub at_handle: String,
    /// Device name sent during login.
    pub device_name: String,
    /// Last error.
    pub error: Option<String>,
    /// Last notice, for example "continue in your browser".
    pub notice: Option<String>,
    /// Configured login providers.
    pub providers: Vec<LoginProviderInfo>,
    /// Providers request in flight.
    pub providers_pending: Option<Promise<ApiResult<Vec<LoginProviderInfo>>>>,
    /// Provider discovery error.
    pub providers_error: Option<String>,
    /// Login start request in flight.
    pub start_pending: Option<Promise<ApiResult<LoginStartResponse>>>,
    /// Login code exchange in flight.
    pub exchange_pending: Option<Promise<ApiResult<AuthSessionResponse>>>,
    /// A login action is in progress.
    pub busy: bool,
}

impl Default for LoginState {
    fn default() -> Self {
        Self {
            server_input: platform::default_server_url(),
            token_input: String::new(),
            show_token: false,
            at_handle: String::new(),
            device_name: platform::default_device_name(),
            error: None,
            notice: None,
            providers: Vec::new(),
            providers_pending: None,
            providers_error: None,
            start_pending: None,
            exchange_pending: None,
            busy: false,
        }
    }
}

/// Create-project form.
#[derive(Default)]
pub struct NewProjectForm {
    /// Project name.
    pub name: String,
    /// Optional description.
    pub description: String,
    /// Optional Git URL to import.
    pub git_url: String,
    /// Create request in flight.
    pub pending: Option<Promise<ApiResult<Project>>>,
}

/// Create-session form.
#[derive(Default)]
pub struct NewSessionForm {
    /// Optional title.
    pub title: String,
    /// Selected model, if the user picked one.
    pub model: Option<String>,
    /// Create request in flight.
    pub pending: Option<Promise<ApiResult<Session>>>,
}

/// File tree and viewer state for the selected project.
#[derive(Default)]
pub struct FilesState {
    /// Root directory listing.
    pub root: Option<FileTree>,
    /// Root request in flight.
    pub root_pending: Option<Promise<(ProjectId, ApiResult<FileTree>)>>,
    /// Lazily loaded directories keyed by path.
    pub dirs: HashMap<String, FileTree>,
    /// Directory requests in flight.
    pub dir_pending: HashMap<String, Promise<(ProjectId, String, ApiResult<FileTree>)>>,
    /// Expanded directory paths.
    pub expanded: HashSet<String>,
    /// Selected file path.
    pub selected: Option<String>,
    /// Loaded file contents.
    pub file: Option<ReadFileResponse>,
    /// File request in flight.
    pub file_pending: Option<Promise<(ProjectId, String, ApiResult<ReadFileResponse>)>>,
    /// Last file/tree error.
    pub error: Option<String>,
}

impl FilesState {
    /// Clears all tree and file state.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Action requested from the jj panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncActionKind {
    /// Create a checkpoint and push.
    Checkpoint,
    /// Fetch from the authoritative remote.
    Fetch,
    /// Undo the last jj operation.
    Undo,
}

impl SyncActionKind {
    /// Label used in toasts.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Checkpoint => "checkpoint",
            Self::Fetch => "fetch",
            Self::Undo => "undo",
        }
    }
}

/// In-flight jj action, tagged with the project it belongs to.
pub type SyncActionTask = Promise<(
    ProjectId,
    SyncActionKind,
    ApiResult<Option<SyncCheckpointResponse>>,
)>;

/// jj panel state for the selected project.
#[derive(Default)]
pub struct SyncState {
    /// Sync status.
    pub status: Option<SyncStatus>,
    /// Status request in flight.
    pub status_pending: Option<Promise<(ProjectId, ApiResult<SyncStatus>)>>,
    /// Working-copy diff.
    pub diff: Option<SyncDiffResponse>,
    /// Diff request in flight.
    pub diff_pending: Option<Promise<(ProjectId, ApiResult<SyncDiffResponse>)>>,
    /// Action request in flight.
    pub action: Option<SyncActionTask>,
    /// Optional checkpoint description.
    pub checkpoint_message: String,
    /// Whether the undo confirmation is open.
    pub confirm_undo: bool,
    /// Last error from the sync endpoint.
    pub error: Option<String>,
    /// Project this state belongs to.
    pub project: Option<ProjectId>,
    /// Whether a status request was already attempted for this project.
    pub attempted_status: bool,
    /// Whether a diff request was already attempted for this project.
    pub attempted_diff: bool,
}

impl SyncState {
    /// Clears all sync state.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Settings category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsCategory {
    /// Account and devices.
    #[default]
    Account,
    /// Providers and models.
    Providers,
    /// Theme and typography.
    Appearance,
    /// Server and token.
    Connection,
}

impl SettingsCategory {
    /// Category label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Account => "Account & devices",
            Self::Providers => "Providers & models",
            Self::Appearance => "Appearance",
            Self::Connection => "Connection",
        }
    }
}

/// Editable credential form for one provider.
#[derive(Debug, Clone, Default)]
pub struct CredentialForm {
    /// New API key; never pre-filled with the saved key.
    pub api_key: String,
    /// Base URL override.
    pub base_url: String,
    /// Whether the key is visible.
    pub show_key: bool,
}

/// Settings dialog state.
#[derive(Default)]
pub struct SettingsState {
    /// Selected category.
    pub category: SettingsCategory,
    /// Provider list.
    pub providers: Option<Vec<ProviderSummary>>,
    /// Provider request in flight.
    pub providers_pending: Option<Promise<ApiResult<Vec<ProviderSummary>>>>,
    /// Model list.
    pub models: Option<Vec<ModelInfo>>,
    /// Model request in flight.
    pub models_pending: Option<Promise<ApiResult<Vec<ModelInfo>>>>,
    /// Device list.
    pub devices: Option<Vec<Device>>,
    /// Device request in flight.
    pub devices_pending: Option<Promise<ApiResult<Vec<Device>>>>,
    /// Revoke requests in flight.
    pub revoke_pending: HashMap<DeviceId, Promise<ApiResult<()>>>,
    /// Device awaiting revoke confirmation.
    pub revoke_confirm: Option<DeviceId>,
    /// Credential forms keyed by provider id.
    pub credential: HashMap<String, CredentialForm>,
    /// Credential save requests in flight.
    pub credential_pending: HashMap<String, Promise<ApiResult<ProviderCredentialStatus>>>,
    /// Credential delete requests in flight.
    pub delete_pending: HashMap<String, Promise<ApiResult<()>>>,
    /// Provider awaiting credential deletion confirmation.
    pub delete_confirm: Option<String>,
    /// Filter text for the category list.
    pub search: String,
}

/// Command palette state.
#[derive(Debug, Default)]
pub struct PaletteState {
    /// Whether the palette is visible.
    pub open: bool,
    /// Filter query.
    pub query: String,
    /// Selected row.
    pub selected: usize,
    /// Whether the query field should take focus on the next frame.
    pub focus: bool,
}

impl PaletteState {
    /// Opens the palette with a fresh query.
    pub fn open_fresh(&mut self) {
        self.open = true;
        self.query.clear();
        self.selected = 0;
        self.focus = true;
    }
}
