use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// Constant-time SHA-256 bearer token verifier.
#[derive(Debug, Clone)]
pub struct TokenVerifier {
    expected_sha256: [u8; 32],
}

impl TokenVerifier {
    /// Parses a `sha256:<64-hex>` or bare `<64-hex>` digest string.
    pub fn from_sha256_spec(spec: &str) -> Result<Self> {
        let hex_part = spec
            .trim()
            .strip_prefix("sha256:")
            .unwrap_or_else(|| spec.trim());
        let bytes = hex::decode(hex_part).context("invalid SHA-256 hex digest")?;
        if bytes.len() != 32 {
            bail!(
                "expected 32-byte (64 hex char) SHA-256 digest, got {} bytes",
                bytes.len()
            );
        }
        let mut expected_sha256 = [0u8; 32];
        expected_sha256.copy_from_slice(&bytes);
        Ok(Self { expected_sha256 })
    }

    /// Verifies an `Authorization: Bearer <token>` header value in constant time.
    #[must_use]
    pub fn verify_authorization_header(&self, header_value: Option<&str>) -> bool {
        let Some(raw) = header_value else {
            return false;
        };
        let Some(token) = raw.strip_prefix("Bearer ").map(str::trim) else {
            return false;
        };
        if token.is_empty() {
            return false;
        }
        let digest = Sha256::digest(token.as_bytes());
        bool::from(digest.as_slice().ct_eq(&self.expected_sha256))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_prefixed_and_bare_digests_and_rejects_wrong_tokens() {
        let secret = "test-kindle-token-123";
        let hex_digest = hex::encode(Sha256::digest(secret.as_bytes()));

        let prefixed = TokenVerifier::from_sha256_spec(&format!("sha256:{hex_digest}")).unwrap();
        let bare = TokenVerifier::from_sha256_spec(&hex_digest).unwrap();

        assert!(prefixed.verify_authorization_header(Some(&format!("Bearer {secret}"))));
        assert!(bare.verify_authorization_header(Some(&format!("Bearer {secret}"))));
        assert!(!prefixed.verify_authorization_header(Some("Bearer wrong")));
        assert!(!prefixed.verify_authorization_header(Some("Bearer ")));
        assert!(!prefixed.verify_authorization_header(Some(secret)));
        assert!(!prefixed.verify_authorization_header(None));
    }

    #[test]
    fn rejects_malformed_sha256_specs() {
        assert!(TokenVerifier::from_sha256_spec("sha256:not-hex").is_err());
        assert!(TokenVerifier::from_sha256_spec("sha256:deadbeef").is_err());
        assert!(TokenVerifier::from_sha256_spec("").is_err());
    }
}
