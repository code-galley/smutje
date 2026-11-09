// SPDX-License-Identifier: AGPL-3.0-or-later
//! LLM provider trait, registry, and provider adapters.
//!
//! The crate exposes a small transport-agnostic model of a chat request and a
//! streaming response. Concrete adapters ([`OpenAiCompatibleProvider`] and
//! [`AnthropicProvider`]) translate that model to the provider wire format,
//! while [`MockProvider`] makes the agent loop testable without a network.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::Arc;

use async_trait::async_trait;
use futures_util::Stream;
use serde::{Deserialize, Serialize};
use smutje_protocol::{ModelCost, ModelInfo, TokenUsage};

pub mod anthropic;
pub mod mock;
pub mod openai;
pub mod sse;

pub use anthropic::{AnthropicConfig, AnthropicProvider};
pub use mock::MockProvider;
pub use openai::{
    AuthStyle, OpenAiCompatConfig, OpenAiCompatibleProvider, azure, deepseek, gemini, groq,
    mistral, ollama, openai, openrouter, xai,
};
pub use sse::{SseDecoder, SseEvent};

/// Default context window assumed for OpenAI-compatible providers.
pub const OPENAI_CONTEXT_WINDOW: u64 = 128_000;
/// Default context window assumed for Anthropic models.
pub const ANTHROPIC_CONTEXT_WINDOW: u64 = 200_000;
/// Default context window assumed for Ollama models.
pub const OLLAMA_CONTEXT_WINDOW: u64 = 32_000;

/// Errors produced while configuring, calling, or decoding a provider.
#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    /// A model reference was not in `provider/model` form.
    #[error("invalid model reference `{0}`; expected `provider/model`")]
    InvalidModelRef(String),
    /// No provider with the requested id is registered.
    #[error("no provider registered with id `{0}`")]
    UnknownProvider(String),
    /// The provider does not expose the requested model.
    #[error("provider `{provider}` has no model `{model}`")]
    UnknownModel { provider: String, model: String },
    /// The underlying HTTP client failed.
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    /// The provider returned a non-success HTTP status.
    #[error("provider returned HTTP {status}: {body}")]
    Status { status: u16, body: String },
    /// A provider payload could not be decoded.
    #[error("failed to decode provider response: {0}")]
    Decode(String),
    /// The provider configuration is invalid.
    #[error("provider misconfigured: {0}")]
    Config(String),
    /// The provider reported an in-band transport error.
    #[error("provider transport error: {0}")]
    Transport(String),
}

/// A fully qualified model reference, `provider/model`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelRef {
    /// Provider id.
    pub provider: String,
    /// Model id within the provider. May itself contain `/` (for example an
    /// OpenRouter model id).
    pub model: String,
}

impl ModelRef {
    /// Parses `provider/model`. The model part may contain further slashes.
    pub fn parse(value: &str) -> Result<Self, ProviderError> {
        let Some((provider, model)) = value.split_once('/') else {
            return Err(ProviderError::InvalidModelRef(value.to_string()));
        };
        if provider.is_empty() || model.is_empty() {
            return Err(ProviderError::InvalidModelRef(value.to_string()));
        }
        Ok(Self {
            provider: provider.to_string(),
            model: model.to_string(),
        })
    }
}

/// Role of a chat message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatRole {
    /// End-user input.
    User,
    /// Model output, possibly including tool calls.
    Assistant,
    /// A tool result fed back to the model.
    Tool,
}

/// A completed tool call requested by the model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    /// Provider-assigned call id, used to correlate the result.
    pub id: String,
    /// Tool name.
    pub name: String,
    /// Parsed JSON arguments.
    pub input: serde_json::Value,
}

/// One piece of message content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentPart {
    /// Plain text.
    Text(String),
    /// A tool call requested by the assistant.
    ToolCall(ToolCall),
    /// The result of executing a tool call.
    ToolResult {
        /// Id of the call this result belongs to.
        call_id: String,
        /// Textual result content.
        content: String,
    },
}

/// A message in the conversation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatMessage {
    /// Message role.
    pub role: ChatRole,
    /// Ordered content parts.
    pub parts: Vec<ContentPart>,
}

/// A tool the model may call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolDefinition {
    /// Tool name.
    pub name: String,
    /// Human-readable description.
    pub description: String,
    /// JSON Schema for the tool arguments.
    pub input_schema: serde_json::Value,
}

/// A request to generate one assistant turn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatRequest {
    /// Model id within the provider.
    pub model: String,
    /// Optional system prompt.
    pub system: Option<String>,
    /// Conversation history.
    pub messages: Vec<ChatMessage>,
    /// Tools exposed to the model.
    pub tools: Vec<ToolDefinition>,
    /// Sampling temperature.
    pub temperature: Option<f32>,
    /// Maximum output tokens.
    pub max_output_tokens: Option<u32>,
}

/// Why generation stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FinishReason {
    /// Natural stop.
    Stop,
    /// The model wants to call tools.
    ToolCalls,
    /// Output token limit reached.
    Length,
    /// Content was filtered by the provider.
    ContentFilter,
    /// Provider reported an error.
    Error,
}

/// One event in a streamed model response.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamEvent {
    /// A chunk of assistant text.
    TextDelta(String),
    /// A chunk of reasoning/thinking text.
    ReasoningDelta(String),
    /// A completed tool call.
    ToolCall(ToolCall),
    /// Token usage for the call.
    Usage(TokenUsage),
    /// The stream is complete.
    Finish(FinishReason),
}

/// A boxed, sendable stream of provider events.
pub type ProviderStream = Pin<Box<dyn Stream<Item = Result<StreamEvent, ProviderError>> + Send>>;

/// An LLM provider.
#[async_trait]
pub trait Provider: Send + Sync {
    /// Stable provider id, for example `anthropic`.
    fn id(&self) -> &str;

    /// Human-readable provider name. Defaults to the id.
    fn name(&self) -> &str {
        self.id()
    }

    /// Lists models known to the provider.
    async fn list_models(&self) -> Result<Vec<ModelInfo>, ProviderError>;

    /// Starts a streamed chat completion.
    fn stream(&self, request: ChatRequest) -> ProviderStream;

    /// Rough token estimate for a conversation. The default is a
    /// four-characters-per-token heuristic.
    fn count_tokens(&self, _model: &str, messages: &[ChatMessage]) -> u64 {
        let chars: usize = messages
            .iter()
            .flat_map(|message| message.parts.iter())
            .map(part_char_len)
            .sum();
        if chars == 0 {
            0
        } else {
            ((chars / 4) as u64).max(1)
        }
    }
}

/// Estimates tokens as `chars / 4`, with a floor of one.
#[must_use]
pub fn estimate_tokens(text: &str) -> u64 {
    ((text.chars().count() / 4) as u64).max(1)
}

/// Computes the USD cost of a call from per-million pricing.
#[must_use]
pub fn compute_cost(
    cost: Option<&ModelCost>,
    input_tokens: u64,
    output_tokens: u64,
) -> Option<f64> {
    cost.map(|cost| {
        (input_tokens as f64 / 1_000_000.0) * cost.input_per_million
            + (output_tokens as f64 / 1_000_000.0) * cost.output_per_million
    })
}

/// Default context window for a provider id.
#[must_use]
pub fn default_context_window(provider_id: &str) -> u64 {
    match provider_id {
        "anthropic" => ANTHROPIC_CONTEXT_WINDOW,
        "ollama" => OLLAMA_CONTEXT_WINDOW,
        _ => OPENAI_CONTEXT_WINDOW,
    }
}

fn part_char_len(part: &ContentPart) -> usize {
    match part {
        ContentPart::Text(text) => text.chars().count(),
        ContentPart::ToolCall(call) => {
            call.id.chars().count()
                + call.name.chars().count()
                + call.input.to_string().chars().count()
        }
        ContentPart::ToolResult { call_id, content } => {
            call_id.chars().count() + content.chars().count()
        }
    }
}

/// A collection of providers keyed by id.
#[derive(Default)]
pub struct ProviderRegistry {
    providers: BTreeMap<String, Arc<dyn Provider>>,
}

impl ProviderRegistry {
    /// Creates an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a provider, replacing any provider with the same id.
    pub fn register(&mut self, provider: Arc<dyn Provider>) {
        self.providers.insert(provider.id().to_string(), provider);
    }

    /// Returns the provider with the given id.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<Arc<dyn Provider>> {
        self.providers.get(id).cloned()
    }

    /// Returns `(id, name)` pairs sorted by id.
    #[must_use]
    pub fn providers(&self) -> Vec<(String, String)> {
        self.providers
            .iter()
            .map(|(id, provider)| (id.clone(), provider.name().to_string()))
            .collect()
    }

    /// Lists models from every provider, skipping providers that fail.
    pub async fn list_models(&self) -> Vec<ModelInfo> {
        let mut models = Vec::new();
        for provider in self.providers.values() {
            match provider.list_models().await {
                Ok(mut listed) => models.append(&mut listed),
                Err(error) => {
                    tracing::warn!(
                        provider = provider.id(),
                        %error,
                        "skipping provider while listing models"
                    );
                }
            }
        }
        models
    }

    /// Resolves a model reference to a provider and its metadata.
    ///
    /// `model` is normally `provider/model`. When it has no slash and exactly
    /// one provider is registered, that provider's first model is used.
    pub async fn resolve(
        &self,
        model: &str,
    ) -> Result<(Arc<dyn Provider>, ModelInfo), ProviderError> {
        match ModelRef::parse(model) {
            Ok(reference) => {
                let provider = self
                    .get(&reference.provider)
                    .ok_or_else(|| ProviderError::UnknownProvider(reference.provider.clone()))?;
                let models = provider.list_models().await?;
                let info = models
                    .into_iter()
                    .find(|info| info.id == reference.model)
                    .ok_or_else(|| ProviderError::UnknownModel {
                        provider: reference.provider.clone(),
                        model: reference.model.clone(),
                    })?;
                Ok((provider, info))
            }
            Err(error) => {
                if model.contains('/') || self.providers.len() != 1 {
                    return Err(error);
                }
                let provider = self
                    .providers
                    .values()
                    .next()
                    .cloned()
                    .expect("registry has exactly one provider");
                let provider_id = provider.id().to_string();
                let info = provider
                    .list_models()
                    .await?
                    .into_iter()
                    .next()
                    .ok_or_else(|| ProviderError::UnknownModel {
                        provider: provider_id,
                        model: model.to_string(),
                    })?;
                Ok((provider, info))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use async_trait::async_trait;

    fn model(provider: &str, id: &str) -> ModelInfo {
        ModelInfo {
            provider: provider.to_string(),
            id: id.to_string(),
            name: id.to_string(),
            context_window: 1_000,
            max_output_tokens: 100,
            supports_tools: true,
            supports_reasoning: false,
            cost: None,
        }
    }

    struct FailingProvider;

    #[async_trait]
    impl Provider for FailingProvider {
        fn id(&self) -> &str {
            "bad"
        }

        async fn list_models(&self) -> Result<Vec<ModelInfo>, ProviderError> {
            Err(ProviderError::Transport("boom".to_string()))
        }

        fn stream(&self, _request: ChatRequest) -> ProviderStream {
            Box::pin(futures_util::stream::empty::<
                Result<StreamEvent, ProviderError>,
            >())
        }
    }

    #[test]
    fn model_ref_parses_provider_and_model() {
        let parsed = ModelRef::parse("openai/gpt-4o").expect("valid reference");
        assert_eq!(parsed.provider, "openai");
        assert_eq!(parsed.model, "gpt-4o");
    }

    #[test]
    fn model_ref_allows_slashes_in_model() {
        let parsed =
            ModelRef::parse("openrouter/anthropic/claude-3.5-sonnet").expect("valid reference");
        assert_eq!(parsed.provider, "openrouter");
        assert_eq!(parsed.model, "anthropic/claude-3.5-sonnet");
    }

    #[test]
    fn model_ref_rejects_missing_slash() {
        assert!(matches!(
            ModelRef::parse("gpt-4o"),
            Err(ProviderError::InvalidModelRef(_))
        ));
    }

    #[test]
    fn model_ref_rejects_empty_parts() {
        assert!(ModelRef::parse("").is_err());
        assert!(ModelRef::parse("/gpt-4o").is_err());
        assert!(ModelRef::parse("openai/").is_err());
    }

    #[test]
    fn token_estimation_uses_chars_over_four() {
        assert_eq!(estimate_tokens(""), 1);
        assert_eq!(estimate_tokens("abc"), 1);
        assert_eq!(estimate_tokens("abcdefgh"), 2);
        assert_eq!(estimate_tokens("abcdefghij"), 2);
    }

    #[test]
    fn count_tokens_sums_message_content() {
        let messages = vec![
            ChatMessage {
                role: ChatRole::User,
                parts: vec![ContentPart::Text("a".repeat(40))],
            },
            ChatMessage {
                role: ChatRole::Assistant,
                parts: vec![ContentPart::ToolCall(ToolCall {
                    id: "call_1".to_string(),
                    name: "read".to_string(),
                    input: serde_json::json!({"path": "a"}),
                })],
            },
        ];
        let provider = MockProvider::new("mock", Vec::new(), Vec::new());
        assert_eq!(provider.count_tokens("m", &messages), 15);
        assert_eq!(provider.count_tokens("m", &[]), 0);
    }

    #[test]
    fn cost_is_computed_from_per_million_pricing() {
        let cost = ModelCost {
            input_per_million: 3.0,
            output_per_million: 15.0,
        };
        let value = compute_cost(Some(&cost), 1_000_000, 1_000_000).expect("cost");
        assert!((value - 18.0).abs() < f64::EPSILON);
        assert_eq!(compute_cost(None, 1, 1), None);
    }

    #[test]
    fn default_context_windows_match_provider_defaults() {
        assert_eq!(default_context_window("openai"), OPENAI_CONTEXT_WINDOW);
        assert_eq!(
            default_context_window("anthropic"),
            ANTHROPIC_CONTEXT_WINDOW
        );
        assert_eq!(default_context_window("ollama"), OLLAMA_CONTEXT_WINDOW);
        assert_eq!(default_context_window("custom"), OPENAI_CONTEXT_WINDOW);
    }

    #[tokio::test]
    async fn registry_lists_providers_sorted_and_skips_failures() {
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(MockProvider::new(
            "zeta",
            vec![model("zeta", "z1")],
            Vec::new(),
        )));
        registry.register(Arc::new(MockProvider::new(
            "alpha",
            vec![model("alpha", "a1")],
            Vec::new(),
        )));
        registry.register(Arc::new(FailingProvider));

        assert_eq!(
            registry.providers(),
            vec![
                ("alpha".to_string(), "alpha".to_string()),
                ("bad".to_string(), "bad".to_string()),
                ("zeta".to_string(), "zeta".to_string()),
            ]
        );
        assert!(registry.get("alpha").is_some());
        assert!(registry.get("missing").is_none());

        let models = registry.list_models().await;
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].provider, "alpha");
        assert_eq!(models[1].provider, "zeta");
    }

    #[tokio::test]
    async fn registry_resolves_qualified_and_bare_models() {
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(MockProvider::new(
            "solo",
            vec![model("solo", "m1"), model("solo", "m2")],
            Vec::new(),
        )));

        let (provider, info) = registry.resolve("solo/m2").await.expect("qualified");
        assert_eq!(provider.id(), "solo");
        assert_eq!(info.id, "m2");

        let (provider, info) = registry
            .resolve("m1")
            .await
            .expect("bare with one provider");
        assert_eq!(provider.id(), "solo");
        assert_eq!(info.id, "m1");

        let error = registry
            .resolve("solo/missing")
            .await
            .err()
            .expect("unknown model");
        assert!(matches!(error, ProviderError::UnknownModel { .. }));
        let error = registry
            .resolve("other/m1")
            .await
            .err()
            .expect("unknown provider");
        assert!(matches!(error, ProviderError::UnknownProvider(_)));
    }

    #[tokio::test]
    async fn registry_rejects_bare_model_with_multiple_providers() {
        let mut registry = ProviderRegistry::new();
        registry.register(Arc::new(MockProvider::new(
            "one",
            vec![model("one", "m1")],
            Vec::new(),
        )));
        registry.register(Arc::new(MockProvider::new(
            "two",
            vec![model("two", "m2")],
            Vec::new(),
        )));

        let error = registry.resolve("m1").await.err().expect("ambiguous model");
        assert!(matches!(error, ProviderError::InvalidModelRef(_)));
    }
}
