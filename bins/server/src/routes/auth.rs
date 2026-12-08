// SPDX-License-Identifier: AGPL-3.0-or-later
//! Login, account linking, token, and device endpoints.

use axum::{
    Extension, Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use smutje_auth::{AtProtoSession, Identity};
use smutje_protocol::{
    AtProtoLoginStartRequest, AuthExchangeRequest, AuthSessionResponse, DeviceId, DeviceInfo,
    DeviceList, LoginProviderInfo, LoginProviderList, LoginStartResponse, MeResponse,
    OAuthClientMetadata, OidcLoginStartRequest, RefreshTokenRequest, UserId,
};
use url::Url;

use crate::{
    auth::bearer_token,
    auth_service::{AuthContext, AuthError, StoredLoginState},
    error::ApiError,
    state::AppState,
};

#[derive(Debug, Deserialize)]
pub struct CallbackQuery {
    code: String,
    state: String,
    #[serde(default)]
    iss: Option<String>,
}

/// `GET /api/v1/auth/providers`
pub async fn providers(State(state): State<AppState>) -> Json<LoginProviderList> {
    let mut items: Vec<LoginProviderInfo> = state
        .auth_client
        .config()
        .providers()
        .into_iter()
        .map(|provider| LoginProviderInfo {
            id: provider.id,
            name: provider.name,
            kind: match provider.kind {
                smutje_auth::ProviderKind::Oidc => "oidc".to_string(),
                smutje_auth::ProviderKind::GitHub => "github".to_string(),
                smutje_auth::ProviderKind::Matrix => "matrix".to_string(),
            },
        })
        .collect();
    if state.auth_client.config().atproto.is_some() {
        items.push(LoginProviderInfo {
            id: "atproto".to_string(),
            name: "AT Protocol".to_string(),
            kind: "atproto".to_string(),
        });
    }
    Json(LoginProviderList { items })
}

/// `POST /api/v1/auth/atproto/start`
pub async fn atproto_start(
    State(state): State<AppState>,
    Json(request): Json<AtProtoLoginStartRequest>,
) -> Result<Json<LoginStartResponse>, ApiError> {
    start_atproto(
        &state,
        &request.handle,
        request.device,
        None,
        request.app_redirect,
    )
    .await
}

/// `POST /api/v1/auth/link/atproto/start`
pub async fn atproto_link_start(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Json(request): Json<AtProtoLoginStartRequest>,
) -> Result<Json<LoginStartResponse>, ApiError> {
    start_atproto(
        &state,
        &request.handle,
        request.device,
        Some(context.user.id),
        None,
    )
    .await
}

/// `POST /api/v1/auth/oidc/{provider}/start`
pub async fn oidc_start(
    State(state): State<AppState>,
    Path(provider): Path<String>,
    Json(request): Json<OidcLoginStartRequest>,
) -> Result<Json<LoginStartResponse>, ApiError> {
    start_oidc(
        &state,
        &provider,
        request.device,
        None,
        request.app_redirect,
    )
    .await
}

/// `POST /api/v1/auth/link/oidc/{provider}/start`
pub async fn oidc_link_start(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(provider): Path<String>,
    Json(request): Json<OidcLoginStartRequest>,
) -> Result<Json<LoginStartResponse>, ApiError> {
    start_oidc(
        &state,
        &provider,
        request.device,
        Some(context.user.id),
        None,
    )
    .await
}

/// `GET /api/v1/auth/callback/atproto`
pub async fn atproto_callback(
    State(state): State<AppState>,
    Query(query): Query<CallbackQuery>,
) -> Result<Response, ApiError> {
    let stored = state
        .auth_svc
        .take_login_state(&query.state)
        .await
        .map_err(ApiError::from)?;
    let Some(stored) = stored else {
        return Err(ApiError::BadRequest(
            "unknown or expired login state".into(),
        ));
    };
    let login = state
        .auth_client
        .complete_atproto(&query.code, query.iss.as_deref(), &stored.login)
        .await
        .map_err(auth_error)?;
    complete_login(&state, login.identity, login.session, stored).await
}

/// `GET /api/v1/auth/callback/oidc/{provider}`
pub async fn oidc_callback(
    State(state): State<AppState>,
    Path(provider): Path<String>,
    Query(query): Query<CallbackQuery>,
) -> Result<Response, ApiError> {
    let stored = state
        .auth_svc
        .take_login_state(&query.state)
        .await
        .map_err(ApiError::from)?;
    let Some(stored) = stored else {
        return Err(ApiError::BadRequest(
            "unknown or expired login state".into(),
        ));
    };
    if stored.login.provider != provider {
        return Err(ApiError::BadRequest(
            "login state belongs to another provider".into(),
        ));
    }
    let identity = state
        .auth_client
        .complete_oidc(&provider, &query.code, &stored.login)
        .await
        .map_err(auth_error)?;
    complete_login(&state, identity, None, stored).await
}

/// `POST /api/v1/auth/refresh`
pub async fn refresh(
    State(state): State<AppState>,
    Json(request): Json<RefreshTokenRequest>,
) -> Result<Json<AuthSessionResponse>, ApiError> {
    let (tokens, user_id, device_id) = state
        .auth_svc
        .refresh(&request.refresh_token)
        .await
        .map_err(ApiError::from)?;
    let user = state
        .auth_svc
        .user(user_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or(ApiError::Unauthorized)?;
    let device = state
        .auth_svc
        .device(device_id)
        .await
        .map_err(ApiError::internal)?
        .ok_or(ApiError::Unauthorized)?;
    let response = state
        .auth_svc
        .session_response(&user, device, tokens)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(response))
}

/// `POST /api/v1/auth/logout`
pub async fn logout(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
) -> Result<StatusCode, ApiError> {
    let Some(token) = bearer_token(&headers) else {
        return Err(ApiError::Unauthorized);
    };
    state.auth_svc.logout(token).await;
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/v1/auth/me`
pub async fn me(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
) -> Result<Json<MeResponse>, ApiError> {
    let me = state
        .auth_svc
        .me(&context)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(me))
}

/// `GET /api/v1/devices`
pub async fn devices(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
) -> Result<Json<DeviceList>, ApiError> {
    let items = state
        .auth_svc
        .devices(context.user.id)
        .await
        .map_err(ApiError::internal)?;
    Ok(Json(DeviceList { items }))
}

/// `DELETE /api/v1/devices/{device_id}`
pub async fn revoke_device(
    State(state): State<AppState>,
    Extension(context): Extension<AuthContext>,
    Path(device_id): Path<DeviceId>,
) -> Result<StatusCode, ApiError> {
    let revoked = state
        .auth_svc
        .revoke_device(context.user.id, device_id)
        .await
        .map_err(ApiError::internal)?;
    if revoked {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound("device"))
    }
}

/// `GET /oauth/client-metadata.json`
pub async fn client_metadata(
    State(state): State<AppState>,
) -> Result<Json<OAuthClientMetadata>, ApiError> {
    let Some(config) = state.auth_client.config().atproto.as_ref() else {
        return Err(ApiError::NotFound("AT Protocol login"));
    };
    Ok(Json(OAuthClientMetadata {
        client_id: config.client_id.clone(),
        client_name: "Smutje".to_string(),
        redirect_uris: vec![config.redirect_uri.clone()],
        grant_types: vec![
            "authorization_code".to_string(),
            "refresh_token".to_string(),
        ],
        response_types: vec!["code".to_string()],
        scope: config.scopes.clone(),
        dpop_bound_access_tokens: true,
        token_endpoint_auth_method: "none".to_string(),
        application_type: "web".to_string(),
    }))
}

async fn start_atproto(
    state: &AppState,
    handle: &str,
    device: Option<DeviceInfo>,
    link_user: Option<UserId>,
    app_redirect: Option<String>,
) -> Result<Json<LoginStartResponse>, ApiError> {
    if state.auth_client.config().atproto.is_none() {
        return Err(ApiError::Unavailable(
            "AT Protocol login is not configured".into(),
        ));
    }
    let started = state
        .auth_client
        .start_atproto(handle)
        .await
        .map_err(auth_error)?;
    let stored = StoredLoginState {
        login: started.login_state,
        link_user,
        device: device.unwrap_or_default(),
        app_redirect: validate_app_redirect(state, app_redirect)?,
    };
    state
        .auth_svc
        .store_login_state(&started.state, "atproto", &stored)
        .await
        .map_err(ApiError::from)?;
    Ok(Json(LoginStartResponse {
        authorization_url: started.url,
        state: started.state,
    }))
}

async fn start_oidc(
    state: &AppState,
    provider_id: &str,
    device: Option<DeviceInfo>,
    link_user: Option<UserId>,
    app_redirect: Option<String>,
) -> Result<Json<LoginStartResponse>, ApiError> {
    let started = state
        .auth_client
        .start_oidc(provider_id)
        .await
        .map_err(auth_error)?;
    let stored = StoredLoginState {
        login: started.login_state,
        link_user,
        device: device.unwrap_or_default(),
        app_redirect: validate_app_redirect(state, app_redirect)?,
    };
    state
        .auth_svc
        .store_login_state(&started.state, provider_id, &stored)
        .await
        .map_err(ApiError::from)?;
    Ok(Json(LoginStartResponse {
        authorization_url: started.url,
        state: started.state,
    }))
}

async fn finish_login(
    state: &AppState,
    identity: Identity,
    pds_session: Option<AtProtoSession>,
    stored: StoredLoginState,
) -> Result<AuthSessionResponse, ApiError> {
    state
        .auth_client
        .config()
        .allow_identity(&identity)
        .map_err(auth_error)?;
    let user = state
        .auth_svc
        .resolve_identity(&identity, stored.link_user)
        .await
        .map_err(ApiError::from)?;
    if let Some(session) = pds_session {
        state
            .auth_svc
            .save_atproto_session(user.id, &session)
            .await
            .map_err(ApiError::internal)?;
    }
    let device = state
        .auth_svc
        .create_device(user.id, &stored.device)
        .await
        .map_err(ApiError::internal)?;
    let tokens = state
        .auth_svc
        .issue_session(user.id, device.id, None)
        .await
        .map_err(ApiError::internal)?;
    state
        .auth_svc
        .session_response(&user, device, tokens)
        .await
        .map_err(ApiError::internal)
}

async fn complete_login(
    state: &AppState,
    identity: Identity,
    pds_session: Option<AtProtoSession>,
    stored: StoredLoginState,
) -> Result<Response, ApiError> {
    let redirect = stored.app_redirect.clone();
    let session = finish_login(state, identity, pds_session, stored).await?;
    if let Some(redirect) = redirect {
        let code = state
            .auth_svc
            .store_exchange(&session)
            .await
            .map_err(ApiError::from)?;
        let mut url = Url::parse(&redirect)
            .map_err(|_| ApiError::BadRequest("invalid app_redirect".into()))?;
        url.query_pairs_mut().append_pair("login_code", &code);
        return Ok(Redirect::to(url.as_str()).into_response());
    }
    Ok(Json(session).into_response())
}

/// `POST /api/v1/auth/exchange`
pub async fn exchange(
    State(state): State<AppState>,
    Json(request): Json<AuthExchangeRequest>,
) -> Result<Json<AuthSessionResponse>, ApiError> {
    let session = state
        .auth_svc
        .take_exchange(&request.code)
        .await
        .map_err(ApiError::from)?
        .ok_or_else(|| ApiError::BadRequest("invalid or expired login code".into()))?;
    Ok(Json(session))
}

fn validate_app_redirect(
    state: &AppState,
    value: Option<String>,
) -> Result<Option<String>, ApiError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let url =
        Url::parse(&value).map_err(|_| ApiError::BadRequest("invalid app_redirect".into()))?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err(ApiError::BadRequest(
            "app_redirect must be an http(s) URL".into(),
        ));
    }
    let allowed = state
        .settings
        .allowed_redirects
        .iter()
        .any(|prefix| value.starts_with(prefix))
        || state
            .settings
            .public_url
            .as_ref()
            .is_some_and(|public| value.starts_with(public.trim_end_matches('/')))
        || url
            .host_str()
            .is_some_and(|host| matches!(host, "localhost" | "127.0.0.1" | "::1"));
    if !allowed {
        return Err(ApiError::BadRequest(
            "app_redirect is not allowed by this server".into(),
        ));
    }
    Ok(Some(value))
}

fn auth_error(error: impl std::fmt::Display) -> ApiError {
    ApiError::BadRequest(error.to_string())
}

/// Converts service errors to API errors.
impl From<AuthError> for ApiError {
    fn from(error: AuthError) -> Self {
        match error {
            AuthError::InvalidToken => Self::Unauthorized,
            AuthError::Conflict(message) => Self::Conflict(message),
            AuthError::Storage(_) | AuthError::Internal(_) => Self::internal(error),
        }
    }
}
