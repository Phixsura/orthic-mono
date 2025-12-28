//! Signature verification errors.

use thiserror::Error;

/// Signature verification error.
#[derive(Debug, Error)]
pub enum SignatureError {
    #[error("invalid timestamp format")]
    InvalidTimestamp,

    #[error("timestamp expired")]
    TimestampExpired,

    #[error("nonce already used")]
    NonceReused,

    #[error("invalid signature")]
    InvalidSignature,

    #[error("signature required")]
    SignatureRequired,

    #[error("nonce cache error: {0}")]
    CacheError(String),
}
