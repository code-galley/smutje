// SPDX-License-Identifier: AGPL-3.0-or-later
//! Offline end-to-end coverage for the OIDC, GitHub, and AT Protocol flows.
//!
//! Every authorization server runs in-process on `127.0.0.1:0`, so these tests
//! never touch the network or a real provider.

use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
};

use axum::{
    Json, Router,
    extract::{Form, Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use smutje_auth::{
    AtProtoConfig, AuthClient, AuthConfig, AuthError, DpopKey, Identity, OidcProviderConfig,
    ProviderKind, sha256_base64url,
};
use url::Url;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

async fn spawn<F>(build: F) -> String
where
    F: FnOnce(String) -> Router + Send + 'static,
{
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock server");
    let address = listener.local_addr().expect("mock address");
    let base = format!("http://{address}");
    let app = build(base.clone());
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve mock auth");
    });
    base
}

fn header_string(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

fn set<T>(slot: &Mutex<Option<T>>, value: T) {
    *slot.lock().expect("capture lock") = Some(value);
}

fn capture_optional(slot: &Mutex<Option<String>>, value: Option<String>) {
    *slot.lock().expect("capture lock") = value;
}

fn take<T: Clone>(slot: &Mutex<Option<T>>) -> Option<T> {
    slot.lock().expect("capture lock").clone()
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().expect("capture lock")
}

fn query_pairs(url: &str) -> HashMap<String, String> {
    Url::parse(url)
        .expect("authorization URL")
        .query_pairs()
        .into_owned()
        .collect()
}

fn decode_dpop(proof: &str) -> (Value, Value) {
    let parts: Vec<&str> = proof.split('.').collect();
    assert_eq!(parts.len(), 3, "DPoP proof is a compact JWS");
    let header = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).expect("header base64"))
        .expect("header JSON");
    let payload =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).expect("payload base64"))
            .expect("payload JSON");
    (header, payload)
}

// ---------------------------------------------------------------------------
// OIDC
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct OidcMock {
    base: String,
    token_form: Arc<Mutex<Option<HashMap<String, String>>>>,
    userinfo_auth: Arc<Mutex<Option<String>>>,
}

async fn oidc_discovery(State(mock): State<OidcMock>) -> Json<Value> {
    Json(json!({
        "issuer": format!("{}/oidc", mock.base),
        "authorization_endpoint": format!("{}/oidc/authorize", mock.base),
        "token_endpoint": format!("{}/oidc/token", mock.base),
        "userinfo_endpoint": format!("{}/oidc/userinfo", mock.base),
    }))
}

async fn oidc_token(
    State(mock): State<OidcMock>,
    Form(form): Form<HashMap<String, String>>,
) -> Json<Value> {
    set(&mock.token_form, form);
    Json(json!({
        "access_token": "oidc-access",
        "token_type": "Bearer",
        "expires_in": 3600,
    }))
}

async fn oidc_userinfo(State(mock): State<OidcMock>, headers: HeaderMap) -> Response {
    capture_optional(
        &mock.userinfo_auth,
        header_string(&headers, "authorization"),
    );
    Json(json!({
        "sub": "oidc-user-1",
        "email": "alice@example.com",
        "name": "Alice Example",
        "preferred_username": "alice",
    }))
    .into_response()
}

#[tokio::test]
async fn oidc_authorization_code_flow() {
    let token_form = Arc::new(Mutex::new(None));
    let userinfo_auth = Arc::new(Mutex::new(None));
    let (token_capture, userinfo_capture) = (token_form.clone(), userinfo_auth.clone());

    let base = spawn(move |base| {
        let mock = OidcMock {
            base,
            token_form: token_capture,
            userinfo_auth: userinfo_capture,
        };
        Router::new()
            .route(
                "/oidc/.well-known/openid-configuration",
                get(oidc_discovery),
            )
            .route("/oidc/token", post(oidc_token))
            .route("/oidc/userinfo", get(oidc_userinfo))
            .with_state(mock)
    })
    .await;

    let issuer = format!("{base}/oidc");
    let config = AuthConfig {
        oidc: BTreeMap::from([(
            "example".to_owned(),
            OidcProviderConfig {
                id: "example".to_owned(),
                name: Some("Example".to_owned()),
                issuer: issuer.clone(),
                client_id: "smutje-client".to_owned(),
                client_secret: Some("client-secret".to_owned()),
                scopes: Vec::new(),
                kind: ProviderKind::Oidc,
                allow_http: true,
                authorization_endpoint: None,
                token_endpoint: None,
                userinfo_endpoint: None,
                redirect_uri: Some("http://localhost:7777/cb?existing=1".to_owned()),
            },
        )]),
        ..AuthConfig::default()
    };
    let client = AuthClient::new(config).expect("client");

    let start = client.start_oidc("example").await.expect("start OIDC");
    let params = query_pairs(&start.url);
    assert_eq!(params["response_type"], "code");
    assert_eq!(params["client_id"], "smutje-client");
    assert_eq!(
        params["redirect_uri"],
        "http://localhost:7777/cb?existing=1"
    );
    assert_eq!(params["scope"], "openid profile email");
    assert_eq!(params["code_challenge_method"], "S256");
    assert_eq!(
        params["code_challenge"],
        sha256_base64url(start.login_state.code_verifier.as_bytes())
    );
    assert_eq!(params["state"], start.state);
    let nonce = params.get("nonce").expect("OIDC nonce");
    assert_eq!(start.login_state.nonce.as_deref(), Some(nonce.as_str()));
    assert_eq!(start.login_state.issuer.as_deref(), Some(issuer.as_str()));
    assert_eq!(
        start.login_state.token_endpoint,
        format!("{base}/oidc/token")
    );

    let identity = client
        .complete_oidc("example", "oidc-code", &start.login_state)
        .await
        .expect("complete OIDC");
    assert_eq!(
        identity,
        Identity {
            provider: "example".to_owned(),
            subject: "oidc-user-1".to_owned(),
            handle: Some("alice".to_owned()),
            email: Some("alice@example.com".to_owned()),
            display_name: Some("Alice Example".to_owned()),
        }
    );

    let form = take(&token_form).expect("token form captured");
    assert_eq!(form["grant_type"], "authorization_code");
    assert_eq!(form["code"], "oidc-code");
    assert_eq!(form["code_verifier"], start.login_state.code_verifier);
    assert_eq!(form["redirect_uri"], "http://localhost:7777/cb?existing=1");
    assert_eq!(form["client_id"], "smutje-client");
    assert_eq!(form["client_secret"], "client-secret");
    assert_eq!(take(&userinfo_auth).as_deref(), Some("Bearer oidc-access"));
}

// ---------------------------------------------------------------------------
// GitHub
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct GitHubMock {
    token_form: Arc<Mutex<Option<HashMap<String, String>>>>,
    user_auth: Arc<Mutex<Option<String>>>,
    emails_auth: Arc<Mutex<Option<String>>>,
}

async fn github_token(
    State(mock): State<GitHubMock>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    set(&mock.token_form, form);
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/x-www-form-urlencoded")],
        "access_token=gho_token&token_type=bearer&scope=read%3Auser",
    )
        .into_response()
}

async fn github_user(State(mock): State<GitHubMock>, headers: HeaderMap) -> Response {
    capture_optional(&mock.user_auth, header_string(&headers, "authorization"));
    Json(json!({
        "id": 4242,
        "login": "octocat",
        "name": "The Octocat",
        "email": Value::Null,
    }))
    .into_response()
}

async fn github_emails(State(mock): State<GitHubMock>, headers: HeaderMap) -> Response {
    capture_optional(&mock.emails_auth, header_string(&headers, "authorization"));
    Json(json!([
        {"email": "secondary@example.com", "primary": false, "verified": true},
        {"email": "primary@example.com", "primary": true, "verified": true},
        {"email": "unverified@example.com", "primary": false, "verified": false},
    ]))
    .into_response()
}

#[tokio::test]
async fn github_oauth_flow_reads_primary_email() {
    let mocks = GitHubMock::default();
    let captured = mocks.clone();
    let base = spawn(move |_base| {
        Router::new()
            .route("/github/token", post(github_token))
            .route("/github/user", get(github_user))
            .route("/github/user/emails", get(github_emails))
            .with_state(captured)
    })
    .await;

    let config = AuthConfig {
        oidc: BTreeMap::from([(
            "github".to_owned(),
            OidcProviderConfig {
                id: "github".to_owned(),
                name: None,
                issuer: "https://github.com".to_owned(),
                client_id: "gh-client".to_owned(),
                client_secret: None,
                scopes: Vec::new(),
                kind: ProviderKind::GitHub,
                allow_http: true,
                authorization_endpoint: Some(format!("{base}/github/authorize")),
                token_endpoint: Some(format!("{base}/github/token")),
                userinfo_endpoint: Some(format!("{base}/github/user")),
                redirect_uri: Some("http://localhost:7777/cb".to_owned()),
            },
        )]),
        ..AuthConfig::default()
    };
    let client = AuthClient::new(config).expect("client");

    let start = client.start_oidc("github").await.expect("start GitHub");
    let params = query_pairs(&start.url);
    assert_eq!(params["response_type"], "code");
    assert_eq!(params["scope"], "read:user user:email");
    assert_eq!(
        params["code_challenge"],
        sha256_base64url(start.login_state.code_verifier.as_bytes())
    );
    assert!(!params.contains_key("nonce"));
    assert_eq!(start.login_state.issuer, None);

    let identity = client
        .complete_oidc("github", "gh-code", &start.login_state)
        .await
        .expect("complete GitHub");
    assert_eq!(
        identity,
        Identity {
            provider: "github".to_owned(),
            subject: "4242".to_owned(),
            handle: Some("octocat".to_owned()),
            email: Some("primary@example.com".to_owned()),
            display_name: Some("The Octocat".to_owned()),
        }
    );

    let form = take(&mocks.token_form).expect("GitHub token form");
    assert_eq!(form["code_verifier"], start.login_state.code_verifier);
    assert_eq!(form["redirect_uri"], "http://localhost:7777/cb");
    assert_eq!(take(&mocks.user_auth).as_deref(), Some("Bearer gho_token"));
    assert_eq!(
        take(&mocks.emails_auth).as_deref(),
        Some("Bearer gho_token")
    );
}

// ---------------------------------------------------------------------------
// AT Protocol
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct AtMock {
    base: String,
    par_form: Arc<Mutex<Option<HashMap<String, String>>>>,
    par_dpop: Arc<Mutex<Option<String>>>,
    par_attempts: Arc<Mutex<Vec<String>>>,
    token_form: Arc<Mutex<Option<HashMap<String, String>>>>,
    token_dpop: Arc<Mutex<Option<String>>>,
    session_auth: Arc<Mutex<Option<String>>>,
    session_dpop: Arc<Mutex<Option<String>>>,
}

async fn at_handle(Path(_handle): Path<String>) -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        "did:plc:abc123",
    )
}

async fn at_did(State(mock): State<AtMock>, Path(did): Path<String>) -> Json<Value> {
    Json(json!({
        "id": did,
        "service": [{
            "id": "#atproto_pds",
            "type": "AtprotoPersonalDataServer",
            "serviceEndpoint": format!("{}/pds", mock.base),
        }],
    }))
}

async fn at_metadata(State(mock): State<AtMock>) -> Json<Value> {
    Json(json!({
        "issuer": format!("{}/at", mock.base),
        "authorization_endpoint": format!("{}/at/authorize", mock.base),
        "token_endpoint": format!("{}/at/token", mock.base),
        "pushed_authorization_request_endpoint": format!("{}/at/par", mock.base),
    }))
}

async fn at_par(
    State(mock): State<AtMock>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let proof = header_string(&headers, "DPoP").unwrap_or_default();
    lock(&mock.par_attempts).push(proof.clone());
    // A real authorization server (bsky's does) may answer the first, nonce-less
    // proof with `use_dpop_nonce` and a `DPoP-Nonce` header.
    let has_nonce = proof_nonce(&proof).as_deref() == Some("mock-nonce");
    if !has_nonce {
        return (
            StatusCode::BAD_REQUEST,
            [(header::HeaderName::from_static("dpop-nonce"), "mock-nonce")],
            Json(json!({ "error": "use_dpop_nonce" })),
        )
            .into_response();
    }
    set(&mock.par_form, form);
    set(&mock.par_dpop, proof);
    Json(json!({
        "request_uri": "urn:ietf:params:oauth:request_uri:mock",
        "expires_in": 60,
    }))
    .into_response()
}

fn proof_nonce(proof: &str) -> Option<String> {
    let (_, payload) = decode_dpop(proof);
    payload
        .get("nonce")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

async fn at_token(
    State(mock): State<AtMock>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let Some(dpop) = header_string(&headers, "DPoP") else {
        return (StatusCode::BAD_REQUEST, "missing DPoP").into_response();
    };
    set(&mock.token_form, form);
    set(&mock.token_dpop, dpop);
    Json(json!({
        "access_token": "at-access",
        "token_type": "DPoP",
        "expires_in": 3600,
    }))
    .into_response()
}

async fn at_session(State(mock): State<AtMock>, headers: HeaderMap) -> Response {
    capture_optional(&mock.session_auth, header_string(&headers, "authorization"));
    set(
        &mock.session_dpop,
        header_string(&headers, "DPoP").unwrap_or_default(),
    );
    Json(json!({
        "did": "did:plc:abc123",
        "handle": "alice.test",
        "email": "alice@example.com",
    }))
    .into_response()
}

#[tokio::test]
async fn atproto_par_dpop_flow() {
    let par_form = Arc::new(Mutex::new(None));
    let par_dpop = Arc::new(Mutex::new(None));
    let par_attempts = Arc::new(Mutex::new(Vec::new()));
    let token_form = Arc::new(Mutex::new(None));
    let token_dpop = Arc::new(Mutex::new(None));
    let session_auth = Arc::new(Mutex::new(None));
    let session_dpop = Arc::new(Mutex::new(None));
    let (par_form_c, par_dpop_c) = (par_form.clone(), par_dpop.clone());
    let (token_form_c, token_dpop_c) = (token_form.clone(), token_dpop.clone());
    let (session_auth_c, session_dpop_c) = (session_auth.clone(), session_dpop.clone());

    let par_attempts_c = par_attempts.clone();
    let base = spawn(move |base| {
        let mock = AtMock {
            base,
            par_form: par_form_c,
            par_dpop: par_dpop_c,
            par_attempts: par_attempts_c,
            token_form: token_form_c,
            token_dpop: token_dpop_c,
            session_auth: session_auth_c,
            session_dpop: session_dpop_c,
        };
        Router::new()
            .route("/handle/{handle}", get(at_handle))
            .route("/did/{did}", get(at_did))
            .route(
                "/at/.well-known/oauth-authorization-server",
                get(at_metadata),
            )
            .route("/at/par", post(at_par))
            .route("/at/token", post(at_token))
            .route("/pds/xrpc/com.atproto.server.getSession", get(at_session))
            .with_state(mock)
    })
    .await;

    let config = AuthConfig {
        atproto: Some(AtProtoConfig {
            client_id: "https://client.example/oauth-client.json".to_owned(),
            redirect_uri: "http://localhost:7777/cb?existing=1".to_owned(),
            scopes: "atproto".to_owned(),
            allow_http: true,
            handle_resolver_url: Some(format!("{base}/handle/{{handle}}")),
            did_resolver_url: Some(format!("{base}/did/{{did}}")),
            authorization_server_url: Some(format!("{base}/at")),
            pds_url: None,
        }),
        ..AuthConfig::default()
    };
    let client = AuthClient::new(config).expect("client");

    let start = client.start_atproto("alice.test").await.expect("start AT");
    assert_eq!(start.login_state.provider, "atproto");
    assert_eq!(
        start.login_state.issuer.as_deref(),
        Some(format!("{base}/at").as_str())
    );
    assert_eq!(
        start.login_state.pds_url.as_deref(),
        Some(format!("{base}/pds").as_str())
    );
    assert_eq!(start.login_state.subject.as_deref(), Some("did:plc:abc123"));
    assert_eq!(start.login_state.handle.as_deref(), Some("alice.test"));
    let dpop = DpopKey::from_bytes(
        start
            .login_state
            .dpop_private
            .as_deref()
            .expect("DPoP private key"),
    )
    .expect("restore DPoP key");

    let params = query_pairs(&start.url);
    assert_eq!(
        params["client_id"],
        "https://client.example/oauth-client.json"
    );
    assert_eq!(
        params["request_uri"],
        "urn:ietf:params:oauth:request_uri:mock"
    );

    let par = take(&par_form).expect("PAR form captured");
    assert_eq!(par["client_id"], "https://client.example/oauth-client.json");
    assert_eq!(par["redirect_uri"], "http://localhost:7777/cb?existing=1");
    assert_eq!(par["response_type"], "code");
    assert_eq!(par["scope"], "atproto");
    assert_eq!(par["state"], start.state);
    assert_eq!(
        par["code_challenge"],
        sha256_base64url(start.login_state.code_verifier.as_bytes())
    );
    assert_eq!(par["code_challenge_method"], "S256");
    assert_eq!(par["login_hint"], "alice.test");
    assert_eq!(par["dpop_jkt"], dpop.jkt());
    // PAR is DPoP-protected: the first attempt is challenged with
    // `use_dpop_nonce`, the second carries the server's nonce.
    let attempts = lock(&par_attempts).clone();
    assert_eq!(attempts.len(), 2, "one challenge, one accepted proof");
    let (_, first) = decode_dpop(&attempts[0]);
    assert!(
        first.get("nonce").is_none(),
        "the first proof cannot know the nonce yet"
    );
    let (accepted_header, accepted) = decode_dpop(&attempts[1]);
    assert_eq!(accepted["nonce"], "mock-nonce");
    assert_eq!(accepted["htm"], "POST");
    assert_eq!(accepted["htu"], format!("{base}/at/par"));
    assert_eq!(accepted_header["jwk"]["x"], dpop.public_jwk()["x"]);
    assert_eq!(
        take(&par_dpop).unwrap_or_default(),
        attempts[1],
        "the stored proof is the accepted one"
    );

    let mismatch = client
        .complete_atproto("at-code", Some("https://evil.example"), &start.login_state)
        .await
        .expect_err("issuer mismatch");
    assert!(matches!(mismatch, AuthError::IssuerMismatch { .. }));

    let login = client
        .complete_atproto("at-code", Some(&format!("{base}/at")), &start.login_state)
        .await
        .expect("complete AT");
    assert_eq!(
        login.identity,
        Identity {
            provider: "atproto".to_owned(),
            subject: "did:plc:abc123".to_owned(),
            handle: Some("alice.test".to_owned()),
            email: Some("alice@example.com".to_owned()),
            display_name: Some("alice.test".to_owned()),
        }
    );

    let form = take(&token_form).expect("token form captured");
    assert_eq!(form["grant_type"], "authorization_code");
    assert_eq!(form["code"], "at-code");
    assert_eq!(form["code_verifier"], start.login_state.code_verifier);
    assert_eq!(form["redirect_uri"], "http://localhost:7777/cb?existing=1");

    let token_proof = take(&token_dpop).expect("token DPoP proof");
    let (header, payload) = decode_dpop(&token_proof);
    assert_eq!(header["typ"], "dpop+jwt");
    assert_eq!(header["alg"], "EdDSA");
    assert_eq!(header["jwk"]["x"], dpop.public_jwk()["x"]);
    assert_eq!(payload["htm"], "POST");
    assert_eq!(payload["htu"], format!("{base}/at/token"));
    assert!(payload.get("ath").is_none());

    assert_eq!(take(&session_auth).as_deref(), Some("DPoP at-access"));
    let session_proof = take(&session_dpop).expect("session DPoP proof");
    let (_, payload) = decode_dpop(&session_proof);
    assert_eq!(payload["htm"], "GET");
    assert_eq!(
        payload["htu"],
        format!("{base}/pds/xrpc/com.atproto.server.getSession")
    );
    assert_eq!(payload["ath"], sha256_base64url(b"at-access"));
}

// ---------------------------------------------------------------------------
// URL construction
// ---------------------------------------------------------------------------

#[tokio::test]
async fn authorization_url_keeps_existing_query_and_encodes_parameters() {
    let config = AuthConfig {
        oidc: BTreeMap::from([(
            "example".to_owned(),
            OidcProviderConfig {
                id: "example".to_owned(),
                name: None,
                issuer: "https://issuer.example".to_owned(),
                client_id: "https://client.example/oauth.json".to_owned(),
                client_secret: None,
                scopes: vec!["openid".to_owned()],
                kind: ProviderKind::Oidc,
                allow_http: false,
                authorization_endpoint: Some("http://127.0.0.1:9/authorize?existing=1".to_owned()),
                token_endpoint: Some("http://127.0.0.1:9/token".to_owned()),
                userinfo_endpoint: Some("http://127.0.0.1:9/userinfo".to_owned()),
                redirect_uri: Some("http://localhost:7777/cb?existing=2".to_owned()),
            },
        )]),
        ..AuthConfig::default()
    };
    let client = AuthClient::new(config).expect("client");
    let start = client
        .start_oidc("example")
        .await
        .expect("start without network");

    assert!(
        start
            .url
            .contains("client_id=https%3A%2F%2Fclient.example%2Foauth.json"),
        "client_id must be percent-encoded: {}",
        start.url
    );
    assert!(
        start
            .url
            .contains("redirect_uri=http%3A%2F%2Flocalhost%3A7777%2Fcb%3Fexisting%3D2"),
        "redirect_uri must be percent-encoded: {}",
        start.url
    );
    let params = query_pairs(&start.url);
    assert_eq!(params["existing"], "1");
    assert_eq!(params["client_id"], "https://client.example/oauth.json");
    assert_eq!(
        params["redirect_uri"],
        "http://localhost:7777/cb?existing=2"
    );
    assert_eq!(params["scope"], "openid");
}
