// SPDX-License-Identifier: AGPL-3.0-or-later
//! OpenAI-compatible chat completions adapter.

use std::collections::BTreeMap;

use async_trait::async_trait;
use futures_util::StreamExt;
use serde_json::{Map, Value, json};
use smutje_protocol::{ModelInfo, TokenUsage};

use crate::{
    ChatRequest, ChatRole, ContentPart, FinishReason, Provider, ProviderError, ProviderStream,
    StreamEvent, ToolCall, ToolDefinition, compute_cost, default_context_window, sse::SseDecoder,
};

/// Default base URL used by the Ollama preset.
pub const OLLAMA_DEFAULT_BASE_URL: &str = "http://localhost:11434/v1";

/// How the API key is sent to an OpenAI-compatible endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AuthStyle {
    /// `Authorization: Bearer <key>`.
    #[default]
    Bearer,
    /// A custom header, for example `api-key` for Azure OpenAI.
    ApiKeyHeader(String),
    /// No authentication header (for example a local Ollama server).
    None,
}

/// Configuration for an OpenAI-compatible provider.
#[derive(Debug, Clone)]
pub struct OpenAiCompatConfig {
    /// Stable provider id.
    pub id: String,
    /// Human-readable provider name.
    pub name: String,
    /// API base URL, including any version path such as `/v1`.
    pub base_url: String,
    /// API key, when the endpoint requires one.
    pub api_key: Option<String>,
    /// How the API key is sent.
    pub auth: AuthStyle,
    /// Additional request headers.
    pub headers: BTreeMap<String, String>,
    /// Model metadata advertised without a network call.
    pub models: Vec<ModelInfo>,
    /// Extra top-level JSON fields merged into the request body.
    pub extra_body: serde_json::Map<String, serde_json::Value>,
}

/// An OpenAI-compatible chat completions provider.
#[derive(Clone)]
pub struct OpenAiCompatibleProvider {
    config: OpenAiCompatConfig,
    client: reqwest::Client,
}

impl OpenAiCompatibleProvider {
    /// Creates a provider from configuration.
    pub fn new(mut config: OpenAiCompatConfig) -> Result<Self, ProviderError> {
        if config.id.trim().is_empty() {
            return Err(ProviderError::Config(
                "provider id must not be empty".to_string(),
            ));
        }
        let base_url = config.base_url.trim().trim_end_matches('/').to_string();
        if base_url.is_empty() {
            return Err(ProviderError::Config(
                "base_url must not be empty".to_string(),
            ));
        }
        config.base_url = base_url;

        let context_window = default_context_window(&config.id);
        for model in &mut config.models {
            if model.context_window == 0 {
                model.context_window = context_window;
            }
        }

        let client = reqwest::Client::builder().build()?;
        Ok(Self { config, client })
    }

    /// Returns the provider configuration.
    #[must_use]
    pub fn config(&self) -> &OpenAiCompatConfig {
        &self.config
    }

    fn endpoint(&self, path: &str) -> String {
        format!("{}/{}", self.config.base_url.trim_end_matches('/'), path)
    }

    async fn fetch_models(&self) -> Result<Vec<ModelInfo>, ProviderError> {
        let request = apply_auth(&self.config, self.client.get(self.endpoint("models")));
        let response = request.send().await?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(ProviderError::Status {
                status: status.as_u16(),
                body: truncate_body(body),
            });
        }
        let value: Value = response.json().await?;
        Ok(parse_model_list(
            &self.config.id,
            &value,
            &self.config.models,
        ))
    }
}

#[async_trait]
impl Provider for OpenAiCompatibleProvider {
    fn id(&self) -> &str {
        &self.config.id
    }

    fn name(&self) -> &str {
        &self.config.name
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ProviderError> {
        match self.fetch_models().await {
            Ok(models) if !models.is_empty() => Ok(models),
            Ok(_) if !self.config.models.is_empty() => Ok(self.config.models.clone()),
            Ok(_) => Ok(Vec::new()),
            Err(error) if !self.config.models.is_empty() => {
                tracing::warn!(
                    provider = self.config.id,
                    %error,
                    "falling back to configured models"
                );
                Ok(self.config.models.clone())
            }
            Err(error) => Err(error),
        }
    }

    fn stream(&self, request: ChatRequest) -> ProviderStream {
        let client = self.client.clone();
        let config = self.config.clone();
        let body = build_request(&config, &request);
        let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
        let cost = config
            .models
            .iter()
            .find(|model| model.id == request.model)
            .and_then(|model| model.cost);

        Box::pin(async_stream::stream! {
            let response = match apply_auth(&config, client.post(url).json(&body)).send().await {
                Ok(response) => response,
                Err(error) => {
                    yield Err(ProviderError::Http(error));
                    return;
                }
            };
            let status = response.status();
            if !status.is_success() {
                let body = response.text().await.unwrap_or_default();
                yield Err(ProviderError::Status {
                    status: status.as_u16(),
                    body: truncate_body(body),
                });
                return;
            }

            let mut accumulator = ChunkAccumulator::new(cost);
            let mut decoder = SseDecoder::new();
            let mut bytes = response.bytes_stream();
            let mut done = false;

            while let Some(item) = bytes.next().await {
                let chunk = match item {
                    Ok(chunk) => chunk,
                    Err(error) => {
                        yield Err(ProviderError::Http(error));
                        return;
                    }
                };
                for event in decoder.push(&chunk) {
                    match decode_sse_data(&event.data, &mut accumulator) {
                        Ok(Some(events)) => {
                            for event in events {
                                yield Ok(event);
                            }
                        }
                        Ok(None) => {
                            done = true;
                            break;
                        }
                        Err(error) => {
                            yield Err(error);
                            return;
                        }
                    }
                }
                if done {
                    break;
                }
            }

            if !done {
                for event in decoder.finish() {
                    match decode_sse_data(&event.data, &mut accumulator) {
                        Ok(Some(events)) => {
                            for event in events {
                                yield Ok(event);
                            }
                        }
                        Ok(None) => {
                            break;
                        }
                        Err(error) => {
                            yield Err(error);
                            return;
                        }
                    }
                }
            }

            match accumulator.finish() {
                Ok(events) => {
                    for event in events {
                        yield Ok(event);
                    }
                }
                Err(error) => yield Err(error),
            }
        })
    }
}

fn apply_auth(
    config: &OpenAiCompatConfig,
    mut request: reqwest::RequestBuilder,
) -> reqwest::RequestBuilder {
    match &config.auth {
        AuthStyle::Bearer => {
            if let Some(key) = &config.api_key {
                request = request.bearer_auth(key);
            }
        }
        AuthStyle::ApiKeyHeader(header) => {
            if let Some(key) = &config.api_key {
                request = request.header(header.as_str(), key.as_str());
            }
        }
        AuthStyle::None => {}
    }
    for (name, value) in &config.headers {
        request = request.header(name.as_str(), value.as_str());
    }
    request
}

fn truncate_body(body: String) -> String {
    const LIMIT: usize = 2048;
    if body.chars().count() <= LIMIT {
        body
    } else {
        let mut truncated: String = body.chars().take(LIMIT).collect();
        truncated.push_str("...");
        truncated
    }
}

fn decode_sse_data(
    data: &str,
    accumulator: &mut ChunkAccumulator,
) -> Result<Option<Vec<StreamEvent>>, ProviderError> {
    let data = data.trim();
    if data.is_empty() {
        return Ok(Some(Vec::new()));
    }
    if data == "[DONE]" {
        return Ok(None);
    }
    let value: Value = serde_json::from_str(data)
        .map_err(|error| ProviderError::Decode(format!("invalid JSON in SSE data: {error}")))?;
    accumulator.push_chunk(&value).map(Some)
}

/// Builds the OpenAI-compatible JSON body for a request.
#[must_use]
pub fn build_request(config: &OpenAiCompatConfig, request: &ChatRequest) -> Value {
    let mut body = Map::new();
    body.insert("model".to_string(), Value::String(request.model.clone()));
    body.insert("messages".to_string(), Value::Array(map_messages(request)));
    body.insert("stream".to_string(), Value::Bool(true));
    body.insert("stream_options".to_string(), json!({"include_usage": true}));

    if let Some(temperature) = request.temperature {
        body.insert("temperature".to_string(), json!(temperature));
    }
    if let Some(max_tokens) = request.max_output_tokens {
        body.insert("max_tokens".to_string(), json!(max_tokens));
    }
    if !request.tools.is_empty() {
        body.insert(
            "tools".to_string(),
            Value::Array(request.tools.iter().map(tool_definition).collect()),
        );
    }
    for (key, value) in &config.extra_body {
        body.insert(key.clone(), value.clone());
    }

    Value::Object(body)
}

fn tool_definition(tool: &ToolDefinition) -> Value {
    json!({
        "type": "function",
        "function": {
            "name": tool.name,
            "description": tool.description,
            "parameters": tool.input_schema,
        },
    })
}

fn map_messages(request: &ChatRequest) -> Vec<Value> {
    let mut messages = Vec::new();
    if let Some(system) = &request.system {
        messages.push(json!({"role": "system", "content": system}));
    }
    for message in &request.messages {
        match message.role {
            ChatRole::User => {
                messages.push(json!({
                    "role": "user",
                    "content": collect_text(&message.parts),
                }));
            }
            ChatRole::Assistant => {
                let mut object = Map::new();
                object.insert("role".to_string(), Value::String("assistant".to_string()));
                let text = collect_text(&message.parts);
                if text.is_empty() {
                    object.insert("content".to_string(), Value::Null);
                } else {
                    object.insert("content".to_string(), Value::String(text));
                }
                let calls: Vec<Value> = message
                    .parts
                    .iter()
                    .filter_map(|part| match part {
                        ContentPart::ToolCall(call) => Some(json!({
                            "id": call.id,
                            "type": "function",
                            "function": {
                                "name": call.name,
                                "arguments": call.input.to_string(),
                            },
                        })),
                        _ => None,
                    })
                    .collect();
                if !calls.is_empty() {
                    object.insert("tool_calls".to_string(), Value::Array(calls));
                }
                messages.push(Value::Object(object));
            }
            ChatRole::Tool => {
                let mut any = false;
                for part in &message.parts {
                    if let ContentPart::ToolResult { call_id, content } = part {
                        any = true;
                        messages.push(json!({
                            "role": "tool",
                            "tool_call_id": call_id,
                            "content": content,
                        }));
                    }
                }
                if !any {
                    messages.push(json!({
                        "role": "tool",
                        "content": collect_text(&message.parts),
                    }));
                }
            }
        }
    }
    messages
}

fn collect_text(parts: &[ContentPart]) -> String {
    parts
        .iter()
        .filter_map(|part| match part {
            ContentPart::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("")
}

/// Parses an OpenAI `data[].id` model list, preserving configured metadata.
#[must_use]
pub fn parse_model_list(
    provider_id: &str,
    value: &Value,
    configured: &[ModelInfo],
) -> Vec<ModelInfo> {
    let context_window = default_context_window(provider_id);
    let Some(data) = value.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    data.iter()
        .filter_map(|entry| {
            let id = entry.get("id").and_then(Value::as_str)?;
            if id.is_empty() {
                return None;
            }
            if let Some(existing) = configured.iter().find(|model| model.id == id) {
                let mut model = existing.clone();
                if model.context_window == 0 {
                    model.context_window = context_window;
                }
                return Some(model);
            }
            let name = entry
                .get("name")
                .or_else(|| entry.get("display_name"))
                .and_then(Value::as_str)
                .filter(|name| !name.is_empty())
                .unwrap_or(id);
            Some(ModelInfo {
                provider: provider_id.to_string(),
                id: id.to_string(),
                name: name.to_string(),
                context_window,
                max_output_tokens: 4096,
                supports_tools: true,
                supports_reasoning: false,
                cost: None,
            })
        })
        .collect()
}

#[derive(Debug, Default)]
struct PartialToolCall {
    id: String,
    name: String,
    arguments: String,
}

/// Accumulates OpenAI streaming chunks into [`StreamEvent`]s.
#[derive(Debug, Default)]
pub struct ChunkAccumulator {
    cost: Option<smutje_protocol::ModelCost>,
    tool_calls: BTreeMap<u64, PartialToolCall>,
    finish_reason: Option<FinishReason>,
    finished: bool,
    tool_calls_emitted: bool,
}

impl ChunkAccumulator {
    /// Creates an accumulator that computes cost from the model pricing.
    #[must_use]
    pub fn new(cost: Option<smutje_protocol::ModelCost>) -> Self {
        Self {
            cost,
            ..Self::default()
        }
    }

    /// Processes one decoded JSON chunk.
    pub fn push_chunk(&mut self, chunk: &Value) -> Result<Vec<StreamEvent>, ProviderError> {
        let mut events = Vec::new();

        if let Some(choice) = chunk
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|choices| choices.first())
        {
            if let Some(delta) = choice.get("delta") {
                if let Some(content) = delta.get("content").and_then(Value::as_str)
                    && !content.is_empty()
                {
                    events.push(StreamEvent::TextDelta(content.to_string()));
                }
                let reasoning = delta
                    .get("reasoning_content")
                    .and_then(Value::as_str)
                    .or_else(|| delta.get("reasoning").and_then(Value::as_str));
                if let Some(reasoning) = reasoning
                    && !reasoning.is_empty()
                {
                    events.push(StreamEvent::ReasoningDelta(reasoning.to_string()));
                }
                if let Some(calls) = delta.get("tool_calls").and_then(Value::as_array) {
                    self.accumulate_tool_calls(calls);
                }
            }

            if let Some(reason) = choice.get("finish_reason").and_then(Value::as_str)
                && !reason.is_empty()
            {
                let reason = finish_reason_from_openai(reason);
                if reason == FinishReason::ToolCalls {
                    events.extend(self.take_tool_calls()?);
                }
                self.finish_reason = Some(reason);
            }
        }

        if let Some(usage) = usage_event(chunk, self.cost.as_ref()) {
            events.push(usage);
        }

        Ok(events)
    }

    /// Flushes pending tool calls and emits the final event.
    pub fn finish(&mut self) -> Result<Vec<StreamEvent>, ProviderError> {
        if self.finished {
            return Ok(Vec::new());
        }
        self.finished = true;
        let mut events = self.take_tool_calls()?;
        let had_tool_calls = !events.is_empty() || self.tool_calls_emitted;
        let reason = self.finish_reason.unwrap_or(if had_tool_calls {
            FinishReason::ToolCalls
        } else {
            FinishReason::Stop
        });
        events.push(StreamEvent::Finish(reason));
        Ok(events)
    }

    fn accumulate_tool_calls(&mut self, calls: &[Value]) {
        for (fallback_index, call) in calls.iter().enumerate() {
            let index = call
                .get("index")
                .and_then(Value::as_u64)
                .unwrap_or(fallback_index as u64);
            let entry = self.tool_calls.entry(index).or_default();

            if let Some(id) = call.get("id").and_then(Value::as_str)
                && !id.is_empty()
            {
                entry.id = id.to_string();
            }
            if let Some(function) = call.get("function") {
                if let Some(name) = function.get("name").and_then(Value::as_str)
                    && !name.is_empty()
                {
                    entry.name = name.to_string();
                }
                match function.get("arguments") {
                    Some(Value::String(arguments)) => entry.arguments.push_str(arguments),
                    Some(Value::Null) | None => {}
                    Some(other) => entry.arguments.push_str(&other.to_string()),
                }
            }
        }
    }

    fn take_tool_calls(&mut self) -> Result<Vec<StreamEvent>, ProviderError> {
        if self.tool_calls_emitted || self.tool_calls.is_empty() {
            return Ok(Vec::new());
        }
        self.tool_calls_emitted = true;
        let calls = std::mem::take(&mut self.tool_calls);
        let mut events = Vec::with_capacity(calls.len());
        for partial in calls.into_values() {
            events.push(StreamEvent::ToolCall(ToolCall {
                id: partial.id,
                name: partial.name,
                input: parse_tool_arguments(&partial.arguments)?,
            }));
        }
        Ok(events)
    }
}

fn parse_tool_arguments(arguments: &str) -> Result<Value, ProviderError> {
    if arguments.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_str(arguments)
        .map_err(|error| ProviderError::Decode(format!("invalid tool call arguments: {error}")))
}

fn usage_event(chunk: &Value, cost: Option<&smutje_protocol::ModelCost>) -> Option<StreamEvent> {
    let usage = chunk.get("usage").filter(|value| !value.is_null())?;
    let input_tokens = usage
        .get("prompt_tokens")
        .or_else(|| usage.get("input_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let output_tokens = usage
        .get("completion_tokens")
        .or_else(|| usage.get("output_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    Some(StreamEvent::Usage(TokenUsage {
        input_tokens,
        output_tokens,
        cost_usd: compute_cost(cost, input_tokens, output_tokens),
    }))
}

/// Maps an OpenAI `finish_reason` to a [`FinishReason`].
#[must_use]
pub fn finish_reason_from_openai(reason: &str) -> FinishReason {
    match reason {
        "stop" => FinishReason::Stop,
        "tool_calls" | "function_call" => FinishReason::ToolCalls,
        "length" => FinishReason::Length,
        "content_filter" => FinishReason::ContentFilter,
        _ => FinishReason::Error,
    }
}

fn preset_config(
    id: &str,
    name: &str,
    base_url: &str,
    api_key: Option<String>,
    auth: AuthStyle,
) -> OpenAiCompatConfig {
    OpenAiCompatConfig {
        id: id.to_string(),
        name: name.to_string(),
        base_url: base_url.to_string(),
        api_key,
        auth,
        headers: BTreeMap::new(),
        models: Vec::new(),
        extra_body: serde_json::Map::new(),
    }
}

fn preset(config: OpenAiCompatConfig) -> OpenAiCompatibleProvider {
    OpenAiCompatibleProvider::new(config).expect("built-in provider configuration is always valid")
}

/// Creates the OpenAI provider (`https://api.openai.com/v1`).
pub fn openai(api_key: impl Into<String>) -> OpenAiCompatibleProvider {
    preset(preset_config(
        "openai",
        "OpenAI",
        "https://api.openai.com/v1",
        Some(api_key.into()),
        AuthStyle::Bearer,
    ))
}

/// Creates an Ollama provider. An empty `base_url` uses
/// [`OLLAMA_DEFAULT_BASE_URL`]. Ollama does not require an API key.
pub fn ollama(base_url: impl Into<String>) -> OpenAiCompatibleProvider {
    let base_url = base_url.into();
    let base_url = if base_url.trim().is_empty() {
        OLLAMA_DEFAULT_BASE_URL.to_string()
    } else {
        base_url
    };
    preset(preset_config(
        "ollama",
        "Ollama",
        &base_url,
        None,
        AuthStyle::None,
    ))
}

/// Creates the OpenRouter provider.
pub fn openrouter(api_key: impl Into<String>) -> OpenAiCompatibleProvider {
    preset(preset_config(
        "openrouter",
        "OpenRouter",
        "https://openrouter.ai/api/v1",
        Some(api_key.into()),
        AuthStyle::Bearer,
    ))
}

/// Creates the Groq provider.
pub fn groq(api_key: impl Into<String>) -> OpenAiCompatibleProvider {
    preset(preset_config(
        "groq",
        "Groq",
        "https://api.groq.com/openai/v1",
        Some(api_key.into()),
        AuthStyle::Bearer,
    ))
}

/// Creates the DeepSeek provider.
pub fn deepseek(api_key: impl Into<String>) -> OpenAiCompatibleProvider {
    preset(preset_config(
        "deepseek",
        "DeepSeek",
        "https://api.deepseek.com/v1",
        Some(api_key.into()),
        AuthStyle::Bearer,
    ))
}

/// Creates the xAI provider.
pub fn xai(api_key: impl Into<String>) -> OpenAiCompatibleProvider {
    preset(preset_config(
        "xai",
        "xAI",
        "https://api.x.ai/v1",
        Some(api_key.into()),
        AuthStyle::Bearer,
    ))
}

/// Creates the Mistral provider.
pub fn mistral(api_key: impl Into<String>) -> OpenAiCompatibleProvider {
    preset(preset_config(
        "mistral",
        "Mistral",
        "https://api.mistral.ai/v1",
        Some(api_key.into()),
        AuthStyle::Bearer,
    ))
}

/// Creates the Google Gemini provider through its OpenAI-compatible endpoint.
pub fn gemini(api_key: impl Into<String>) -> OpenAiCompatibleProvider {
    preset(preset_config(
        "gemini",
        "Google Gemini",
        "https://generativelanguage.googleapis.com/v1beta/openai",
        Some(api_key.into()),
        AuthStyle::Bearer,
    ))
}

/// Creates an Azure OpenAI provider authenticated with the `api-key` header.
pub fn azure(api_key: impl Into<String>, base_url: impl Into<String>) -> OpenAiCompatibleProvider {
    preset(preset_config(
        "azure",
        "Azure OpenAI",
        &base_url.into(),
        Some(api_key.into()),
        AuthStyle::ApiKeyHeader("api-key".to_string()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChatMessage, ChatRole, ContentPart, ToolDefinition};
    use smutje_protocol::ModelCost;

    fn model(provider: &str, id: &str) -> ModelInfo {
        ModelInfo {
            provider: provider.to_string(),
            id: id.to_string(),
            name: id.to_string(),
            context_window: 128_000,
            max_output_tokens: 4096,
            supports_tools: true,
            supports_reasoning: false,
            cost: None,
        }
    }

    fn config() -> OpenAiCompatConfig {
        OpenAiCompatConfig {
            id: "openai".to_string(),
            name: "OpenAI".to_string(),
            base_url: "https://api.openai.com/v1".to_string(),
            api_key: Some("test-key".to_string()),
            auth: AuthStyle::Bearer,
            headers: BTreeMap::new(),
            models: Vec::new(),
            extra_body: serde_json::Map::new(),
        }
    }

    fn conversation() -> ChatRequest {
        ChatRequest {
            model: "gpt-4o".to_string(),
            system: Some("You are helpful.".to_string()),
            messages: vec![
                ChatMessage {
                    role: ChatRole::User,
                    parts: vec![ContentPart::Text("Read a file".to_string())],
                },
                ChatMessage {
                    role: ChatRole::Assistant,
                    parts: vec![ContentPart::ToolCall(ToolCall {
                        id: "call_1".to_string(),
                        name: "read".to_string(),
                        input: json!({"path": "a.txt"}),
                    })],
                },
                ChatMessage {
                    role: ChatRole::Tool,
                    parts: vec![ContentPart::ToolResult {
                        call_id: "call_1".to_string(),
                        content: "hello".to_string(),
                    }],
                },
            ],
            tools: vec![ToolDefinition {
                name: "read".to_string(),
                description: "Read a file".to_string(),
                input_schema: json!({"type": "object"}),
            }],
            temperature: Some(0.2),
            max_output_tokens: Some(1000),
        }
    }

    #[test]
    fn request_shape_includes_messages_tools_and_stream_options() {
        let body = build_request(&config(), &conversation());
        assert_eq!(body["model"], "gpt-4o");
        assert_eq!(body["stream"], true);
        assert_eq!(body["stream_options"]["include_usage"], true);
        assert_eq!(
            body["temperature"].as_f64().expect("number"),
            0.2_f32 as f64
        );
        assert_eq!(body["max_tokens"], 1000);

        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["messages"][0]["content"], "You are helpful.");
        assert_eq!(body["messages"][1]["role"], "user");
        assert_eq!(body["messages"][1]["content"], "Read a file");

        assert_eq!(body["messages"][2]["role"], "assistant");
        assert_eq!(
            body["messages"][2]["tool_calls"][0]["function"]["name"],
            "read"
        );
        assert_eq!(body["messages"][2]["tool_calls"][0]["id"], "call_1");
        let arguments = body["messages"][2]["tool_calls"][0]["function"]["arguments"]
            .as_str()
            .expect("arguments are a string");
        assert_eq!(
            serde_json::from_str::<Value>(arguments).expect("valid json"),
            json!({"path": "a.txt"})
        );

        assert_eq!(body["messages"][3]["role"], "tool");
        assert_eq!(body["messages"][3]["tool_call_id"], "call_1");
        assert_eq!(body["messages"][3]["content"], "hello");

        assert_eq!(body["tools"][0]["type"], "function");
        assert_eq!(body["tools"][0]["function"]["name"], "read");
        assert_eq!(
            body["tools"][0]["function"]["parameters"],
            json!({"type": "object"})
        );
    }

    #[test]
    fn request_merges_extra_body() {
        let mut config = config();
        config
            .extra_body
            .insert("reasoning_effort".to_string(), json!("high"));
        let body = build_request(&config, &conversation());
        assert_eq!(body["reasoning_effort"], "high");
    }

    #[test]
    fn parses_model_list_and_preserves_configured_metadata() {
        let configured = vec![ModelInfo {
            context_window: 512_000,
            ..model("openai", "gpt-4o")
        }];
        let value = json!({
            "data": [
                {"id": "gpt-4o"},
                {"id": "gpt-4o-mini", "name": "Mini"}
            ]
        });
        let models = parse_model_list("openai", &value, &configured);
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].context_window, 512_000);
        assert_eq!(models[0].name, "gpt-4o");
        assert_eq!(models[1].name, "Mini");
        assert_eq!(models[1].context_window, 128_000);
        assert_eq!(models[1].provider, "openai");
    }

    #[test]
    fn accumulates_text_reasoning_tool_calls_usage_and_finish() {
        let cost = ModelCost {
            input_per_million: 3.0,
            output_per_million: 15.0,
        };
        let mut accumulator = ChunkAccumulator::new(Some(cost));
        let chunks = [
            json!({"choices": [{"delta": {"content": "Hel"}}]}),
            json!({"choices": [{"delta": {"content": "lo"}}]}),
            json!({"choices": [{"delta": {"reasoning_content": "think"}}]}),
            json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": "call_1", "function": {"name": "read", "arguments": "{\"path\":"}}]}}]}),
            json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "function": {"arguments": "\"a.txt\"}"}}]}}]}),
            json!({"choices": [{"delta": {}, "finish_reason": "tool_calls"}]}),
            json!({"choices": [], "usage": {"prompt_tokens": 100, "completion_tokens": 50}}),
        ];
        let mut events = Vec::new();
        for chunk in &chunks {
            events.extend(accumulator.push_chunk(chunk).expect("chunk decodes"));
        }
        events.extend(accumulator.finish().expect("finish decodes"));

        assert_eq!(events[0], StreamEvent::TextDelta("Hel".to_string()));
        assert_eq!(events[1], StreamEvent::TextDelta("lo".to_string()));
        assert_eq!(events[2], StreamEvent::ReasoningDelta("think".to_string()));
        assert_eq!(
            events[3],
            StreamEvent::ToolCall(ToolCall {
                id: "call_1".to_string(),
                name: "read".to_string(),
                input: json!({"path": "a.txt"}),
            })
        );
        let usage = match &events[4] {
            StreamEvent::Usage(usage) => usage,
            other => panic!("expected usage, got {other:?}"),
        };
        assert_eq!(usage.input_tokens, 100);
        assert_eq!(usage.output_tokens, 50);
        let expected = 100.0 * 3.0 / 1_000_000.0 + 50.0 * 15.0 / 1_000_000.0;
        assert!((usage.cost_usd.expect("cost") - expected).abs() < 1e-12);
        assert_eq!(events[5], StreamEvent::Finish(FinishReason::ToolCalls));
    }

    #[test]
    fn empty_tool_arguments_become_empty_object() {
        let mut accumulator = ChunkAccumulator::new(None);
        accumulator
            .push_chunk(&json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": "c", "function": {"name": "noop", "arguments": ""}}]}}]}))
            .expect("chunk");
        let events = accumulator.finish().expect("finish");
        assert_eq!(
            events,
            vec![
                StreamEvent::ToolCall(ToolCall {
                    id: "c".to_string(),
                    name: "noop".to_string(),
                    input: json!({}),
                }),
                StreamEvent::Finish(FinishReason::ToolCalls),
            ]
        );
    }

    #[test]
    fn invalid_tool_arguments_are_a_decode_error() {
        let mut accumulator = ChunkAccumulator::new(None);
        accumulator
            .push_chunk(&json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "function": {"name": "broken", "arguments": "{not json"}}]}}]}))
            .expect("chunk");
        let error = accumulator.finish().expect_err("invalid arguments");
        assert!(matches!(error, ProviderError::Decode(_)));
    }

    #[test]
    fn finish_reasons_map_to_the_public_enum() {
        assert_eq!(finish_reason_from_openai("stop"), FinishReason::Stop);
        assert_eq!(
            finish_reason_from_openai("tool_calls"),
            FinishReason::ToolCalls
        );
        assert_eq!(
            finish_reason_from_openai("function_call"),
            FinishReason::ToolCalls
        );
        assert_eq!(finish_reason_from_openai("length"), FinishReason::Length);
        assert_eq!(
            finish_reason_from_openai("content_filter"),
            FinishReason::ContentFilter
        );
        assert_eq!(finish_reason_from_openai("other"), FinishReason::Error);
    }

    #[test]
    fn reasoning_field_in_usage_is_supported() {
        let mut accumulator = ChunkAccumulator::new(None);
        let events = accumulator
            .push_chunk(&json!({
                "choices": [{"delta": {"reasoning": "step"}}],
                "usage": {"input_tokens": 2, "output_tokens": 3}
            }))
            .expect("chunk");
        assert_eq!(events[0], StreamEvent::ReasoningDelta("step".to_string()));
        assert_eq!(
            events[1],
            StreamEvent::Usage(TokenUsage {
                input_tokens: 2,
                output_tokens: 3,
                cost_usd: None,
            })
        );
    }

    #[test]
    fn configured_context_windows_are_filled_in() {
        let mut config = config();
        config.models = vec![ModelInfo {
            context_window: 0,
            ..model("openai", "gpt-4o")
        }];
        let provider = OpenAiCompatibleProvider::new(config).expect("valid config");
        assert_eq!(provider.config().models[0].context_window, 128_000);
    }

    #[test]
    fn presets_use_expected_endpoints() {
        assert_eq!(openai("k").config().base_url, "https://api.openai.com/v1");
        assert_eq!(ollama("").config().base_url, "http://localhost:11434/v1");
        assert_eq!(ollama("").config().auth, AuthStyle::None);
        assert_eq!(
            azure("k", "https://example.openai.azure.com").config().auth,
            AuthStyle::ApiKeyHeader("api-key".to_string())
        );
        assert_eq!(openai("k").config().models, Vec::<ModelInfo>::new());
        assert_eq!(xai("k").config().base_url, "https://api.x.ai/v1");
        assert_eq!(
            groq("k").config().base_url,
            "https://api.groq.com/openai/v1"
        );
        assert_eq!(
            deepseek("k").config().base_url,
            "https://api.deepseek.com/v1"
        );
        assert_eq!(mistral("k").config().base_url, "https://api.mistral.ai/v1");
        assert_eq!(
            gemini("k").config().base_url,
            "https://generativelanguage.googleapis.com/v1beta/openai"
        );
        assert_eq!(
            openrouter("k").config().base_url,
            "https://openrouter.ai/api/v1"
        );
    }

    #[test]
    fn unknown_extra_model_ids_are_dropped() {
        let value = json!({"data": [{"id": ""}, {"name": "no id"}]});
        assert!(parse_model_list("custom", &value, &[]).is_empty());
    }

    #[test]
    fn no_duplicate_events_after_finish() {
        let mut accumulator = ChunkAccumulator::new(None);
        let first = accumulator.finish().expect("finish");
        assert_eq!(first, vec![StreamEvent::Finish(FinishReason::Stop)]);
        assert!(accumulator.finish().expect("finish again").is_empty());
    }

    #[test]
    fn duplicate_tool_call_indices_accumulate() {
        let mut accumulator = ChunkAccumulator::new(None);
        accumulator
            .push_chunk(&json!({"choices": [{"delta": {"tool_calls": [{"index": 1, "id": "c1", "function": {"name": "a", "arguments": "{\"x\":"}}]}}]}))
            .expect("chunk");
        accumulator
            .push_chunk(&json!({"choices": [{"delta": {"tool_calls": [{"index": 1, "function": {"arguments": "1}"}}]}}]}))
            .expect("chunk");
        let events = accumulator.finish().expect("finish");
        assert_eq!(
            events[0],
            StreamEvent::ToolCall(ToolCall {
                id: "c1".to_string(),
                name: "a".to_string(),
                input: json!({"x": 1}),
            })
        );
    }
}
