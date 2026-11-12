// SPDX-License-Identifier: AGPL-3.0-or-later
//! Phase 1 development authentication.
//!
//! A single static bearer token from `SMUTJE_DEV_TOKEN` protects every API
//! route. Browsers cannot attach headers to a WebSocket handshake, so the token
//! is also accepted as the `token` query parameter on the WebSocket route. This
//! whole module is removed in Phase 5 when real accounts and device tokens
//! land.

use axum::{
    extract::{Request, State},
    http::header::AUTHORIZATION,
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::{auth_service::AuthContext, error::ApiError, state::AppState};

/// Extracts a bearer token from the `Authorization` header.
#[must_use]
pub fn bearer_token(headers: &axum::http::HeaderMap) -> Option<&str> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let token = value.strip_prefix("Bearer ")?;
    let token = token.trim();
    if token.is_empty() { None } else { Some(token) }
}

/// Extracts the password from an HTTP Basic `Authorization` header.
///
/// Git clients cannot send a bearer token, so the Git smart-HTTP endpoints
/// accept the access token as the Basic password. The username is ignored:
/// the token already identifies the device, and Git needs *something* there,
/// so clients conventionally send a placeholder.
#[must_use]
pub fn basic_password(headers: &axum::http::HeaderMap) -> Option<String> {
    use base64::Engine as _;
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let encoded = value.strip_prefix("Basic ")?.trim();
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()?;
    let decoded = String::from_utf8(decoded).ok()?;
    let (_user, password) = decoded.split_once(':')?;
    if password.is_empty() {
        None
    } else {
        Some(password.to_owned())
    }
}

/// Extracts `token=` from a raw query string.
#[must_use]
pub fn query_token(query: Option<&str>) -> Option<&str> {
    query?.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == "token" && !value.is_empty()).then_some(value)
    })
}

/// Axum middleware that authenticates a device access token (or the deprecated
/// development token) and stashes an [`AuthContext`] in the request extensions.
pub async fn require_token(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    // Basic is accepted so Git clients can authenticate with the access token
    // as the password; everything else uses the bearer header.
    let basic = basic_password(request.headers());
    let provided = bearer_token(request.headers())
        .or_else(|| query_token(request.uri().query()))
        .map(str::to_owned)
        .or(basic);

    let Some(token) = provided else {
        return unauthorized(request.uri().path());
    };
    let token = token.as_str();

    let context = if tokens_match(&state.settings.dev_token, token) {
        Some(AuthContext {
            user: state.dev_user.clone(),
            device: None,
            token_id: None,
        })
    } else {
        state.auth_svc.authenticate(token).await
    };

    match context {
        Some(context) => {
            request.extensions_mut().insert(context);
            next.run(request).await
        }
        None => unauthorized(request.uri().path()),
    }
}

/// Refuses a request, asking Git clients for credentials.
///
/// Without the `WWW-Authenticate` challenge a Git client fails outright
/// instead of consulting its credential helper, so the Git endpoints get the
/// challenge and everything else keeps the plain 401.
fn unauthorized(path: &str) -> Response {
    let mut response = ApiError::Unauthorized.into_response();
    if path.contains("/git/") {
        response.headers_mut().insert(
            axum::http::header::WWW_AUTHENTICATE,
            axum::http::HeaderValue::from_static("Basic realm=\"smutje\""),
        );
    }
    response
}

/// Constant-ish comparison helper. The dev token is not a long-term secret, so
/// a byte loop is enough to avoid the most obvious early-exit timing signal.
#[must_use]
pub fn tokens_match(expected: &str, provided: &str) -> bool {
    let expected = expected.as_bytes();
    let provided = provided.as_bytes();
    if expected.len() != provided.len() {
        return false;
    }
    let mut difference = 0_u8;
    for (a, b) in expected.iter().zip(provided) {
        difference |= a ^ b;
    }
    difference == 0
}

/// Returns `true` when the given query string carries a valid token.
#[must_use]
pub fn authorized_query(state: &AppState, query: Option<&str>) -> bool {
    query_token(query).is_some_and(|token| tokens_match(&state.settings.dev_token, token))
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, HeaderValue};

    use super::*;

    #[test]
    fn a_basic_header_yields_its_password() {
        use base64::Engine as _;
        let encoded = base64::engine::general_purpose::STANDARD.encode("smutje:secret-token");
        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("Basic {encoded}")).expect("header"),
        );
        assert_eq!(basic_password(&headers).as_deref(), Some("secret-token"));
    }

    #[test]
    fn a_basic_password_may_contain_colons() {
        use base64::Engine as _;
        // A token is opaque; splitting on the last colon would corrupt one
        // that contains a colon of its own.
        let encoded = base64::engine::general_purpose::STANDARD.encode("user:a:b:c");
        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("Basic {encoded}")).expect("header"),
        );
        assert_eq!(basic_password(&headers).as_deref(), Some("a:b:c"));
    }

    #[test]
    fn malformed_basic_headers_are_rejected() {
        for value in ["Basic !!!notbase64", "Basic ", "Bearer something"] {
            let mut headers = HeaderMap::new();
            headers.insert(AUTHORIZATION, HeaderValue::from_str(value).expect("header"));
            assert_eq!(basic_password(&headers), None, "{value} was accepted");
        }
    }

    #[test]
    fn an_empty_basic_password_is_not_a_token() {
        use base64::Engine as _;
        let encoded = base64::engine::general_purpose::STANDARD.encode("user:");
        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("Basic {encoded}")).expect("header"),
        );
        assert_eq!(basic_password(&headers), None);
    }

    #[test]
    fn bearer_header_is_parsed() {
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, HeaderValue::from_static("Bearer secret"));
        assert_eq!(bearer_token(&headers), Some("secret"));
    }

    #[test]
    fn malformed_headers_are_rejected() {
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, HeaderValue::from_static("Basic nope"));
        assert_eq!(bearer_token(&headers), None);

        headers.insert(AUTHORIZATION, HeaderValue::from_static("Bearer   "));
        assert_eq!(bearer_token(&headers), None);
    }

    #[test]
    fn query_tokens_are_parsed() {
        assert_eq!(query_token(Some("after=3&token=abc")), Some("abc"));
        assert_eq!(query_token(Some("after=3")), None);
        assert_eq!(query_token(Some("token=")), None);
        assert_eq!(query_token(None), None);
    }

    #[test]
    fn token_comparison_is_exact() {
        assert!(tokens_match("abc", "abc"));
        assert!(!tokens_match("abc", "abd"));
        assert!(!tokens_match("abc", "abcd"));
        assert!(!tokens_match("", "a"));
    }
}
