//! Shared encryption/decryption helpers for provider API keys.
//!
//! Extracted from provider.rs and provider_key.rs to eliminate duplication.

use orthic_storage::{EncryptedData, EncryptionService};
use secrecy::ExposeSecret;
use std::sync::Arc;

use crate::error::{ConsoleError, ConsoleResult};

/// Encrypt an API key using the EncryptionService, or fallback to base64.
///
/// Returns (encrypted_key, nonce). Nonce is `None` when encryption is disabled.
pub(crate) async fn encrypt_api_key(
    encryption: &Option<Arc<EncryptionService>>,
    org_id: Option<&str>,
    api_key: &str,
) -> ConsoleResult<(String, Option<String>)> {
    if let Some(ref encryption) = encryption {
        let encrypted = encryption
            .encrypt_api_key(org_id, api_key)
            .await
            .map_err(|e| ConsoleError::internal(format!("encryption error: {}", e)))?;
        let ciphertext_hex = hex::encode(&encrypted.ciphertext);
        let nonce_b64 = {
            use base64::{engine::general_purpose::STANDARD, Engine};
            STANDARD.encode(encrypted.nonce)
        };
        Ok((ciphertext_hex, Some(nonce_b64)))
    } else {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let encoded = STANDARD.encode(api_key.as_bytes());
        Ok((encoded, None))
    }
}

/// Decrypt an API key using the EncryptionService, or fallback to base64.
pub(crate) async fn decrypt_api_key(
    encryption: &Option<Arc<EncryptionService>>,
    org_id: Option<&str>,
    encrypted_key: &str,
    nonce: Option<&str>,
) -> ConsoleResult<String> {
    if let (Some(ref encryption), Some(nonce_b64)) = (encryption, nonce) {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let ciphertext = hex::decode(encrypted_key)
            .map_err(|e| ConsoleError::internal(format!("invalid ciphertext: {}", e)))?;
        let nonce_vec = STANDARD
            .decode(nonce_b64)
            .map_err(|e| ConsoleError::internal(format!("invalid nonce: {}", e)))?;
        let nonce: [u8; 12] = nonce_vec
            .try_into()
            .map_err(|_| ConsoleError::internal("invalid nonce length"))?;

        let encrypted_data = EncryptedData { ciphertext, nonce };
        let decrypted = encryption
            .decrypt_api_key(org_id, &encrypted_data)
            .await
            .map_err(|e| ConsoleError::internal(format!("decryption error: {}", e)))?;
        Ok(decrypted.expose_secret().to_string())
    } else {
        use base64::{engine::general_purpose::STANDARD, Engine};
        let decoded = STANDARD
            .decode(encrypted_key)
            .map_err(|e| ConsoleError::internal(format!("invalid base64: {}", e)))?;
        String::from_utf8(decoded)
            .map_err(|e| ConsoleError::internal(format!("invalid UTF-8: {}", e)))
    }
}
