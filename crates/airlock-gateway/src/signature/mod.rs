//! Request signature verification.
//!
//! Provides HMAC-SHA256 based request signing for tamper protection.
//!
//! ## Headers
//!
//! - `X-Signature-Timestamp`: Unix timestamp (seconds)
//! - `X-Signature-Nonce`: Unique request ID (prevents replay)
//! - `X-Signature`: Base64-encoded HMAC-SHA256 signature
//!
//! ## Signature Calculation
//!
//! ```text
//! message = METHOD + "\n" + PATH + "\n" + TIMESTAMP + "\n" + NONCE + "\n" + SHA256(BODY)
//! signature = Base64(HMAC-SHA256(API_KEY, message))
//! ```

mod error;
mod nonce;
mod verifier;

pub use error::SignatureError;
pub use nonce::NonceCache;
pub use verifier::{SignatureData, SignatureVerifier};
