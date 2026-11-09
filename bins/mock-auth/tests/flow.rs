// SPDX-License-Identifier: AGPL-3.0-or-later
//! In-process end-to-end coverage for the mock authorization server.
//!
//! The router is driven with `tower::ServiceExt::oneshot`, so the tests never
//! touch the network and can inspect redirects directly.

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
};
use base64::Engine as _;
use http_body_util::BodyExt as _;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use smutje_mock_auth::{AppState, Config, router};
use tower::ServiceExt as _;

const REDIRECT: &str = "http://localhost:7777/cb?existing=1";
const OIDC_VERIFIER: &str = "oidc-verifier-0123456789abcdefghijklmnopqrstuvwxyz";
const AT_VERIFIER: &str = "at-verifier-0123456789abcdefghijklmnopqrstuvwxyz";

fn test_config() -> Config {
    Config {
        public_url: "http://mock.test".to_owned(),
        ..Config::default()
    }
}

fn pkce_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}

fn encode(value: &str) -> String {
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

fn get_request(uri: &str) -> Request<Body> {
    Request::builder()
        .uri(uri)
        .body(Body::empty())
        .expect("request")
}

fn form_request(uri: &str, body: String) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(body))
        .expect("request")
}

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, HeaderMap, Vec<u8>) {
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let headers = response.headers().clone();
    let body = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes()
        .to_vec();
    (status, headers, body)
}

fn parse_json(body: &[u8]) -> Value {
    serde_json::from_slice(body).expect("json body")
}

fn location(headers: &HeaderMap) -> String {
    headers
        .get(header::LOCATION)
        .expect("location header")
        .to_str()
        .expect("location is text")
        .to_owned()
}

fn query_param(url: &str, key: &str) -> String {
    let query = url.split_once('?').map(|(_, query)| query).unwrap_or(url);
    for pair in query.split('&') {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        if name == key {
            return value.to_owned();
        }
    }
    panic!("missing query parameter {key} in {url}");
}

#[tokio::test]
async fn oidc_authorization_code_flow_with_pkce() {
    let app = router(AppState::new(test_config()));

    // Discovery advertises the mock endpoints.
    let (status, _, body) = send(&app, get_request("/oidc/.well-known/openid-configuration")).await;
    assert_eq!(status, StatusCode::OK);
    let discovery = parse_json(&body);
    assert_eq!(discovery["issuer"], "http://mock.test/oidc");
    assert_eq!(
        discovery["authorization_endpoint"],
        "http://mock.test/oidc/authorize"
    );
    assert_eq!(discovery["token_endpoint"], "http://mock.test/oidc/token");
    assert_eq!(
        discovery["userinfo_endpoint"],
        "http://mock.test/oidc/userinfo"
    );
    assert_eq!(discovery["jwks_uri"], "http://mock.test/oidc/jwks");
    assert_eq!(
        discovery["id_token_signing_alg_values_supported"],
        json!(["none"])
    );

    // Authorize stores a PKCE-protected code and redirects with state intact.
    let challenge = pkce_challenge(OIDC_VERIFIER);
    let uri = format!(
        "/oidc/authorize?client_id=smutje&redirect_uri={}&state=state-1&code_challenge={challenge}&code_challenge_method=S256&scope=openid%20profile%20email&nonce=nonce-1",
        encode(REDIRECT)
    );
    let (status, headers, _) = send(&app, get_request(&uri)).await;
    assert_eq!(status, StatusCode::FOUND);
    let redirect = location(&headers);
    assert!(
        redirect.starts_with("http://localhost:7777/cb?existing=1&"),
        "unexpected redirect: {redirect}"
    );
    assert_eq!(query_param(&redirect, "state"), "state-1");
    let code = query_param(&redirect, "code");

    // Exchange the code for tokens.
    let token_form = format!(
        "grant_type=authorization_code&code={code}&code_verifier={OIDC_VERIFIER}&client_id=smutje&redirect_uri={}",
        encode(REDIRECT)
    );
    let (status, _, body) = send(&app, form_request("/oidc/token", token_form.clone())).await;
    assert_eq!(status, StatusCode::OK);
    let tokens = parse_json(&body);
    let access = tokens["access_token"]
        .as_str()
        .expect("access token")
        .to_owned();
    assert!(access.starts_with("mock-oidc-access-"));
    assert_eq!(tokens["token_type"], "Bearer");
    assert_eq!(tokens["expires_in"], 3600);
    assert_eq!(tokens["id_token"], "mock-id-token");
    assert_eq!(tokens["scope"], "openid profile email");

    // The code is single-use.
    let (status, _, body) = send(&app, form_request("/oidc/token", token_form)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(parse_json(&body)["error"], "invalid_grant");

    // Userinfo accepts the issued bearer token.
    let request = Request::builder()
        .uri("/oidc/userinfo")
        .header(header::AUTHORIZATION, format!("Bearer {access}"))
        .body(Body::empty())
        .expect("request");
    let (status, _, body) = send(&app, request).await;
    assert_eq!(status, StatusCode::OK);
    let info = parse_json(&body);
    assert_eq!(info["sub"], "oidc-user-1");
    assert_eq!(info["email"], "alice@example.com");
    assert_eq!(info["name"], "Alice Example");
    assert_eq!(info["preferred_username"], "alice");

    // Unknown tokens are rejected.
    let request = Request::builder()
        .uri("/oidc/userinfo")
        .header(header::AUTHORIZATION, "Bearer not-a-token")
        .body(Body::empty())
        .expect("request");
    let (status, _, _) = send(&app, request).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn oidc_rejects_a_mismatched_pkce_verifier() {
    let app = router(AppState::new(test_config()));

    let challenge = pkce_challenge(OIDC_VERIFIER);
    let uri = format!(
        "/oidc/authorize?client_id=smutje&redirect_uri={}&state=s&code_challenge={challenge}&code_challenge_method=S256",
        encode(REDIRECT)
    );
    let (status, headers, _) = send(&app, get_request(&uri)).await;
    assert_eq!(status, StatusCode::FOUND);
    let code = query_param(&location(&headers), "code");

    let token_form = format!(
        "grant_type=authorization_code&code={code}&code_verifier=wrong-verifier&client_id=smutje&redirect_uri={}",
        encode(REDIRECT)
    );
    let (status, _, body) = send(&app, form_request("/oidc/token", token_form)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(parse_json(&body)["error"], "invalid_grant");
}

#[tokio::test]
async fn atproto_par_authorization_and_session() {
    let app = router(AppState::new(test_config()));

    // Metadata points at the mock AT endpoints.
    let (status, _, body) = send(
        &app,
        get_request("/at/.well-known/oauth-authorization-server"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let metadata = parse_json(&body);
    assert_eq!(metadata["issuer"], "http://mock.test/at");
    assert_eq!(
        metadata["authorization_endpoint"],
        "http://mock.test/at/authorize"
    );
    assert_eq!(metadata["token_endpoint"], "http://mock.test/at/token");
    assert_eq!(
        metadata["pushed_authorization_request_endpoint"],
        "http://mock.test/at/par"
    );
    assert_eq!(metadata["scopes_supported"], json!(["atproto"]));
    assert_eq!(
        metadata["dpop_signing_alg_values_supported"],
        json!(["EdDSA"])
    );

    // Handle resolution and DID document.
    let (status, headers, body) = send(&app, get_request("/handle/alice.test")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        headers[header::CONTENT_TYPE]
            .to_str()
            .expect("content type"),
        "text/plain; charset=utf-8"
    );
    assert_eq!(String::from_utf8(body).expect("utf8"), "did:plc:mockalice");

    let (status, _, body) = send(&app, get_request("/did/did:plc:mockalice")).await;
    assert_eq!(status, StatusCode::OK);
    let document = parse_json(&body);
    assert_eq!(document["id"], "did:plc:mockalice");
    assert_eq!(
        document["service"][0]["serviceEndpoint"],
        "http://mock.test/pds"
    );

    // Pushed authorization request.
    let challenge = pkce_challenge(AT_VERIFIER);
    let par_form = format!(
        "client_id=smutje&redirect_uri={}&code_challenge={challenge}&dpop_jkt=jkt-1&login_hint=alice.test&state=at-state",
        encode(REDIRECT)
    );
    let (status, _, body) = send(&app, form_request("/at/par", par_form)).await;
    assert_eq!(status, StatusCode::OK);
    let par = parse_json(&body);
    let request_uri = par["request_uri"].as_str().expect("request uri").to_owned();
    assert!(request_uri.starts_with("urn:ietf:params:oauth:request_uri:"));
    assert_eq!(par["expires_in"], 600);

    // Authorize redeems the request_uri.
    let uri = format!(
        "/at/authorize?client_id=smutje&request_uri={}",
        encode(&request_uri)
    );
    let (status, headers, _) = send(&app, get_request(&uri)).await;
    assert_eq!(status, StatusCode::FOUND);
    let redirect = location(&headers);
    assert_eq!(query_param(&redirect, "state"), "at-state");
    assert!(redirect.contains("iss=http%3A%2F%2Fmock.test%2Fat"));
    let code = query_param(&redirect, "code");

    // Token exchange requires a DPoP proof header.
    let token_form = format!(
        "grant_type=authorization_code&code={code}&code_verifier={AT_VERIFIER}&client_id=smutje&redirect_uri={}",
        encode(REDIRECT)
    );
    let (status, _, body) = send(&app, form_request("/at/token", token_form.clone())).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(parse_json(&body)["error"], "invalid_dpop_proof");

    let request = Request::builder()
        .method("POST")
        .uri("/at/token")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header("DPoP", "abc")
        .body(Body::from(token_form))
        .expect("request");
    let (status, _, body) = send(&app, request).await;
    assert_eq!(status, StatusCode::OK);
    let tokens = parse_json(&body);
    let access = tokens["access_token"]
        .as_str()
        .expect("access token")
        .to_owned();
    assert!(access.starts_with("mock-at-access-"));
    assert_eq!(tokens["token_type"], "DPoP");
    assert_eq!(tokens["expires_in"], 3600);
    assert!(
        tokens["refresh_token"]
            .as_str()
            .expect("refresh token")
            .starts_with("mock-at-refresh-")
    );
    assert_eq!(tokens["scope"], "atproto");

    // Session lookup needs both the DPoP authorization scheme and proof header.
    let request = Request::builder()
        .uri("/pds/xrpc/com.atproto.server.getSession")
        .header(header::AUTHORIZATION, format!("DPoP {access}"))
        .header("DPoP", "abc")
        .body(Body::empty())
        .expect("request");
    let (status, _, body) = send(&app, request).await;
    assert_eq!(status, StatusCode::OK);
    let session = parse_json(&body);
    assert_eq!(session["did"], "did:plc:mockalice");
    assert_eq!(session["handle"], "alice.test");
    assert_eq!(session["email"], "alice@example.com");
    assert_eq!(session["active"], Value::Bool(true));

    let request = Request::builder()
        .uri("/pds/xrpc/com.atproto.server.getSession")
        .header(header::AUTHORIZATION, format!("DPoP {access}"))
        .body(Body::empty())
        .expect("request");
    let (status, _, _) = send(&app, request).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
