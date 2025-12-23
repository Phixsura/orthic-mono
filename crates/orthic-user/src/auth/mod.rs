//! Authentication module for orthic-user.
//!
//! This module handles JWT token management, password hashing, session management,
//! and token blacklisting.
//!
//! # JWT Design
//!
//! - **Access Token**: Short-lived (5-15 min), contains user claims
//! - **Refresh Token**: Long-lived (7-30 days), stored in `user_sessions` table
//! - **Algorithm**: RS256 (RSA with SHA-256)
//! - **Blacklist**: Redis-based jti blacklist for emergency revocation

mod blacklist;
mod jwt;
mod jwks;
mod password;
mod session;

// Re-export types
pub use blacklist::{BlacklistChecker, NoopTokenBlacklist, TokenBlacklist};
pub use jwt::{AccessToken, Claims, JwtConfig, JwtService, RefreshToken, RefreshTokenInfo, TokenPair};
pub use jwks::{Jwk, Jwks, JwksError};
pub use password::{PasswordHasher, PasswordPolicy, PasswordStrength};
pub use session::{SessionConfig, SessionService};

#[cfg(feature = "redis")]
pub use blacklist::RedisTokenBlacklist;
