// SPDX-License-Identifier: AGPL-3.0-or-later
//! Server URL helpers: REST base normalization and WebSocket URL construction.

use anyhow::{Context, Result, bail};
use reqwest::Url;
use smutje_protocol::{EventId, SessionId};

/// Normalizes a REST base URL by trimming trailing slashes.
#[must_use]
pub fn rest_base(base: &str) -> String {
    base.trim_end_matches('/').to_owned()
}

/// Converts an `http`/`https` base URL to its `ws`/`wss` equivalent.
///
/// `ws`/`wss` inputs are returned unchanged (trailing slashes removed).
pub fn http_to_ws(base: &str) -> Result<String> {
    let base = rest_base(base);
    if let Some(rest) = base.strip_prefix("https://") {
        Ok(format!("wss://{rest}"))
    } else if let Some(rest) = base.strip_prefix("http://") {
        Ok(format!("ws://{rest}"))
    } else if base.starts_with("ws://") || base.starts_with("wss://") {
        Ok(base)
    } else {
        bail!("unsupported server URL (expected http:// or https://): {base}");
    }
}

/// Builds the authenticated WebSocket URL for a session's event stream.
pub fn session_ws_url(
    base: &str,
    session: SessionId,
    token: &str,
    after: EventId,
) -> Result<String> {
    let ws_base = http_to_ws(base)?;
    let mut url = Url::parse(&format!("{ws_base}/api/v1/sessions/{session}/events/ws"))
        .with_context(|| format!("invalid server URL: {base}"))?;
    url.query_pairs_mut()
        .append_pair("token", token)
        .append_pair("after", &after.to_string());
    Ok(url.to_string())
}

#[cfg(test)]
mod tests {
    use smutje_protocol::SessionId;
    use uuid::Uuid;

    use super::*;

    fn session() -> SessionId {
        SessionId::from_uuid(Uuid::from_u128(42))
    }

    #[test]
    fn rest_base_trims_trailing_slashes() {
        assert_eq!(rest_base("http://127.0.0.1:8080/"), "http://127.0.0.1:8080");
        assert_eq!(
            rest_base("http://127.0.0.1:8080///"),
            "http://127.0.0.1:8080"
        );
        assert_eq!(rest_base("https://example.com"), "https://example.com");
    }

    #[test]
    fn http_to_ws_rewrites_schemes() {
        assert_eq!(
            http_to_ws("http://127.0.0.1:8080").unwrap(),
            "ws://127.0.0.1:8080"
        );
        assert_eq!(
            http_to_ws("https://smutje.example/").unwrap(),
            "wss://smutje.example"
        );
        assert_eq!(
            http_to_ws("ws://127.0.0.1:8080").unwrap(),
            "ws://127.0.0.1:8080"
        );
        assert!(http_to_ws("ftp://example.com").is_err());
    }

    #[test]
    fn session_ws_url_contains_path_and_query() {
        let url = session_ws_url(
            "http://127.0.0.1:8080/",
            session(),
            "dev-token",
            EventId::new(7),
        )
        .unwrap();

        assert!(
            url.starts_with("ws://127.0.0.1:8080/api/v1/sessions/"),
            "{url}"
        );
        assert!(url.contains("/events/ws?"), "{url}");
        assert!(url.contains("token=dev-token"), "{url}");
        assert!(url.contains("after=7"), "{url}");
        assert!(!url.contains("//events"), "{url}");
    }

    #[test]
    fn session_ws_url_uses_wss_for_https_and_encodes_token() {
        let url = session_ws_url(
            "https://smutje.example",
            session(),
            "a token&with=chars",
            EventId::new(0),
        )
        .unwrap();

        assert!(url.starts_with("wss://smutje.example/"), "{url}");
        assert!(!url.contains(' '), "token must be encoded: {url}");
        assert!(url.contains("after=0"), "{url}");
    }
}
