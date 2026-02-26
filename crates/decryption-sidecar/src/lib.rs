//! Decryption Sidecar for Provider Keys.
//!
//! This crate provides a secure decryption service that runs as a separate process
//! from the Gateway. It handles Provider Key decryption to ensure the Gateway
//! never has access to plaintext API keys.
//!
//! # Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                        Gateway Process                           │
//! │  ┌──────────────┐     ┌─────────────────┐                       │
//! │  │ Forward Svc  │────▶│ Sidecar Client  │                       │
//! │  └──────────────┘     └────────┬────────┘                       │
//! └────────────────────────────────┼────────────────────────────────┘
//!                                  │ gRPC (Unix Socket)
//!                                  ▼
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                      Sidecar Process                             │
//! │  ┌──────────────┐     ┌─────────────────┐     ┌──────────────┐ │
//! │  │ gRPC Server  │────▶│ Decryption Svc  │────▶│ Master Key   │ │
//! │  └──────────────┘     └─────────────────┘     └──────────────┘ │
//! └─────────────────────────────────────────────────────────────────┘
//! ```
//!
//! # Security Model
//!
//! - The Sidecar runs with minimal privileges
//! - Master key is loaded once at startup and held in protected memory
//! - Decrypted keys are zeroized immediately after use
//! - Communication uses Unix domain socket (no network exposure)
//! - Audit logging for all decryption operations

pub mod config;
pub mod proto;
pub mod security;
pub mod server;
pub mod service;

pub use config::SidecarConfig;
pub use security::{
    clear_env_var, harden_process, mlock_key, platform_security_info, verify_hardening,
};
pub use server::start_server;
pub use service::DecryptionServiceImpl;
