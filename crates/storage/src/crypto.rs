// SPDX-License-Identifier: AGPL-3.0-or-later
//! Encryption helpers for secrets stored at rest.
//!
//! Secrets (currently provider API keys) are encrypted with AES-256-GCM. The
//! stored blob is `nonce (12 bytes) || ciphertext || tag`, so keys can be
//! rotated by re-encrypting the plaintext with a new [`SecretCipher`].

use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, OsRng, rand_core::RngCore},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};

use crate::error::{Result, StorageError};

const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;

/// Symmetric cipher used for secrets at rest.
#[derive(Clone)]
pub struct SecretCipher {
    key: [u8; KEY_LEN],
}

impl std::fmt::Debug for SecretCipher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretCipher(…)")
    }
}

impl SecretCipher {
    /// Builds a cipher from a base64-encoded 32-byte key.
    pub fn from_base64(encoded: &str) -> Result<Self> {
        let bytes = STANDARD
            .decode(encoded.trim())
            .map_err(|error| StorageError::Crypto(format!("invalid encryption key: {error}")))?;
        let key: [u8; KEY_LEN] = bytes.try_into().map_err(|_| {
            StorageError::Crypto("encryption key must be exactly 32 bytes".to_string())
        })?;
        Ok(Self { key })
    }

    /// Derives a key from a passphrase. Used for development when no explicit
    /// key is configured; not suitable as a long-term KMS replacement.
    #[must_use]
    pub fn from_passphrase(passphrase: &str) -> Self {
        let digest = Sha256::digest(passphrase.as_bytes());
        let mut key = [0_u8; KEY_LEN];
        key.copy_from_slice(&digest);
        Self { key }
    }

    /// Generates a random key. Secrets encrypted with it cannot be decrypted
    /// after a restart unless the key is persisted.
    #[must_use]
    pub fn generate() -> Self {
        let mut key = [0_u8; KEY_LEN];
        OsRng.fill_bytes(&mut key);
        Self { key }
    }

    /// Encrypts `plaintext` into `nonce || ciphertext`.
    pub fn encrypt(&self, plaintext: &str) -> Result<Vec<u8>> {
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|error| StorageError::Crypto(error.to_string()))?;
        let mut nonce_bytes = [0_u8; NONCE_LEN];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, plaintext.as_bytes())
            .map_err(|error| StorageError::Crypto(error.to_string()))?;
        let mut out = Vec::with_capacity(NONCE_LEN + ciphertext.len());
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ciphertext);
        Ok(out)
    }

    /// Decrypts a blob produced by [`Self::encrypt`].
    pub fn decrypt(&self, blob: &[u8]) -> Result<String> {
        if blob.len() <= NONCE_LEN {
            return Err(StorageError::Crypto(
                "encrypted blob is too short".to_string(),
            ));
        }
        let (nonce_bytes, ciphertext) = blob.split_at(NONCE_LEN);
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|error| StorageError::Crypto(error.to_string()))?;
        let nonce = Nonce::from_slice(nonce_bytes);
        let plaintext = cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| StorageError::Crypto("could not decrypt secret".to_string()))?;
        String::from_utf8(plaintext)
            .map_err(|error| StorageError::Crypto(format!("secret is not valid UTF-8: {error}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let cipher = SecretCipher::from_passphrase("dev-token");
        let blob = cipher.encrypt("sk-secret-value").unwrap();
        assert_ne!(blob, b"sk-secret-value");
        assert_eq!(cipher.decrypt(&blob).unwrap(), "sk-secret-value");
    }

    #[test]
    fn decryption_rejects_tampering() {
        let cipher = SecretCipher::from_passphrase("dev-token");
        let mut blob = cipher.encrypt("secret").unwrap();
        let last = blob.len() - 1;
        blob[last] ^= 0xFF;
        assert!(cipher.decrypt(&blob).is_err());
    }

    #[test]
    fn keys_must_be_32_bytes() {
        assert!(SecretCipher::from_base64("AAAA").is_err());
        let key = STANDARD.encode([7_u8; 32]);
        assert!(SecretCipher::from_base64(&key).is_ok());
    }

    #[test]
    fn distinct_nonces() {
        let cipher = SecretCipher::generate();
        let a = cipher.encrypt("same").unwrap();
        let b = cipher.encrypt("same").unwrap();
        assert_ne!(a, b);
    }
}
