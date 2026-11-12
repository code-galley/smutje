// SPDX-License-Identifier: AGPL-3.0-or-later
//! Provider configuration and model listing endpoints.

use std::time::Duration;

use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};
use smutje_config::ConfigLoader;
use smutje_protocol::{
    ModelList, ProviderCredentialStatus, ProviderList, ProviderSummary,
    UpdateProviderCredentialRequest,
};
use smutje_storage::ProviderCredentialRepository;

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
            models,
            error,
        });
    }
    Ok(Json(ProviderList { items }))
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
