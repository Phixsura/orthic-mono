//! JSON Web Key Set (JWKS) support for public key distribution.
//!
//! JWKS is a standard format (RFC 7517) for publishing public keys used to verify JWTs.
//! This allows clients to verify tokens without sharing the private signing key.
//!
//! # Usage
//!
//! ```ignore
//! // Create rotation service
//! let rotation_service = KeyRotationService::new(KeyRotationConfig::default());
//!
//! // Start automatic rotation background task
//! rotation_service.start_rotation_task();
//!
//! // Get current signing key
//! let signing_key = rotation_service.get_active_key().await?;
//!
//! // Serve JWKS at /.well-known/jwks.json
//! let jwks = rotation_service.get_jwks().await?;
//! let json = serde_json::to_string(&jwks)?;
//! ```
//!
//! # Key Rotation
//!
//! The KeyRotationService automatically rotates keys:
//! - New keys are generated periodically (default: 30 days)
//! - Old keys are kept during grace period (default: 7 days)
//! - JWKS includes all valid public keys
//! - Tokens signed with old keys remain valid during grace period

mod key_pair;
mod rotation;
mod types;

pub use key_pair::{KeyPair, KeyRotationConfig};
pub use rotation::{KeyRotationService, KeyRotationStats};
pub use types::{Jwk, Jwks, JwksError};
