// SPDX-License-Identifier: AGPL-3.0-or-later
//! Authenticated REST client for the Smutje server.

use anyhow::{Context, Result, bail};
use reqwest::{Client, RequestBuilder, StatusCode};
use smutje_protocol::{
    CreateProjectRequest, CreateSessionRequest, ErrorResponse, MessageRole, PermissionDecision,
    PermissionResponseRequest, PostMessageRequest, PostMessageResponse, Project, ProjectId,
    ReadFileResponse, Session, SessionId, WriteFileRequest, WriteFileResponse,
};

/// Minimal REST client for the endpoints the dev CLI needs.
pub struct ApiClient {
    http: Client,
    base: String,
    token: String,
}

impl ApiClient {
    /// Creates a client for the given REST base URL and bearer token.
    pub fn new(base: impl Into<String>, token: impl Into<String>) -> Result<Self> {
        let http = Client::builder().build().context("building HTTP client")?;
        Ok(Self {
            http,
            base: base.into(),
            token: token.into(),
        })
    }

    /// `POST /api/v1/projects`
    pub async fn create_project(&self, name: &str, description: Option<&str>) -> Result<Project> {
        self.create_project_with_git(name, description, None).await
    }

    /// `POST /api/v1/projects` with an optional Git URL to import.
    pub async fn create_project_with_git(
        &self,
        name: &str,
        description: Option<&str>,
        git_url: Option<&str>,
    ) -> Result<Project> {
        let body = CreateProjectRequest {
            name: name.to_owned(),
            git_url: git_url.map(str::to_owned),
            description: description.map(str::to_owned),
            sandbox_image: None,
        };
        let text = self
            .send(
                self.http
                    .post(self.endpoint("/api/v1/projects"))
                    .json(&body),
            )
            .await?;
        serde_json::from_str(&text).with_context(|| format!("decoding project response: {text}"))
    }

    /// `POST /api/v1/sessions`
    pub async fn create_session(
        &self,
        project_id: ProjectId,
        title: Option<&str>,
    ) -> Result<Session> {
        let body = CreateSessionRequest {
            project_id,
            title: title.map(str::to_owned),
            agent: None,
            model: None,
        };
        let text = self
            .send(
                self.http
                    .post(self.endpoint("/api/v1/sessions"))
                    .json(&body),
            )
            .await?;
        serde_json::from_str(&text).with_context(|| format!("decoding session response: {text}"))
    }

    /// `POST /api/v1/sessions/{id}/messages`
    pub async fn post_message(
        &self,
        session_id: SessionId,
        text: &str,
    ) -> Result<PostMessageResponse> {
        let body = PostMessageRequest {
            text: text.to_owned(),
            role: MessageRole::User,
            author: None,
        };
        let path = format!("/api/v1/sessions/{session_id}/messages");
        let text = self
            .send(self.http.post(self.endpoint(&path)).json(&body))
            .await?;
        serde_json::from_str(&text)
            .with_context(|| format!("decoding posted-message response: {text}"))
    }

    /// `PUT /api/v1/projects/{id}/files?path=...`
    pub async fn write_file(
        &self,
        project_id: ProjectId,
        path: &str,
        content: &str,
    ) -> Result<WriteFileResponse> {
        let url = format!(
            "{}/api/v1/projects/{project_id}/files?path={}",
            self.base,
            urlencode(path)
        );
        let text = self
            .send(self.http.put(url).json(&WriteFileRequest {
                content: content.to_string(),
            }))
            .await?;
        serde_json::from_str(&text).with_context(|| format!("decoding write-file response: {text}"))
    }

    /// `GET /api/v1/projects/{id}/files?path=...`
    pub async fn read_file(&self, project_id: ProjectId, path: &str) -> Result<ReadFileResponse> {
        let url = format!(
            "{}/api/v1/projects/{project_id}/files?path={}",
            self.base,
            urlencode(path)
        );
        let text = self.send(self.http.get(url)).await?;
        serde_json::from_str(&text).with_context(|| format!("decoding read-file response: {text}"))
    }

    /// `POST /api/v1/sessions/{id}/permissions/{request_id}`
    pub async fn answer_permission(
        &self,
        session_id: SessionId,
        request_id: &str,
        decision: PermissionDecision,
    ) -> Result<()> {
        let url = format!(
            "{}/api/v1/sessions/{session_id}/permissions/{}",
            self.base,
            urlencode(request_id)
        );
        self.send(
            self.http
                .post(url)
                .json(&PermissionResponseRequest { decision }),
        )
        .await?;
        Ok(())
    }

    /// `POST /api/v1/projects/{id}/terminals`
    pub async fn create_terminal(
        &self,
        project_id: ProjectId,
        cols: u16,
        rows: u16,
    ) -> Result<smutje_protocol::TerminalInfo> {
        let body = smutje_protocol::CreateTerminalRequest {
            session_id: None,
            title: Some("devcli".to_string()),
            cols,
            rows,
        };
        let text = self
            .send(
                self.http
                    .post(self.endpoint(&format!("/api/v1/projects/{project_id}/terminals")))
                    .json(&body),
            )
            .await?;
        serde_json::from_str(&text).context("decoding terminal response")
    }

    /// `DELETE /api/v1/projects/{id}/terminals/{terminal_id}`
    pub async fn delete_terminal(
        &self,
        project_id: ProjectId,
        terminal_id: smutje_protocol::TerminalId,
    ) -> Result<()> {
        self.send(self.http.delete(self.endpoint(&format!(
            "/api/v1/projects/{project_id}/terminals/{terminal_id}"
        ))))
        .await?;
        Ok(())
    }

    /// `GET /api/v1/projects/{id}/sync`
    pub async fn sync_status(&self, project_id: ProjectId) -> Result<serde_json::Value> {
        let text = self
            .send(
                self.http
                    .get(self.endpoint(&format!("/api/v1/projects/{project_id}/sync"))),
            )
            .await?;
        serde_json::from_str(&text).context("decoding sync status")
    }

    /// `POST /api/v1/projects/{id}/sync/snapshot`
    pub async fn sync_snapshot(&self, project_id: ProjectId) -> Result<serde_json::Value> {
        let text = self
            .send(
                self.http
                    .post(self.endpoint(&format!("/api/v1/projects/{project_id}/sync/snapshot"))),
            )
            .await?;
        serde_json::from_str(&text).context("decoding sync snapshot")
    }

    /// `POST /api/v1/projects/{id}/sync/checkpoint`
    pub async fn sync_checkpoint(
        &self,
        project_id: ProjectId,
        message: Option<&str>,
    ) -> Result<serde_json::Value> {
        let body = serde_json::json!({ "message": message });
        let text = self
            .send(
                self.http
                    .post(self.endpoint(&format!("/api/v1/projects/{project_id}/sync/checkpoint")))
                    .json(&body),
            )
            .await?;
        serde_json::from_str(&text).context("decoding sync checkpoint")
    }

    /// `POST /api/v1/projects/{id}/sync/fetch`
    pub async fn sync_fetch(&self, project_id: ProjectId) -> Result<()> {
        self.send(
            self.http
                .post(self.endpoint(&format!("/api/v1/projects/{project_id}/sync/fetch"))),
        )
        .await?;
        Ok(())
    }

    /// `GET /api/v1/projects/{id}/sync/diff`
    pub async fn sync_diff(&self, project_id: ProjectId) -> Result<serde_json::Value> {
        let text = self
            .send(
                self.http
                    .get(self.endpoint(&format!("/api/v1/projects/{project_id}/sync/diff"))),
            )
            .await?;
        serde_json::from_str(&text).context("decoding sync diff")
    }

    /// `POST /api/v1/projects/{id}/sync/undo`
    pub async fn sync_undo(&self, project_id: ProjectId) -> Result<()> {
        self.send(
            self.http
                .post(self.endpoint(&format!("/api/v1/projects/{project_id}/sync/undo"))),
        )
        .await?;
        Ok(())
    }

    fn endpoint(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    async fn send(&self, request: RequestBuilder) -> Result<String> {
        let response = request
            .bearer_auth(&self.token)
            .send()
            .await
            .context("sending request to the server")?;
        let status = response.status();
        let body = response.text().await.context("reading response body")?;
        if !status.is_success() {
            bail!("{}", describe_error(status, &body));
        }
        Ok(body)
    }
}

fn urlencode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn describe_error(status: StatusCode, body: &str) -> String {
    match serde_json::from_str::<ErrorResponse>(body) {
        Ok(error) => format!(
            "request failed with {status}: {}: {}",
            error.code, error.message
        ),
        Err(_) => format!("request failed with {status}: {body}"),
    }
}
