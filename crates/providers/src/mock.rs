// SPDX-License-Identifier: AGPL-3.0-or-later
//! Scripted in-memory provider for tests.

use std::collections::VecDeque;
use std::sync::Mutex;

use async_trait::async_trait;
use smutje_protocol::ModelInfo;

use crate::{ChatRequest, FinishReason, Provider, ProviderError, ProviderStream, StreamEvent};

/// A provider whose responses are scripted ahead of time.
///
/// Each call to [`Provider::stream`] pops the next scripted turn. Once the
/// script is exhausted (or a scripted turn is empty) the stream emits
/// [`FinishReason::Stop`]. Every request is recorded for assertions.
pub struct MockProvider {
    id: String,
    models: Vec<ModelInfo>,
    turns: Mutex<VecDeque<Vec<StreamEvent>>>,
    requests: Mutex<Vec<ChatRequest>>,
}

impl MockProvider {
    /// Creates a mock provider with an id, advertised models, and scripted
    /// turns.
    pub fn new(
        id: impl Into<String>,
        models: Vec<ModelInfo>,
        turns: Vec<Vec<StreamEvent>>,
    ) -> Self {
        Self {
            id: id.into(),
            models,
            turns: Mutex::new(turns.into()),
            requests: Mutex::new(Vec::new()),
        }
    }

    /// Returns every request received so far, in order.
    #[must_use]
    pub fn requests(&self) -> Vec<ChatRequest> {
        lock(&self.requests).clone()
    }

    /// Appends a scripted turn.
    pub fn push_turn(&self, events: Vec<StreamEvent>) {
        lock(&self.turns).push_back(events);
    }
}

#[async_trait]
impl Provider for MockProvider {
    fn id(&self) -> &str {
        &self.id
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ProviderError> {
        Ok(self.models.clone())
    }

    fn stream(&self, request: ChatRequest) -> ProviderStream {
        lock(&self.requests).push(request);
        let events = match lock(&self.turns).pop_front() {
            Some(events) if !events.is_empty() => events,
            _ => vec![StreamEvent::Finish(FinishReason::Stop)],
        };
        Box::pin(futures_util::stream::iter(
            events.into_iter().map(Ok::<StreamEvent, ProviderError>),
        ))
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ChatMessage, ChatRole, ContentPart};
    use futures_util::StreamExt;
    use smutje_protocol::ModelInfo;

    fn request() -> ChatRequest {
        ChatRequest {
            model: "m1".to_string(),
            system: None,
            messages: vec![ChatMessage {
                role: ChatRole::User,
                parts: vec![ContentPart::Text("hello".to_string())],
            }],
            tools: Vec::new(),
            temperature: None,
            max_output_tokens: None,
        }
    }

    async fn collect(provider: &MockProvider, request: ChatRequest) -> Vec<StreamEvent> {
        provider
            .stream(request)
            .map(|item| item.expect("mock stream never errors"))
            .collect()
            .await
    }

    #[tokio::test]
    async fn scripts_turns_and_records_requests() {
        let mock = MockProvider::new(
            "mock",
            vec![ModelInfo {
                provider: "mock".to_string(),
                id: "m1".to_string(),
                name: "M1".to_string(),
                context_window: 1_000,
                max_output_tokens: 100,
                supports_tools: false,
                supports_reasoning: false,
                cost: None,
            }],
            vec![vec![
                StreamEvent::TextDelta("hi".to_string()),
                StreamEvent::Finish(FinishReason::Stop),
            ]],
        );

        assert_eq!(
            collect(&mock, request()).await,
            vec![
                StreamEvent::TextDelta("hi".to_string()),
                StreamEvent::Finish(FinishReason::Stop),
            ]
        );

        assert_eq!(
            collect(&mock, request()).await,
            vec![StreamEvent::Finish(FinishReason::Stop)]
        );

        mock.push_turn(vec![StreamEvent::TextDelta("again".to_string())]);
        assert_eq!(
            collect(&mock, request()).await,
            vec![StreamEvent::TextDelta("again".to_string())]
        );

        assert_eq!(mock.requests().len(), 3);
        assert_eq!(mock.requests()[0].model, "m1");
    }

    #[tokio::test]
    async fn empty_turn_emits_stop() {
        let mock = MockProvider::new("mock", Vec::new(), vec![Vec::new()]);
        assert_eq!(
            collect(&mock, request()).await,
            vec![StreamEvent::Finish(FinishReason::Stop)]
        );
    }

    #[tokio::test]
    async fn list_models_returns_configured_models() {
        let models = vec![ModelInfo {
            provider: "mock".to_string(),
            id: "m1".to_string(),
            name: "M1".to_string(),
            context_window: 1_000,
            max_output_tokens: 100,
            supports_tools: false,
            supports_reasoning: false,
            cost: None,
        }];
        let mock = MockProvider::new("mock", models.clone(), Vec::new());
        assert_eq!(mock.list_models().await.expect("models"), models);
    }
}
