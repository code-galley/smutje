// SPDX-License-Identifier: AGPL-3.0-or-later
//! HTTP client for the Smutje server.
//!
//! Every request is async; callers wrap them in a [`poll_promise::Promise`] so
//! the immediate-mode UI never blocks. The same code runs natively (reqwest
//! with rustls) and in the browser (reqwest's `fetch` backend). Authentication
//! is a bearer token, except for the public login/health routes.

use reqwest::{RequestBuilder, Response, StatusCode};
use serde::{Serialize, de::DeserializeOwned};
use smutje_protocol::{
    AtProtoLoginStartRequest, AuthExchangeRequest, AuthSessionResponse, CompletionResponse,
    CreateProjectRequest, CreateProviderRequest, CreateSessionRequest, CreateTerminalRequest,
    DeviceId, DeviceList, DiagnosticsRequest, DiagnosticsResponse, ErrorResponse, FileTree,
    FormatRequest, FormatResponse, HealthResponse, HoverResponse, ListMessagesQuery,
    ListSessionsQuery, LocationsResponse, LoginProviderList, LoginStartResponse,
    LspPositionRequest, McpServerList, McpServerSummary, MeResponse, Message, MessageList,
    ModelList, OidcLoginStartRequest, PermissionDecision, PermissionResponseRequest,
    PostMessageRequest, PostMessageResponse, Project, ProjectId, ProjectList,
    ProviderCredentialStatus, ProviderList, ProviderSummary, ProviderTestResponse,
    ReadFileResponse, RenameRequest, Session, SessionId, SessionList, SyncCheckpointRequest,
    SyncCheckpointResponse, SyncDiffResponse, SyncStatus, TerminalId, TerminalInfo,
    UpdateProviderCredentialRequest, UpdateProviderRequest, UpdateSessionRequest,
    WorkspaceEditResponse, WriteFileRequest, WriteFileResponse,
};

/// Base URL used when the user has not configured one.
pub const DEFAULT_SERVER: &str = "http://127.0.0.1:8080";

/// Normalizes a user-entered server address.
#[must_use]
pub fn normalize_base(input: &str) -> String {
    let trimmed = input.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        DEFAULT_SERVER.to_owned()
    } else if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_owned()
    } else {
        format!("http://{trimmed}")
    }
}

/// Returns whether the address can be used by the HTTP client.
#[must_use]
pub fn is_valid_base(input: &str) -> bool {
    let normalized = normalize_base(input);
    normalized.starts_with("http://") || normalized.starts_with("https://")
}

/// A failed API request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    /// Human readable explanation, never containing a token.
    pub message: String,
    /// HTTP status when the server answered.
    pub status: Option<u16>,
}

impl ApiError {
    /// Builds a transport-level error.
    #[must_use]
    pub fn network(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: None,
        }
    }

    /// Builds an error from an unexpected payload.
    #[must_use]
    pub fn decode(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            status: None,
        }
    }

    /// Whether the server rejected the token.
    #[must_use]
    pub fn is_unauthorized(&self) -> bool {
        self.status == Some(StatusCode::UNAUTHORIZED.as_u16())
    }

    /// Whether the server says the addressed resource does not exist.
    #[must_use]
    pub fn is_not_found(&self) -> bool {
        self.status == Some(StatusCode::NOT_FOUND.as_u16())
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.status {
            Some(status) => write!(formatter, "{} (HTTP {status})", self.message),
            None => formatter.write_str(&self.message),
        }
    }
}

/// Result of an API call.
pub type ApiResult<T> = Result<T, ApiError>;

/// What `POST /api/v1/sessions/{id}/cancel` achieved.
///
/// The route returns `204` when it signalled a server-executed turn and `409`
/// when there was none. Both are success for the caller's desired end state,
/// but only the first actually stopped something, so the distinction stays
/// visible instead of collapsing into `()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelOutcome {
    /// The server signalled its running turn.
    Stopped,
    /// No turn was running on the server (or it is device-executed).
    AlreadyEnded,
}

/// HTTP API client.
#[derive(Debug, Clone)]
pub struct Api {
    /// Normalized base URL.
    pub base: String,
    /// Bearer token, empty when not logged in.
    pub token: String,
    /// Shared HTTP client.
    http: reqwest::Client,
}

impl Api {
    /// Creates a client for a base URL and bearer token.
    #[must_use]
    pub fn new(base: &str, token: &str) -> Self {
        Self {
            base: normalize_base(base),
            token: token.to_owned(),
            http: reqwest::Client::new(),
        }
    }

    /// `GET /healthz`
    pub async fn health(&self) -> ApiResult<HealthResponse> {
        let response = self
            .http
            .get(self.path("/healthz"))
            .send()
            .await
            .map_err(network)?;
        decode(response).await
    }

    /// `GET /api/v1/auth/providers`
    pub async fn login_providers(&self) -> ApiResult<Vec<smutje_protocol::LoginProviderInfo>> {
        let response = self
            .http
            .get(self.path("/api/v1/auth/providers"))
            .send()
            .await
            .map_err(network)?;
        let list: LoginProviderList = decode(response).await?;
        Ok(list.items)
    }

    /// `POST /api/v1/auth/oidc/{provider}/start`
    pub async fn oidc_start(
        &self,
        provider: &str,
        request: &OidcLoginStartRequest,
    ) -> ApiResult<LoginStartResponse> {
        let response = self
            .http
            .post(self.path(&format!("/api/v1/auth/oidc/{provider}/start")))
            .json(request)
            .send()
            .await
            .map_err(network)?;
        decode(response).await
    }

    /// `POST /api/v1/auth/atproto/start`
    pub async fn atproto_start(
        &self,
        request: &AtProtoLoginStartRequest,
    ) -> ApiResult<LoginStartResponse> {
        let response = self
            .http
            .post(self.path("/api/v1/auth/atproto/start"))
            .json(request)
            .send()
            .await
            .map_err(network)?;
        decode(response).await
    }

    /// `POST /api/v1/auth/exchange`
    pub async fn exchange(&self, code: &str) -> ApiResult<AuthSessionResponse> {
        let response = self
            .http
            .post(self.path("/api/v1/auth/exchange"))
            .json(&AuthExchangeRequest {
                code: code.to_owned(),
            })
            .send()
            .await
            .map_err(network)?;
        decode(response).await
    }

    /// `POST /api/v1/auth/logout`
    pub async fn logout(&self) -> ApiResult<()> {
        let response = self
            .auth(self.http.post(self.path("/api/v1/auth/logout")))
            .send()
            .await
            .map_err(network)?;
        let _ = check(response).await?;
        Ok(())
    }

    /// `GET /api/v1/auth/me`
    pub async fn me(&self) -> ApiResult<MeResponse> {
        self.get_json("/api/v1/auth/me").await
    }

    /// `GET /api/v1/devices`
    pub async fn devices(&self) -> ApiResult<Vec<smutje_protocol::Device>> {
        let list: DeviceList = self.get_json("/api/v1/devices").await?;
        Ok(list.items)
    }

    /// `DELETE /api/v1/devices/{id}`
    pub async fn revoke_device(&self, device: DeviceId) -> ApiResult<()> {
        self.delete(&format!("/api/v1/devices/{device}")).await
    }

    /// `GET /api/v1/projects`
    pub async fn projects(&self) -> ApiResult<Vec<Project>> {
        let list: ProjectList = self.get_json("/api/v1/projects").await?;
        Ok(list.items)
    }

    /// `POST /api/v1/projects`
    pub async fn create_project(&self, request: &CreateProjectRequest) -> ApiResult<Project> {
        self.post_json("/api/v1/projects", request).await
    }

    /// `GET /api/v1/sessions?project_id=`
    pub async fn sessions(&self, project: ProjectId) -> ApiResult<Vec<Session>> {
        let query = ListSessionsQuery {
            project_id: Some(project),
        };
        let response = self
            .auth(self.http.get(self.path("/api/v1/sessions")).query(&query))
            .send()
            .await
            .map_err(network)?;
        let list: SessionList = decode(response).await?;
        Ok(list.items)
    }

    /// `POST /api/v1/sessions`
    pub async fn create_session(&self, request: &CreateSessionRequest) -> ApiResult<Session> {
        self.post_json("/api/v1/sessions", request).await
    }

    /// `GET /api/v1/sessions/{id}/messages`
    pub async fn messages(&self, session: SessionId, limit: u32) -> ApiResult<Vec<Message>> {
        let query = ListMessagesQuery { limit: Some(limit) };
        let response = self
            .auth(
                self.http
                    .get(self.path(&format!("/api/v1/sessions/{session}/messages")))
                    .query(&query),
            )
            .send()
            .await
            .map_err(network)?;
        let list: MessageList = decode(response).await?;
        Ok(list.items)
    }

    /// `POST /api/v1/sessions/{id}/messages`
    pub async fn post_message(
        &self,
        session: SessionId,
        text: &str,
    ) -> ApiResult<PostMessageResponse> {
        let request = PostMessageRequest {
            text: text.to_owned(),
            role: smutje_protocol::MessageRole::User,
            author: None,
        };
        self.post_json(&format!("/api/v1/sessions/{session}/messages"), &request)
            .await
    }

    /// `POST /api/v1/sessions/{id}/cancel`
    ///
    /// Stops a server-executed turn cooperatively. `409 Conflict` means no turn
    /// was running, which is the caller's desired end state already; anything
    /// else is an ordinary error. A device-executed turn lives in the client's
    /// executor, not in the server's `active_turns`, so it also answers `409`
    /// here — the caller must cancel that one locally instead.
    pub async fn cancel_session(&self, session: SessionId) -> ApiResult<CancelOutcome> {
        let response = self
            .auth(
                self.http
                    .post(self.path(&format!("/api/v1/sessions/{session}/cancel"))),
            )
            .send()
            .await
            .map_err(network)?;
        if response.status() == StatusCode::CONFLICT {
            return Ok(CancelOutcome::AlreadyEnded);
        }
        let _ = check(response).await?;
        Ok(CancelOutcome::Stopped)
    }

    /// `PATCH /api/v1/sessions/{id}`
    ///
    /// The body is an [`UpdateSessionRequest`] rather than a hand-built map:
    /// its `model` is double-optional, so "leave it alone", "clear it back to
    /// the server default" and "set it" are three distinct bodies. The server
    /// returns the updated row, which the caller folds into its state — the
    /// write is what happened, not what was asked for.
    pub async fn patch_session(
        &self,
        session: SessionId,
        request: &UpdateSessionRequest,
    ) -> ApiResult<Session> {
        self.patch_json(&format!("/api/v1/sessions/{session}"), request)
            .await
    }

    /// `POST /api/v1/sessions/{id}/permissions/{request_id}`
    pub async fn respond_permission(
        &self,
        session: SessionId,
        request_id: &str,
        decision: PermissionDecision,
    ) -> ApiResult<()> {
        let request = PermissionResponseRequest { decision };
        let response = self
            .auth(
                self.http
                    .post(self.path(&format!(
                        "/api/v1/sessions/{session}/permissions/{request_id}"
                    )))
                    .json(&request),
            )
            .send()
            .await
            .map_err(network)?;
        let _ = check(response).await?;
        Ok(())
    }

    /// `GET /api/v1/projects/{id}/tree?path=`
    pub async fn tree(&self, project: ProjectId, path: &str) -> ApiResult<FileTree> {
        let response = self
            .auth(
                self.http
                    .get(self.path(&format!("/api/v1/projects/{project}/tree")))
                    .query(&[("path", path)]),
            )
            .send()
            .await
            .map_err(network)?;
        decode(response).await
    }

    /// `GET /api/v1/projects/{id}/files?path=`
    pub async fn read_file(&self, project: ProjectId, path: &str) -> ApiResult<ReadFileResponse> {
        let response = self
            .auth(
                self.http
                    .get(self.path(&format!("/api/v1/projects/{project}/files")))
                    .query(&[("path", path)]),
            )
            .send()
            .await
            .map_err(network)?;
        decode(response).await
    }

    /// `PUT /api/v1/projects/{id}/files?path=`
    pub async fn write_file(
        &self,
        project: ProjectId,
        path: &str,
        content: &str,
    ) -> ApiResult<WriteFileResponse> {
        let response = self
            .auth(
                self.http
                    .put(self.path(&format!("/api/v1/projects/{project}/files")))
                    .query(&[("path", path)])
                    .json(&WriteFileRequest {
                        content: content.to_owned(),
                    }),
            )
            .send()
            .await
            .map_err(network)?;
        decode(response).await
    }

    /// `POST /api/v1/projects/{id}/lsp/completion`
    pub async fn lsp_completion(
        &self,
        project: ProjectId,
        request: &LspPositionRequest,
    ) -> ApiResult<CompletionResponse> {
        self.post_json(
            &format!("/api/v1/projects/{project}/lsp/completion"),
            request,
        )
        .await
    }

    /// `POST /api/v1/projects/{id}/lsp/hover`
    pub async fn lsp_hover(
        &self,
        project: ProjectId,
        request: &LspPositionRequest,
    ) -> ApiResult<HoverResponse> {
        self.post_json(&format!("/api/v1/projects/{project}/lsp/hover"), request)
            .await
    }

    /// `POST /api/v1/projects/{id}/lsp/definition`
    pub async fn lsp_definition(
        &self,
        project: ProjectId,
        request: &LspPositionRequest,
    ) -> ApiResult<LocationsResponse> {
        self.post_json(
            &format!("/api/v1/projects/{project}/lsp/definition"),
            request,
        )
        .await
    }

    /// `POST /api/v1/projects/{id}/lsp/references`
    pub async fn lsp_references(
        &self,
        project: ProjectId,
        request: &LspPositionRequest,
    ) -> ApiResult<LocationsResponse> {
        self.post_json(
            &format!("/api/v1/projects/{project}/lsp/references"),
            request,
        )
        .await
    }

    /// `POST /api/v1/projects/{id}/lsp/rename`
    pub async fn lsp_rename(
        &self,
        project: ProjectId,
        request: &RenameRequest,
    ) -> ApiResult<WorkspaceEditResponse> {
        self.post_json(&format!("/api/v1/projects/{project}/lsp/rename"), request)
            .await
    }

    /// `POST /api/v1/projects/{id}/lsp/format`
    pub async fn lsp_format(
        &self,
        project: ProjectId,
        request: &FormatRequest,
    ) -> ApiResult<FormatResponse> {
        self.post_json(&format!("/api/v1/projects/{project}/lsp/format"), request)
            .await
    }

    /// `POST /api/v1/projects/{id}/lsp/diagnostics`
    pub async fn lsp_diagnostics(
        &self,
        project: ProjectId,
        request: &DiagnosticsRequest,
    ) -> ApiResult<DiagnosticsResponse> {
        self.post_json(
            &format!("/api/v1/projects/{project}/lsp/diagnostics"),
            request,
        )
        .await
    }

    /// `GET /api/v1/projects/{id}/terminals`
    pub async fn terminals(&self, project: ProjectId) -> ApiResult<Vec<TerminalInfo>> {
        let response = self
            .auth(
                self.http
                    .get(self.path(&format!("/api/v1/projects/{project}/terminals"))),
            )
            .send()
            .await
            .map_err(network)?;
        let list: smutje_protocol::TerminalList = decode(response).await?;
        Ok(list.items)
    }

    /// `POST /api/v1/projects/{id}/terminals`
    pub async fn create_terminal(
        &self,
        project: ProjectId,
        request: &CreateTerminalRequest,
    ) -> ApiResult<TerminalInfo> {
        self.post_json(&format!("/api/v1/projects/{project}/terminals"), request)
            .await
    }

    /// `DELETE /api/v1/projects/{id}/terminals/{terminal_id}`
    pub async fn delete_terminal(&self, project: ProjectId, terminal: TerminalId) -> ApiResult<()> {
        self.delete(&format!("/api/v1/projects/{project}/terminals/{terminal}"))
            .await
    }

    /// `GET /api/v1/projects/{id}/sync`
    pub async fn sync_status(&self, project: ProjectId) -> ApiResult<SyncStatus> {
        self.get_json(&format!("/api/v1/projects/{project}/sync"))
            .await
    }

    /// `POST /api/v1/projects/{id}/sync/checkpoint`
    pub async fn sync_checkpoint(
        &self,
        project: ProjectId,
        message: Option<String>,
    ) -> ApiResult<SyncCheckpointResponse> {
        let request = SyncCheckpointRequest { message };
        self.post_json(
            &format!("/api/v1/projects/{project}/sync/checkpoint"),
            &request,
        )
        .await
    }

    /// `POST /api/v1/projects/{id}/sync/fetch`
    pub async fn sync_fetch(&self, project: ProjectId) -> ApiResult<()> {
        let response = self
            .auth(
                self.http
                    .post(self.path(&format!("/api/v1/projects/{project}/sync/fetch"))),
            )
            .send()
            .await
            .map_err(network)?;
        let _ = check(response).await?;
        Ok(())
    }

    /// `POST /api/v1/projects/{id}/sync/undo`
    pub async fn sync_undo(&self, project: ProjectId) -> ApiResult<()> {
        let response = self
            .auth(
                self.http
                    .post(self.path(&format!("/api/v1/projects/{project}/sync/undo"))),
            )
            .send()
            .await
            .map_err(network)?;
        let _ = check(response).await?;
        Ok(())
    }

    /// `GET /api/v1/projects/{id}/sync/diff`
    pub async fn sync_diff(&self, project: ProjectId) -> ApiResult<SyncDiffResponse> {
        self.get_json(&format!("/api/v1/projects/{project}/sync/diff"))
            .await
    }

    /// `GET /api/v1/providers`
    pub async fn providers(&self) -> ApiResult<Vec<ProviderSummary>> {
        let list: ProviderList = self.get_json("/api/v1/providers").await?;
        Ok(list.items)
    }

    /// `GET /api/v1/executors`
    pub async fn executors(&self) -> ApiResult<Vec<smutje_protocol::ExecutorInfo>> {
        let list: smutje_protocol::ExecutorList = self.get_json("/api/v1/executors").await?;
        Ok(list.items)
    }

    /// `POST /api/v1/sessions/{id}/executor`
    pub async fn set_session_executor(
        &self,
        session: SessionId,
        target: smutje_protocol::ExecutorTarget,
    ) -> ApiResult<smutje_protocol::Session> {
        self.post_json(
            &format!("/api/v1/sessions/{session}/executor"),
            &smutje_protocol::SetSessionExecutorRequest { target },
        )
        .await
    }

    /// `POST /api/v1/executors/register`
    ///
    /// Only the desktop build acts as an executor; the wasm build never calls
    /// this, which is why the executor methods are native-only.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn register_executor(
        &self,
        request: &smutje_protocol::RegisterExecutorRequest,
    ) -> ApiResult<smutje_protocol::ExecutorHeartbeatResponse> {
        self.post_json("/api/v1/executors/register", request).await
    }

    /// `POST /api/v1/executors/heartbeat`
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn executor_heartbeat(
        &self,
        request: &smutje_protocol::ExecutorHeartbeatRequest,
    ) -> ApiResult<smutje_protocol::ExecutorHeartbeatResponse> {
        self.post_json("/api/v1/executors/heartbeat", request).await
    }

    /// `GET /api/v1/executors/secrets`
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn executor_secrets(&self) -> ApiResult<smutje_protocol::ExecutorSecrets> {
        self.get_json("/api/v1/executors/secrets").await
    }

    /// `POST /api/v1/executors/sessions/{id}/messages`
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn executor_append_message(
        &self,
        session: SessionId,
        request: &smutje_protocol::ExecutorAppendMessageRequest,
    ) -> ApiResult<smutje_protocol::Message> {
        self.post_json(
            &format!("/api/v1/executors/sessions/{session}/messages"),
            request,
        )
        .await
    }

    /// `PATCH /api/v1/executors/messages/{id}`
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn executor_update_message(
        &self,
        message: smutje_protocol::MessageId,
        request: &smutje_protocol::ExecutorUpdateMessageRequest,
    ) -> ApiResult<smutje_protocol::Message> {
        self.patch_json(&format!("/api/v1/executors/messages/{message}"), request)
            .await
    }

    /// `POST /api/v1/executors/sessions/{id}/events`
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn executor_append_event(
        &self,
        session: SessionId,
        request: &smutje_protocol::ExecutorAppendEventRequest,
    ) -> ApiResult<smutje_protocol::Event> {
        self.post_json(
            &format!("/api/v1/executors/sessions/{session}/events"),
            request,
        )
        .await
    }

    /// `PATCH /api/v1/executors/sessions/{id}/status`
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn executor_set_status(
        &self,
        session: SessionId,
        request: &smutje_protocol::ExecutorSetStatusRequest,
    ) -> ApiResult<smutje_protocol::Session> {
        self.patch_json(
            &format!("/api/v1/executors/sessions/{session}/status"),
            request,
        )
        .await
    }

    /// `POST /api/v1/executors/sessions/{id}/permission`
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn executor_permission(
        &self,
        session: SessionId,
        request: &smutje_protocol::ExecutorPermissionRequest,
    ) -> ApiResult<smutje_protocol::ExecutorPermissionResponse> {
        self.post_json(
            &format!("/api/v1/executors/sessions/{session}/permission"),
            request,
        )
        .await
    }

    /// `GET /api/v1/models`
    pub async fn models(&self) -> ApiResult<Vec<smutje_protocol::ModelInfo>> {
        let list: ModelList = self.get_json("/api/v1/models").await?;
        Ok(list.items)
    }

    /// `GET /api/v1/projects/{id}/mcp`
    pub async fn mcp_servers(&self, project: ProjectId) -> ApiResult<Vec<McpServerSummary>> {
        let list: McpServerList = self
            .get_json(&format!("/api/v1/projects/{project}/mcp"))
            .await?;
        Ok(list.items)
    }

    /// `POST /api/v1/providers`
    ///
    /// The protocol request omits `api_key` when it is `None`, so an endpoint
    /// that needs no key (Ollama, LM Studio) sends no key field at all.
    pub async fn create_provider(
        &self,
        request: &CreateProviderRequest,
    ) -> ApiResult<ProviderSummary> {
        self.post_json("/api/v1/providers", request).await
    }

    /// `PATCH /api/v1/providers/{id}`
    ///
    /// An absent field is unchanged, so the protocol request's `Option`s are
    /// what makes the key write-only: omitted keeps it, `Some("")` clears it.
    pub async fn update_provider(
        &self,
        provider: &str,
        request: &UpdateProviderRequest,
    ) -> ApiResult<ProviderSummary> {
        self.patch_json(&format!("/api/v1/providers/{provider}"), request)
            .await
    }

    /// `DELETE /api/v1/providers/{id}`
    pub async fn delete_provider(&self, provider: &str) -> ApiResult<()> {
        self.delete(&format!("/api/v1/providers/{provider}")).await
    }

    /// `POST /api/v1/providers/{id}/test`
    ///
    /// No request body: the endpoint tests the provider the path names.
    pub async fn test_provider(&self, provider: &str) -> ApiResult<ProviderTestResponse> {
        let response = self
            .auth(
                self.http
                    .post(self.path(&format!("/api/v1/providers/{provider}/test"))),
            )
            .send()
            .await
            .map_err(network)?;
        decode(response).await
    }

    /// `PUT /api/v1/providers/{id}/credentials`
    ///
    /// The per-user key and base-URL override for a provider the server
    /// defines. Both fields are omitted when absent, which the endpoint reads
    /// as "keep the stored value"; this route never renames or deletes a row.
    pub async fn put_provider_credentials(
        &self,
        provider: &str,
        request: &UpdateProviderCredentialRequest,
    ) -> ApiResult<ProviderCredentialStatus> {
        let response = self
            .auth(
                self.http
                    .put(self.path(&format!("/api/v1/providers/{provider}/credentials")))
                    .json(request),
            )
            .send()
            .await
            .map_err(network)?;
        decode(response).await
    }

    /// `DELETE /api/v1/providers/{id}/credentials`
    ///
    /// Removes this user's stored key and base-URL override. The provider row
    /// itself is untouched.
    pub async fn delete_provider_credentials(&self, provider: &str) -> ApiResult<()> {
        self.delete(&format!("/api/v1/providers/{provider}/credentials"))
            .await
    }

    async fn get_json<T: DeserializeOwned>(&self, path: &str) -> ApiResult<T> {
        let response = self
            .auth(self.http.get(self.path(path)))
            .send()
            .await
            .map_err(network)?;
        decode(response).await
    }

    async fn post_json<T: DeserializeOwned, B: Serialize + ?Sized>(
        &self,
        path: &str,
        body: &B,
    ) -> ApiResult<T> {
        let response = self
            .auth(self.http.post(self.path(path)).json(body))
            .send()
            .await
            .map_err(network)?;
        decode(response).await
    }

    async fn patch_json<T: DeserializeOwned, B: Serialize + ?Sized>(
        &self,
        path: &str,
        body: &B,
    ) -> ApiResult<T> {
        let response = self
            .auth(self.http.patch(self.path(path)).json(body))
            .send()
            .await
            .map_err(network)?;
        decode(response).await
    }

    async fn delete(&self, path: &str) -> ApiResult<()> {
        let response = self
            .auth(self.http.delete(self.path(path)))
            .send()
            .await
            .map_err(network)?;
        let _ = check(response).await?;
        Ok(())
    }

    fn auth(&self, request: RequestBuilder) -> RequestBuilder {
        if self.token.is_empty() {
            request
        } else {
            request.bearer_auth(&self.token)
        }
    }

    fn path(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }
}

fn network(error: reqwest::Error) -> ApiError {
    let message = error.to_string();
    #[cfg(not(target_arch = "wasm32"))]
    let message = if error.is_connect() {
        format!("could not connect to the server: {message}")
    } else {
        message
    };
    ApiError::network(message)
}

async fn check(response: Response) -> ApiResult<Response> {
    if response.status().is_success() {
        return Ok(response);
    }
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    let message = serde_json::from_str::<ErrorResponse>(&body)
        .map(|error| error.message)
        .ok()
        .filter(|message| !message.trim().is_empty())
        .unwrap_or_else(|| {
            if body.trim().is_empty() {
                format!("request failed with HTTP {}", status.as_u16())
            } else {
                body
            }
        });
    Err(ApiError {
        message,
        status: Some(status.as_u16()),
    })
}

async fn decode<T: DeserializeOwned>(response: Response) -> ApiResult<T> {
    let response = check(response).await?;
    response
        .json::<T>()
        .await
        .map_err(|error| ApiError::decode(format!("unexpected server response: {error}")))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    use super::*;

    /// A one-request HTTP server. Returns its base URL and the join handle.
    fn serve_once(
        status_line: &'static str,
        body: &'static str,
    ) -> (String, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind a local port");
        let address = listener.local_addr().expect("read the local address");
        let handle = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().expect("accept the request");
            let mut buffer = [0_u8; 4096];
            let _ = socket.read(&mut buffer);
            let response = format!(
                "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket
                .write_all(response.as_bytes())
                .expect("write the response");
        });
        (format!("http://{address}"), handle)
    }

    fn session() -> SessionId {
        SessionId::from_uuid(uuid::Uuid::from_u128(1))
    }

    fn block_on(
        future: impl std::future::Future<Output = ApiResult<CancelOutcome>>,
    ) -> ApiResult<CancelOutcome> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("build a test runtime")
            .block_on(future)
    }

    #[test]
    fn cancel_session_accepts_no_content() {
        let (base, server) = serve_once("204 No Content", "");
        let result = block_on(Api::new(&base, "token").cancel_session(session()));
        server.join().expect("the test server thread panicked");
        assert_eq!(
            result,
            Ok(CancelOutcome::Stopped),
            "204 must report a stopped turn: {result:?}"
        );
    }

    #[test]
    fn cancel_session_treats_conflict_as_already_stopped() {
        let (base, server) = serve_once(
            "409 Conflict",
            r#"{"code":"no_turn","message":"no agent turn is running for this session"}"#,
        );
        let result = block_on(Api::new(&base, "token").cancel_session(session()));
        server.join().expect("the test server thread panicked");
        assert_eq!(
            result,
            Ok(CancelOutcome::AlreadyEnded),
            "409 means nothing was signalled and the caller must say so: {result:?}"
        );
    }
}
