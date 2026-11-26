// SPDX-License-Identifier: AGPL-3.0-or-later
//! Generic OpenID Connect and GitHub OAuth flows.

use std::time::Duration;

use reqwest::header::{ACCEPT, AUTHORIZATION};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    config::{AuthConfig, Identity, OidcProviderConfig, ProviderKind},
    error::AuthError,
    util::{
        ensure_success, http_error, json_string, parse_token_response, pkce_pair, random_state,
        secure_url,
    },
};

const GITHUB_AUTHORIZATION_ENDPOINT: &str = "https://github.com/login/oauth/authorize";
const GITHUB_TOKEN_ENDPOINT: &str = "https://github.com/login/oauth/access_token";
const GITHUB_USERINFO_ENDPOINT: &str = "https://api.github.com/user";

/// The login state that must be persisted between the authorization redirect and
/// the callback.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LoginState {
    /// Provider id (`"atproto"` or the configured OIDC provider id).
    pub provider: String,
    /// PKCE code verifier.
    pub code_verifier: String,
    /// OIDC nonce, when the provider supports one.
    pub nonce: Option<String>,
    /// Redirect URI sent with both the authorization and token requests.
    pub redirect_uri: String,
    /// Token endpoint captured during discovery.
    pub token_endpoint: String,
    /// Discovered issuer, used to validate the `iss` callback parameter.
    pub issuer: Option<String>,
    /// OAuth client id.
    pub client_id: String,
    /// OAuth client secret for confidential clients.
    pub client_secret: Option<String>,
    /// Serialized DPoP private key for AT Protocol flows.
    pub dpop_private: Option<Vec<u8>>,
    /// PDS base URL for AT Protocol flows.
    pub pds_url: Option<String>,
    /// Authorization-server issuer for AT Protocol flows.
    pub authorization_server: Option<String>,
    /// DID resolved when the AT Protocol flow started.
    #[serde(default)]
    pub subject: Option<String>,
    /// Handle entered or resolved when the AT Protocol flow started.
    #[serde(default)]
    pub handle: Option<String>,
}

/// Result of starting an authorization code flow.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AuthorizationStart {
    /// URL the user must open in a browser.
    pub url: String,
    /// Opaque state value expected back on the callback.
    pub state: String,
    /// State to persist until the callback arrives.
    pub login_state: LoginState,
}

/// Authentication client holding the HTTP client and provider configuration.
pub struct AuthClient {
    pub(crate) config: AuthConfig,
    pub(crate) http: reqwest::Client,
}

impl AuthClient {
    /// Creates a client from `config`.
    #[allow(clippy::missing_errors_doc)]
    pub fn new(config: AuthConfig) -> Result<Self, AuthError> {
        let http = reqwest::Client::builder()
            .user_agent(concat!("smutje-auth/", env!("CARGO_PKG_VERSION")))
            .timeout(Duration::from_secs(30))
            .build()
            .map_err(http_error)?;
        Ok(Self { config, http })
    }

    /// Returns the configuration this client was built with.
    #[must_use]
    pub fn config(&self) -> &AuthConfig {
        &self.config
    }

    /// Starts an OIDC or GitHub authorization code flow.
    #[allow(clippy::missing_errors_doc)]
    pub async fn start_oidc(&self, provider_id: &str) -> Result<AuthorizationStart, AuthError> {
        let provider = self
            .config
            .oidc
            .get(provider_id)
            .ok_or_else(|| AuthError::UnknownProvider(provider_id.to_owned()))?;
        let endpoints = self.oidc_endpoints(provider).await?;
        let redirect_uri = provider.redirect_uri.clone().ok_or_else(|| {
            AuthError::InvalidRequest(format!(
                "OIDC provider `{provider_id}` has no redirect_uri configured"
            ))
        })?;

        secure_url(&endpoints.authorization_endpoint, provider.allow_http)?;
        secure_url(&endpoints.token_endpoint, provider.allow_http)?;
        secure_url(&endpoints.userinfo_endpoint, provider.allow_http)?;

        let (code_verifier, code_challenge) = pkce_pair();
        let state = random_state();
        let nonce = (provider.kind == ProviderKind::Oidc).then(random_state);
        let scopes = provider.effective_scopes().join(" ");

        let mut url = secure_url(&endpoints.authorization_endpoint, provider.allow_http)?;
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("response_type", "code")
                .append_pair("client_id", &provider.client_id)
                .append_pair("redirect_uri", &redirect_uri)
                .append_pair("scope", &scopes)
                .append_pair("state", &state)
                .append_pair("code_challenge", &code_challenge)
                .append_pair("code_challenge_method", "S256");
            if let Some(nonce) = &nonce {
                query.append_pair("nonce", nonce);
            }
        }

        Ok(AuthorizationStart {
            url: url.to_string(),
            state,
            login_state: LoginState {
                provider: provider_id.to_owned(),
                code_verifier,
                nonce,
                redirect_uri,
                token_endpoint: endpoints.token_endpoint,
                issuer: endpoints.issuer,
                client_id: provider.client_id.clone(),
                client_secret: provider.client_secret.clone(),
                dpop_private: None,
                pds_url: None,
                authorization_server: None,
                subject: None,
                handle: None,
            },
        })
    }

    /// Completes an OIDC or GitHub flow and returns the authenticated identity.
    #[allow(clippy::missing_errors_doc)]
    pub async fn complete_oidc(
        &self,
        provider_id: &str,
        code: &str,
        state: &LoginState,
    ) -> Result<Identity, AuthError> {
        let provider = self
            .config
            .oidc
            .get(provider_id)
            .ok_or_else(|| AuthError::UnknownProvider(provider_id.to_owned()))?;
        if state.provider != provider_id {
            return Err(AuthError::InvalidRequest(format!(
                "login state belongs to provider `{}`, not `{provider_id}`",
                state.provider
            )));
        }

        let token_endpoint = secure_url(&state.token_endpoint, provider.allow_http)?;
        let mut form: Vec<(&str, String)> = vec![
            ("grant_type", "authorization_code".to_owned()),
            ("code", code.to_owned()),
            ("redirect_uri", state.redirect_uri.clone()),
            ("client_id", state.client_id.clone()),
            ("code_verifier", state.code_verifier.clone()),
        ];
        if let Some(secret) = &state.client_secret {
            form.push(("client_secret", secret.clone()));
        }

        let response = self
            .http
            .post(token_endpoint)
            .header(ACCEPT, "application/json")
            .form(&form)
            .send()
            .await
            .map_err(http_error)?;
        let status = response.status();
        let body = response.text().await.map_err(http_error)?;
        ensure_success(status, &body)?;
        let tokens = parse_token_response(&body)?;
        let access_token = json_string(&tokens, "access_token").ok_or_else(|| {
            AuthError::InvalidResponse("token response has no access_token".to_owned())
        })?;

        let endpoints = self.oidc_endpoints(provider).await?;
        let userinfo_url = secure_url(&endpoints.userinfo_endpoint, provider.allow_http)?;
        let response = self
            .http
            .get(userinfo_url)
            .header(ACCEPT, "application/json")
            .bearer_auth(&access_token)
            .send()
            .await
            .map_err(http_error)?;
        let status = response.status();
        let body = response.text().await.map_err(http_error)?;
        ensure_success(status, &body)?;
        let userinfo: Value = serde_json::from_str(&body).map_err(|error| {
            AuthError::InvalidResponse(format!("userinfo response is not JSON: {error}"))
        })?;

        match provider.kind {
            ProviderKind::Oidc => self.oidc_identity(provider_id, &userinfo),
            ProviderKind::Matrix => matrix_identity(provider_id, &userinfo),
            ProviderKind::GitHub => {
                self.github_identity(
                    provider_id,
                    &userinfo,
                    &endpoints.userinfo_endpoint,
                    &access_token,
                    provider.allow_http,
                )
                .await
            }
        }
    }

    fn oidc_identity(&self, provider_id: &str, userinfo: &Value) -> Result<Identity, AuthError> {
        let subject = json_string(userinfo, "sub")
            .ok_or_else(|| AuthError::InvalidResponse("userinfo has no `sub`".to_owned()))?;
        let handle = json_string(userinfo, "preferred_username");
        let display_name = json_string(userinfo, "name").or_else(|| handle.clone());
        Ok(Identity {
            provider: provider_id.to_owned(),
            subject,
            handle,
            email: json_string(userinfo, "email"),
            display_name,
        })
    }

    async fn github_identity(
        &self,
        provider_id: &str,
        userinfo: &Value,
        userinfo_endpoint: &str,
        access_token: &str,
        allow_http: bool,
    ) -> Result<Identity, AuthError> {
        let subject = userinfo
            .get("id")
            .and_then(|value| {
                value
                    .as_u64()
                    .map(|id| id.to_string())
                    .or_else(|| value.as_str().map(str::to_owned))
            })
            .ok_or_else(|| AuthError::InvalidResponse("GitHub user has no `id`".to_owned()))?;
        let handle = json_string(userinfo, "login");
        let display_name = json_string(userinfo, "name");
        let email = match json_string(userinfo, "email") {
            Some(email) => Some(email),
            None => {
                self.github_primary_email(userinfo_endpoint, access_token, allow_http)
                    .await?
            }
        };
        Ok(Identity {
            provider: provider_id.to_owned(),
            subject,
            handle,
            email,
            display_name,
        })
    }

    async fn github_primary_email(
        &self,
        userinfo_endpoint: &str,
        access_token: &str,
        allow_http: bool,
    ) -> Result<Option<String>, AuthError> {
        let url = format!("{}/emails", userinfo_endpoint.trim_end_matches('/'));
        let url = secure_url(&url, allow_http)?;
        let response = self
            .http
            .get(url)
            .header(ACCEPT, "application/json")
            .header(AUTHORIZATION, format!("Bearer {access_token}"))
            .send()
            .await
            .map_err(http_error)?;
        let status = response.status();
        let body = response.text().await.map_err(http_error)?;
        ensure_success(status, &body)?;
        let entries: Value = serde_json::from_str(&body).map_err(|error| {
            AuthError::InvalidResponse(format!("GitHub email response is not JSON: {error}"))
        })?;
        let entries = entries.as_array().ok_or_else(|| {
            AuthError::InvalidResponse("GitHub email response is not a list".to_owned())
        })?;
        let verified =
            |entry: &&Value| entry.get("verified").and_then(Value::as_bool) == Some(true);
        let primary = entries.iter().find(|entry| {
            verified(entry) && entry.get("primary").and_then(Value::as_bool) == Some(true)
        });
        let chosen = primary.or_else(|| entries.iter().find(verified));
        Ok(chosen.and_then(|entry| json_string(entry, "email")))
    }

    /// Resolves the provider's endpoints, using discovery when necessary.
    async fn oidc_endpoints(&self, provider: &OidcProviderConfig) -> Result<Endpoints, AuthError> {
        if provider.kind == ProviderKind::GitHub {
            return Ok(Endpoints {
                authorization_endpoint: provider
                    .authorization_endpoint
                    .clone()
                    .unwrap_or_else(|| GITHUB_AUTHORIZATION_ENDPOINT.to_owned()),
                token_endpoint: provider
                    .token_endpoint
                    .clone()
                    .unwrap_or_else(|| GITHUB_TOKEN_ENDPOINT.to_owned()),
                userinfo_endpoint: provider
                    .userinfo_endpoint
                    .clone()
                    .unwrap_or_else(|| GITHUB_USERINFO_ENDPOINT.to_owned()),
                issuer: None,
            });
        }

        if let (Some(authorization_endpoint), Some(token_endpoint), Some(userinfo_endpoint)) = (
            &provider.authorization_endpoint,
            &provider.token_endpoint,
            &provider.userinfo_endpoint,
        ) {
            return Ok(Endpoints {
                authorization_endpoint: authorization_endpoint.clone(),
                token_endpoint: token_endpoint.clone(),
                userinfo_endpoint: userinfo_endpoint.clone(),
                issuer: Some(provider.issuer.clone()),
            });
        }

        let issuer = provider.issuer.trim().trim_end_matches('/');
        if issuer.is_empty() {
            return Err(AuthError::InvalidRequest(format!(
                "OIDC provider `{}` has no issuer",
                provider.id
            )));
        }
        let discovery_url = format!("{issuer}/.well-known/openid-configuration");
        let discovery_url = secure_url(&discovery_url, provider.allow_http)?;
        let response = self
            .http
            .get(discovery_url)
            .header(ACCEPT, "application/json")
            .send()
            .await
            .map_err(http_error)?;
        let status = response.status();
        let body = response.text().await.map_err(http_error)?;
        ensure_success(status, &body)?;
        let discovered: DiscoveryDocument = serde_json::from_str(&body).map_err(|error| {
            AuthError::InvalidResponse(format!("OIDC discovery is not valid JSON: {error}"))
        })?;

        Ok(Endpoints {
            authorization_endpoint: provider
                .authorization_endpoint
                .clone()
                .unwrap_or(discovered.authorization_endpoint),
            token_endpoint: provider
                .token_endpoint
                .clone()
                .unwrap_or(discovered.token_endpoint),
            userinfo_endpoint: provider
                .userinfo_endpoint
                .clone()
                .unwrap_or(discovered.userinfo_endpoint),
            issuer: discovered.issuer.or_else(|| Some(provider.issuer.clone())),
        })
    }
}

struct Endpoints {
    authorization_endpoint: String,
    token_endpoint: String,
    userinfo_endpoint: String,
    issuer: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DiscoveryDocument {
    #[serde(default)]
    issuer: Option<String>,
    authorization_endpoint: String,
    token_endpoint: String,
    userinfo_endpoint: String,
}

/// A Matrix user's identity: the MXID is the handle, `sub` the subject.
///
/// Matrix Authentication Service returns the MXID as `sub`; other homeservers
/// put it in `preferred_username`. A bare localpart is not a handle here — two
/// homeservers both naming a user `ana` must not look alike — so a value that is
/// not an MXID is dropped rather than shown.
fn matrix_identity(provider_id: &str, userinfo: &Value) -> Result<Identity, AuthError> {
    let subject = json_string(userinfo, "sub")
        .ok_or_else(|| AuthError::InvalidResponse("userinfo has no `sub`".to_owned()))?;
    let handle = mxid(&subject)
        .or_else(|| json_string(userinfo, "preferred_username").and_then(|value| mxid(&value)));
    let display_name = json_string(userinfo, "name")
        .or_else(|| handle.clone())
        .or_else(|| Some(subject.clone()));
    Ok(Identity {
        provider: provider_id.to_owned(),
        subject,
        handle,
        email: json_string(userinfo, "email"),
        display_name,
    })
}

/// A Matrix ID: `@localpart:server`, with no whitespace.
fn mxid(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (trimmed.starts_with('@')
        && trimmed.contains(':')
        && !trimmed.contains(char::is_whitespace)
        && trimmed.len() > 3)
        .then(|| trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::matrix_identity;

    #[test]
    fn matrix_identity_takes_the_mxid_from_sub() {
        let identity = matrix_identity(
            "matrix",
            &json!({ "sub": "@ana:example.org", "name": "Ana" }),
        )
        .unwrap();
        assert_eq!(identity.subject, "@ana:example.org");
        assert_eq!(identity.handle.as_deref(), Some("@ana:example.org"));
        assert_eq!(identity.display_name.as_deref(), Some("Ana"));
    }

    #[test]
    fn matrix_identity_prefers_an_mxid_in_preferred_username() {
        // Some homeservers put the MXID in `preferred_username` and a UUID in
        // `sub`; the handle must still be the MXID, the subject still `sub`.
        let identity = matrix_identity(
            "matrix",
            &json!({ "sub": "1f0c", "preferred_username": "@ana:example.org" }),
        )
        .unwrap();
        assert_eq!(identity.subject, "1f0c");
        assert_eq!(identity.handle.as_deref(), Some("@ana:example.org"));
        assert_eq!(
            identity.display_name.as_deref(),
            Some("@ana:example.org"),
            "a display name falls back to the handle rather than a bare subject"
        );
    }

    #[test]
    fn matrix_identity_never_shows_a_bare_localpart_as_a_handle() {
        let identity = matrix_identity(
            "matrix",
            &json!({ "sub": "1f0c", "preferred_username": "ana" }),
        )
        .unwrap();
        assert_eq!(
            identity.handle, None,
            "a localpart does not identify a Matrix user across homeservers"
        );
        assert_eq!(identity.subject, "1f0c");
    }
}
