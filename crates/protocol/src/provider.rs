// SPDX-License-Identifier: AGPL-3.0-or-later
//! Provider-facing wire types shared by the server, clients, and API.

use serde::{Deserialize, Serialize};

/// Per-million-token pricing for a model.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ModelCost {
    /// USD per million input tokens.
    pub input_per_million: f64,
    /// USD per million output tokens.
    pub output_per_million: f64,
}

/// Metadata about a model exposed by a provider.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelInfo {
    /// Provider id, for example `anthropic` or `ollama`.
    pub provider: String,
    /// Model id within the provider.
    pub id: String,
    /// Human readable model name.
    pub name: String,
    /// Maximum context window in tokens.
    pub context_window: u64,
    /// Maximum output tokens per response.
    pub max_output_tokens: u64,
    /// Whether the model supports tool/function calling.
    #[serde(default)]
    pub supports_tools: bool,
    /// Whether the model exposes reasoning/thinking output.
    #[serde(default)]
    pub supports_reasoning: bool,
    /// Pricing, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<ModelCost>,
}

impl ModelInfo {
    /// Returns the fully qualified `provider/model` identifier.
    #[must_use]
    pub fn qualified_id(&self) -> String {
        format!("{}/{}", self.provider, self.id)
    }
}

/// Token usage and cost of one model call.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    /// Prompt tokens billed.
    #[serde(default)]
    pub input_tokens: u64,
    /// Completion tokens billed.
    #[serde(default)]
    pub output_tokens: u64,
    /// Total cost in USD, when pricing is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
}

impl TokenUsage {
    /// Sum of input and output tokens.
    #[must_use]
    pub const fn total_tokens(&self) -> u64 {
        self.input_tokens + self.output_tokens
    }

    /// Adds two usage records, keeping any known cost.
    #[must_use]
    pub fn saturating_add(self, other: Self) -> Self {
        Self {
            input_tokens: self.input_tokens.saturating_add(other.input_tokens),
            output_tokens: self.output_tokens.saturating_add(other.output_tokens),
            cost_usd: match (self.cost_usd, other.cost_usd) {
                (Some(a), Some(b)) => Some(a + b),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            },
        }
    }
}

/// A provider as exposed by the server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderSummary {
    /// Provider id.
    pub id: String,
    /// Human readable provider name.
    pub name: String,
    /// Whether credentials or a base URL are configured.
    pub configured: bool,
    /// Models this provider currently advertises.
    #[serde(default)]
    pub models: Vec<ModelInfo>,
    /// Why the model list is empty, when listing them failed.
    ///
    /// A configured provider that answers with an error is not the same as one
    /// that genuinely offers no models, and the difference is almost always a
    /// wrong base URL or a rejected key. Clients show this instead of an
    /// unexplained empty list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Request body for `PUT /api/v1/providers/{provider_id}/credentials`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct UpdateProviderCredentialRequest {
    /// API key. Omitted or empty keeps the existing key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    /// Override base URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
}

/// Response for provider credential updates. Secrets are never echoed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderCredentialStatus {
    /// Provider id.
    pub provider_id: String,
    /// Whether a secret is stored.
    pub has_api_key: bool,
    /// Configured base URL, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_info_round_trips() {
        let model = ModelInfo {
            provider: "anthropic".into(),
            id: "claude-sonnet-4".into(),
            name: "Claude Sonnet 4".into(),
            context_window: 200_000,
            max_output_tokens: 8_192,
            supports_tools: true,
            supports_reasoning: true,
            cost: Some(ModelCost {
                input_per_million: 3.0,
                output_per_million: 15.0,
            }),
        };
        let json = serde_json::to_string(&model).unwrap();
        let back: ModelInfo = serde_json::from_str(&json).unwrap();
        assert_eq!(back, model);
        assert_eq!(back.qualified_id(), "anthropic/claude-sonnet-4");
    }

    #[test]
    fn usage_accumulates() {
        let a = TokenUsage {
            input_tokens: 10,
            output_tokens: 5,
            cost_usd: Some(0.01),
        };
        let b = TokenUsage {
            input_tokens: 3,
            output_tokens: 2,
            cost_usd: None,
        };
        let total = a.saturating_add(b);
        assert_eq!(total.total_tokens(), 20);
        assert_eq!(total.cost_usd, Some(0.01));
    }

    #[test]
    fn credential_request_defaults() {
        let request: UpdateProviderCredentialRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(request, UpdateProviderCredentialRequest::default());
    }
}
