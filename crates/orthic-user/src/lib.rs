//! orthic-user: User authentication and authorization for Orthic platform.
//!
//! This crate provides user management, authentication, and RBAC for the
//! Dashboard management interface. It does **NOT** participate in the LLM
//! call path - that uses API Keys validated locally by airlock-gateway.
//!
//! # Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────┐
//! │ Dashboard Flow (JWT-based)                                  │
//! │                                                             │
//! │ Browser ──(JWT)──→ orthic-admin ──(gRPC)──→ orthic-user     │
//! │                                               │             │
//! │                                    ├── User login/SSO       │
//! │                                    ├── RBAC permission      │
//! │                                    └── Organization mgmt    │
//! └─────────────────────────────────────────────────────────────┘
//! ```
//!
//! # Features
//!
//! - `redis` - Enable Redis-based token blacklist
//! - `oauth` - Enable OAuth 2.0 social login providers
//! - `full` - Enable all optional features

pub mod auth;
pub mod error;
pub mod rbac;
pub mod social;
pub mod sso;
pub mod store;
pub mod types;

// Re-export common types
pub use error::{AuthError, RbacError, UserError};
pub use types::{
    Organization, OrganizationMember, OrganizationType, Permission, Project, Role, RoleAssignment,
    Session, User, UserIdentity, UserStatus,
};

// Re-export auth types
pub use auth::{AccessToken, Claims, RefreshToken, TokenPair};

// Re-export RBAC types
pub use rbac::{PermissionChecker, RoleType};

// Re-export store traits
pub use store::{OrganizationStore, SessionStore, UserStore};
