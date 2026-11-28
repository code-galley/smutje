// SPDX-License-Identifier: AGPL-3.0-or-later
//! Small crypto, encoding, and HTTP-response helpers.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::RngCore;
use sha2::{Digest, Sha256};
use url::Url;

use crate::error::AuthError;

/// Encodes bytes with URL-safe base64 without padding.
pub(crate) fn base64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Generates a 32-byte random value encoded as URL-safe base64 without padding.
#[must_use]
pub fn random_state() -> String {
    let mut bytes = [0_u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    base64url(&bytes)
}

/// Hashes `value` with SHA-256 and encodes the digest as URL-safe base64.
#[must_use]
pub fn sha256_base64url(value: &[u8]) -> String {
    base64url(Sha256::digest(value).as_slice())
}

/// Creates a PKCE verifier and its S256 challenge.
#[must_use]
pub fn pkce_pair() -> (String, String) {
    let verifier = random_state();
    let challenge = sha256_base64url(verifier.as_bytes());
    (verifier, challenge)
}

/// Parses `url` and enforces HTTPS unless the host is local or HTTP is allowed.
pub(crate) fn secure_url(url: &str, allow_http: bool) -> Result<Url, AuthError> {
    let parsed = Url::parse(url)
        .map_err(|error| AuthError::InvalidRequest(format!("invalid URL `{url}`: {error}")))?;
    let accepted = match parsed.scheme() {
        "https" => true,
        "http" => allow_http || is_localhost(&parsed),
        _ => false,
    };
    if accepted {
        Ok(parsed)
    } else {
        Err(AuthError::InsecureUrl(url.to_owned()))
    }
}

/// Returns `true` for loopback hosts, where plain HTTP is acceptable.
pub(crate) fn is_localhost(url: &Url) -> bool {
    matches!(
        url.host_str(),
        Some("localhost" | "127.0.0.1" | "::1" | "[::1]")
    )
}

/// Strips the query and fragment from a URL (the DPoP `htu` claim).
pub(crate) fn url_without_query(url: &str) -> Result<String, AuthError> {
    let mut parsed = Url::parse(url)
        .map_err(|error| AuthError::InvalidRequest(format!("invalid URL `{url}`: {error}")))?;
    parsed.set_query(None);
    parsed.set_fragment(None);
    Ok(parsed.to_string())
}

/// Converts a non-success HTTP response into an [`AuthError`].
pub(crate) fn ensure_success(status: reqwest::StatusCode, body: &str) -> Result<(), AuthError> {
    if status.is_success() {
        return Ok(());
    }
    let detail = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| {
            let error = value.get("error")?.as_str()?;
            // OAuth uses `error_description`; AT Protocol's XRPC errors use
            // `message`. Reading only the first turned "Could not resolve handle
            // `alice.test`" into a bare "InvalidRequest", which reads like a bug
            // in the client rather than a typo in the handle.
            let description = value
                .get("error_description")
                .and_then(|v| v.as_str())
                .or_else(|| value.get("message").and_then(|v| v.as_str()));
            Some(match description {
                Some(description) if !description.is_empty() => {
                    format!("{error}: {description}")
                }
                _ => error.to_owned(),
            })
        })
        .unwrap_or_else(|| status.to_string());
    Err(AuthError::OAuth(detail))
}

/// Parses a token endpoint response that can be JSON or form-encoded.
///
/// GitHub returns form encoding when it ignores `Accept: application/json`
/// (for example through some proxies), so both shapes are accepted.
pub(crate) fn parse_token_response(body: &str) -> Result<serde_json::Value, AuthError> {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(body) {
        return Ok(value);
    }
    let mut object = serde_json::Map::new();
    for (key, value) in url::form_urlencoded::parse(body.as_bytes()) {
        object.insert(
            key.into_owned(),
            serde_json::Value::String(value.into_owned()),
        );
    }
    if object.is_empty() {
        Err(AuthError::InvalidResponse(
            "empty token endpoint response".to_owned(),
        ))
    } else {
        Ok(serde_json::Value::Object(object))
    }
}

/// Extracts a string field from a JSON value.
pub(crate) fn json_string(value: &serde_json::Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

/// Converts a reqwest failure into an [`AuthError`] without leaking secrets.
pub(crate) fn http_error(error: reqwest::Error) -> AuthError {
    let kind = if error.is_timeout() {
        "timeout"
    } else if error.is_connect() {
        "connection failed"
    } else {
        "request failed"
    };
    AuthError::Http(kind.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_matches_rfc7636_vector() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            sha256_base64url(verifier.as_bytes()),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn pkce_pair_is_url_safe_and_verifiable() {
        let (verifier, challenge) = pkce_pair();
        assert_eq!(verifier.len(), 43);
        assert_eq!(challenge, sha256_base64url(verifier.as_bytes()));
        assert!(!challenge.contains('='));
    }

    #[test]
    fn random_state_is_32_bytes_of_url_safe_base64() {
        let value = random_state();
        assert_eq!(value.len(), 43);
        assert_eq!(URL_SAFE_NO_PAD.decode(value).expect("base64url").len(), 32);
    }

    #[test]
    fn http_is_only_accepted_for_localhost_or_when_opted_in() {
        assert!(secure_url("http://localhost:8080", false).is_ok());
        assert!(secure_url("http://127.0.0.1:8080", false).is_ok());
        assert!(secure_url("http://example.com", false).is_err());
        assert!(secure_url("http://example.com", true).is_ok());
        assert!(secure_url("https://example.com", false).is_ok());
    }

    #[test]
    fn an_atproto_error_keeps_its_message() {
        let error = ensure_success(
            reqwest::StatusCode::BAD_REQUEST,
            r#"{"error":"InvalidRequest","message":"Could not resolve handle `alice.test`"}"#,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("InvalidRequest"), "{error}");
        assert!(
            error.contains("Could not resolve handle"),
            "the upstream reason must survive: {error}"
        );
    }

    #[test]
    fn an_oauth_error_prefers_its_description() {
        let error = ensure_success(
            reqwest::StatusCode::BAD_REQUEST,
            r#"{"error":"use_dpop_nonce","error_description":"nonce required"}"#,
        )
        .unwrap_err()
        .to_string();
        assert!(error.contains("nonce required"), "{error}");
    }
}
