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
//! - `email` - Enable SMTP email sending
//! - `sms` - Enable SMS providers (Twilio, Aliyun)
//! - `http` - Enable HTTP/REST API server (axum)
//! - `grpc` - Enable gRPC service (tonic)
//! - `full` - Enable all optional features

pub mod auth;
pub mod config;
pub mod dto;
pub mod service;

pub mod adapter;

#[cfg(feature = "http")]
pub use adapter::http;

#[cfg(feature = "grpc")]
pub use adapter::grpc;

pub mod error;
pub mod notify;
pub mod org;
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

// Re-export organization types
pub use org::{
    OrganizationHandler, OrganizationService, OrganizationServiceConfig,
    OrganizationInfo, MemberInfo,
    CreateOrganizationRequest, CreateOrganizationResponse,
    GetOrganizationRequest, GetOrganizationResponse,
    ListOrganizationsRequest, ListOrganizationsResponse,
    UpdateOrganizationRequest, UpdateOrganizationResponse,
    DeleteOrganizationRequest, DeleteOrganizationResponse,
    ListMembersRequest, ListMembersResponse,
    AddMemberRequest, AddMemberResponse,
    RemoveMemberRequest, RemoveMemberResponse,
    UpdateMemberRoleRequest, UpdateMemberRoleResponse,
    CreateInvitationRequest, CreateInvitationResponse,
    AcceptInvitationRequest, AcceptInvitationResponse,
    SwitchOrganizationRequest, SwitchOrganizationResponse,
};

// Re-export store traits
pub use store::{
    OrganizationStore, SessionStore, UserStore,
    OAuthStateStore, OAuthStateData, InMemoryOAuthStateStore,
    SocialAccountStore, SocialMergeTokenStore,
};

// Re-export notification types
pub use notify::{EmailMessage, EmailSender, EmailTemplate, MockEmailSender, MockSmsSender, SmsMessage, SmsSender};

// Re-export social login types
pub use social::{
    SocialLoginService, SocialLoginConfig, AccountLinkResult,
    SocialLoginHandler, SocialHandlerConfig,
    CallbackParams, CallbackResponse,
    LinkedAccountInfo, MergePolicy, SocialProfile, OAuthState,
};

#[cfg(feature = "email")]
pub use notify::SmtpEmailSender;

#[cfg(feature = "sms")]
pub use notify::{AliyunSmsSender, TwilioSmsSender};

// Re-export HTTP types
#[cfg(feature = "http")]
pub use http::{
    build_router, health_routes, ApiError, AppState, AuthUser, ClientIp, HealthStatus, HttpConfig,
    OptionalAuthUser, ReadyStatus, UserAgent,
};
