// SPDX-License-Identifier: AGPL-3.0-or-later
//! Configuration types, the unified identity model, and the login allowlist.

use std::{collections::BTreeMap, path::Path};

use serde::{Deserialize, Serialize};

use crate::error::AuthError;

/// Optional allowlist restricting which identities may log in.
///
/// Every list is empty by default, which means all identities are allowed. As
/// soon as any list is non-empty, only matching identities of the corresponding
/// provider kind are accepted.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Allowlist {
    /// Exact AT Protocol DIDs that may log in.
    #[serde(default)]
    pub atproto_dids: Vec<String>,
    /// AT Protocol handle domains (for example `example.com`) that may log in.
    #[serde(default)]
    pub atproto_domains: Vec<String>,
    /// Exact OIDC/GitHub email addresses that may log in.
    #[serde(default)]
    pub oidc_emails: Vec<String>,
    /// Email domains (the part after `@`) that may log in.
    #[serde(default)]
    pub oidc_domains: Vec<String>,
}

/// The flavour of an OIDC-shaped provider.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    /// A generic OpenID Connect provider.
    #[default]
    Oidc,
    /// GitHub's OAuth 2.0 endpoints (not full OIDC).
    #[serde(rename = "github")]
    GitHub,
    /// A Matrix identity provider speaking OpenID Connect — the Matrix
    /// Authentication Service, or a homeserver that exposes OIDC.
    ///
    /// Same flow as [`Self::Oidc`]; only the identity mapping differs: a Matrix
    /// user's handle is their MXID (`@user:server`), taken from `sub` (MAS puts
    /// it there) or `preferred_username`, never a bare localpart.
    #[serde(rename = "matrix")]
    Matrix,
}

/// Configuration for one OpenID Connect or GitHub provider.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OidcProviderConfig {
    /// Stable provider id used by clients and stored with linked identities.
    pub id: String,
    /// Display name; defaults to the provider id.
    #[serde(default)]
    pub name: Option<String>,
    /// OIDC issuer URL (the base of `/.well-known/openid-configuration`).
    pub issuer: String,
    /// OAuth client id.
    pub client_id: String,
    /// OAuth client secret, when the provider is a confidential client.
    #[serde(default)]
    pub client_secret: Option<String>,
    /// Scopes to request; provider-specific defaults apply when empty.
    #[serde(default)]
    pub scopes: Vec<String>,
    /// Provider flavour.
    #[serde(default)]
    pub kind: ProviderKind,
    /// Allow plain HTTP for local development.
    #[serde(default)]
    pub allow_http: bool,
    /// Explicit authorization endpoint (skips discovery when all are set).
    #[serde(default)]
    pub authorization_endpoint: Option<String>,
    /// Explicit token endpoint.
    #[serde(default)]
    pub token_endpoint: Option<String>,
    /// Explicit userinfo endpoint.
    #[serde(default)]
    pub userinfo_endpoint: Option<String>,
    /// Callback URI registered with the provider. Required to start a flow.
    #[serde(default)]
    pub redirect_uri: Option<String>,
}

impl OidcProviderConfig {
    /// Scopes to request, falling back to sensible provider defaults.
    pub(crate) fn effective_scopes(&self) -> Vec<String> {
        if !self.scopes.is_empty() {
            return self.scopes.clone();
        }
        match self.kind {
            ProviderKind::GitHub => vec!["read:user".to_owned(), "user:email".to_owned()],
            ProviderKind::Oidc => vec![
                "openid".to_owned(),
                "profile".to_owned(),
                "email".to_owned(),
            ],
            // Matrix Authentication Service does not offer `email`; asking for
            // it makes some deployments reject the request outright.
            ProviderKind::Matrix => vec!["openid".to_owned(), "profile".to_owned()],
        }
    }
}

/// Configuration for the AT Protocol OAuth flow.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AtProtoConfig {
    /// URL of the OAuth client metadata document (the public client id).
    pub client_id: String,
    /// Callback URI registered with the authorization server.
    pub redirect_uri: String,
    /// OAuth scopes; AT Protocol uses `atproto`.
    #[serde(default = "default_atproto_scope")]
    pub scopes: String,
    /// Allow plain HTTP for local development.
    #[serde(default)]
    pub allow_http: bool,
    /// Optional template for handle resolution; must contain `{handle}`.
    #[serde(default)]
    pub handle_resolver_url: Option<String>,
    /// Optional template for DID document resolution; must contain `{did}`.
    #[serde(default)]
    pub did_resolver_url: Option<String>,
    /// Optional authorization-server base URL (metadata is discovered below it).
    #[serde(default)]
    pub authorization_server_url: Option<String>,
    /// Optional PDS URL override; skips DID-document service discovery.
    #[serde(default)]
    pub pds_url: Option<String>,
}

fn default_atproto_scope() -> String {
    "atproto".to_owned()
}

/// Complete authentication configuration.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct AuthConfig {
    /// AT Protocol login settings; disabled when absent.
    #[serde(default)]
    pub atproto: Option<AtProtoConfig>,
    /// OIDC/GitHub providers, keyed by provider id.
    #[serde(default)]
    pub oidc: BTreeMap<String, OidcProviderConfig>,
    /// Optional allowlist.
    #[serde(default)]
    pub allowlist: Allowlist,
}

/// Public description of a configured login provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderSummary {
    /// Provider id, as used in [`Identity::provider`].
    pub id: String,
    /// Display name.
    pub name: String,
    /// Provider kind.
    pub kind: ProviderKind,
}

/// A user identity returned by a successful login.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    /// `"atproto"` or the configured OIDC provider id.
    pub provider: String,
    /// Stable subject: DID, OIDC `sub`, or GitHub user id.
    pub subject: String,
    /// AT Protocol handle, OIDC username, or GitHub login.
    pub handle: Option<String>,
    /// Email address when the provider exposes one.
    pub email: Option<String>,
    /// Human-readable name when the provider exposes one.
    pub display_name: Option<String>,
}

impl AuthConfig {
    /// Parses an authentication configuration from TOML.
    pub fn from_toml_str(value: &str) -> Result<Self, AuthError> {
        let config: Self =
            toml::from_str(value).map_err(|error| AuthError::Config(error.to_string()))?;
        config.validate()?;
        Ok(config)
    }

    /// Rejects a configuration that can only fail later.
    ///
    /// The resolver templates are substituted at login time, so a template
    /// without its placeholder used to parse, start the server, and then answer
    /// `400 atproto.handle_resolver_url must contain {handle}` to the first person
    /// who tried to sign in. A boot failure is a better place to learn that.
    fn validate(&self) -> Result<(), AuthError> {
        if let Some(atproto) = &self.atproto {
            if let Some(template) = &atproto.handle_resolver_url
                && !template.contains("{handle}")
            {
                return Err(AuthError::Config(
                    "atproto.handle_resolver_url must contain {handle}".to_owned(),
                ));
            }
            if let Some(template) = &atproto.did_resolver_url
                && !template.contains("{did}")
            {
                return Err(AuthError::Config(
                    "atproto.did_resolver_url must contain {did}".to_owned(),
                ));
            }
        }
        Ok(())
    }

    /// Reads and parses an authentication configuration from `path`.
    pub fn from_path(path: &Path) -> Result<Self, AuthError> {
        let contents =
            std::fs::read_to_string(path).map_err(|error| AuthError::Io(error.to_string()))?;
        Self::from_toml_str(&contents)
    }

    /// Lists configured OIDC/GitHub providers, ordered by provider id.
    ///
    /// AT Protocol is configured through [`AuthConfig::atproto`] and surfaced to
    /// clients separately; [`ProviderKind`] only describes the OIDC-shaped
    /// providers.
    pub fn providers(&self) -> Vec<ProviderSummary> {
        self.oidc
            .iter()
            .map(|(id, provider)| ProviderSummary {
                id: id.clone(),
                name: provider.name.clone().unwrap_or_else(|| id.clone()),
                kind: provider.kind,
            })
            .collect()
    }

    /// Checks `identity` against the configured allowlist.
    #[allow(clippy::missing_errors_doc)]
    pub fn allow_identity(&self, identity: &Identity) -> Result<(), AuthError> {
        let allowlist = &self.allowlist;
        let empty = allowlist.atproto_dids.is_empty()
            && allowlist.atproto_domains.is_empty()
            && allowlist.oidc_emails.is_empty()
            && allowlist.oidc_domains.is_empty();
        if empty {
            return Ok(());
        }

        if identity.provider == "atproto" {
            let did_allowed = allowlist
                .atproto_dids
                .iter()
                .any(|did| did == &identity.subject);
            let handle_allowed = identity.handle.as_deref().is_some_and(|handle| {
                allowlist
                    .atproto_domains
                    .iter()
                    .any(|domain| domain_matches(handle, domain))
            });
            if did_allowed || handle_allowed {
                return Ok(());
            }
            return Err(AuthError::NotAllowed);
        }

        let email = identity.email.as_deref().ok_or(AuthError::NotAllowed)?;
        let email_allowed = allowlist
            .oidc_emails
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(email));
        let domain_allowed = email.split_once('@').is_some_and(|(_, domain)| {
            allowlist
                .oidc_domains
                .iter()
                .any(|candidate| domain_matches(domain, candidate))
        });
        if email_allowed || domain_allowed {
            Ok(())
        } else {
            Err(AuthError::NotAllowed)
        }
    }
}

/// Returns true when `value` equals `domain` or is a dotted subdomain of it.
///
/// `domain` may be written with a leading dot (`example.com` and
/// `.example.com` behave identically), matching how allowlists are usually
/// written in configuration files.
fn domain_matches(value: &str, domain: &str) -> bool {
    let domain = domain.trim().trim_start_matches('.').trim_end_matches('.');
    if domain.is_empty() {
        return false;
    }
    let value = value.trim().trim_end_matches('.');
    value.eq_ignore_ascii_case(domain)
        || value
            .len()
            .checked_sub(domain.len())
            .and_then(|index| value.get(index..).map(|suffix| (index, suffix)))
            .is_some_and(|(index, suffix)| {
                index > 0
                    && value.as_bytes().get(index - 1) == Some(&b'.')
                    && suffix.eq_ignore_ascii_case(domain)
            })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(
        provider: &str,
        subject: &str,
        handle: Option<&str>,
        email: Option<&str>,
    ) -> Identity {
        Identity {
            provider: provider.to_owned(),
            subject: subject.to_owned(),
            handle: handle.map(str::to_owned),
            email: email.map(str::to_owned),
            display_name: None,
        }
    }

    fn config_with(allowlist: Allowlist) -> AuthConfig {
        AuthConfig {
            allowlist,
            ..AuthConfig::default()
        }
    }

    #[test]
    fn parses_atproto_oidc_and_allowlist() {
        let config = AuthConfig::from_toml_str(
            r#"
            [atproto]
            client_id = "https://client.example/oauth-client.json"
            redirect_uri = "https://app.example/auth/callback"
            allow_http = true

            [oidc.example]
            id = "example"
            name = "Example"
            issuer = "https://issuer.example"
            client_id = "client-id"
            client_secret = "client-secret"
            redirect_uri = "https://app.example/auth/callback"

            [oidc.github]
            id = "github"
            issuer = "https://github.com"
            client_id = "gh-client"
            kind = "github"

            [oidc.matrix]
            id = "matrix"
            name = "Matrix"
            issuer = "https://auth.example.org/"
            client_id = "matrix-client"
            kind = "matrix"

            [allowlist]
            atproto_dids = ["did:plc:abc"]
            atproto_domains = [".example.com"]
            oidc_emails = ["alice@example.org"]
            oidc_domains = ["corp.example"]
            "#,
        )
        .expect("config parses");

        let atproto = config.atproto.as_ref().expect("atproto config");
        assert_eq!(atproto.scopes, "atproto");
        assert!(atproto.allow_http);
        assert_eq!(atproto.redirect_uri, "https://app.example/auth/callback");

        let example = config.oidc.get("example").expect("example provider");
        assert_eq!(example.kind, ProviderKind::Oidc);
        assert_eq!(example.scopes, Vec::<String>::new());
        assert_eq!(
            example.effective_scopes(),
            vec!["openid", "profile", "email"]
        );

        let github = config.oidc.get("github").expect("github provider");
        assert_eq!(github.kind, ProviderKind::GitHub);
        let matrix = config.oidc.get("matrix").expect("matrix provider");
        assert_eq!(matrix.kind, ProviderKind::Matrix);
        assert_eq!(matrix.effective_scopes(), vec!["openid", "profile"]);
        assert_eq!(github.effective_scopes(), vec!["read:user", "user:email"]);

        assert_eq!(config.allowlist.atproto_dids, vec!["did:plc:abc"]);
        assert_eq!(config.allowlist.oidc_domains, vec!["corp.example"]);
    }

    #[test]
    fn provider_summaries_follow_provider_ids() {
        let config = AuthConfig::from_toml_str(
            r#"
            [oidc.zeta]
            id = "zeta"
            issuer = "https://zeta.example"
            client_id = "z"

            [oidc.alpha]
            id = "alpha"
            name = "Alpha Login"
            issuer = "https://alpha.example"
            client_id = "a"
            kind = "github"
            "#,
        )
        .expect("config parses");

        let providers = config.providers();
        assert_eq!(providers.len(), 2);
        assert_eq!(
            providers[0],
            ProviderSummary {
                id: "alpha".to_owned(),
                name: "Alpha Login".to_owned(),
                kind: ProviderKind::GitHub,
            }
        );
        assert_eq!(
            providers[1],
            ProviderSummary {
                id: "zeta".to_owned(),
                name: "zeta".to_owned(),
                kind: ProviderKind::Oidc,
            }
        );
    }

    #[test]
    fn empty_allowlist_allows_everything() {
        let config = AuthConfig::default();
        assert!(
            config
                .allow_identity(&identity("atproto", "did:plc:x", Some("x.test"), None))
                .is_ok()
        );
        assert!(
            config
                .allow_identity(&identity(
                    "oidc",
                    "sub",
                    None,
                    Some("someone@elsewhere.test")
                ))
                .is_ok()
        );
    }

    #[test]
    fn atproto_allowlist_matches_dids_and_handle_domains() {
        let config = config_with(Allowlist {
            atproto_dids: vec!["did:plc:allowed".to_owned()],
            atproto_domains: vec![".example.com".to_owned()],
            ..Allowlist::default()
        });
        assert!(
            config
                .allow_identity(&identity(
                    "atproto",
                    "did:plc:allowed",
                    Some("anyone.test"),
                    None
                ))
                .is_ok()
        );
        assert!(
            config
                .allow_identity(&identity(
                    "atproto",
                    "did:plc:other",
                    Some("alice.example.com"),
                    None
                ))
                .is_ok()
        );
        assert!(
            config
                .allow_identity(&identity(
                    "atproto",
                    "did:plc:other",
                    Some("example.com"),
                    None
                ))
                .is_ok()
        );
        assert!(
            config
                .allow_identity(&identity(
                    "atproto",
                    "did:plc:other",
                    Some("notexample.com"),
                    None
                ))
                .is_err()
        );
        assert!(
            config
                .allow_identity(&identity(
                    "atproto",
                    "did:plc:other",
                    Some("bob.elsewhere.test"),
                    None
                ))
                .is_err()
        );
    }

    #[test]
    fn oidc_allowlist_matches_emails_and_domains() {
        let config = config_with(Allowlist {
            oidc_emails: vec!["Alice@Example.org".to_owned()],
            oidc_domains: vec!["corp.example".to_owned()],
            ..Allowlist::default()
        });
        assert!(
            config
                .allow_identity(&identity("oidc", "sub", None, Some("alice@example.org")))
                .is_ok()
        );
        assert!(
            config
                .allow_identity(&identity(
                    "github",
                    "1",
                    Some("bob"),
                    Some("bob@corp.example")
                ))
                .is_ok()
        );
        assert!(
            config
                .allow_identity(&identity("oidc", "sub", None, Some("bob@other.example")))
                .is_err()
        );
        assert!(
            config
                .allow_identity(&identity("oidc", "sub", None, None))
                .is_err()
        );
    }

    #[test]
    fn a_resolver_template_without_its_placeholder_is_a_config_error() {
        let base = r#"
[atproto]
client_id = "https://app.example/client"
redirect_uri = "https://app.example/callback"
handle_resolver_url = "https://resolver.example/handle"
"#;
        let error = AuthConfig::from_toml_str(base).unwrap_err().to_string();
        assert!(
            error.contains("{handle}"),
            "a template missing its placeholder must be rejected at parse time: {error}"
        );

        let did = r#"
[atproto]
client_id = "https://app.example/client"
redirect_uri = "https://app.example/callback"
did_resolver_url = "https://resolver.example/did"
"#;
        let error = AuthConfig::from_toml_str(did).unwrap_err().to_string();
        assert!(error.contains("{did}"), "{error}");

        let good = r#"
[atproto]
client_id = "https://app.example/client"
redirect_uri = "https://app.example/callback"
handle_resolver_url = "https://resolver.example/handle?h={handle}"
did_resolver_url = "https://resolver.example/did/{did}"
"#;
        assert!(AuthConfig::from_toml_str(good).is_ok());
    }

}
