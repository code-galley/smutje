// SPDX-License-Identifier: AGPL-3.0-or-later
//! Provider configuration and model listing endpoints.

use std::{collections::BTreeMap, time::Duration};

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};
use smutje_config::ConfigLoader;
use smutje_protocol::{
    CreateProviderRequest, ModelList, ProviderApi, ProviderCredentialStatus, ProviderList,
    ProviderSource, ProviderSummary, ProviderTestResponse, UpdateProviderCredentialRequest,
    UpdateProviderRequest,
};
use smutje_storage::{
    NewProviderDefinition, ProviderCredentialRepository, ProviderCredentialSummary,
    ProviderDefinition, ProviderDefinitionRepository, ProviderSecretUpdate,
};
use url::Url;

use crate::{auth_service::AuthContext, error::ApiError, providers_setup, state::AppState};

const MODEL_LIST_TIMEOUT: Duration = Duration::from_secs(10);

/// `GET /api/v1/providers`
pub async fn list(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
) -> Result<Json<ProviderList>, ApiError> {
    let config = ConfigLoader::new(&state.settings.data_dir)
        .load()
        .map_err(ApiError::internal)?;
    let definitions = state
        .store
        .list_user_provider_definitions(context.user.id)
        .await?;
    let credentials = state
        .store
        .list_provider_credentials(context.user.id)
        .await?;
    let definition_by_id: BTreeMap<&str, &ProviderDefinition> = definitions
        .iter()
        .map(|definition| (definition.id.as_str(), definition))
        .collect();
    let credential_by_id: BTreeMap<&str, &ProviderCredentialSummary> = credentials
        .iter()
        .map(|credential| (credential.provider_id.as_str(), credential))
        .collect();
    let registry = providers_setup::build_registry(
        &config,
        &state.store,
        &state.cipher,
        context.user.id,
        state.mock.clone(),
    )
    .await
    .map_err(ApiError::internal)?;

    let mut items = Vec::new();
    for (id, name) in registry.providers() {
        let definition = definition_by_id.get(id.as_str()).copied();
        // A user definition is the only editable source. Environment keys are
        // checked before config because a preset the server process can already
        // reach is what the id identifies, not just its config entry.
        let source = if definition.is_some() {
            ProviderSource::User
        } else if providers_setup::provider_has_environment(&id) {
            ProviderSource::Environment
        } else {
            ProviderSource::Config
        };
        let (api, base_url) = match definition {
            Some(definition) => (Some(definition.api), Some(definition.base_url.clone())),
            None => {
                let config_base_url = config.config.provider.get(&id).and_then(|provider| {
                    provider
                        .options
                        .base_url
                        .clone()
                        .or_else(|| provider.api.clone())
                });
                let credential_base_url = credential_by_id
                    .get(id.as_str())
                    .and_then(|credential| credential.base_url.clone());
                let base_url = config_base_url
                    .or(credential_base_url)
                    .or_else(|| providers_setup::environment_base_url(&id));
                let api = if id == "anthropic" {
                    ProviderApi::Anthropic
                } else {
                    ProviderApi::Openai
                };
                (Some(api), base_url)
            }
        };
        // A failed listing is reported rather than dropped: an empty list with
        // no reason reads as "this provider has no models", when it almost
        // always means a wrong base URL or a rejected key.
        let (models, error) = match registry.get(&id) {
            Some(provider) => {
                match tokio::time::timeout(MODEL_LIST_TIMEOUT, provider.list_models()).await {
                    Ok(Ok(models)) => (models, None),
                    Ok(Err(error)) => {
                        tracing::warn!(provider = %id, %error, "listing models failed");
                        (Vec::new(), Some(error.to_string()))
                    }
                    Err(_) => (
                        Vec::new(),
                        Some(format!("timed out after {}s", MODEL_LIST_TIMEOUT.as_secs())),
                    ),
                }
            }
            None => (Vec::new(), None),
        };
        items.push(ProviderSummary {
            id,
            name,
            // A provider is registered only when credentials, a base URL, or a
            // config entry made it usable.
            configured: true,
            source,
            api,
            base_url,
            models,
            error,
        });
    }
    Ok(Json(ProviderList { items }))
}

/// `POST /api/v1/providers`
pub async fn create(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Json(request): Json<CreateProviderRequest>,
) -> Result<(StatusCode, Json<ProviderSummary>), ApiError> {
    validate_defined_provider_id(&request.id)?;
    let name = request.name.trim();
    if name.is_empty() {
        return Err(ApiError::BadRequest(
            "provider name must not be empty".into(),
        ));
    }
    let base_url = request.base_url.trim();
    validate_base_url(base_url)?;

    if state
        .store
        .get_user_provider_definition(context.user.id, &request.id)
        .await?
        .is_some()
    {
        return Err(ApiError::Conflict(format!(
            "provider `{}` is already defined",
            request.id
        )));
    }

    let api_key = request
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|key| !key.is_empty());
    let secret_ciphertext = api_key
        .map(|key| state.cipher.encrypt(key))
        .transpose()
        .map_err(ApiError::internal)?;
    let definition = state
        .store
        .create_user_provider_definition(
            context.user.id,
            NewProviderDefinition {
                id: request.id,
                name: name.to_string(),
                api: request.api,
                base_url: base_url.to_string(),
            },
            secret_ciphertext.as_deref(),
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(ProviderSummary {
            id: definition.id,
            name: definition.name,
            configured: true,
            source: ProviderSource::User,
            api: Some(definition.api),
            base_url: Some(definition.base_url),
            // Clients reload `GET /providers` to list models; probing here
            // would turn a create into a slow network call.
            models: Vec::new(),
            error: None,
        }),
    ))
}

/// `PATCH /api/v1/providers/{provider_id}`
pub async fn update(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(provider_id): Path<String>,
    Json(request): Json<UpdateProviderRequest>,
) -> Result<Json<ProviderCredentialStatus>, ApiError> {
    validate_defined_provider_id(&provider_id)?;
    if state
        .store
        .get_user_provider_definition(context.user.id, &provider_id)
        .await?
        .is_none()
    {
        return Err(ApiError::BadRequest(
            "that provider is server-managed".into(),
        ));
    }

    let name = match request.name {
        Some(name) => {
            let name = name.trim();
            if name.is_empty() {
                return Err(ApiError::BadRequest(
                    "provider name must not be empty".into(),
                ));
            }
            Some(name.to_string())
        }
        None => None,
    };
    let base_url = match request.base_url {
        Some(base_url) => {
            let base_url = base_url.trim();
            validate_base_url(base_url)?;
            Some(base_url.to_string())
        }
        None => None,
    };
    let secret = match request.api_key {
        Some(key) => {
            let key = key.trim();
            if key.is_empty() {
                ProviderSecretUpdate::Clear
            } else {
                ProviderSecretUpdate::Replace(
                    state.cipher.encrypt(key).map_err(ApiError::internal)?,
                )
            }
        }
        None => ProviderSecretUpdate::Keep,
    };

    let Some(definition) = state
        .store
        .update_user_provider_definition(
            context.user.id,
            &provider_id,
            name.as_deref(),
            base_url.as_deref(),
            secret,
        )
        .await?
    else {
        return Err(ApiError::NotFound("provider"));
    };
    Ok(Json(ProviderCredentialStatus {
        provider_id: definition.id,
        has_api_key: definition.has_secret,
        base_url: Some(definition.base_url),
    }))
}

/// `DELETE /api/v1/providers/{provider_id}`
pub async fn delete(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(provider_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    validate_defined_provider_id(&provider_id)?;
    if state
        .store
        .get_user_provider_definition(context.user.id, &provider_id)
        .await?
        .is_none()
    {
        return Err(ApiError::BadRequest(
            "that provider is server-managed".into(),
        ));
    }
    let deleted = state
        .store
        .delete_user_provider_definition(context.user.id, &provider_id)
        .await?;
    if deleted {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound("provider"))
    }
}

/// `POST /api/v1/providers/{provider_id}/test`
pub async fn test_provider(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(provider_id): Path<String>,
) -> Result<Json<ProviderTestResponse>, ApiError> {
    validate_defined_provider_id(&provider_id)?;
    let config = ConfigLoader::new(&state.settings.data_dir)
        .load()
        .map_err(ApiError::internal)?;
    let provider = match providers_setup::build_provider(
        &config,
        &state.store,
        &state.cipher,
        context.user.id,
        &provider_id,
    )
    .await
    {
        Ok(Some(provider)) => provider,
        Ok(None) => return Err(ApiError::NotFound("provider")),
        // A broken definition is a provider failure like any other; the test
        // endpoint answers it in-band rather than with a 500.
        Err(error) => {
            return Ok(Json(ProviderTestResponse {
                ok: false,
                models: 0,
                error: Some(error.to_string()),
            }));
        }
    };
    let response = match tokio::time::timeout(MODEL_LIST_TIMEOUT, provider.list_models()).await {
        Ok(Ok(models)) => ProviderTestResponse {
            ok: true,
            models: u32::try_from(models.len()).unwrap_or(u32::MAX),
            error: None,
        },
        Ok(Err(error)) => ProviderTestResponse {
            ok: false,
            models: 0,
            error: Some(error.to_string()),
        },
        Err(_) => ProviderTestResponse {
            ok: false,
            models: 0,
            error: Some(format!("timed out after {}s", MODEL_LIST_TIMEOUT.as_secs())),
        },
    };
    Ok(Json(response))
}

/// `GET /api/v1/models`
pub async fn models(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
) -> Result<Json<ModelList>, ApiError> {
    let config = ConfigLoader::new(&state.settings.data_dir)
        .load()
        .map_err(ApiError::internal)?;
    let registry = providers_setup::build_registry(
        &config,
        &state.store,
        &state.cipher,
        context.user.id,
        state.mock.clone(),
    )
    .await
    .map_err(ApiError::internal)?;
    Ok(Json(ModelList {
        items: registry.list_models().await,
    }))
}

/// `PUT /api/v1/providers/{provider_id}/credentials`
pub async fn put_credentials(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(provider_id): Path<String>,
    Json(request): Json<UpdateProviderCredentialRequest>,
) -> Result<Json<ProviderCredentialStatus>, ApiError> {
    validate_provider_id(&provider_id)?;
    let api_key = request
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|key| !key.is_empty());
    state
        .store
        .upsert_provider_credential(
            context.user.id,
            &provider_id,
            &state.cipher,
            api_key,
            request.base_url.as_deref(),
        )
        .await?;
    let status = state
        .store
        .list_provider_credentials(context.user.id)
        .await?
        .into_iter()
        .find(|summary| summary.provider_id == provider_id);
    Ok(Json(ProviderCredentialStatus {
        provider_id,
        has_api_key: status.as_ref().is_some_and(|summary| summary.has_api_key),
        base_url: status.and_then(|summary| summary.base_url),
    }))
}

/// `DELETE /api/v1/providers/{provider_id}/credentials`
pub async fn delete_credentials(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(provider_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    validate_provider_id(&provider_id)?;
    let deleted = state
        .store
        .delete_provider_credential(context.user.id, &provider_id)
        .await?;
    if deleted {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound("provider credential"))
    }
}

fn validate_provider_id(provider_id: &str) -> Result<(), ApiError> {
    if provider_id.is_empty() || provider_id.len() > 64 {
        return Err(ApiError::BadRequest("invalid provider id".into()));
    }
    if !provider_id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        return Err(ApiError::BadRequest(
            "provider id may only contain letters, digits, '-', '_' and '.'".into(),
        ));
    }
    Ok(())
}

/// The stricter id rule for user-defined providers:
/// `^[a-z0-9][a-z0-9._-]{0,47}$`.
fn validate_defined_provider_id(provider_id: &str) -> Result<(), ApiError> {
    let bytes = provider_id.as_bytes();
    let valid_length = !bytes.is_empty() && bytes.len() <= 48;
    let valid_first = bytes
        .first()
        .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
    let valid_rest = bytes.iter().skip(1).all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
    });
    if valid_length && valid_first && valid_rest {
        Ok(())
    } else {
        Err(ApiError::BadRequest(
            "provider id must match ^[a-z0-9][a-z0-9._-]{0,47}$".into(),
        ))
    }
}

fn validate_base_url(base_url: &str) -> Result<(), ApiError> {
    if base_url.is_empty() {
        return Err(ApiError::BadRequest("base URL must not be empty".into()));
    }
    let url = Url::parse(base_url).map_err(|_| ApiError::BadRequest("invalid base URL".into()))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(ApiError::BadRequest(
            "base URL must be an absolute http(s) URL".into(),
        ));
    }
    Ok(())
}
