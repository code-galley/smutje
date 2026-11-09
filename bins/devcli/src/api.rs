// SPDX-License-Identifier: AGPL-3.0-or-later
//! Authenticated REST client for the Smutje server.

use anyhow::{Context, Result, bail};
use reqwest::{Client, RequestBuilder, StatusCode};
use smutje_protocol::{
    CreateProjectRequest, CreateSessionRequest, ErrorResponse, MessageRole, PostMessageRequest,
    PostMessageResponse, Project, ProjectId, Session, SessionId,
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
        let body = CreateProjectRequest {
            name: name.to_owned(),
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

fn describe_error(status: StatusCode, body: &str) -> String {
    match serde_json::from_str::<ErrorResponse>(body) {
        Ok(error) => format!(
            "request failed with {status}: {}: {}",
            error.code, error.message
        ),
        Err(_) => format!("request failed with {status}: {body}"),
    }
}
