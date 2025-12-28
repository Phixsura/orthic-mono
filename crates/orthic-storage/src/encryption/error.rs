//! Encryption error types.

use thiserror::Error;

/// Encryption errors.
#[derive(Debug, Error)]
pub enum EncryptionError {
    /// Master key not found or invalid.
    #[error("master key error: {0}")]
    MasterKey(String),

    /// DEK not found.
    #[error("DEK not found for scope: {0}")]
    DekNotFound(String),

    /// Encryption failed.
    #[error("encryption failed: {0}")]
    Encrypt(String),

    /// Decryption failed.
    #[error("decryption failed: {0}")]
    Decrypt(String),

    /// Invalid key length.
    #[error("invalid key length: expected {expected}, got {got}")]
    InvalidKeyLength { expected: usize, got: usize },

    /// Database error.
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    /// Encryption not enabled.
    #[error("encryption not enabled")]
    NotEnabled,
}
