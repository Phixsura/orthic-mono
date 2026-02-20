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

mod admin;
mod audit;
mod blacklist;
mod claims_refresh;
mod jwks;
mod jwt;
mod login;
mod mfa;
mod password;
pub mod phone;
mod reset;
mod session;
mod verification;

// Re-export types
pub use admin::AdminService;
pub use audit::{
    AlertHandler, AlertSeverity, AlertType, AuditConfig, AuditContext, AuditService,
    BruteForceStatus, LoginHistoryEntry, NoopAlertHandler, SecurityAlert,
};
pub use blacklist::{BlacklistChecker, NoopTokenBlacklist, TokenBlacklist};
pub use claims_refresh::{
    ClaimsRefreshService, ClaimsValidationResult, ClaimsValidator, NoopClaimsRefreshService,
    UserPermissions,
};
pub use jwks::{
    Jwk, Jwks, JwksError, KeyPair, KeyRotationConfig, KeyRotationService, KeyRotationStats,
};
pub use jwt::{
    AccessToken, Claims, JwtConfig, JwtService, RefreshToken, RefreshTokenInfo, TokenPair,
};
pub use login::{
    ApiLoginRequest, ApiLoginResponse, LoginConfig, LoginRequest, LoginResponse, LoginService,
    OrganizationInfo,
};
pub use mfa::{
    MfaConfig, MfaDisableRequest, MfaDisableResponse, MfaEnableRequest, MfaService,
    MfaSetupResponse, MfaVerifyRequest,
};
pub use password::{PasswordHasher, PasswordPolicy, PasswordStrength};
pub use phone::{
    PhoneCode, PhoneVerificationConfig, PhoneVerificationService, SendCodeRequest,
    VerifyCodeRequest,
};
pub use reset::{
    PasswordResetConfig, PasswordResetConfirmRequest, PasswordResetRequest, PasswordResetService,
};
pub use verification::{
    EmailVerificationConfig, EmailVerificationConfirmRequest, EmailVerificationRequest,
    EmailVerificationService,
};

// Re-export ResetToken type for use in stores
pub use reset::ResetToken;
pub use session::{hash_token, SessionConfig, SessionService};

#[cfg(feature = "redis")]
pub use blacklist::RedisTokenBlacklist;

#[cfg(feature = "redis")]
pub use claims_refresh::RedisClaimsRefreshService;
