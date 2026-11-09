// SPDX-License-Identifier: AGPL-3.0-or-later
//! Anthropic Messages API adapter.

use std::collections::BTreeMap;

use async_trait::async_trait;
use futures_util::StreamExt;
use serde_json::{Map, Value, json};
use smutje_protocol::{ModelCost, ModelInfo, TokenUsage};

use crate::{
    ChatRequest, ChatRole, ContentPart, FinishReason, Provider, ProviderError, ProviderStream,
    StreamEvent, ToolCall, ToolDefinition, compute_cost, sse::SseDecoder,
};

/// Default Anthropic API version header value.
pub const ANTHROPIC_DEFAULT_VERSION: &str = "2023-06-01";
/// Default `max_tokens` when a request does not set one.
pub const ANTHROPIC_DEFAULT_MAX_TOKENS: u32 = 4096;

/// Configuration for the Anthropic Messages API.
#[derive(Debug, Clone)]
pub struct AnthropicConfig {
    /// API key.
    pub api_key: String,
    /// API base URL, for example `https://api.anthropic.com`.
    pub base_url: String,
    /// `anthropic-version` header value. Empty means the default.
    pub version: String,
    /// Model metadata advertised without a network call.
    pub models: Vec<ModelInfo>,
}

/// An Anthropic Messages API provider.
#[derive(Clone)]
pub struct AnthropicProvider {
    config: AnthropicConfig,
    client: reqwest::Client,
}

impl AnthropicProvider {
    /// Creates a provider from configuration.
    pub fn new(mut config: AnthropicConfig) -> Result<Self, ProviderError> {
        let base_url = config.base_url.trim().trim_end_matches('/').to_string();
        if base_url.is_empty() {
            return Err(ProviderError::Config(
                "base_url must not be empty".to_string(),
            ));
        }
        config.base_url = base_url;
        if config.version.trim().is_empty() {
            config.version = ANTHROPIC_DEFAULT_VERSION.to_string();
        }
        for model in &mut config.models {
            if model.context_window == 0 {
                model.context_window = crate::ANTHROPIC_CONTEXT_WINDOW;
            }
        }
        let client = reqwest::Client::builder().build()?;
        Ok(Self { config, client })
    }

    /// Returns the provider configuration.
    #[must_use]
    pub fn config(&self) -> &AnthropicConfig {
        &self.config
    }

    fn endpoint(&self, path: &str) -> String {
        format!("{}/{}", self.config.base_url.trim_end_matches('/'), path)
    }

    fn auth_request(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        request
            .header("x-api-key", self.config.api_key.as_str())
            .header("anthropic-version", self.config.version.as_str())
    }

    async fn fetch_models(&self) -> Result<Vec<ModelInfo>, ProviderError> {
        let request = self.auth_request(self.client.get(self.endpoint("models")));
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
            &self.config.models,
            &value,
            crate::ANTHROPIC_CONTEXT_WINDOW,
        ))
    }
}

#[async_trait]
impl Provider for AnthropicProvider {
    fn id(&self) -> &str {
        "anthropic"
    }

    fn name(&self) -> &str {
        "Anthropic"
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ProviderError> {
        match self.fetch_models().await {
            Ok(models) if !models.is_empty() => Ok(models),
            Ok(_) if !self.config.models.is_empty() => Ok(self.config.models.clone()),
            Ok(_) => Ok(Vec::new()),
            Err(error) if !self.config.models.is_empty() => {
                tracing::warn!(%error, "falling back to configured Anthropic models");
                Ok(self.config.models.clone())
            }
            Err(error) => Err(error),
        }
    }

    fn stream(&self, request: ChatRequest) -> ProviderStream {
        let client = self.client.clone();
        let config = self.config.clone();
        let body = build_request(&request);
        let url = format!("{}/v1/messages", config.base_url.trim_end_matches('/'));
        let cost = config
            .models
            .iter()
            .find(|model| model.id == request.model)
            .and_then(|model| model.cost);

        Box::pin(async_stream::stream! {
            let response = match client
                .post(url)
                .header("x-api-key", config.api_key.as_str())
                .header("anthropic-version", config.version.as_str())
                .header("content-type", "application/json")
                .json(&body)
                .send()
                .await
            {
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

            let mut accumulator = AnthropicAccumulator::new(cost);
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
    accumulator: &mut AnthropicAccumulator,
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
    if value.get("type").and_then(Value::as_str) == Some("error") {
        let message = value
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("unknown error");
        return Err(ProviderError::Transport(format!(
            "anthropic stream error: {message}"
        )));
    }
    accumulator.push_event(&value).map(Some)
}

/// Builds the Anthropic Messages API JSON body for a request.
#[must_use]
pub fn build_request(request: &ChatRequest) -> Value {
    let mut body = Map::new();
    body.insert("model".to_string(), Value::String(request.model.clone()));
    body.insert(
        "max_tokens".to_string(),
        json!(
            request
                .max_output_tokens
                .unwrap_or(ANTHROPIC_DEFAULT_MAX_TOKENS)
        ),
    );
    body.insert("stream".to_string(), Value::Bool(true));
    if let Some(system) = &request.system {
        body.insert("system".to_string(), Value::String(system.clone()));
    }
    if let Some(temperature) = request.temperature {
        body.insert("temperature".to_string(), json!(temperature));
    }
    body.insert("messages".to_string(), Value::Array(map_messages(request)));
    if !request.tools.is_empty() {
        body.insert(
            "tools".to_string(),
            Value::Array(request.tools.iter().map(tool_definition).collect()),
        );
    }
    Value::Object(body)
}

fn tool_definition(tool: &ToolDefinition) -> Value {
    json!({
        "name": tool.name,
        "description": tool.description,
        "input_schema": tool.input_schema,
    })
}

fn map_messages(request: &ChatRequest) -> Vec<Value> {
    let mut messages: Vec<Value> = Vec::new();
    for message in &request.messages {
        let role = match message.role {
            ChatRole::Assistant => "assistant",
            ChatRole::User | ChatRole::Tool => "user",
        };
        let blocks = content_blocks(&message.parts);
        if blocks.is_empty() {
            continue;
        }
        if let Some(last) = messages.last_mut()
            && last.get("role").and_then(Value::as_str) == Some(role)
            && let Some(content) = last.get_mut("content").and_then(Value::as_array_mut)
        {
            content.extend(blocks);
            continue;
        }
        messages.push(json!({"role": role, "content": blocks}));
    }
    messages
}

fn content_blocks(parts: &[ContentPart]) -> Vec<Value> {
    parts
        .iter()
        .filter_map(|part| match part {
            ContentPart::Text(text) => {
                if text.is_empty() {
                    None
                } else {
                    Some(json!({"type": "text", "text": text}))
                }
            }
            ContentPart::ToolCall(call) => Some(json!({
                "type": "tool_use",
                "id": call.id,
                "name": call.name,
                "input": call.input,
            })),
            ContentPart::ToolResult { call_id, content } => Some(json!({
                "type": "tool_result",
                "tool_use_id": call_id,
                "content": content,
            })),
        })
        .collect()
}

/// Parses an Anthropic `data[].id`/`display_name` model list.
#[must_use]
pub fn parse_model_list(
    configured: &[ModelInfo],
    value: &Value,
    context_window: u64,
) -> Vec<ModelInfo> {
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
                .get("display_name")
                .or_else(|| entry.get("name"))
                .and_then(Value::as_str)
                .filter(|name| !name.is_empty())
                .unwrap_or(id);
            Some(ModelInfo {
                provider: "anthropic".to_string(),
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

/// Maps an Anthropic `stop_reason` to a [`FinishReason`].
#[must_use]
pub fn finish_reason_from_anthropic(reason: &str) -> FinishReason {
    match reason {
        "end_turn" | "stop_sequence" | "pause_turn" => FinishReason::Stop,
        "tool_use" => FinishReason::ToolCalls,
        "max_tokens" => FinishReason::Length,
        "refusal" => FinishReason::ContentFilter,
        _ => FinishReason::Error,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum BlockKind {
    #[default]
    Text,
    Thinking,
    ToolUse,
}

#[derive(Debug, Default)]
struct BlockState {
    kind: BlockKind,
    tool_id: String,
    tool_name: String,
    arguments: String,
}

/// Accumulates Anthropic streaming events into [`StreamEvent`]s.
#[derive(Debug, Default)]
pub struct AnthropicAccumulator {
    cost: Option<ModelCost>,
    input_tokens: u64,
    output_tokens: u64,
    usage_emitted: bool,
    blocks: BTreeMap<u64, BlockState>,
    finish_reason: Option<FinishReason>,
    finished: bool,
    had_tool_call: bool,
}

impl AnthropicAccumulator {
    /// Creates an accumulator that computes cost from the model pricing.
    #[must_use]
    pub fn new(cost: Option<ModelCost>) -> Self {
        Self {
            cost,
            ..Self::default()
        }
    }

    /// Processes one decoded Anthropic SSE event.
    pub fn push_event(&mut self, value: &Value) -> Result<Vec<StreamEvent>, ProviderError> {
        let mut events = Vec::new();
        match value
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default()
        {
            "message_start" => {
                if let Some(input) = value
                    .pointer("/message/usage/input_tokens")
                    .and_then(Value::as_u64)
                {
                    self.input_tokens = input;
                }
            }
            "content_block_start" => {
                let index = value
                    .get("index")
                    .and_then(Value::as_u64)
                    .unwrap_or_default();
                let block = value.get("content_block").unwrap_or(&Value::Null);
                let block_type = block.get("type").and_then(Value::as_str).unwrap_or("text");
                let mut state = BlockState::default();
                match block_type {
                    "tool_use" => {
                        state.kind = BlockKind::ToolUse;
                        state.tool_id = block
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string();
                        state.tool_name = block
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string();
                    }
                    "thinking" => {
                        state.kind = BlockKind::Thinking;
                        if let Some(thinking) = block.get("thinking").and_then(Value::as_str)
                            && !thinking.is_empty()
                        {
                            events.push(StreamEvent::ReasoningDelta(thinking.to_string()));
                        }
                    }
                    _ => {
                        state.kind = BlockKind::Text;
                        if let Some(text) = block.get("text").and_then(Value::as_str)
                            && !text.is_empty()
                        {
                            events.push(StreamEvent::TextDelta(text.to_string()));
                        }
                    }
                }
                self.blocks.insert(index, state);
            }
            "content_block_delta" => {
                let index = value
                    .get("index")
                    .and_then(Value::as_u64)
                    .unwrap_or_default();
                let delta = value.get("delta").unwrap_or(&Value::Null);
                match delta
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                {
                    "text_delta" => {
                        if let Some(text) = delta.get("text").and_then(Value::as_str)
                            && !text.is_empty()
                        {
                            events.push(StreamEvent::TextDelta(text.to_string()));
                        }
                    }
                    "thinking_delta" => {
                        if let Some(thinking) = delta.get("thinking").and_then(Value::as_str)
                            && !thinking.is_empty()
                        {
                            events.push(StreamEvent::ReasoningDelta(thinking.to_string()));
                        }
                    }
                    "input_json_delta" => {
                        if let Some(partial) = delta.get("partial_json").and_then(Value::as_str)
                            && let Some(block) = self.blocks.get_mut(&index)
                        {
                            block.arguments.push_str(partial);
                        }
                    }
                    _ => {}
                }
            }
            "content_block_stop" => {
                let index = value
                    .get("index")
                    .and_then(Value::as_u64)
                    .unwrap_or_default();
                if let Some(block) = self.blocks.remove(&index)
                    && block.kind == BlockKind::ToolUse
                {
                    events.push(StreamEvent::ToolCall(ToolCall {
                        id: block.tool_id,
                        name: block.tool_name,
                        input: parse_tool_arguments(&block.arguments)?,
                    }));
                    self.had_tool_call = true;
                }
            }
            "message_delta" => {
                if let Some(usage) = value.get("usage") {
                    if let Some(output) = usage.get("output_tokens").and_then(Value::as_u64) {
                        self.output_tokens = output;
                    }
                    if let Some(input) = usage.get("input_tokens").and_then(Value::as_u64) {
                        self.input_tokens = input;
                    }
                }
                if let Some(reason) = value.pointer("/delta/stop_reason").and_then(Value::as_str) {
                    self.finish_reason = Some(finish_reason_from_anthropic(reason));
                }
                events.extend(self.take_usage());
            }
            "message_stop" => {
                events.extend(self.take_usage());
                if !self.finished {
                    self.finished = true;
                    events.push(StreamEvent::Finish(self.final_reason()));
                }
            }
            _ => {}
        }
        Ok(events)
    }

    /// Flushes any pending state and emits the final event when needed.
    pub fn finish(&mut self) -> Result<Vec<StreamEvent>, ProviderError> {
        if self.finished {
            return Ok(Vec::new());
        }
        self.finished = true;
        let mut events = Vec::new();
        for (_, block) in std::mem::take(&mut self.blocks) {
            if block.kind == BlockKind::ToolUse {
                events.push(StreamEvent::ToolCall(ToolCall {
                    id: block.tool_id,
                    name: block.tool_name,
                    input: parse_tool_arguments(&block.arguments)?,
                }));
                self.had_tool_call = true;
            }
        }
        events.extend(self.take_usage());
        events.push(StreamEvent::Finish(self.final_reason()));
        Ok(events)
    }

    fn take_usage(&mut self) -> Vec<StreamEvent> {
        if self.usage_emitted {
            return Vec::new();
        }
        if self.input_tokens == 0 && self.output_tokens == 0 && self.cost.is_none() {
            return Vec::new();
        }
        self.usage_emitted = true;
        vec![StreamEvent::Usage(TokenUsage {
            input_tokens: self.input_tokens,
            output_tokens: self.output_tokens,
            cost_usd: compute_cost(self.cost.as_ref(), self.input_tokens, self.output_tokens),
        })]
    }

    fn final_reason(&self) -> FinishReason {
        self.finish_reason.unwrap_or(if self.had_tool_call {
            FinishReason::ToolCalls
        } else {
            FinishReason::Stop
        })
    }
}

fn parse_tool_arguments(arguments: &str) -> Result<Value, ProviderError> {
    if arguments.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_str(arguments)
        .map_err(|error| ProviderError::Decode(format!("invalid tool call arguments: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChatMessage;
    use smutje_protocol::ModelCost;

    fn conversation() -> ChatRequest {
        ChatRequest {
            model: "claude-sonnet-4".to_string(),
            system: Some("You are helpful.".to_string()),
            messages: vec![
                ChatMessage {
                    role: ChatRole::User,
                    parts: vec![ContentPart::Text("Read a file".to_string())],
                },
                ChatMessage {
                    role: ChatRole::Assistant,
                    parts: vec![ContentPart::ToolCall(ToolCall {
                        id: "toolu_1".to_string(),
                        name: "read".to_string(),
                        input: json!({"path": "a.txt"}),
                    })],
                },
                ChatMessage {
                    role: ChatRole::Tool,
                    parts: vec![ContentPart::ToolResult {
                        call_id: "toolu_1".to_string(),
                        content: "hello".to_string(),
                    }],
                },
            ],
            tools: vec![ToolDefinition {
                name: "read".to_string(),
                description: "Read a file".to_string(),
                input_schema: json!({"type": "object"}),
            }],
            temperature: Some(0.0),
            max_output_tokens: None,
        }
    }

    #[test]
    fn request_shape_uses_content_blocks_and_default_max_tokens() {
        let body = build_request(&conversation());
        assert_eq!(body["model"], "claude-sonnet-4");
        assert_eq!(body["max_tokens"], 4096);
        assert_eq!(body["stream"], true);
        assert_eq!(body["system"], "You are helpful.");
        assert_eq!(body["temperature"], 0.0);

        assert_eq!(body["messages"][0]["role"], "user");
        assert_eq!(body["messages"][0]["content"][0]["type"], "text");
        assert_eq!(body["messages"][0]["content"][0]["text"], "Read a file");

        assert_eq!(body["messages"][1]["role"], "assistant");
        assert_eq!(body["messages"][1]["content"][0]["type"], "tool_use");
        assert_eq!(body["messages"][1]["content"][0]["id"], "toolu_1");
        assert_eq!(body["messages"][1]["content"][0]["name"], "read");
        assert_eq!(
            body["messages"][1]["content"][0]["input"],
            json!({"path": "a.txt"})
        );

        assert_eq!(body["messages"][2]["role"], "user");
        assert_eq!(body["messages"][2]["content"][0]["type"], "tool_result");
        assert_eq!(body["messages"][2]["content"][0]["tool_use_id"], "toolu_1");
        assert_eq!(body["messages"][2]["content"][0]["content"], "hello");

        assert_eq!(body["tools"][0]["name"], "read");
        assert_eq!(body["tools"][0]["input_schema"], json!({"type": "object"}));
        assert!(body["tools"][0].get("function").is_none());
    }

    #[test]
    fn explicit_max_tokens_is_honored() {
        let mut request = conversation();
        request.max_output_tokens = Some(64);
        assert_eq!(build_request(&request)["max_tokens"], 64);
    }

    #[test]
    fn consecutive_tool_results_merge_into_one_user_message() {
        let mut request = conversation();
        request.messages = vec![
            request.messages[1].clone(),
            ChatMessage {
                role: ChatRole::Tool,
                parts: vec![ContentPart::ToolResult {
                    call_id: "toolu_1".to_string(),
                    content: "one".to_string(),
                }],
            },
            ChatMessage {
                role: ChatRole::Tool,
                parts: vec![ContentPart::ToolResult {
                    call_id: "toolu_2".to_string(),
                    content: "two".to_string(),
                }],
            },
        ];
        let body = build_request(&request);
        assert_eq!(body["messages"].as_array().expect("messages").len(), 2);
        assert_eq!(
            body["messages"][1]["content"]
                .as_array()
                .expect("blocks")
                .len(),
            2
        );
    }

    #[test]
    fn accumulates_events_into_text_tool_call_usage_and_finish() {
        let cost = ModelCost {
            input_per_million: 3.0,
            output_per_million: 15.0,
        };
        let mut accumulator = AnthropicAccumulator::new(Some(cost));
        let events = [
            json!({"type": "message_start", "message": {"usage": {"input_tokens": 12}}}),
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Hi"}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "content_block_start", "index": 1, "content_block": {"type": "tool_use", "id": "toolu_1", "name": "read", "input": {}}}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "input_json_delta", "partial_json": "{\"path\":\"a.txt\"}"}}),
            json!({"type": "content_block_stop", "index": 1}),
            json!({"type": "message_delta", "delta": {"stop_reason": "tool_use"}, "usage": {"output_tokens": 7}}),
            json!({"type": "message_stop"}),
        ];
        let mut collected = Vec::new();
        for event in &events {
            collected.extend(accumulator.push_event(event).expect("event decodes"));
        }
        collected.extend(accumulator.finish().expect("finish"));

        assert_eq!(collected[0], StreamEvent::TextDelta("Hi".to_string()));
        assert_eq!(
            collected[1],
            StreamEvent::ToolCall(ToolCall {
                id: "toolu_1".to_string(),
                name: "read".to_string(),
                input: json!({"path": "a.txt"}),
            })
        );
        let usage = match &collected[2] {
            StreamEvent::Usage(usage) => usage,
            other => panic!("expected usage, got {other:?}"),
        };
        assert_eq!(usage.input_tokens, 12);
        assert_eq!(usage.output_tokens, 7);
        let expected = 12.0 * 3.0 / 1_000_000.0 + 7.0 * 15.0 / 1_000_000.0;
        assert!((usage.cost_usd.expect("cost") - expected).abs() < 1e-12);
        assert_eq!(collected[3], StreamEvent::Finish(FinishReason::ToolCalls));
        assert_eq!(collected.len(), 4);
    }

    #[test]
    fn thinking_delta_is_reasoning() {
        let mut accumulator = AnthropicAccumulator::new(None);
        let events = accumulator
            .push_event(&json!({
                "type": "content_block_delta",
                "index": 0,
                "delta": {"type": "thinking_delta", "thinking": "hmm"}
            }))
            .expect("event");
        assert_eq!(events, vec![StreamEvent::ReasoningDelta("hmm".to_string())]);
    }

    #[test]
    fn message_stop_without_stop_reason_uses_stop() {
        let mut accumulator = AnthropicAccumulator::new(None);
        let events = accumulator
            .push_event(&json!({"type": "message_stop"}))
            .expect("event");
        assert_eq!(events, vec![StreamEvent::Finish(FinishReason::Stop)]);
        assert!(accumulator.finish().expect("finish").is_empty());
    }

    #[test]
    fn invalid_tool_arguments_are_a_decode_error() {
        let mut accumulator = AnthropicAccumulator::new(None);
        accumulator
            .push_event(&json!({"type": "content_block_start", "index": 0, "content_block": {"type": "tool_use", "id": "t", "name": "x"}}))
            .expect("start");
        accumulator
            .push_event(&json!({"type": "content_block_delta", "index": 0, "delta": {"type": "input_json_delta", "partial_json": "{broken"}}))
            .expect("delta");
        let error = accumulator
            .push_event(&json!({"type": "content_block_stop", "index": 0}))
            .expect_err("invalid json");
        assert!(matches!(error, ProviderError::Decode(_)));
    }

    #[test]
    fn parses_anthropic_model_list() {
        let configured = vec![ModelInfo {
            provider: "anthropic".to_string(),
            id: "claude-sonnet-4".to_string(),
            name: "Configured".to_string(),
            context_window: 300_000,
            max_output_tokens: 8192,
            supports_tools: true,
            supports_reasoning: true,
            cost: None,
        }];
        let value = json!({
            "data": [
                {"id": "claude-sonnet-4", "display_name": "Ignored"},
                {"id": "claude-haiku-3.5", "display_name": "Haiku"}
            ]
        });
        let models = parse_model_list(&configured, &value, crate::ANTHROPIC_CONTEXT_WINDOW);
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].name, "Configured");
        assert_eq!(models[0].context_window, 300_000);
        assert_eq!(models[1].name, "Haiku");
        assert_eq!(models[1].context_window, 200_000);
    }

    #[test]
    fn finish_reason_mapping() {
        assert_eq!(finish_reason_from_anthropic("end_turn"), FinishReason::Stop);
        assert_eq!(
            finish_reason_from_anthropic("tool_use"),
            FinishReason::ToolCalls
        );
        assert_eq!(
            finish_reason_from_anthropic("max_tokens"),
            FinishReason::Length
        );
        assert_eq!(
            finish_reason_from_anthropic("refusal"),
            FinishReason::ContentFilter
        );
        assert_eq!(finish_reason_from_anthropic("?"), FinishReason::Error);
    }

    #[test]
    fn missing_content_block_stop_is_flushed_at_finish() {
        let mut accumulator = AnthropicAccumulator::new(None);
        accumulator
            .push_event(&json!({"type": "content_block_start", "index": 0, "content_block": {"type": "tool_use", "id": "t", "name": "x", "input": {}}}))
            .expect("start");
        accumulator
            .push_event(&json!({"type": "content_block_delta", "index": 0, "delta": {"type": "input_json_delta", "partial_json": "{}"}}))
            .expect("delta");
        let events = accumulator.finish().expect("finish");
        assert_eq!(
            events,
            vec![
                StreamEvent::ToolCall(ToolCall {
                    id: "t".to_string(),
                    name: "x".to_string(),
                    input: json!({}),
                }),
                StreamEvent::Finish(FinishReason::ToolCalls),
            ]
        );
    }
}
