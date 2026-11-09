// SPDX-License-Identifier: AGPL-3.0-or-later
//! Scripted mock provider used by end-to-end tests and demos.
//!
//! The script is a small JSON document:
//!
//! ```json
//! {
//!   "models": [{ "id": "mock-model", "context_window": 32000 }],
//!   "turns": [
//!     [{ "type": "text", "text": "Looking." },
//!      { "type": "tool_call", "id": "c1", "name": "read", "input": { "path": "a.txt" } }],
//!     [{ "type": "text", "text": "Done." }]
//!   ]
//! }
//! ```
//!
//! Each model call consumes one turn. When the script runs out the provider
//! emits an empty `stop` turn so a stray call cannot hang a test.

use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;
use smutje_protocol::{ModelCost, ModelInfo};
use smutje_providers::{FinishReason, MockProvider, StreamEvent};

#[derive(Debug, Deserialize)]
struct MockScript {
    #[serde(default)]
    models: Vec<MockModel>,
    #[serde(default)]
    turns: Vec<Vec<MockStep>>,
}

#[derive(Debug, Deserialize)]
struct MockModel {
    id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    context_window: Option<u64>,
    #[serde(default)]
    max_output_tokens: Option<u64>,
    #[serde(default)]
    supports_tools: Option<bool>,
    #[serde(default)]
    supports_reasoning: Option<bool>,
    #[serde(default)]
    cost: Option<MockCost>,
}

#[derive(Debug, Deserialize)]
struct MockCost {
    input_per_million: f64,
    output_per_million: f64,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum MockStep {
    Text {
        text: String,
    },
    Reasoning {
        text: String,
    },
    ToolCall {
        id: String,
        name: String,
        #[serde(default)]
        input: serde_json::Value,
    },
    Usage {
        #[serde(default)]
        input_tokens: u64,
        #[serde(default)]
        output_tokens: u64,
        #[serde(default)]
        cost_usd: Option<f64>,
    },
    Finish {
        #[serde(default)]
        reason: MockFinishReason,
    },
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum MockFinishReason {
    #[default]
    Stop,
    ToolCalls,
    Length,
    ContentFilter,
}

impl From<MockFinishReason> for FinishReason {
    fn from(reason: MockFinishReason) -> Self {
        match reason {
            MockFinishReason::Stop => Self::Stop,
            MockFinishReason::ToolCalls => Self::ToolCalls,
            MockFinishReason::Length => Self::Length,
            MockFinishReason::ContentFilter => Self::ContentFilter,
        }
    }
}

/// Loads a mock provider from a JSON script.
pub fn load_mock_provider(path: &Path) -> Result<MockProvider> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("reading mock script {}", path.display()))?;
    let script: MockScript = serde_json::from_str(&raw)
        .with_context(|| format!("parsing mock script {}", path.display()))?;
    Ok(build_provider(script))
}

fn build_provider(script: MockScript) -> MockProvider {
    let models = if script.models.is_empty() {
        vec![default_model()]
    } else {
        script.models.into_iter().map(to_model_info).collect()
    };

    let turns = script
        .turns
        .into_iter()
        .map(|steps| {
            let mut events = Vec::with_capacity(steps.len() + 1);
            let mut has_tool_call = false;
            let mut has_finish = false;
            for step in steps {
                match step {
                    MockStep::Text { text } => events.push(StreamEvent::TextDelta(text)),
                    MockStep::Reasoning { text } => {
                        events.push(StreamEvent::ReasoningDelta(text));
                    }
                    MockStep::ToolCall { id, name, input } => {
                        has_tool_call = true;
                        events.push(StreamEvent::ToolCall(smutje_providers::ToolCall {
                            id,
                            name,
                            input,
                        }));
                    }
                    MockStep::Usage {
                        input_tokens,
                        output_tokens,
                        cost_usd,
                    } => events.push(StreamEvent::Usage(smutje_protocol::TokenUsage {
                        input_tokens,
                        output_tokens,
                        cost_usd,
                    })),
                    MockStep::Finish { reason } => {
                        has_finish = true;
                        events.push(StreamEvent::Finish(reason.into()));
                    }
                }
            }
            if !has_finish {
                events.push(StreamEvent::Finish(if has_tool_call {
                    FinishReason::ToolCalls
                } else {
                    FinishReason::Stop
                }));
            }
            events
        })
        .collect();

    MockProvider::new("mock", models, turns)
}

fn to_model_info(model: MockModel) -> ModelInfo {
    ModelInfo {
        provider: "mock".to_string(),
        name: model.name.unwrap_or_else(|| model.id.clone()),
        id: model.id,
        context_window: model.context_window.unwrap_or(32_000),
        max_output_tokens: model.max_output_tokens.unwrap_or(4_096),
        supports_tools: model.supports_tools.unwrap_or(true),
        supports_reasoning: model.supports_reasoning.unwrap_or(false),
        cost: model.cost.map(|cost| ModelCost {
            input_per_million: cost.input_per_million,
            output_per_million: cost.output_per_million,
        }),
    }
}

fn default_model() -> ModelInfo {
    ModelInfo {
        provider: "mock".to_string(),
        id: "mock-model".to_string(),
        name: "Mock model".to_string(),
        context_window: 32_000,
        max_output_tokens: 4_096,
        supports_tools: true,
        supports_reasoning: false,
        cost: None,
    }
}

#[cfg(test)]
mod tests {
    use smutje_providers::Provider;

    use super::*;

    #[tokio::test]
    async fn script_turns_get_implicit_finish() {
        let script: MockScript = serde_json::from_str(
            r#"{
                "models": [{"id": "m"}],
                "turns": [
                    [{"type": "tool_call", "id": "c1", "name": "read", "input": {"path": "a"}}],
                    [{"type": "text", "text": "done"}]
                ]
            }"#,
        )
        .unwrap();
        let provider = build_provider(script);
        let models = provider.list_models().await.unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].qualified_id(), "mock/m");
    }
}
