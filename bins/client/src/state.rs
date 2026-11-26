// SPDX-License-Identifier: AGPL-3.0-or-later
//! Serializable preferences and in-memory UI state.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use ewebsock::{WsReceiver, WsSender};
use poll_promise::Promise;
use serde::{Deserialize, Serialize};
use smutje_editor::{EditorStore, LineHighlights, VimEditor};
use smutje_protocol::{
    AuthSessionResponse, CodeLocation, CompletionItem, CreateProviderRequest, Device, DeviceId,
    EditorDiagnostic, FileTree, LoginProviderInfo, LoginStartResponse, McpServerSummary, ModelInfo,
    Project, ProjectId, ProviderApi, ProviderCredentialStatus, ProviderSummary,
    ProviderTestResponse, ReadFileResponse, Session, SessionId, SyncCheckpointResponse,
    SyncDiffResponse, SyncStatus, TerminalId, TerminalInfo, UpdateProviderCredentialRequest,
    UpdateProviderRequest,
};
use smutje_terminal::TerminalScreen;

use crate::{
    api::ApiResult,
    platform,
    router::LayoutClass,
    theme::{self, AccentSwatch, ThemeChoice},
};

/// Storage key for the small JSON blob persisted by eframe.
pub const STORAGE_KEY: &str = "smutje-client";

/// Geometry of the resizable chrome for one device class (SESSION-08,
/// `docs/ui-design.md` §2.3).
///
/// Sizes are *what the user last dragged to*; the two flags are *what they last
/// collapsed*. The pair is per class because §2.3's panels are per class: a
/// width dragged at Desktop must not decide what Compact or Phone open at.
///
/// Every field has a value from [`PanelPrefs::default`], and the container is
/// `#[serde(default)]`, so a blob that names only some of these keys keeps the
/// rest rather than failing to parse and dropping the stored token with it
/// (T-04-18).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelPrefs {
    /// Right context panel width, as last dragged to.
    pub right: f32,
    /// Bottom terminal height, as last dragged to.
    pub terminal: f32,
    /// Whether the right context panel is open, as last collapsed.
    pub right_open: bool,
    /// Whether the bottom terminal is open, as last collapsed.
    pub terminal_open: bool,
}

impl Default for PanelPrefs {
    fn default() -> Self {
        // The shipped behaviour: the context panel starts open and the terminal
        // starts closed.
        Self {
            right: theme::size::CONTEXT_PANEL,
            terminal: theme::size::TERMINAL_SESSION,
            right_open: true,
            terminal_open: false,
        }
    }
}

/// One [`PanelPrefs`] per device class (SESSION-08).
///
/// The class is the key because the layout class decides which panels are
/// mounted (D-30): Desktop, Compact and Phone each remember their own geometry,
/// and a partial `panels` object in an older blob fills the rest from
/// [`PanelPrefs::default`] (T-04-18).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PanelLayout {
    /// Wide layout: every panel is mounted.
    pub desktop: PanelPrefs,
    /// Narrow layout: the context panel collapses, the terminal stays.
    pub compact: PanelPrefs,
    /// Phone layout: the sidebar is not mounted and the terminal is a sheet.
    pub phone: PanelPrefs,
}

impl PanelLayout {
    /// The preferences for `class`.
    #[must_use]
    #[allow(
        dead_code,
        reason = "plan 07 reads the persisted geometry when it mounts the panels"
    )]
    pub fn get(&self, class: LayoutClass) -> PanelPrefs {
        match class {
            LayoutClass::Desktop => self.desktop,
            LayoutClass::Compact => self.compact,
            LayoutClass::Phone => self.phone,
        }
    }

    /// The preferences for `class`, mutably.
    #[allow(
        dead_code,
        reason = "plan 07 writes the observed geometry back through this"
    )]
    pub fn get_mut(&mut self, class: LayoutClass) -> &mut PanelPrefs {
        match class {
            LayoutClass::Desktop => &mut self.desktop,
            LayoutClass::Compact => &mut self.compact,
            LayoutClass::Phone => &mut self.phone,
        }
    }
}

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
    /// Accent swatch.
    ///
    /// Deserialized leniently: a blob from a build that names an unknown
    /// swatch degrades to the default instead of failing the whole blob and
    /// dropping the stored token with it (T-01-04).
    #[serde(default, deserialize_with = "deserialize_accent")]
    pub accent: AccentSwatch,
    /// Panel geometry per device class (SESSION-08).
    ///
    /// `#[serde(default)]` keeps a blob written before the field existed
    /// loading with its token, theme and everything else intact (T-04-18).
    #[serde(default)]
    pub panels: PanelLayout,
    /// Body font size.
    pub font_size: f32,
    /// Whether reasoning parts are expanded.
    pub show_reasoning: bool,
    /// Whether unchanged diff context is collapsed.
    pub compact_diffs: bool,
    /// Whether Vim key handling is enabled.
    pub vim_mode: bool,
    /// Whether this device offers itself as an executor (desktop only).
    #[serde(default)]
    pub act_as_executor: bool,
    /// Whether files are formatted before saving.
    pub format_on_save: bool,
    /// Whether editor diagnostics are requested.
    pub diagnostics_enabled: bool,
    /// Whether completion is requested.
    pub completion_enabled: bool,
    /// Terminal font size in points.
    pub terminal_font_size: f32,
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
            accent: AccentSwatch::Rust,
            panels: PanelLayout::default(),
            font_size: 13.0,
            show_reasoning: true,
            compact_diffs: true,
            vim_mode: false,
            act_as_executor: false,
            format_on_save: false,
            diagnostics_enabled: true,
            completion_enabled: true,
            terminal_font_size: 12.0,
            selected_project: None,
            selected_session: None,
        }
    }
}

/// The persisted accent swatch degrades to the default rather than failing
/// the whole blob when a build wrote a variant this build does not know
/// (T-01-04).
fn deserialize_accent<'de, D>(deserializer: D) -> Result<AccentSwatch, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(AccentSwatch::deserialize(deserializer).unwrap_or_default())
}

impl Persisted {
    /// The panel geometry for `class`.
    ///
    /// A delegation so a call site names one class and never reaches through
    /// two fields, and so the panel's `default_size` and its persisted value
    /// are read from the same place (SESSION-08).
    #[must_use]
    #[allow(
        dead_code,
        reason = "plan 07 reads the persisted geometry when it mounts the panels"
    )]
    pub fn panels(&self, class: LayoutClass) -> PanelPrefs {
        self.panels.get(class)
    }

    /// The panel geometry for `class`, mutably.
    #[allow(
        dead_code,
        reason = "plan 07 writes the observed geometry back through this"
    )]
    pub fn panels_mut(&mut self, class: LayoutClass) -> &mut PanelPrefs {
        self.panels.get_mut(class)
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
    /// Confirm a jj undo.
    ConfirmUndo,
    /// The component gallery from `docs/ui-design.md` §7.
    Gallery,
    /// The executor switcher from `docs/ui-design.md` §4.4.
    Executors,
}

/// Right context panel tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContextTab {
    /// File tree and editor.
    #[default]
    Files,
    /// Editable file tabs.
    Editor,
    /// Working-copy and live diffs.
    Diff,
    /// jj change log.
    Sync,
    /// The agent's todo list as a state snapshot rather than a stream row
    /// (`docs/ui-design.md` §4.1, D-41).
    Todo,
    /// The project's configured MCP servers and what the server reports about
    /// them. The same list backs focus mode's `LSP and MCP` section; nothing
    /// reports LSP, so that half stays `not reported`.
    Mcp,
}

impl ContextTab {
    /// Tab label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Files => "FILES",
            Self::Editor => "EDITOR",
            Self::Diff => "DIFF",
            Self::Sync => "JJ",
            Self::Todo => "TODO",
            Self::Mcp => "MCP",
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
    /// Editable files.
    Editor,
    /// Terminal.
    Terminal,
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
            Self::Editor => "Editor",
            Self::Terminal => "Terminal",
            Self::Diff => "Diff",
            Self::Sync => "jj",
        }
    }
}

/// Which view the bottom panel shows (SESSION-08, `docs/ui-design.md` §4.1).
///
/// §4.1 lists "Terminal · sandbox", "Problems 0" and "Debug". Terminal and
/// Problems exist here; **there is no `Debug` variant, on purpose**. There is no
/// debugger until spec Phase 8, and a tab that opens an empty pane is the lying
/// control this milestone's Out of Scope table rejects — so the absence is
/// recorded here rather than drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BottomTab {
    /// The session's terminal panel.
    #[default]
    Terminal,
    /// Diagnostics aggregated from the open editor tabs.
    Problems,
}

impl BottomTab {
    /// Tab label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Terminal => "Terminal",
            Self::Problems => "Problems",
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

/// Executor switcher state (`docs/ui-design.md` §4.4).
pub struct ExecutorsState {
    /// Executors the account can move the session to.
    pub items: Vec<smutje_protocol::ExecutorInfo>,
    /// Listing request in flight.
    pub pending: Option<Promise<ApiResult<Vec<smutje_protocol::ExecutorInfo>>>>,
    /// Move request in flight.
    pub move_pending: Option<Promise<ApiResult<smutje_protocol::Session>>>,
    /// Target highlighted in the dialog.
    pub selected: smutje_protocol::ExecutorTarget,
}

impl Default for ExecutorsState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            pending: None,
            move_pending: None,
            selected: smutje_protocol::ExecutorTarget::Server,
        }
    }
}

/// Jujutsu sync state for the selected project.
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

/// MCP server status for the selected project — one source for two surfaces.
///
/// The context panel's `MCP` tab and focus mode's `LSP and MCP` section both
/// read `servers`, so the two can never disagree about which servers exist or
/// what state they are in.
///
/// `attempted` is the "not loaded" vs "loaded and empty" seam: `servers` is
/// `None` until the first answer arrives (or when a request failed), while an
/// empty `Some(vec![])` means the server reported that the project configures
/// no MCP servers. The first is `not reported`; the second has its own
/// sentence. `attempted` also keeps the panel from spawning a request on every
/// frame.
#[derive(Default)]
pub struct McpState {
    /// Servers the server reported. `None` before the first answer.
    pub servers: Option<Vec<McpServerSummary>>,
    /// Listing request in flight, tagged with its project.
    pub pending: Option<Promise<(ProjectId, ApiResult<Vec<McpServerSummary>>)>>,
    /// Last transport error from the MCP route (not a server's own `failed`).
    pub error: Option<String>,
    /// Project this state belongs to.
    pub project: Option<ProjectId>,
    /// Whether a request was already issued for this project.
    pub attempted: bool,
}

impl McpState {
    /// Clears the list, any in-flight request and the project tag.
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
    /// This device's executor role.
    Executor,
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
            Self::Executor => "Executor",
            Self::Appearance => "Appearance",
            Self::Connection => "Connection",
        }
    }
}

/// The wire name of a provider's protocol, as the API spells it.
#[must_use]
pub const fn api_name(api: ProviderApi) -> &'static str {
    match api {
        ProviderApi::Openai => "openai",
        ProviderApi::Anthropic => "anthropic",
    }
}

/// The trimmed value, or `None` when it is blank.
///
/// The one place a text field becomes an optional request field, so "blank"
/// means the same thing for a create and for a save.
fn nonempty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// The add-provider form.
///
/// Every field stays exactly as typed on a rejection, so the user can fix the
/// one value the server refused instead of retyping the whole form.
#[derive(Debug, Clone)]
pub struct AddProviderForm {
    /// Whether the form is open.
    pub open: bool,
    /// Stable provider id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Wire protocol the endpoint speaks.
    pub api: ProviderApi,
    /// Base URL of the API.
    pub base_url: String,
    /// API key; blank means the endpoint needs none.
    pub api_key: String,
    /// The last refusal, verbatim: a local rule's sentence or the server's own
    /// message. `None` until a submit is refused.
    pub error: Option<String>,
}

impl Default for AddProviderForm {
    fn default() -> Self {
        Self {
            open: false,
            id: String::new(),
            name: String::new(),
            // OpenAI-compatible is the larger family: Ollama, LM Studio, vLLM,
            // OpenRouter and most gateways all speak it.
            api: ProviderApi::Openai,
            base_url: String::new(),
            api_key: String::new(),
            error: None,
        }
    }
}

impl AddProviderForm {
    /// The `POST /api/v1/providers` body this form describes.
    ///
    /// Trimming and the "no key" case live here, not in the widget, so the
    /// request shape can be asserted without a frame.
    #[must_use]
    pub fn request(&self) -> CreateProviderRequest {
        CreateProviderRequest {
            id: self.id.trim().to_owned(),
            name: self.name.trim().to_owned(),
            api: self.api,
            base_url: self.base_url.trim().to_owned(),
            api_key: nonempty(&self.api_key),
        }
    }
}

/// The edit form for one `source: "user"` provider.
///
/// The key field is write-only and two-state on its own: blank means "leave the
/// stored key alone", anything else replaces it. Clearing a key is a separate,
/// explicit action ([`EditProviderForm::clear_key_request`]), never an empty
/// string smuggled through the field, so a blank form can never wipe a key the
/// user never touched.
#[derive(Debug, Clone, Default)]
pub struct EditProviderForm {
    /// Display name.
    pub name: String,
    /// Base URL.
    pub base_url: String,
    /// New key, still in the field. Never pre-filled from the server.
    pub api_key: String,
    /// Why the last save was refused, verbatim.
    pub error: Option<String>,
}

impl EditProviderForm {
    /// The `PATCH` body for a save.
    ///
    /// An untouched field is `None`, which serde omits: the server keeps the
    /// stored key. A typed value replaces it.
    #[must_use]
    pub fn update_request(&self) -> UpdateProviderRequest {
        UpdateProviderRequest {
            name: Some(self.name.trim().to_owned()),
            base_url: Some(self.base_url.trim().to_owned()),
            api_key: nonempty(&self.api_key),
        }
    }

    /// The `PATCH` body for the explicit "Clear key" action.
    ///
    /// An empty string, not an absent field: the contract reads `Some("")` as
    /// "remove the stored key" and `None` as "leave it alone".
    #[must_use]
    pub fn clear_key_request() -> UpdateProviderRequest {
        UpdateProviderRequest {
            name: None,
            base_url: None,
            api_key: Some(String::new()),
        }
    }
}

/// The inline "Set key" form for a server-managed provider.
///
/// The server owns such a row's id, name and existence, but the key and the
/// base-URL override are per user. Both fields are write-only on the wire: a
/// blank field is `None` and serde omits it, which the credentials endpoint
/// reads as "keep what is stored". Removing a stored key is therefore a
/// separate, explicit action, never an empty field.
#[derive(Debug, Clone, Default)]
pub struct CredentialForm {
    /// New key, still in the field. Never pre-filled from the server.
    pub api_key: String,
    /// Optional base URL override for this user.
    pub base_url: String,
    /// Why the last save was refused, verbatim.
    pub error: Option<String>,
}

impl CredentialForm {
    /// The `PUT /api/v1/providers/{id}/credentials` body this form describes.
    ///
    /// A blank key is `None`, which serde omits: the endpoint keeps the stored
    /// key. Only `DELETE …/credentials` removes one.
    #[must_use]
    pub fn request(&self) -> UpdateProviderCredentialRequest {
        UpdateProviderCredentialRequest {
            api_key: nonempty(&self.api_key),
            base_url: nonempty(&self.base_url),
        }
    }
}

/// The last connection test for one provider.
///
/// A failed test is an error, never a model count: `0 models` would claim the
/// endpoint answered with an empty list when it did not answer at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderTest {
    /// The endpoint listed its models.
    Ok {
        /// How many it advertised.
        models: u32,
    },
    /// It did not; the text is the server's or transport's message, verbatim.
    Failed {
        /// Why it failed.
        error: String,
    },
}

/// Which write an in-flight provider update is, for the right success toast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderUpdate {
    /// A form save.
    Edit,
    /// The explicit "Clear key" action.
    ClearKey,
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
    /// The add-provider form and its last refusal.
    pub add: AddProviderForm,
    /// Add request in flight.
    pub create_pending: Option<Promise<ApiResult<ProviderSummary>>>,
    /// Open edit forms, keyed by provider id. Absent means collapsed.
    pub edit: HashMap<String, EditProviderForm>,
    /// Saves and key clears in flight, keyed by provider id.
    pub update_pending: HashMap<String, (ProviderUpdate, Promise<ApiResult<ProviderSummary>>)>,
    /// Provider delete requests in flight.
    pub delete_pending: HashMap<String, Promise<ApiResult<()>>>,
    /// Provider awaiting the "this also deletes its stored key" confirmation.
    pub delete_confirm: Option<String>,
    /// Connection tests in flight, keyed by provider id.
    pub test_pending: HashMap<String, Promise<ApiResult<ProviderTestResponse>>>,
    /// Last connection-test result, keyed by provider id.
    pub test_results: HashMap<String, ProviderTest>,
    /// Inline "Set key" forms for server-managed rows, keyed by provider id.
    pub credential: HashMap<String, CredentialForm>,
    /// Credential saves in flight, keyed by provider id.
    pub credential_pending: HashMap<String, Promise<ApiResult<ProviderCredentialStatus>>>,
    /// Credential deletes in flight, keyed by provider id.
    pub credential_delete_pending: HashMap<String, Promise<ApiResult<()>>>,
    /// Row whose stored-key removal is awaiting confirmation.
    pub clear_credential_confirm: Option<String>,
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

/// Per-tab editor view data, kept next to the rope buffer in `EditorStore`.
pub struct EditorTabState {
    /// Project-relative path.
    pub path: String,
    /// Mirror string bound to the egui `TextEdit`.
    pub text: String,
    /// Diagnostics for this file.
    pub diagnostics: Vec<EditorDiagnostic>,
    /// Whether the agent changed this file on disk.
    pub stale: bool,
    /// Last disk contents, used for stale reloads and hunk accept/reject.
    pub disk_text: Option<String>,
    /// Character offset to focus after the next frame.
    pub pending_cursor: Option<usize>,
    /// Selected character range from the last frame.
    pub selection: Option<Range<usize>>,
    /// Last known caret character offset.
    pub caret: usize,
    /// Last known caret screen position, used to anchor popups.
    pub caret_pos: egui::Pos2,
    /// Time of the last edit, for diagnostics debounce.
    pub last_edit_at: f64,
    /// Whether diagnostics should be requested for the current text.
    pub diagnostics_due: bool,
    /// Cached syntax spans.
    pub highlights: Vec<LineHighlights>,
    /// Buffer version that produced `highlights`.
    pub highlights_version: u64,
}

impl EditorTabState {
    /// Creates tab state for a freshly loaded document.
    #[must_use]
    pub fn new(path: String, text: String) -> Self {
        Self {
            path,
            text,
            diagnostics: Vec::new(),
            stale: false,
            disk_text: None,
            pending_cursor: None,
            selection: None,
            caret: 0,
            caret_pos: egui::Pos2::ZERO,
            last_edit_at: -1.0,
            diagnostics_due: true,
            highlights: Vec::new(),
            highlights_version: u64::MAX,
        }
    }
}

/// A location popup kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocationKind {
    /// Go-to-definition results.
    Definition,
    /// Find-references results.
    References,
}

impl LocationKind {
    /// Popup title.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Definition => "Definitions",
            Self::References => "References",
        }
    }
}

/// Completion popup anchored at the caret.
pub struct CompletionPopup {
    /// File the completion belongs to.
    pub path: String,
    /// Candidates.
    pub items: Vec<CompletionItem>,
    /// Selected row.
    pub selected: usize,
    /// Screen anchor.
    pub anchor: egui::Pos2,
}

/// Definition/reference popup.
pub struct LocationsPopup {
    /// File the request came from.
    pub path: String,
    /// Kind of locations.
    pub kind: LocationKind,
    /// Results.
    pub locations: Vec<CodeLocation>,
}

/// Hover popup anchored at the caret.
pub struct HoverPopup {
    /// File the hover belongs to.
    pub path: String,
    /// Rendered hover text.
    pub text: String,
    /// Screen anchor.
    pub anchor: egui::Pos2,
}

/// In-flight completion request.
pub type CompletionTask = Promise<(
    String,
    usize,
    egui::Pos2,
    ApiResult<smutje_protocol::CompletionResponse>,
)>;

/// Editor state: open buffers, transient popups, and in-flight requests.
pub struct EditorState {
    /// Rope-backed open documents.
    pub store: EditorStore,
    /// Per-path UI state.
    pub tabs: HashMap<String, EditorTabState>,
    /// File finder visibility.
    pub finder_open: bool,
    /// File finder query.
    pub finder_query: String,
    /// File finder selection.
    pub finder_selected: usize,
    /// Flattened project paths used by the finder.
    pub finder_paths: Vec<String>,
    /// Completion popup.
    pub completion: Option<CompletionPopup>,
    /// Definition/reference popup.
    pub locations: Option<LocationsPopup>,
    /// Hover popup.
    pub hover: Option<HoverPopup>,
    /// Rename dialog target.
    pub rename_path: Option<String>,
    /// Rename dialog value.
    pub rename_value: String,
    /// Dirty close confirmation.
    pub close_confirm: Option<String>,
    /// Status/error line shown above the editor.
    pub message: Option<String>,
    /// Vim key state.
    pub vim: VimEditor,
    /// File reads for newly opened tabs.
    pub pending_read: HashMap<String, Promise<(String, ApiResult<ReadFileResponse>)>>,
    /// Save in flight, with the saved path.
    pub pending_save: Option<Promise<(String, ApiResult<smutje_protocol::WriteFileResponse>)>>,
    /// Diagnostics in flight, with path and buffer version.
    pub pending_diagnostics:
        HashMap<String, Promise<(String, u64, ApiResult<smutje_protocol::DiagnosticsResponse>)>>,
    /// Completion request in flight.
    pub pending_completion: Option<CompletionTask>,
    /// Hover request in flight.
    pub pending_hover: Option<
        Promise<(
            String,
            egui::Pos2,
            ApiResult<smutje_protocol::HoverResponse>,
        )>,
    >,
    /// Definition/reference request in flight.
    pub pending_locations: Option<
        Promise<(
            String,
            LocationKind,
            ApiResult<smutje_protocol::LocationsResponse>,
        )>,
    >,
    /// Rename workspace edit in flight.
    pub pending_rename:
        Option<Promise<(String, ApiResult<smutje_protocol::WorkspaceEditResponse>)>>,
    /// Format response in flight, with path and whether to save afterwards.
    pub pending_format: Option<Promise<(String, bool, ApiResult<smutje_protocol::FormatResponse>)>>,
    /// Edits waiting for a file to finish loading.
    pub pending_edits: HashMap<String, Vec<smutje_protocol::TextEdit>>,
    /// Disk contents read for stale files and hunks.
    pub disk_pending: HashMap<String, Promise<(String, ApiResult<ReadFileResponse>)>>,
    /// Files waiting for a disk reload after an agent edit.
    pub reload_pending: HashSet<String>,
    /// Location to focus after an asynchronously loaded file opens.
    pub pending_open_at: Option<(String, usize)>,
    /// Last live diff patch seen per path, to detect agent edits.
    pub seen_patches: HashMap<String, String>,
    /// Native tree-sitter highlighters, one per open tab.
    #[cfg(not(target_arch = "wasm32"))]
    pub highlighters: HashMap<String, smutje_editor::TreeSitterHighlighter>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorState {
    /// Creates an empty editor state.
    #[must_use]
    pub fn new() -> Self {
        Self {
            store: EditorStore::new(),
            tabs: HashMap::new(),
            finder_open: false,
            finder_query: String::new(),
            finder_selected: 0,
            finder_paths: Vec::new(),
            completion: None,
            locations: None,
            hover: None,
            rename_path: None,
            rename_value: String::new(),
            close_confirm: None,
            message: None,
            vim: VimEditor::new(),
            pending_read: HashMap::new(),
            pending_save: None,
            pending_diagnostics: HashMap::new(),
            pending_completion: None,
            pending_hover: None,
            pending_locations: None,
            pending_rename: None,
            pending_format: None,
            pending_edits: HashMap::new(),
            disk_pending: HashMap::new(),
            reload_pending: HashSet::new(),
            pending_open_at: None,
            seen_patches: HashMap::new(),
            #[cfg(not(target_arch = "wasm32"))]
            highlighters: HashMap::new(),
        }
    }

    /// Clears every open tab and pending request.
    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

/// State of one terminal socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TerminalLinkState {
    /// No socket yet.
    #[default]
    Idle,
    /// Connecting.
    Connecting,
    /// Socket open.
    Open,
    /// Waiting to reconnect.
    Retrying,
    /// Shell exited or socket closed.
    Closed,
    /// Fatal error.
    Failed,
}

impl TerminalLinkState {
    /// Short label for the panel.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Connecting => "connecting",
            Self::Open => "live",
            Self::Retrying => "reconnecting",
            Self::Closed => "closed",
            Self::Failed => "failed",
        }
    }
}

/// Per-terminal socket and screen state.
pub struct TerminalTabState {
    /// Server metadata.
    pub info: TerminalInfo,
    /// VT screen fed by output frames.
    pub screen: TerminalScreen,
    /// WebSocket sender.
    pub sender: Option<WsSender>,
    /// WebSocket receiver.
    pub receiver: Option<WsReceiver>,
    /// Connection state.
    pub link: TerminalLinkState,
    /// Last socket error.
    pub error: Option<String>,
    /// Retry deadline.
    pub retry_at: f64,
    /// Reconnect attempt count.
    pub attempt: u32,
    /// Replay cursor for the socket.
    pub after: u64,
    /// Current screen size.
    pub size: (u16, u16),
    /// Pending debounced resize.
    pub pending_size: Option<(u16, u16)>,
    /// Time the pending resize was first seen.
    pub pending_size_at: f64,
}

impl TerminalTabState {
    /// Creates a tab from server metadata.
    #[must_use]
    pub fn new(info: TerminalInfo) -> Self {
        let size = (info.cols.max(1), info.rows.max(1));
        Self {
            screen: TerminalScreen::new(size.0, size.1, 2000),
            info,
            sender: None,
            receiver: None,
            link: TerminalLinkState::Idle,
            error: None,
            retry_at: 0.0,
            attempt: 0,
            after: 0,
            size,
            pending_size: None,
            pending_size_at: 0.0,
        }
    }
}

/// Terminal panel state.
pub struct TerminalState {
    /// Whether the desktop bottom panel is open.
    pub open: bool,
    /// Terminals known for the selected project.
    pub terminals: Vec<TerminalInfo>,
    /// Per-terminal screen/socket state.
    pub tabs: HashMap<TerminalId, TerminalTabState>,
    /// Active terminal.
    pub active: Option<TerminalId>,
    /// Terminal list request in flight.
    pub list_pending: Option<Promise<(ProjectId, ApiResult<Vec<TerminalInfo>>)>>,
    /// Create request in flight.
    pub create_pending: Option<Promise<(ProjectId, ApiResult<TerminalInfo>)>>,
    /// Delete requests in flight.
    pub delete_pending: HashMap<TerminalId, Promise<(TerminalId, ApiResult<()>)>>,
    /// Last terminal error.
    pub message: Option<String>,
    /// Most recent viewport size, used when creating a terminal.
    pub last_size: (u16, u16),
}

impl Default for TerminalState {
    fn default() -> Self {
        Self::new()
    }
}

impl TerminalState {
    /// Creates an empty terminal state.
    #[must_use]
    pub fn new() -> Self {
        Self {
            open: false,
            terminals: Vec::new(),
            tabs: HashMap::new(),
            active: None,
            list_pending: None,
            create_pending: None,
            delete_pending: HashMap::new(),
            message: None,
            last_size: (80, 24),
        }
    }

    /// Clears terminals and sockets.
    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

/// One message written while the agent was busy (SESSION-05).
///
/// It has no timestamp on purpose: the queued line is live chrome, and the
/// delivered message carries its own meta line when it lands, so a stored time
/// would be a second, worse copy of the same fact.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QueuedMessage {
    /// The text the viewer wrote, trimmed.
    pub text: String,
    /// Who wrote it, from the one author fact this client owns.
    pub author: String,
    /// The device it was written on, when the client knows one.
    pub device: Option<String>,
}

/// The composer's per-session state: the draft, the queue, and the two facts
/// that decide whether the queue may move.
///
/// Kept in `ClientApp` (not `SessionState`) because a draft and a queue are
/// client-authored state that outlives a route, and neither is folded from a
/// server event (D-24's precedent).
#[derive(Debug, Clone, Default)]
pub struct SessionComposer {
    /// What the viewer typed, restored when they come back to this session.
    pub draft: String,
    /// Messages written while the agent was busy, oldest first.
    pub queue: Vec<QueuedMessage>,
    /// The `SessionState.checkpoints` value observed when the queue was last
    /// armed — on the first enqueue, and again after every flush.
    ///
    /// A later enqueue must not move this baseline, or the flush would wait for
    /// a turn that has already completed.
    pub armed_at: u32,
    /// The wall-clock deadline before which the flush must not try again,
    /// because the message just posted may still be starting a turn.
    ///
    /// Together with [`SessionComposer::armed_at`] this stops the second queued
    /// message being posted into the turn the first one started; the deadline
    /// is also what keeps that guard from wedging the queue when no turn starts
    /// at all (a project with no model configured still accepts the POST).
    pub awaiting_turn_until: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A blob written before the accent field existed still loads — the rest
    /// of the preferences survive and the accent is the default — and a blob
    /// carrying an unknown swatch degrades the same way (T-01-04).
    ///
    /// The same blob predates `panels`, so it also proves the panel geometry's
    /// `#[serde(default)]` keeps the stored token rather than failing the parse
    /// (T-04-18).
    #[test]
    fn legacy_settings_without_an_accent_load() {
        let legacy = r#"{
            "server_url": "https://example.invalid",
            "token": "tok-123",
            "theme": "light",
            "font_size": 14.0
        }"#;
        let persisted: Persisted = serde_json::from_str(legacy).expect("legacy blob loads");
        assert_eq!(persisted.token, "tok-123");
        assert_eq!(persisted.theme, ThemeChoice::Light);
        assert!((persisted.font_size - 14.0).abs() < 0.001);
        assert_eq!(persisted.accent, AccentSwatch::Rust);
        // No `panels` key at all: every class opens at the shipped geometry.
        assert!((persisted.panels.desktop.terminal - 168.0).abs() < 0.001);
        assert!((persisted.panels.compact.terminal - 168.0).abs() < 0.001);
        assert!((persisted.panels.phone.terminal - 168.0).abs() < 0.001);
        assert!(persisted.panels.desktop.right_open);

        let foreign = r#"{"token": "tok-123", "accent": "chartreuse"}"#;
        let persisted: Persisted = serde_json::from_str(foreign)
            .expect("an unknown swatch degrades instead of failing the blob");
        assert_eq!(persisted.token, "tok-123");
        assert_eq!(persisted.accent, AccentSwatch::Rust);
    }

    /// A blob that carries a *partial* `panels` object — one class, one field —
    /// loads with the omitted classes and fields defaulted instead of failing
    /// the whole blob and dropping the token (T-04-18).
    ///
    /// This is why `PanelPrefs` carries `#[serde(default)]` as a container: a
    /// container default fills each missing key from that struct's `Default`,
    /// which is where the 168 / 340 / open / closed values come from.
    #[test]
    fn a_blob_with_a_short_panels_object_loads() {
        let partial = r#"{
            "token": "tok-123",
            "theme": "light",
            "panels": { "desktop": { "right": 400.0 } }
        }"#;
        let persisted: Persisted =
            serde_json::from_str(partial).expect("a partial panels object degrades to defaults");
        assert_eq!(persisted.token, "tok-123");
        assert_eq!(persisted.theme, ThemeChoice::Light);
        assert!((persisted.panels.desktop.right - 400.0).abs() < 0.001);
        // The named class keeps the fields the object omitted.
        assert!((persisted.panels.desktop.terminal - 168.0).abs() < 0.001);
        assert!(persisted.panels.desktop.right_open);
        assert!(!persisted.panels.desktop.terminal_open);
        // The classes the object omitted entirely keep the defaults too.
        assert!((persisted.panels.compact.terminal - 168.0).abs() < 0.001);
        assert!((persisted.panels.phone.right - theme::size::CONTEXT_PANEL).abs() < 0.001);
    }

    /// Each class's geometry survives a restart independently.
    #[test]
    fn panel_prefs_round_trip_per_class() {
        let mut layout = PanelLayout::default();
        layout.get_mut(LayoutClass::Desktop).terminal = 181.0;
        layout.get_mut(LayoutClass::Compact).terminal = 142.0;
        layout.get_mut(LayoutClass::Phone).terminal = 120.0;

        let persisted = Persisted {
            panels: layout,
            ..Persisted::default()
        };
        let json = serde_json::to_string(&persisted).expect("serialize");
        let back: Persisted = serde_json::from_str(&json).expect("round trip");
        assert!((back.panels(LayoutClass::Desktop).terminal - 181.0).abs() < 0.001);
        assert!((back.panels(LayoutClass::Compact).terminal - 142.0).abs() < 0.001);
        assert!((back.panels(LayoutClass::Phone).terminal - 120.0).abs() < 0.001);
    }

    /// Mutating one class must not touch the other two: a `get_mut` that
    /// returned the same slot for every class would pass every other test.
    #[test]
    fn the_three_classes_are_distinct_prefs() {
        let mut layout = PanelLayout::default();
        layout.get_mut(LayoutClass::Desktop).right = 512.0;
        layout.get_mut(LayoutClass::Desktop).terminal_open = true;

        assert!((layout.get(LayoutClass::Desktop).right - 512.0).abs() < 0.001);
        assert!(layout.get(LayoutClass::Desktop).terminal_open);

        for untouched in [LayoutClass::Compact, LayoutClass::Phone] {
            assert!(
                (layout.get(untouched).right - theme::size::CONTEXT_PANEL).abs() < 0.001,
                "{untouched:?} must keep its own right-panel width"
            );
            assert!(
                !layout.get(untouched).terminal_open,
                "{untouched:?} must keep its own terminal flag"
            );
        }
    }

    /// The composer's data types carry no hidden state: a default composer is
    /// empty, unarmed and has no deadline, and a clone keeps them.
    #[test]
    fn the_composer_types_default_and_clone() {
        let composer = SessionComposer::default();
        assert!(composer.draft.is_empty());
        assert!(composer.queue.is_empty());
        assert_eq!(composer.armed_at, 0);
        assert_eq!(composer.awaiting_turn_until, None);

        let queued = QueuedMessage {
            text: "and add a changelog entry".to_owned(),
            author: "Jonas".to_owned(),
            device: Some("from phone".to_owned()),
        };
        let mut armed = SessionComposer {
            queue: vec![queued.clone()],
            armed_at: 7,
            awaiting_turn_until: Some(12.5),
            ..SessionComposer::default()
        };
        armed.draft = "half a thought".to_owned();
        let cloned = armed.clone();
        assert_eq!(cloned.queue, vec![queued]);
        assert_eq!(cloned.armed_at, 7);
        assert_eq!(cloned.awaiting_turn_until, Some(12.5));
        assert_eq!(cloned.draft, "half a thought");
    }

    /// The field round-trips through the blob so the chosen swatch survives a
    /// restart.
    #[test]
    fn the_accent_round_trips_through_the_blob() {
        for swatch in AccentSwatch::ALL {
            let persisted = Persisted {
                accent: swatch,
                ..Persisted::default()
            };
            let json = serde_json::to_string(&persisted).expect("serialize");
            let back: Persisted = serde_json::from_str(&json).expect("round trip");
            assert_eq!(back.accent, swatch);
        }
    }
}
