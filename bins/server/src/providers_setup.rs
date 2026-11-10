// SPDX-License-Identifier: AGPL-3.0-or-later
//! Builds the provider registry from environment variables, stored
//! credentials, and OpenCode-compatible configuration.

use std::{collections::BTreeMap, sync::Arc};

use anyhow::{Context, Result};
use smutje_config::{LoadedConfig, ModelConfig, ProviderConfig};
use smutje_protocol::{ModelCost, ModelInfo, UserId};
use smutje_providers::{
    AnthropicConfig, AnthropicProvider, AuthStyle, MockProvider, OpenAiCompatConfig,
    OpenAiCompatibleProvider, Provider, ProviderRegistry, azure, deepseek, gemini, groq, mistral,
    ollama, openai, openrouter, xai,
};
use smutje_storage::{PgStore, ProviderCredentialRepository, SecretCipher};

/// Builds the registry for one request/turn.
pub async fn build_registry(
    config: &LoadedConfig,
    store: &PgStore,
    cipher: &SecretCipher,
    user: UserId,
    mock: Option<Arc<MockProvider>>,
) -> Result<ProviderRegistry> {
    let mut registry = ProviderRegistry::new();

    if let Some(mock) = mock {
        registry.register(mock);
    }

    // Environment-provided keys are the simplest setup for local development.
    if let Some(key) = env("OPENAI_API_KEY") {
        let provider = match env("SMUTJE_OPENAI_BASE_URL") {
            Some(base_url) => openai_compatible(
                "openai",
                "OpenAI",
                base_url,
                Some(key),
                AuthStyle::Bearer,
                Vec::new(),
                BTreeMap::new(),
            )?,
            None => openai(key),
        };
        registry.register(Arc::new(provider));
    }
    if let Some(key) = env("ANTHROPIC_API_KEY") {
        let base_url = env("SMUTJE_ANTHROPIC_BASE_URL")
            .unwrap_or_else(|| "https://api.anthropic.com".to_string());
        registry.register(Arc::new(
            AnthropicProvider::new(AnthropicConfig {
                api_key: key,
                base_url,
                version: "2023-06-01".to_string(),
                models: Vec::new(),
            })
            .context("creating Anthropic provider")?,
        ));
    }
    if let Some(base_url) = env("SMUTJE_OLLAMA_BASE_URL").or_else(|| env("OLLAMA_BASE_URL")) {
        registry.register(Arc::new(ollama(base_url)));
    } else if env("SMUTJE_ENABLE_OLLAMA").is_some_and(|value| value == "1") {
        registry.register(Arc::new(ollama("http://127.0.0.1:11434/v1")));
    }
    if let Some(key) = env("OPENROUTER_API_KEY") {
        registry.register(Arc::new(openrouter(key)));
    }
    if let Some(key) = env("GROQ_API_KEY") {
        registry.register(Arc::new(groq(key)));
    }
    if let Some(key) = env("DEEPSEEK_API_KEY") {
        registry.register(Arc::new(deepseek(key)));
    }
    if let Some(key) = env("XAI_API_KEY") {
        registry.register(Arc::new(xai(key)));
    }
    if let Some(key) = env("MISTRAL_API_KEY") {
        registry.register(Arc::new(mistral(key)));
    }
    if let Some(key) = env("GEMINI_API_KEY").or_else(|| env("GOOGLE_API_KEY")) {
        registry.register(Arc::new(gemini(key)));
    }
    if let (Some(key), Some(endpoint)) = (env("AZURE_OPENAI_API_KEY"), env("AZURE_OPENAI_ENDPOINT"))
    {
        registry.register(Arc::new(azure(key, endpoint)));
    }

    // Stored credentials take precedence over the environment.
    let summaries = store
        .list_provider_credentials(user)
        .await
        .context("listing provider credentials")?;
    for summary in summaries {
        let Some(credential) = store
            .get_provider_credential(user, &summary.provider_id, cipher)
            .await
            .with_context(|| format!("loading credential for {}", summary.provider_id))?
        else {
            continue;
        };
        let api_key = credential
            .api_key
            .or_else(|| env_for_provider(&summary.provider_id));
        let base_url = credential.base_url;
        if let Some(provider) =
            provider_from_id(&summary.provider_id, api_key, base_url, Vec::new())
        {
            registry.register(provider);
        } else {
            tracing::warn!(
                provider = %summary.provider_id,
                "stored credential has no known provider preset and no base URL"
            );
        }
    }

    // OpenCode configuration providers are explicit and win last.
    for (id, provider_config) in &config.config.provider {
        match provider_from_opencode(id, provider_config) {
            Ok(Some(provider)) => registry.register(provider),
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(provider = %id, %error, "skipping invalid provider config")
            }
        }
    }

    if registry.providers().is_empty() {
        tracing::warn!(
            "no model provider configured; set OPENAI_API_KEY, ANTHROPIC_API_KEY, \
             SMUTJE_OLLAMA_BASE_URL, or add a provider to opencode.json"
        );
    }
    Ok(registry)
}

fn env_for_provider(provider_id: &str) -> Option<String> {
    match provider_id {
        "openai" => env("OPENAI_API_KEY"),
        "anthropic" => env("ANTHROPIC_API_KEY"),
        "openrouter" => env("OPENROUTER_API_KEY"),
        "groq" => env("GROQ_API_KEY"),
        "deepseek" => env("DEEPSEEK_API_KEY"),
        "xai" => env("XAI_API_KEY"),
        "mistral" => env("MISTRAL_API_KEY"),
        "gemini" => env("GEMINI_API_KEY").or_else(|| env("GOOGLE_API_KEY")),
        "azure" => env("AZURE_OPENAI_API_KEY"),
        _ => None,
    }
}

fn provider_from_id(
    id: &str,
    api_key: Option<String>,
    base_url: Option<String>,
    models: Vec<ModelInfo>,
) -> Option<Arc<dyn Provider>> {
    if id == "ollama" {
        return Some(Arc::new(ollama(
            base_url.unwrap_or_else(|| "http://127.0.0.1:11434/v1".to_string()),
        )));
    }
    let Some(key) = api_key else {
        // Local/no-auth OpenAI-compatible endpoints may be configured with an
        // empty key and an explicit base URL. Anthropic requires a key.
        if id == "anthropic" {
            return None;
        }
        let base_url = base_url?;
        return Some(Arc::new(
            openai_compatible(
                id,
                id,
                base_url,
                None,
                AuthStyle::None,
                models,
                BTreeMap::new(),
            )
            .ok()?,
        ));
    };
    let provider: Arc<dyn Provider> = match id {
        "openai" => Arc::new(match base_url {
            Some(base_url) => openai_compatible(
                "openai",
                "OpenAI",
                base_url,
                Some(key),
                AuthStyle::Bearer,
                models,
                BTreeMap::new(),
            )
            .ok()?,
            None => openai(key),
        }),
        "anthropic" => Arc::new(
            AnthropicProvider::new(AnthropicConfig {
                api_key: key,
                base_url: base_url.unwrap_or_else(|| "https://api.anthropic.com".to_string()),
                version: "2023-06-01".to_string(),
                models,
            })
            .ok()?,
        ),
        "openrouter" => Arc::new(openrouter(key)),
        "groq" => Arc::new(groq(key)),
        "deepseek" => Arc::new(deepseek(key)),
        "xai" => Arc::new(xai(key)),
        "mistral" => Arc::new(mistral(key)),
        "gemini" => Arc::new(gemini(key)),
        "azure" => Arc::new(azure(key, base_url?)),
        _ => {
            let base_url = base_url?;
            Arc::new(
                openai_compatible(
                    id,
                    id,
                    base_url,
                    Some(key),
                    AuthStyle::Bearer,
                    models,
                    BTreeMap::new(),
                )
                .ok()?,
            )
        }
    };
    Some(provider)
}

fn provider_from_opencode(id: &str, config: &ProviderConfig) -> Result<Option<Arc<dyn Provider>>> {
    let base_url = config
        .options
        .base_url
        .clone()
        .or_else(|| config.api.clone());
    let Some(base_url) = base_url else {
        return Ok(None);
    };
    let api_key = config.options.api_key.clone();
    let auth = if id == "azure" || id.starts_with("azure") {
        AuthStyle::ApiKeyHeader("api-key".to_string())
    } else if api_key.is_some() {
        AuthStyle::Bearer
    } else {
        AuthStyle::None
    };
    let models = config
        .models
        .iter()
        .map(|(model_id, model)| model_info(id, model_id, model))
        .collect();
    let headers: BTreeMap<String, String> = config
        .options
        .headers
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let name = config.name.clone().unwrap_or_else(|| id.to_string());
    let provider = openai_compatible(id, &name, base_url, api_key, auth, models, headers)?;
    Ok(Some(Arc::new(provider)))
}

fn openai_compatible(
    id: &str,
    name: &str,
    base_url: String,
    api_key: Option<String>,
    auth: AuthStyle,
    models: Vec<ModelInfo>,
    headers: BTreeMap<String, String>,
) -> Result<OpenAiCompatibleProvider> {
    OpenAiCompatibleProvider::new(OpenAiCompatConfig {
        id: id.to_string(),
        name: name.to_string(),
        base_url,
        api_key,
        auth,
        headers,
        models,
        extra_body: serde_json::Map::new(),
    })
    .with_context(|| format!("creating provider {id}"))
}

fn model_info(provider: &str, id: &str, model: &ModelConfig) -> ModelInfo {
    ModelInfo {
        provider: provider.to_string(),
        id: id.to_string(),
        name: model.name.clone().unwrap_or_else(|| id.to_string()),
        context_window: model.context.unwrap_or(128_000),
        max_output_tokens: model.output.unwrap_or(8_192),
        supports_tools: model.tool_call.unwrap_or(true),
        supports_reasoning: model.reasoning.unwrap_or(false),
        cost: model.cost.as_ref().map(|cost| ModelCost {
            input_per_million: cost.input,
            output_per_million: cost.output,
        }),
    }
}

fn env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}
