// SPDX-License-Identifier: AGPL-3.0-or-later
//! AT Protocol OAuth: handle/DID resolution, PAR, PKCE, and DPoP sessions.

use reqwest::header::{ACCEPT, AUTHORIZATION};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    config::{AtProtoConfig, Identity},
    dpop::DpopKey,
    error::AuthError,
    oidc::{AuthClient, AuthorizationStart, LoginState},
    util::{
        ensure_success, http_error, json_string, parse_token_response, pkce_pair, random_state,
        secure_url,
    },
};

/// The PDS OAuth session worth persisting: the tokens plus what a later refresh
/// needs (the DPoP key, the token endpoint, and the client id).
#[derive(Debug, Clone)]
pub struct AtProtoSession {
    /// Current PDS access token.
    pub access_token: String,
    /// Rotating PDS refresh token (single use on refresh).
    pub refresh_token: String,
    /// Access-token lifetime in seconds, when the server reports it.
    pub expires_in: Option<u64>,
    /// Authorization-server token endpoint.
    pub token_endpoint: String,
    /// OAuth client id used for the flow.
    pub client_id: String,
    /// Granted scope.
    pub scope: String,
    /// PDS base URL, when known.
    pub pds_url: Option<String>,
    /// Serialized DPoP private key the session is bound to.
    pub dpop_private: Vec<u8>,
}

/// A completed AT Protocol login: the identity plus the PDS session to persist.
#[derive(Debug, Clone)]
pub struct AtProtoLogin {
    /// The authenticated identity.
    pub identity: Identity,
    /// The PDS session, when the server issued a refresh token.
    pub session: Option<AtProtoSession>,
}

/// Builds an [`AtProtoSession`] from a token-endpoint response.
///
/// Returns `None` when the response carries no `refresh_token` (AT Protocol
/// issues one, but a server that does not leaves nothing to refresh), so the
/// caller stores only a session it can actually refresh.
fn pds_session_from_tokens(
    tokens: &Value,
    token_endpoint: &str,
    client_id: &str,
    scope: &str,
    pds_url: Option<&str>,
    dpop_private: &[u8],
) -> Option<AtProtoSession> {
    Some(AtProtoSession {
        access_token: json_string(tokens, "access_token")?,
        refresh_token: json_string(tokens, "refresh_token")?,
        expires_in: tokens.get("expires_in").and_then(Value::as_u64),
        token_endpoint: token_endpoint.to_owned(),
        client_id: client_id.to_owned(),
        scope: scope.to_owned(),
        pds_url: pds_url.map(str::to_owned),
        dpop_private: dpop_private.to_vec(),
    })
}

impl AuthClient {
    /// Starts an AT Protocol authorization flow for a handle or DID.
    #[allow(clippy::missing_errors_doc)]
    pub async fn start_atproto(&self, handle: &str) -> Result<AuthorizationStart, AuthError> {
        let config = self.config.atproto.as_ref().ok_or_else(|| {
            AuthError::InvalidRequest("AT Protocol login is not configured".to_owned())
        })?;
        let input = handle.trim().trim_start_matches('@');
        if input.is_empty() {
            return Err(AuthError::InvalidRequest(
                "an AT Protocol handle or DID is required".to_owned(),
            ));
        }

        let (did, resolved_handle) = self.resolve_handle(input, config).await?;
        let pds = match &config.pds_url {
            Some(url) => url.clone(),
            None => self.resolve_pds(&did, config).await?,
        };
        let pds = secure_url(&pds, config.allow_http)?.to_string();
        let metadata = self.atproto_metadata(&pds, config).await?;

        let dpop = DpopKey::generate();
        let jkt = dpop.jkt();
        let state = random_state();
        let (code_verifier, code_challenge) = pkce_pair();
        let login_hint = resolved_handle.clone().unwrap_or_else(|| did.clone());

        let par_endpoint = secure_url(
            &metadata.pushed_authorization_request_endpoint,
            config.allow_http,
        )?;
        let form: Vec<(&str, String)> = vec![
            ("client_id", config.client_id.clone()),
            ("redirect_uri", config.redirect_uri.clone()),
            ("response_type", "code".to_owned()),
            ("scope", config.scopes.clone()),
            ("state", state.clone()),
            ("code_challenge", code_challenge),
            ("code_challenge_method", "S256".to_owned()),
            ("login_hint", login_hint),
            ("dpop_jkt", jkt),
        ];
        // AT Protocol's PAR is a DPoP-protected request: the authorization
        // server requires a proof here, not only at the token endpoint, and it
        // may answer with `use_dpop_nonce` before accepting one.
        let (status, body) = dpop_send(|nonce| {
            let proof = dpop.proof("POST", par_endpoint.as_str(), nonce, None)?;
            Ok(self
                .http
                .post(par_endpoint.clone())
                .header(ACCEPT, "application/json")
                .header("DPoP", proof)
                .form(&form))
        })
        .await?;
        ensure_success(status, &body)?;
        let par = parse_token_response(&body)?;
        let request_uri = json_string(&par, "request_uri").ok_or_else(|| {
            AuthError::InvalidResponse(
                "pushed authorization response has no request_uri".to_owned(),
            )
        })?;

        let mut url = secure_url(&metadata.authorization_endpoint, config.allow_http)?;
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("client_id", &config.client_id)
                .append_pair("request_uri", &request_uri);
        }

        Ok(AuthorizationStart {
            url: url.to_string(),
            state,
            login_state: LoginState {
                provider: "atproto".to_owned(),
                code_verifier,
                nonce: None,
                redirect_uri: config.redirect_uri.clone(),
                token_endpoint: metadata.token_endpoint,
                issuer: Some(metadata.issuer.clone()),
                client_id: config.client_id.clone(),
                client_secret: None,
                dpop_private: Some(dpop.to_bytes()),
                pds_url: Some(pds),
                authorization_server: Some(
                    config
                        .authorization_server_url
                        .clone()
                        .unwrap_or(metadata.issuer),
                ),
                subject: Some(did),
                handle: resolved_handle,
            },
        })
    }

    /// Completes an AT Protocol flow and returns the identity plus the PDS
    /// session (for persistence and later refresh).
    #[allow(clippy::missing_errors_doc)]
    pub async fn complete_atproto(
        &self,
        code: &str,
        iss: Option<&str>,
        state: &LoginState,
    ) -> Result<AtProtoLogin, AuthError> {
        let config = self.config.atproto.as_ref().ok_or_else(|| {
            AuthError::InvalidRequest("AT Protocol login is not configured".to_owned())
        })?;
        if let (Some(expected), Some(actual)) = (state.issuer.as_deref(), iss)
            && expected != actual
        {
            return Err(AuthError::IssuerMismatch {
                expected: expected.to_owned(),
                actual: actual.to_owned(),
            });
        }

        let pds = state.pds_url.as_ref().ok_or_else(|| {
            AuthError::InvalidRequest("AT Protocol login state has no PDS URL".to_owned())
        })?;
        let dpop_bytes = state.dpop_private.as_ref().ok_or_else(|| {
            AuthError::InvalidRequest("AT Protocol login state has no DPoP key".to_owned())
        })?;
        let dpop = DpopKey::from_bytes(dpop_bytes)?;

        let token_endpoint = secure_url(&state.token_endpoint, config.allow_http)?;
        let form: Vec<(&str, String)> = vec![
            ("grant_type", "authorization_code".to_owned()),
            ("code", code.to_owned()),
            ("redirect_uri", state.redirect_uri.clone()),
            ("client_id", state.client_id.clone()),
            ("code_verifier", state.code_verifier.clone()),
        ];
        let (status, body) = dpop_send(|nonce| {
            let proof = dpop.proof("POST", token_endpoint.as_str(), nonce, None)?;
            Ok(self
                .http
                .post(token_endpoint.clone())
                .header(ACCEPT, "application/json")
                .header("DPoP", proof)
                .form(&form))
        })
        .await?;
        ensure_success(status, &body)?;
        let tokens = parse_token_response(&body)?;
        let access_token = json_string(&tokens, "access_token").ok_or_else(|| {
            AuthError::InvalidResponse("token response has no access_token".to_owned())
        })?;
        let token_type = json_string(&tokens, "token_type").unwrap_or_default();
        if !token_type.eq_ignore_ascii_case("dpop") && !token_type.eq_ignore_ascii_case("bearer") {
            return Err(AuthError::OAuth(format!(
                "unsupported AT Protocol token_type `{token_type}`"
            )));
        }

        let session_url = format!(
            "{}/xrpc/com.atproto.server.getSession",
            pds.trim_end_matches('/')
        );
        let session_endpoint = secure_url(&session_url, config.allow_http)?;
        let (status, body) = dpop_send(|nonce| {
            let proof = dpop.proof("GET", &session_url, nonce, Some(&access_token))?;
            Ok(self
                .http
                .get(session_endpoint.clone())
                .header(ACCEPT, "application/json")
                .header(AUTHORIZATION, format!("DPoP {access_token}"))
                .header("DPoP", proof))
        })
        .await?;
        ensure_success(status, &body)?;
        let session: Value = serde_json::from_str(&body).map_err(|error| {
            AuthError::InvalidResponse(format!("session response is not JSON: {error}"))
        })?;

        let subject = json_string(&session, "did")
            .or_else(|| state.subject.clone())
            .ok_or_else(|| AuthError::InvalidResponse("session response has no DID".to_owned()))?;
        let handle = json_string(&session, "handle").or_else(|| state.handle.clone());
        let identity = Identity {
            provider: "atproto".to_owned(),
            subject,
            display_name: handle.clone(),
            handle,
            email: json_string(&session, "email"),
        };
        let pds_session = pds_session_from_tokens(
            &tokens,
            &state.token_endpoint,
            &state.client_id,
            &config.scopes,
            state.pds_url.as_deref(),
            dpop_bytes,
        );
        Ok(AtProtoLogin {
            identity,
            session: pds_session,
        })
    }

    /// Refreshes a PDS session. AT Protocol refresh is DPoP-bound and rotates
    /// the refresh token, so the returned session replaces the stored one.
    #[allow(clippy::missing_errors_doc)]
    pub async fn refresh_atproto(
        &self,
        session: &AtProtoSession,
    ) -> Result<AtProtoSession, AuthError> {
        let config = self.config.atproto.as_ref().ok_or_else(|| {
            AuthError::InvalidRequest("AT Protocol login is not configured".to_owned())
        })?;
        let dpop = DpopKey::from_bytes(&session.dpop_private)?;
        let token_endpoint = secure_url(&session.token_endpoint, config.allow_http)?;
        let form: Vec<(&str, String)> = vec![
            ("grant_type", "refresh_token".to_owned()),
            ("refresh_token", session.refresh_token.clone()),
            ("client_id", session.client_id.clone()),
        ];
        let (status, body) = dpop_send(|nonce| {
            let proof = dpop.proof("POST", token_endpoint.as_str(), nonce, None)?;
            Ok(self
                .http
                .post(token_endpoint.clone())
                .header(ACCEPT, "application/json")
                .header("DPoP", proof)
                .form(&form))
        })
        .await?;
        ensure_success(status, &body)?;
        let tokens = parse_token_response(&body)?;
        pds_session_from_tokens(
            &tokens,
            &session.token_endpoint,
            &session.client_id,
            &session.scope,
            session.pds_url.as_deref(),
            &session.dpop_private,
        )
        .ok_or_else(|| AuthError::InvalidResponse("refresh response is missing a token".to_owned()))
    }

    async fn resolve_handle(
        &self,
        input: &str,
        config: &AtProtoConfig,
    ) -> Result<(String, Option<String>), AuthError> {
        // People paste the handle as their client shows it (`@name.bsky.social`).
        // An AT Protocol handle never carries the `@`, and a resolver answers that
        // form with "Unable to resolve handle", so normalise before asking.
        let input = normalized_handle(input);
        if input.starts_with("did:") {
            return Ok((input.to_owned(), None));
        }

        let url = match &config.handle_resolver_url {
            Some(template) if template.contains("{handle}") => template.replace("{handle}", input),
            Some(_) => {
                return Err(AuthError::InvalidRequest(
                    "atproto.handle_resolver_url must contain {handle}".to_owned(),
                ));
            }
            None => format!("https://{input}/.well-known/atproto-did"),
        };
        let url = secure_url(&url, config.allow_http)?;
        let response = self.http.get(url).send().await.map_err(http_error)?;
        let status = response.status();
        let body = response.text().await.map_err(http_error)?;
        ensure_success(status, &body)?;
        let did = did_from_resolver_body(&body).ok_or_else(|| {
            AuthError::InvalidResponse("handle resolver did not return a DID".to_owned())
        })?;
        Ok((did, Some(input.to_owned())))
    }

    async fn resolve_pds(&self, did: &str, config: &AtProtoConfig) -> Result<String, AuthError> {
        let url = if let Some(template) = &config.did_resolver_url {
            if !template.contains("{did}") {
                return Err(AuthError::InvalidRequest(
                    "atproto.did_resolver_url must contain {did}".to_owned(),
                ));
            }
            template.replace("{did}", did)
        } else if let Some(rest) = did.strip_prefix("did:plc:") {
            format!("https://plc.directory/did:plc:{rest}")
        } else if let Some(rest) = did.strip_prefix("did:web:") {
            did_web_url(rest)
        } else {
            return Err(AuthError::InvalidRequest(format!(
                "unsupported DID method in `{did}`"
            )));
        };
        let url = secure_url(&url, config.allow_http)?;
        let response = self.http.get(url).send().await.map_err(http_error)?;
        let status = response.status();
        let body = response.text().await.map_err(http_error)?;
        ensure_success(status, &body)?;
        let document: Value = serde_json::from_str(&body).map_err(|error| {
            AuthError::InvalidResponse(format!("DID document is not JSON: {error}"))
        })?;
        let services = document
            .get("service")
            .and_then(Value::as_array)
            .ok_or_else(|| AuthError::InvalidResponse("DID document has no services".to_owned()))?;
        services
            .iter()
            .find(|service| {
                let id_matches = service
                    .get("id")
                    .and_then(Value::as_str)
                    .is_some_and(|id| id.ends_with("#atproto_pds"));
                let type_matches = match service.get("type") {
                    Some(Value::String(kind)) => kind == "AtprotoPersonalDataServer",
                    Some(Value::Array(kinds)) => kinds
                        .iter()
                        .any(|kind| kind.as_str() == Some("AtprotoPersonalDataServer")),
                    _ => false,
                };
                id_matches || type_matches
            })
            .and_then(|service| json_string(service, "serviceEndpoint"))
            .ok_or_else(|| {
                AuthError::InvalidResponse("DID document has no AT Protocol PDS service".to_owned())
            })
    }

    async fn authorization_server_from_resource(
        &self,
        resource_url: &str,
        allow_http: bool,
    ) -> Option<String> {
        let url = secure_url(resource_url, allow_http).ok()?;
        let response = self
            .http
            .get(url)
            .header(ACCEPT, "application/json")
            .send()
            .await
            .ok()?;
        if !response.status().is_success() {
            return None;
        }
        let value: serde_json::Value = response.json().await.ok()?;
        value
            .get("authorization_servers")?
            .as_array()?
            .first()?
            .as_str()
            .map(str::to_string)
    }

    async fn atproto_metadata(
        &self,
        pds: &str,
        config: &AtProtoConfig,
    ) -> Result<AtProtoMetadata, AuthError> {
        let metadata_url = match &config.authorization_server_url {
            Some(url) if url.contains("/.well-known/oauth-authorization-server") => url.clone(),
            Some(url) => format!(
                "{}/.well-known/oauth-authorization-server",
                url.trim_end_matches('/')
            ),
            None => {
                // Current AT Proto deployments may advertise the authorization
                // server through protected-resource metadata on the PDS.
                let resource = format!(
                    "{}/.well-known/oauth-protected-resource",
                    pds.trim_end_matches('/')
                );
                match self
                    .authorization_server_from_resource(&resource, config.allow_http)
                    .await
                {
                    Some(server) => format!(
                        "{}/.well-known/oauth-authorization-server",
                        server.trim_end_matches('/')
                    ),
                    None => format!(
                        "{}/.well-known/oauth-authorization-server",
                        pds.trim_end_matches('/')
                    ),
                }
            }
        };
        let url = secure_url(&metadata_url, config.allow_http)?;
        let response = self
            .http
            .get(url)
            .header(ACCEPT, "application/json")
            .send()
            .await
            .map_err(http_error)?;
        let status = response.status();
        let body = response.text().await.map_err(http_error)?;
        ensure_success(status, &body)?;
        let metadata: AtProtoMetadata = serde_json::from_str(&body).map_err(|error| {
            AuthError::InvalidResponse(format!(
                "authorization server metadata is not JSON: {error}"
            ))
        })?;
        if metadata
            .pushed_authorization_request_endpoint
            .trim()
            .is_empty()
        {
            return Err(AuthError::InvalidResponse(
                "authorization server does not advertise PAR".to_owned(),
            ));
        }
        Ok(metadata)
    }
}

#[derive(Debug, Deserialize)]
struct AtProtoMetadata {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    #[serde(default)]
    pushed_authorization_request_endpoint: String,
}

/// Builds the DID document URL for a `did:web` method-specific id.
fn did_web_url(method_specific: &str) -> String {
    let parts: Vec<String> = method_specific.split(':').map(percent_decode).collect();
    let host = &parts[0];
    if parts.len() == 1 {
        format!("https://{host}/.well-known/did.json")
    } else {
        let path = parts[1..].join("/");
        format!("https://{host}/{path}/did.json")
    }
}

/// Decodes percent escapes in a `did:web` segment (notably `%3A` for ports).
fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) =
                (hex_digit(bytes[index + 1]), hex_digit(bytes[index + 2]))
        {
            decoded.push(high * 16 + low);
            index += 3;
            continue;
        }
        decoded.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Sends a DPoP-protected request, retrying once with the nonce an
/// authorization server asks for.
///
/// A server that wants a nonce answers `400 {"error":"use_dpop_nonce"}` with a
/// `DPoP-Nonce` header; the proof must then carry that value in its `nonce`
/// claim. Both AT Protocol's PAR and its token endpoint do this (bsky's
/// authorization server does), and a fresh proof is signed for each attempt
/// because the `jti` may not be reused.
async fn dpop_send(
    mut build: impl FnMut(Option<&str>) -> Result<reqwest::RequestBuilder, AuthError>,
) -> Result<(reqwest::StatusCode, String), AuthError> {
    let mut nonce: Option<String> = None;
    for attempt in 0..2 {
        let response = build(nonce.as_deref())?.send().await.map_err(http_error)?;
        let status = response.status();
        let challenge = response
            .headers()
            .get("dpop-nonce")
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let body = response.text().await.map_err(http_error)?;
        if status.is_success() {
            return Ok((status, body));
        }
        if attempt == 0
            && needs_dpop_nonce(&body)
            && let Some(challenge) = challenge
        {
            nonce = Some(challenge);
            continue;
        }
        return Ok((status, body));
    }
    unreachable!("at most two attempts")
}

/// Whether an error body is the DPoP nonce challenge.
fn needs_dpop_nonce(body: &str) -> bool {
    body.contains("use_dpop_nonce")
}

/// An AT Protocol handle without the `@` a client may show in front of it.
fn normalized_handle(input: &str) -> &str {
    input.trim().trim_start_matches('@')
}

/// The DID in a handle-resolver response.
///
/// Two shapes are legal: `https://<handle>/.well-known/atproto-did` answers with
/// the bare DID as text, while the AppView's
/// `com.atproto.identity.resolveHandle` answers `{"did":"did:plc:…"}`. The
/// deployment uses the latter because it resolves custom-domain handles too, so
/// accepting only text rejected a perfectly good answer (2026-11-26).
fn did_from_resolver_body(body: &str) -> Option<String> {
    let trimmed = body.trim();
    if trimmed.starts_with("did:") {
        return Some(trimmed.to_owned());
    }
    let value: serde_json::Value = serde_json::from_str(trimmed).ok()?;
    value
        .get("did")
        .and_then(serde_json::Value::as_str)
        .filter(|did| did.starts_with("did:"))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::{did_from_resolver_body, normalized_handle, pds_session_from_tokens};

    #[test]
    fn a_pasted_at_sign_is_not_part_of_the_handle() {
        assert_eq!(normalized_handle("@alice.bsky.social"), "alice.bsky.social");
        assert_eq!(
            normalized_handle("  @alice.bsky.social "),
            "alice.bsky.social"
        );
        assert_eq!(normalized_handle("alice.bsky.social"), "alice.bsky.social");
    }

    #[test]
    fn a_handle_resolver_may_answer_text_or_json() {
        assert_eq!(
            did_from_resolver_body("did:plc:abc\n"),
            Some("did:plc:abc".to_owned()),
            "the .well-known endpoint answers with the bare DID"
        );
        assert_eq!(
            did_from_resolver_body(r#"{"did":"did:plc:abc"}"#),
            Some("did:plc:abc".to_owned()),
            "com.atproto.identity.resolveHandle answers with JSON"
        );
        assert_eq!(did_from_resolver_body(r#"{"did":"nope"}"#), None);
        assert_eq!(did_from_resolver_body("not a did"), None);
    }

    #[test]
    fn a_token_response_becomes_a_pds_session() {
        let tokens: serde_json::Value = serde_json::from_str(
            r#"{"access_token":"at","refresh_token":"rt","expires_in":3600,"token_type":"DPoP"}"#,
        )
        .unwrap();
        let session = pds_session_from_tokens(
            &tokens,
            "https://pds.example/token",
            "client-x",
            "atproto",
            Some("https://pds.example"),
            b"dpop-key",
        )
        .expect("a refresh token makes a persistable session");
        assert_eq!(session.access_token, "at");
        assert_eq!(session.refresh_token, "rt");
        assert_eq!(session.expires_in, Some(3600));
        assert_eq!(session.pds_url.as_deref(), Some("https://pds.example"));
        assert_eq!(session.dpop_private, b"dpop-key");

        let without_refresh: serde_json::Value =
            serde_json::from_str(r#"{"access_token":"at"}"#).unwrap();
        assert!(
            pds_session_from_tokens(&without_refresh, "t", "c", "s", None, b"k").is_none(),
            "no refresh token means nothing to persist"
        );
    }
}
