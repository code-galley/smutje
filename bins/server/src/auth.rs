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
    let provided = bearer_token(request.headers()).or_else(|| query_token(request.uri().query()));

    let Some(token) = provided else {
        return ApiError::Unauthorized.into_response();
    };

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
        None => ApiError::Unauthorized.into_response(),
    }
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
