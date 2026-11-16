// SPDX-License-Identifier: AGPL-3.0-or-later
//! An OpenAI-compatible mock model endpoint for end-to-end tests.
//!
//! Executors build their provider registry from stored credentials rather than
//! the server's `SMUTJE_MOCK_SCRIPT`, so a test that runs a real executor turn
//! needs a model endpoint it can reach over HTTP. This binary streams one
//! scripted reply through `POST /v1/chat/completions`, lists the model on
//! `GET /v1/models`, and counts the calls it served so a test can assert that
//! the executor did not answer the same message twice.
//!
//! Everything is configuration through the environment:
//!
//! | variable | default | meaning |
//! |---|---|---|
//! | `MOCK_LLM_BIND` | `127.0.0.1:19003` | listen address |
//! | `MOCK_LLM_MODEL` | `mock-model` | model id to advertise and answer for |
//! | `MOCK_LLM_REPLY` | `Ahoy from the mock model.` | assistant text; `{call}` becomes the 1-based call number |

use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use axum::{
    Json, Router,
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};

/// What the endpoint serves and where it listens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Address to bind, for example `127.0.0.1:19003`.
    pub bind: String,
    /// Model id advertised on `/v1/models` and accepted in requests.
    pub model: String,
    /// Assistant text returned for every completion.
    pub reply: String,
}

impl Config {
    /// Reads the configuration from the environment.
    #[must_use]
    pub fn from_env() -> Self {
        Self {
            bind: std::env::var("MOCK_LLM_BIND").unwrap_or_else(|_| "127.0.0.1:19003".to_owned()),
            model: std::env::var("MOCK_LLM_MODEL").unwrap_or_else(|_| "mock-model".to_owned()),
            reply: std::env::var("MOCK_LLM_REPLY")
                .unwrap_or_else(|_| "Ahoy from the mock model.".to_owned()),
        }
    }
}

/// Shared state behind the routes.
#[derive(Debug)]
pub struct MockLlm {
    model: String,
    reply: String,
    calls: AtomicU64,
}

impl MockLlm {
    /// Creates the endpoint state.
    #[must_use]
    pub fn new(model: impl Into<String>, reply: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            reply: reply.into(),
            calls: AtomicU64::new(0),
        }
    }

    /// How many completions have been served.
    #[must_use]
    pub fn calls(&self) -> u64 {
        self.calls.load(Ordering::Relaxed)
    }
}

/// Builds the router so tests can drive it without a socket.
pub fn router(state: Arc<MockLlm>) -> Router {
    Router::new()
        .route("/healthz", get(health))
        .route("/v1/models", get(models))
        .route("/v1/chat/completions", post(completions))
        .with_state(state)
}

/// Runs the endpoint until the process is stopped.
pub async fn serve(config: Config) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind(&config.bind).await?;
    let address = listener.local_addr()?;
    let state = Arc::new(MockLlm::new(config.model, config.reply));
    tracing::info!(%address, "mock model endpoint listening");
    axum::serve(listener, router(state)).await?;
    Ok(())
}

async fn health() -> &'static str {
    "ok"
}

async fn models(State(state): State<Arc<MockLlm>>) -> Json<Value> {
    Json(json!({
        "object": "list",
        "data": [{ "id": &state.model, "object": "model", "owned_by": "smutje" }],
    }))
}

async fn completions(State(state): State<Arc<MockLlm>>, Json(body): Json<Value>) -> Response {
    let call = state.calls.fetch_add(1, Ordering::Relaxed) + 1;
    let model = body
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or(&state.model)
        .to_owned();
    // The test reads this line to count model calls.
    eprintln!("mock-llm: completion #{call} model={model}");
    // `{call}` lets a test tell the first answer from the second.
    let reply = state.reply.replace("{call}", &call.to_string());
    let stream = completion_stream(&model, &reply);
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/event-stream"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        stream,
    )
        .into_response()
}

/// One scripted completion, as the server-sent-event body the OpenAI adapter
/// decodes: a role chunk, the reply in one or two deltas, a stop reason, usage,
/// and the terminator.
fn completion_stream(model: &str, reply: &str) -> String {
    let mut body = String::new();
    let chunk = |delta: Value, finish: Value| {
        json!({
            "id": "chatcmpl-mock",
            "object": "chat.completion.chunk",
            "created": 0,
            "model": model,
            "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }],
        })
    };

    push_event(
        &mut body,
        &chunk(json!({ "role": "assistant" }), Value::Null),
    );
    let split = reply
        .char_indices()
        .nth(reply.chars().count() / 2)
        .map_or(reply.len(), |(index, _)| index);
    if split == 0 {
        push_event(&mut body, &chunk(json!({ "content": reply }), Value::Null));
    } else {
        let (first, second) = reply.split_at(split);
        push_event(&mut body, &chunk(json!({ "content": first }), Value::Null));
        push_event(&mut body, &chunk(json!({ "content": second }), Value::Null));
    }
    push_event(
        &mut body,
        &chunk(json!({}), Value::String("stop".to_owned())),
    );
    push_event(
        &mut body,
        &json!({
            "id": "chatcmpl-mock",
            "object": "chat.completion.chunk",
            "created": 0,
            "model": model,
            "choices": [],
            "usage": {
                "prompt_tokens": 1,
                "completion_tokens": reply.chars().count().max(1),
                "total_tokens": reply.chars().count() + 1,
            },
        }),
    );
    body.push_str("data: [DONE]\n\n");
    body
}

fn push_event(body: &mut String, value: &Value) {
    body.push_str("data: ");
    body.push_str(&value.to_string());
    body.push_str("\n\n");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use http_body_util::BodyExt as _;
    use tower::ServiceExt as _;

    fn request(uri: &str) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"model":"mock-model","stream":true}"#))
            .unwrap()
    }

    /// The adapter joins the `data:` payloads; every one must be valid JSON so
    /// a single malformed line would fail the whole turn.
    async fn completion_text(app: Router) -> String {
        let response = app
            .clone()
            .oneshot(request("/v1/chat/completions"))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let body = String::from_utf8(body.to_vec()).unwrap();
        assert!(body.ends_with("data: [DONE]\n\n"), "{body}");
        let mut text = String::new();
        for line in body.lines().filter_map(|line| line.strip_prefix("data: ")) {
            if line == "[DONE]" {
                continue;
            }
            let value: Value = serde_json::from_str(line).expect("every data line is JSON");
            if let Some(content) = value["choices"][0]["delta"]["content"].as_str() {
                text.push_str(content);
            }
        }
        text
    }

    #[tokio::test]
    async fn the_stream_carries_the_configured_reply() {
        let state = Arc::new(MockLlm::new("mock-model", "Ahoy from the mock model."));
        let text = completion_text(router(Arc::clone(&state))).await;
        assert_eq!(text, "Ahoy from the mock model.");
        assert_eq!(state.calls(), 1);
    }

    #[tokio::test]
    async fn every_completion_is_counted() {
        let state = Arc::new(MockLlm::new("mock-model", "reply {call}"));
        let app = router(Arc::clone(&state));
        let _ = completion_text(app.clone()).await;
        let second = completion_text(app).await;
        assert_eq!(state.calls(), 2);
        assert_eq!(second, "reply 2", "the call number is substituted");
    }

    #[tokio::test]
    async fn the_model_is_listed() {
        let state = Arc::new(MockLlm::new("mock-model", "hi"));
        let response = router(state)
            .oneshot(
                Request::builder()
                    .uri("/v1/models")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let value: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["data"][0]["id"], "mock-model");
    }
}
