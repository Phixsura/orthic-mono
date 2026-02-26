//! Master Key provider implementations.
//!
//! The master key is used to encrypt/decrypt DEKs (Data Encryption Keys).
//! DEKs are then used to encrypt Provider API keys.

use super::EncryptionError;
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use async_trait::async_trait;
use secrecy::{ExposeSecret, SecretBox, SecretString};

/// AES-256 key length in bytes.
pub const KEY_LENGTH: usize = 32;

/// AES-GCM nonce length in bytes.
pub const NONCE_LENGTH: usize = 12;

/// Secret bytes container (wraps `Vec<u8>` with zeroize-on-drop).
pub type SecretBytes = SecretBox<Vec<u8>>;

/// Master key provider trait.
///
/// Implementations provide encrypt/decrypt operations using the master key.
/// The master key itself is never exposed outside the provider.
#[async_trait]
pub trait MasterKeyProvider: Send + Sync {
    /// Encrypt data using the master key.
    async fn encrypt(
        &self,
        plaintext: &[u8],
    ) -> Result<(Vec<u8>, [u8; NONCE_LENGTH]), EncryptionError>;

    /// Decrypt data using the master key.
    async fn decrypt(
        &self,
        ciphertext: &[u8],
        nonce: &[u8; NONCE_LENGTH],
    ) -> Result<SecretBytes, EncryptionError>;
}

/// Environment variable-based master key provider.
///
/// Reads the master key from an environment variable at construction time.
/// The key must be base64-encoded and decode to exactly 32 bytes.
pub struct EnvMasterKeyProvider {
    key: SecretBytes,
}

impl EnvMasterKeyProvider {
    /// Create a new provider from an environment variable.
    ///
    /// # Arguments
    /// * `env_var` - Name of the environment variable containing the base64-encoded key
    ///
    /// # Errors
    /// Returns an error if the variable is not set or contains an invalid key.
    pub fn from_env(env_var: &str) -> Result<Self, EncryptionError> {
        let encoded = std::env::var(env_var).map_err(|_| {
            EncryptionError::MasterKey(format!("environment variable {} not set", env_var))
        })?;

        Self::from_base64(&encoded)
    }

    /// Create a new provider from a file path.
    ///
    /// # Arguments
    /// * `path` - Path to file containing base64-encoded key
    ///
    /// # Errors
    /// Returns an error if the file cannot be read or contains an invalid key.
    pub fn from_file(path: &str) -> Result<Self, EncryptionError> {
        let encoded = std::fs::read_to_string(path).map_err(|e| {
            EncryptionError::MasterKey(format!("failed to read key file {}: {}", path, e))
        })?;

        Self::from_base64(encoded.trim())
    }

    /// Create a new provider from a base64-encoded key.
    pub fn from_base64(encoded: &str) -> Result<Self, EncryptionError> {
        use base64::{engine::general_purpose::STANDARD, Engine};

        let key_bytes = STANDARD
            .decode(encoded.trim())
            .map_err(|e| EncryptionError::MasterKey(format!("invalid base64: {}", e)))?;

        if key_bytes.len() != KEY_LENGTH {
            return Err(EncryptionError::InvalidKeyLength {
                expected: KEY_LENGTH,
                got: key_bytes.len(),
            });
        }

        Ok(Self {
            key: SecretBox::new(Box::new(key_bytes)),
        })
    }

    /// Create a new provider from raw bytes (for testing).
    #[cfg(test)]
    pub fn from_bytes(key: [u8; KEY_LENGTH]) -> Self {
        Self {
            key: SecretBox::new(Box::new(key.to_vec())),
        }
    }

    /// Generate a random master key (for testing/setup).
    ///
    /// SECURITY (LOW-001 fix): Uses CSPRNG (OsRng) for key generation.
    /// Required for SOC2, GDPR, and 等保 compliance.
    pub fn generate() -> Self {
        use rand::rngs::OsRng;
        use rand::RngCore;
        let mut key = [0u8; KEY_LENGTH];
        OsRng.fill_bytes(&mut key);
        Self {
            key: SecretBox::new(Box::new(key.to_vec())),
        }
    }

    /// Export the key as base64 (for initial setup only).
    pub fn export_base64(&self) -> SecretString {
        use base64::{engine::general_purpose::STANDARD, Engine};
        SecretString::from(STANDARD.encode(self.key.expose_secret()))
    }
}

#[async_trait]
impl MasterKeyProvider for EnvMasterKeyProvider {
    async fn encrypt(
        &self,
        plaintext: &[u8],
    ) -> Result<(Vec<u8>, [u8; NONCE_LENGTH]), EncryptionError> {
        use rand::rngs::OsRng;
        use rand::RngCore;

        // SECURITY (LOW-001 fix): Generate random nonce using CSPRNG
        // Required for SOC2, GDPR, and 等保 compliance
        let mut nonce_bytes = [0u8; NONCE_LENGTH];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        // Create cipher
        let cipher = Aes256Gcm::new_from_slice(self.key.expose_secret())
            .map_err(|e| EncryptionError::Encrypt(e.to_string()))?;

        // Encrypt
        let ciphertext = cipher
            .encrypt(nonce, plaintext)
            .map_err(|e| EncryptionError::Encrypt(e.to_string()))?;

        Ok((ciphertext, nonce_bytes))
    }

    async fn decrypt(
        &self,
        ciphertext: &[u8],
        nonce: &[u8; NONCE_LENGTH],
    ) -> Result<SecretBytes, EncryptionError> {
        let nonce = Nonce::from_slice(nonce);

        // Create cipher
        let cipher = Aes256Gcm::new_from_slice(self.key.expose_secret())
            .map_err(|e| EncryptionError::Decrypt(e.to_string()))?;

        // Decrypt
        let plaintext = cipher
            .decrypt(nonce, ciphertext)
            .map_err(|e| EncryptionError::Decrypt(e.to_string()))?;

        Ok(SecretBox::new(Box::new(plaintext)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_encrypt_decrypt_roundtrip() {
        let provider = EnvMasterKeyProvider::generate();
        let plaintext = b"hello world";

        let (ciphertext, nonce) = provider.encrypt(plaintext).await.unwrap();
        let decrypted = provider.decrypt(&ciphertext, &nonce).await.unwrap();

        assert_eq!(decrypted.expose_secret(), plaintext);
    }

    #[test]
    fn test_from_base64() {
        use base64::{engine::general_purpose::STANDARD, Engine};

        let key = [42u8; KEY_LENGTH];
        let encoded = STANDARD.encode(key);

        let provider = EnvMasterKeyProvider::from_base64(&encoded).unwrap();
        assert_eq!(provider.key.expose_secret(), &key);
    }

    #[test]
    fn test_invalid_key_length() {
        use base64::{engine::general_purpose::STANDARD, Engine};

        let key = [42u8; 16]; // Wrong length
        let encoded = STANDARD.encode(key);

        let result = EnvMasterKeyProvider::from_base64(&encoded);
        assert!(matches!(
            result,
            Err(EncryptionError::InvalidKeyLength { .. })
        ));
    }
}
