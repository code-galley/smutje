// SPDX-License-Identifier: AGPL-3.0-or-later
//! DPoP (demonstrating proof of possession) keys and JWT proofs.
//!
//! AT Protocol OAuth binds access tokens to an Ed25519 key. The key is generated
//! when authentication starts, its public JWK thumbprint is sent with the pushed
//! authorization request, and every token/session request carries a freshly
//! signed proof.

use std::time::{SystemTime, UNIX_EPOCH};

use ed25519_dalek::{Signer as _, SigningKey};
use rand::RngCore;
use serde_json::{Value, json};

use crate::{
    error::AuthError,
    util::{base64url, random_state, sha256_base64url, url_without_query},
};

/// An Ed25519 key used to sign DPoP proofs.
pub struct DpopKey {
    signing: SigningKey,
}

impl std::fmt::Debug for DpopKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DpopKey")
            .field("jkt", &self.jkt())
            .finish()
    }
}

impl DpopKey {
    /// Generates a fresh random key.
    #[must_use]
    pub fn generate() -> Self {
        let mut bytes = [0_u8; 32];
        rand::thread_rng().fill_bytes(&mut bytes);
        Self {
            signing: SigningKey::from_bytes(&bytes),
        }
    }

    /// Restores a key previously serialized with [`DpopKey::to_bytes`].
    #[allow(clippy::missing_errors_doc)]
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, AuthError> {
        let secret: [u8; 32] = bytes.try_into().map_err(|_| {
            AuthError::Dpop("an Ed25519 secret key must be exactly 32 bytes".to_owned())
        })?;
        Ok(Self {
            signing: SigningKey::from_bytes(&secret),
        })
    }

    /// Returns the raw 32-byte Ed25519 secret key.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        self.signing.to_bytes().to_vec()
    }

    /// Returns the public key as a JWK.
    #[must_use]
    pub fn public_jwk(&self) -> Value {
        json!({
            "kty": "OKP",
            "crv": "Ed25519",
            "x": base64url(&self.signing.verifying_key().to_bytes()),
        })
    }

    /// Returns the RFC 7638 JWK thumbprint of the public key.
    #[must_use]
    pub fn jkt(&self) -> String {
        sha256_base64url(self.canonical_jwk().as_bytes())
    }

    /// Creates a compact DPoP proof JWT.
    ///
    /// `access_token` adds the `ath` claim required when a proof accompanies a
    /// DPoP-bound access token. `nonce` is included when the server supplied one.
    #[allow(clippy::missing_errors_doc)]
    pub fn proof(
        &self,
        method: &str,
        url: &str,
        nonce: Option<&str>,
        access_token: Option<&str>,
    ) -> Result<String, AuthError> {
        let header = json!({
            "typ": "dpop+jwt",
            "alg": "EdDSA",
            "jwk": self.public_jwk(),
        });
        let header =
            serde_json::to_vec(&header).map_err(|error| AuthError::Dpop(error.to_string()))?;

        let mut payload = serde_json::Map::new();
        payload.insert("jti".to_owned(), Value::String(random_state()));
        payload.insert("htm".to_owned(), Value::String(method.to_ascii_uppercase()));
        payload.insert("htu".to_owned(), Value::String(url_without_query(url)?));
        payload.insert("iat".to_owned(), Value::from(unix_now()));
        if let Some(nonce) = nonce {
            payload.insert("nonce".to_owned(), Value::String(nonce.to_owned()));
        }
        if let Some(token) = access_token {
            payload.insert(
                "ath".to_owned(),
                Value::String(sha256_base64url(token.as_bytes())),
            );
        }
        let payload = serde_json::to_vec(&Value::Object(payload))
            .map_err(|error| AuthError::Dpop(error.to_string()))?;

        let signing_input = format!("{}.{}", base64url(&header), base64url(&payload));
        let signature = self.signing.sign(signing_input.as_bytes());
        Ok(format!(
            "{signing_input}.{}",
            base64url(&signature.to_bytes())
        ))
    }

    /// Canonical JWK JSON: exactly `crv`, `kty`, and `x`, in that order.
    fn canonical_jwk(&self) -> String {
        format!(
            "{{\"crv\":\"Ed25519\",\"kty\":\"OKP\",\"x\":\"{}\"}}",
            base64url(&self.signing.verifying_key().to_bytes())
        )
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

#[cfg(test)]
mod tests {
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
    use ed25519_dalek::{Signature, Verifier as _, VerifyingKey};

    use super::*;

    fn decode_proof(proof: &str) -> (Value, Value) {
        let parts: Vec<&str> = proof.split('.').collect();
        assert_eq!(parts.len(), 3, "proof must be a compact JWS");
        let header: Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).expect("base64url header"))
                .expect("JSON header");
        let payload: Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).expect("base64url payload"))
                .expect("JSON payload");
        let signature = URL_SAFE_NO_PAD
            .decode(parts[2])
            .expect("base64url signature");
        let signature = Signature::from_slice(&signature).expect("signature");
        let x = header["jwk"]["x"].as_str().expect("public key x");
        let key_bytes: [u8; 32] = URL_SAFE_NO_PAD
            .decode(x)
            .expect("public key bytes")
            .try_into()
            .expect("32-byte key");
        let verifying_key = VerifyingKey::from_bytes(&key_bytes).expect("verifying key");
        let signing_input = format!("{}.{}", parts[0], parts[1]);
        verifying_key
            .verify(signing_input.as_bytes(), &signature)
            .expect("valid signature");
        (header, payload)
    }

    #[test]
    fn proof_is_signed_and_well_formed() {
        let key = DpopKey::generate();
        let proof = key
            .proof("POST", "https://pds.example/token?foo=bar#frag", None, None)
            .expect("proof");
        let (header, payload) = decode_proof(&proof);
        assert_eq!(header["typ"], "dpop+jwt");
        assert_eq!(header["alg"], "EdDSA");
        assert_eq!(header["jwk"], key.public_jwk());
        assert_eq!(payload["htm"], "POST");
        assert_eq!(payload["htu"], "https://pds.example/token");
        assert!(payload.get("nonce").is_none());
        assert!(payload.get("ath").is_none());
    }

    #[test]
    fn proof_carries_nonce_and_access_token_hash() {
        let key = DpopKey::generate();
        let proof = key
            .proof(
                "get",
                "https://pds.example/xrpc/com.atproto.server.getSession",
                Some("server-nonce"),
                Some("access-token"),
            )
            .expect("proof");
        let (_, payload) = decode_proof(&proof);
        assert_eq!(payload["htm"], "GET");
        assert_eq!(payload["nonce"], "server-nonce");
        assert_eq!(payload["ath"], sha256_base64url(b"access-token"));
    }

    #[test]
    fn jkt_is_stable_and_a_sha256_thumbprint() {
        let key = DpopKey::generate();
        let jkt = key.jkt();
        assert_eq!(jkt.len(), 43);
        assert_eq!(jkt, key.jkt());
        let restored = DpopKey::from_bytes(&key.to_bytes()).expect("restore");
        assert_eq!(restored.jkt(), jkt);
        assert_eq!(restored.public_jwk(), key.public_jwk());
    }

    #[test]
    fn rejects_wrong_key_length() {
        assert!(DpopKey::from_bytes(&[0_u8; 31]).is_err());
        assert!(DpopKey::from_bytes(&[0_u8; 33]).is_err());
    }
}
