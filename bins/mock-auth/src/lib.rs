// SPDX-License-Identifier: AGPL-3.0-or-later
//! In-memory mock authorization server for Phase 5 acceptance tests.
//!
//! One listener hosts three independent providers used by `scripts/auth-e2e.sh`
//! and the integration tests:
//!
//! * an OpenID Connect provider under `/oidc`,
//! * a GitHub-style OAuth provider under `/github`,
//! * an AT Protocol authorization server under `/at` plus a minimal PDS under
//!   `/pds`.
//!
//! All state lives in memory and is discarded when the process exits.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::{Form, Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};
use uuid::Uuid;

/// Authorization codes and pushed authorization requests expire after ten
/// minutes.
const CODE_TTL: Duration = Duration::from_secs(600);
/// Issued access tokens are accepted for one hour.
const TOKEN_TTL: Duration = Duration::from_secs(3600);

/// Runtime configuration, populated from the environment by [`Config::from_env`].
#[derive(Debug, Clone)]
pub struct Config {
    /// Address the HTTP listener binds to.
    pub bind: String,
    /// Externally visible base URL used to build issuer and endpoint URLs.
    pub public_url: String,
    /// `sub` claim returned by the OIDC userinfo endpoint.
    pub oidc_subject: String,
    /// `email` claim returned by the OIDC userinfo endpoint.
    pub oidc_email: String,
    /// `name` claim returned by the OIDC userinfo endpoint.
    pub oidc_name: String,
    /// `preferred_username` claim returned by the OIDC userinfo endpoint.
    ///
    /// A bare localpart by default, which is what a generic provider shows and
    /// what a `kind = "matrix"` provider deliberately refuses to treat as a
    /// handle; set it to an MXID (`@alice:mock.local`) to exercise the Matrix
    /// mapping.
    pub oidc_username: String,
    /// DID resolved by the AT Protocol handle endpoint.
    pub atproto_did: String,
    /// Handle returned by the PDS session endpoint.
    pub atproto_handle: String,
    /// Email returned by the PDS session endpoint.
    pub atproto_email: String,
}

impl Default for Config {
    fn default() -> Self {
        let bind = "127.0.0.1:19000".to_owned();
        Self {
            public_url: format!("http://{bind}"),
            bind,
            oidc_subject: "oidc-user-1".to_owned(),
            oidc_email: "alice@example.com".to_owned(),
            oidc_name: "Alice Example".to_owned(),
            oidc_username: "alice".to_owned(),
            atproto_did: "did:plc:mockalice".to_owned(),
            atproto_handle: "alice.test".to_owned(),
            atproto_email: "alice@example.com".to_owned(),
        }
    }
}

impl Config {
    /// Reads configuration from the `MOCK_AUTH_*` environment variables.
    #[must_use]
    pub fn from_env() -> Self {
        let defaults = Self::default();
        let bind = env_or("MOCK_AUTH_BIND", defaults.bind);
        Self {
            public_url: env_or("MOCK_AUTH_PUBLIC_URL", format!("http://{bind}")),
            bind,
            oidc_subject: env_or("MOCK_AUTH_OIDC_SUBJECT", defaults.oidc_subject),
            oidc_email: env_or("MOCK_AUTH_OIDC_EMAIL", defaults.oidc_email),
            oidc_name: env_or("MOCK_AUTH_OIDC_NAME", defaults.oidc_name),
            oidc_username: env_or("MOCK_AUTH_OIDC_USERNAME", defaults.oidc_username),
            atproto_did: env_or("MOCK_AUTH_ATPROTO_DID", defaults.atproto_did),
            atproto_handle: env_or("MOCK_AUTH_ATPROTO_HANDLE", defaults.atproto_handle),
            atproto_email: env_or("MOCK_AUTH_ATPROTO_EMAIL", defaults.atproto_email),
        }
    }

    /// The public base URL without a trailing slash.
    #[must_use]
    pub fn base(&self) -> &str {
        self.public_url.trim_end_matches('/')
    }
}

fn env_or(key: &str, default: String) -> String {
    std::env::var(key).unwrap_or(default)
}

/// Shared server state handed to every handler.
#[derive(Clone)]
pub struct AppState {
    inner: Arc<Inner>,
}

struct Inner {
    config: Config,
    oidc_codes: Mutex<HashMap<String, CodeEntry>>,
    github_codes: Mutex<HashMap<String, CodeEntry>>,
    at_par: Mutex<HashMap<String, ParRequest>>,
    at_codes: Mutex<HashMap<String, CodeEntry>>,
    oidc_tokens: Mutex<HashMap<String, Instant>>,
    at_tokens: Mutex<HashMap<String, Instant>>,
    counter: AtomicU64,
}

impl AppState {
    /// Creates empty in-memory state for `config`.
    #[must_use]
    pub fn new(config: Config) -> Self {
        Self {
            inner: Arc::new(Inner {
                config,
                oidc_codes: Mutex::new(HashMap::new()),
                github_codes: Mutex::new(HashMap::new()),
                at_par: Mutex::new(HashMap::new()),
                at_codes: Mutex::new(HashMap::new()),
                oidc_tokens: Mutex::new(HashMap::new()),
                at_tokens: Mutex::new(HashMap::new()),
                counter: AtomicU64::new(0),
            }),
        }
    }
}

impl Inner {
    fn next_id(&self) -> u64 {
        self.counter.fetch_add(1, Ordering::Relaxed) + 1
    }
}

#[derive(Clone)]
struct CodeEntry {
    redirect_uri: String,
    code_challenge: Option<String>,
    nonce: Option<String>,
    request_uri: Option<String>,
    expires_at: Instant,
}

struct ParRequest {
    form: HashMap<String, String>,
    expires_at: Instant,
}

trait Expiring {
    fn expires_at(&self) -> Instant;
}

impl Expiring for CodeEntry {
    fn expires_at(&self) -> Instant {
        self.expires_at
    }
}

impl Expiring for ParRequest {
    fn expires_at(&self) -> Instant {
        self.expires_at
    }
}

impl Expiring for Instant {
    fn expires_at(&self) -> Instant {
        *self
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn purge<V: Expiring>(map: &mut HashMap<String, V>) {
    let now = Instant::now();
    map.retain(|_, value| value.expires_at() > now);
}

/// Builds the router hosting every mock endpoint.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route(
            "/oidc/.well-known/openid-configuration",
            get(oidc_discovery),
        )
        .route("/oidc/authorize", get(oidc_authorize))
        .route("/oidc/token", post(oidc_token))
        .route("/oidc/userinfo", get(oidc_userinfo))
        .route("/oidc/jwks", get(oidc_jwks))
        .route("/github/authorize", get(github_authorize))
        .route("/github/token", post(github_token))
        .route("/github/user", get(github_user))
        .route("/github/user/emails", get(github_emails))
        .route("/handle/{handle}", get(at_handle))
        .route("/did/{did}", get(at_did))
        .route(
            "/at/.well-known/oauth-authorization-server",
            get(at_metadata),
        )
        .route("/at/par", post(at_par))
        .route("/at/authorize", get(at_authorize))
        .route("/at/token", post(at_token))
        .route(
            "/pds/xrpc/com.atproto.server.getSession",
            get(pds_get_session),
        )
        .with_state(state)
}

/// Serves the mock authorization server until ctrl-c is received.
pub async fn serve(config: Config) -> anyhow::Result<()> {
    let bind = config.bind.clone();
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    let app = router(AppState::new(config));
    tracing::info!("mock auth listening on {bind}");
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// OIDC
// ---------------------------------------------------------------------------

async fn oidc_discovery(State(state): State<AppState>) -> Json<Value> {
    let base = state.inner.config.base();
    Json(json!({
        "issuer": format!("{base}/oidc"),
        "authorization_endpoint": format!("{base}/oidc/authorize"),
        "token_endpoint": format!("{base}/oidc/token"),
        "userinfo_endpoint": format!("{base}/oidc/userinfo"),
        "jwks_uri": format!("{base}/oidc/jwks"),
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["none"],
        "scopes_supported": ["openid", "profile", "email"],
        "token_endpoint_auth_methods_supported": ["client_secret_post", "none"],
    }))
}

async fn oidc_authorize(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let Some(redirect_uri) = params.get("redirect_uri") else {
        return error_response(StatusCode::BAD_REQUEST, "invalid_request");
    };

    let code = new_code();
    {
        let mut codes = lock(&state.inner.oidc_codes);
        purge(&mut codes);
        codes.insert(
            code.clone(),
            CodeEntry {
                redirect_uri: redirect_uri.clone(),
                code_challenge: params.get("code_challenge").cloned(),
                nonce: params.get("nonce").cloned(),
                request_uri: None,
                expires_at: Instant::now() + CODE_TTL,
            },
        );
    }

    let mut query = vec![("code", code.as_str())];
    if let Some(state_param) = params.get("state") {
        query.push(("state", state_param.as_str()));
    }
    redirect_with(redirect_uri, &query)
}

async fn oidc_token(
    State(state): State<AppState>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    if form.get("grant_type").map(String::as_str) != Some("authorization_code") {
        return error_response(StatusCode::BAD_REQUEST, "unsupported_grant_type");
    }
    let Some(code) = form.get("code") else {
        return error_response(StatusCode::BAD_REQUEST, "invalid_grant");
    };

    let entry = {
        let mut codes = lock(&state.inner.oidc_codes);
        purge(&mut codes);
        codes.get(code).cloned()
    };
    let Some(entry) = entry else {
        return error_response(StatusCode::BAD_REQUEST, "invalid_grant");
    };

    if let (Some(verifier), Some(challenge)) =
        (form.get("code_verifier"), entry.code_challenge.as_deref())
        && !verify_pkce(verifier, challenge)
    {
        return error_response(StatusCode::BAD_REQUEST, "invalid_grant");
    }
    if let Some(redirect_uri) = form.get("redirect_uri")
        && redirect_uri != &entry.redirect_uri
    {
        return error_response(StatusCode::BAD_REQUEST, "invalid_grant");
    }

    {
        let mut codes = lock(&state.inner.oidc_codes);
        codes.remove(code);
    }
    tracing::debug!(
        nonce = entry.nonce.as_deref(),
        request_uri = entry.request_uri.as_deref(),
        "exchanging OIDC authorization code"
    );

    let id = state.inner.next_id();
    let access_token = format!("mock-oidc-access-{id}");
    {
        let mut tokens = lock(&state.inner.oidc_tokens);
        purge(&mut tokens);
        tokens.insert(access_token.clone(), Instant::now() + TOKEN_TTL);
    }

    Json(json!({
        "access_token": access_token,
        "token_type": "Bearer",
        "expires_in": 3600,
        "id_token": "mock-id-token",
        "scope": "openid profile email",
    }))
    .into_response()
}

async fn oidc_userinfo(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(token) = bearer_token(&headers) else {
        return unauthorized();
    };
    let valid = {
        let mut tokens = lock(&state.inner.oidc_tokens);
        purge(&mut tokens);
        tokens.contains_key(token)
    };
    if !valid {
        return unauthorized();
    }

    let config = &state.inner.config;
    Json(json!({
        "sub": config.oidc_subject,
        "email": config.oidc_email,
        "name": config.oidc_name,
        "preferred_username": config.oidc_username,
    }))
    .into_response()
}

async fn oidc_jwks() -> Json<Value> {
    Json(json!({"keys": []}))
}

// ---------------------------------------------------------------------------
// GitHub-style OAuth
// ---------------------------------------------------------------------------

async fn github_authorize(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let Some(redirect_uri) = params.get("redirect_uri") else {
        return error_response(StatusCode::BAD_REQUEST, "invalid_request");
    };

    let code = new_code();
    {
        let mut codes = lock(&state.inner.github_codes);
        purge(&mut codes);
        codes.insert(
            code.clone(),
            CodeEntry {
                redirect_uri: redirect_uri.clone(),
                code_challenge: params.get("code_challenge").cloned(),
                nonce: params.get("nonce").cloned(),
                request_uri: None,
                expires_at: Instant::now() + CODE_TTL,
            },
        );
    }

    let mut query = vec![("code", code.as_str())];
    if let Some(state_param) = params.get("state") {
        query.push(("state", state_param.as_str()));
    }
    redirect_with(redirect_uri, &query)
}

async fn github_token() -> Json<Value> {
    Json(json!({
        "access_token": "mock-github-token",
        "token_type": "bearer",
        "scope": "read:user user:email",
    }))
}

async fn github_user(headers: HeaderMap) -> Response {
    if bearer_token(&headers).is_none() {
        return unauthorized();
    }
    Json(json!({
        "id": 4242,
        "login": "mockgithub",
        "name": "Mock GitHub",
        "email": Value::Null,
    }))
    .into_response()
}

async fn github_emails(headers: HeaderMap) -> Response {
    if bearer_token(&headers).is_none() {
        return unauthorized();
    }
    Json(json!([
        {"email": "github@example.com", "primary": true, "verified": true},
        {"email": "old@example.com", "primary": false, "verified": true},
    ]))
    .into_response()
}

// ---------------------------------------------------------------------------
// AT Protocol
// ---------------------------------------------------------------------------

async fn at_handle(
    State(state): State<AppState>,
    Path(_handle): Path<String>,
) -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        state.inner.config.atproto_did.clone(),
    )
}

async fn at_did(State(state): State<AppState>, Path(did): Path<String>) -> Json<Value> {
    let base = state.inner.config.base();
    Json(json!({
        "id": did,
        "service": [{
            "id": "#atproto_pds",
            "type": "AtprotoPersonalDataServer",
            "serviceEndpoint": format!("{base}/pds"),
        }],
    }))
}

async fn at_metadata(State(state): State<AppState>) -> Json<Value> {
    let base = state.inner.config.base();
    Json(json!({
        "issuer": format!("{base}/at"),
        "authorization_endpoint": format!("{base}/at/authorize"),
        "token_endpoint": format!("{base}/at/token"),
        "pushed_authorization_request_endpoint": format!("{base}/at/par"),
        "scopes_supported": ["atproto"],
        "dpop_signing_alg_values_supported": ["EdDSA"],
    }))
}

async fn at_par(
    State(state): State<AppState>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    const REQUIRED: [&str; 6] = [
        "client_id",
        "redirect_uri",
        "code_challenge",
        "dpop_jkt",
        "login_hint",
        "state",
    ];
    for key in REQUIRED {
        if form.get(key).is_none_or(|value| value.is_empty()) {
            return error_response(StatusCode::BAD_REQUEST, "invalid_request");
        }
    }

    let request_uri = format!("urn:ietf:params:oauth:request_uri:{}", Uuid::new_v4());
    {
        let mut par = lock(&state.inner.at_par);
        purge(&mut par);
        par.insert(
            request_uri.clone(),
            ParRequest {
                form,
                expires_at: Instant::now() + CODE_TTL,
            },
        );
    }

    Json(json!({"request_uri": request_uri, "expires_in": 600})).into_response()
}

async fn at_authorize(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let Some(request_uri) = params.get("request_uri") else {
        return error_response(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let request = {
        let mut par = lock(&state.inner.at_par);
        purge(&mut par);
        par.get(request_uri).map(|entry| ParRequest {
            form: entry.form.clone(),
            expires_at: entry.expires_at,
        })
    };
    let Some(request) = request else {
        return error_response(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let Some(redirect_uri) = request.form.get("redirect_uri").cloned() else {
        return error_response(StatusCode::BAD_REQUEST, "invalid_request");
    };

    let code = new_code();
    {
        let mut codes = lock(&state.inner.at_codes);
        purge(&mut codes);
        codes.insert(
            code.clone(),
            CodeEntry {
                redirect_uri: redirect_uri.clone(),
                code_challenge: request.form.get("code_challenge").cloned(),
                nonce: None,
                request_uri: Some(request_uri.clone()),
                expires_at: Instant::now() + CODE_TTL,
            },
        );
    }

    let state_value = request.form.get("state").cloned().unwrap_or_default();
    let issuer = format!("{}/at", state.inner.config.base());
    redirect_with(
        &redirect_uri,
        &[
            ("code", code.as_str()),
            ("state", state_value.as_str()),
            ("iss", issuer.as_str()),
        ],
    )
}

async fn at_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    if !has_header(&headers, "dpop") {
        return error_response(StatusCode::BAD_REQUEST, "invalid_dpop_proof");
    }
    if form.get("grant_type").map(String::as_str) != Some("authorization_code") {
        return error_response(StatusCode::BAD_REQUEST, "unsupported_grant_type");
    }
    let Some(code) = form.get("code") else {
        return error_response(StatusCode::BAD_REQUEST, "invalid_grant");
    };

    let entry = {
        let mut codes = lock(&state.inner.at_codes);
        purge(&mut codes);
        codes.get(code).cloned()
    };
    let Some(entry) = entry else {
        return error_response(StatusCode::BAD_REQUEST, "invalid_grant");
    };

    if let (Some(verifier), Some(challenge)) =
        (form.get("code_verifier"), entry.code_challenge.as_deref())
        && !verify_pkce(verifier, challenge)
    {
        return error_response(StatusCode::BAD_REQUEST, "invalid_grant");
    }
    if let Some(redirect_uri) = form.get("redirect_uri")
        && redirect_uri != &entry.redirect_uri
    {
        return error_response(StatusCode::BAD_REQUEST, "invalid_grant");
    }

    {
        let mut codes = lock(&state.inner.at_codes);
        codes.remove(code);
    }
    tracing::debug!(
        request_uri = entry.request_uri.as_deref(),
        "exchanging AT Protocol authorization code"
    );

    let id = state.inner.next_id();
    let access_token = format!("mock-at-access-{id}");
    let refresh_token = format!("mock-at-refresh-{id}");
    {
        let mut tokens = lock(&state.inner.at_tokens);
        purge(&mut tokens);
        tokens.insert(access_token.clone(), Instant::now() + TOKEN_TTL);
    }

    Json(json!({
        "access_token": access_token,
        "token_type": "DPoP",
        "expires_in": 3600,
        "refresh_token": refresh_token,
        "scope": "atproto",
    }))
    .into_response()
}

async fn pds_get_session(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(token) = header_token(&headers, "DPoP") else {
        return unauthorized();
    };
    if !has_header(&headers, "dpop") {
        return unauthorized();
    }
    let valid = {
        let mut tokens = lock(&state.inner.at_tokens);
        purge(&mut tokens);
        tokens.contains_key(token)
    };
    if !valid {
        return unauthorized();
    }

    let config = &state.inner.config;
    Json(json!({
        "did": config.atproto_did,
        "handle": config.atproto_handle,
        "email": config.atproto_email,
        "active": true,
    }))
    .into_response()
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn new_code() -> String {
    Uuid::new_v4().simple().to_string()
}

fn verify_pkce(verifier: &str, challenge: &str) -> bool {
    use base64::Engine as _;
    use sha2::{Digest as _, Sha256};

    let digest = Sha256::digest(verifier.as_bytes());
    let encoded = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest);
    encoded == challenge.trim_end_matches('=')
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    header_token(headers, "Bearer")
}

fn header_token<'a>(headers: &'a HeaderMap, scheme: &str) -> Option<&'a str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (prefix, token) = value.split_once(' ')?;
    (prefix.eq_ignore_ascii_case(scheme) && !token.is_empty()).then_some(token)
}

fn has_header(headers: &HeaderMap, name: &str) -> bool {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| !value.is_empty())
}

fn error_response(status: StatusCode, error: &str) -> Response {
    (status, Json(json!({"error": error}))).into_response()
}

fn unauthorized() -> Response {
    error_response(StatusCode::UNAUTHORIZED, "invalid_token")
}

fn redirect_with(base: &str, params: &[(&str, &str)]) -> Response {
    let location = append_query(base, params);
    match HeaderValue::from_str(&location) {
        Ok(value) => (StatusCode::FOUND, [(header::LOCATION, value)]).into_response(),
        Err(_) => error_response(StatusCode::BAD_REQUEST, "invalid_redirect_uri"),
    }
}

fn append_query(base: &str, params: &[(&str, &str)]) -> String {
    let mut url = base.to_owned();
    let separator = if url.ends_with('?') || url.ends_with('&') {
        ""
    } else if url.contains('?') {
        "&"
    } else {
        "?"
    };
    url.push_str(separator);
    for (index, (key, value)) in params.iter().enumerate() {
        if index > 0 {
            url.push('&');
        }
        url.push_str(key);
        url.push('=');
        url.push_str(&percent_encode(value));
    }
    url
}

fn percent_encode(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(char::from(byte));
            }
            _ => {
                encoded.push('%');
                encoded.push(char::from(HEX[usize::from(byte >> 4)]));
                encoded.push(char::from(HEX[usize::from(byte & 0x0f)]));
            }
        }
    }
    encoded
}
