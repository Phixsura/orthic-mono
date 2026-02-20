//! Provider API Key encryption.
//!
//! Uses AES-256-GCM encryption similar to Portkey's approach:
//! - Master key stored in config file or separate key file
//! - DEK (Data Encryption Key) per organization for multi-tenant isolation
//! - Decryption only at request time in isolated context
//!
//! # Architecture
//!
//! ```text
//! Master Key (from config or file)
//!     │ encrypts
//!     ▼
//! DEK (per instance or organization)
//!     │ encrypts
//!     ▼
//! Provider API Key (stored in database)
//! ```
//!
//! # Security Properties
//!
//! - AES-256-GCM authenticated encryption
//! - Unique nonce per encryption operation
//! - DEK isolation per organization (SaaS mode)
//! - Master key never exposed in logs or errors

mod config;
mod error;
mod factory;
mod master_key;
mod service;

pub use config::{DekStrategy, EncryptionConfig, MasterKeySource};
pub use error::EncryptionError;
pub use factory::{create_encryption_service, create_master_key_provider};
pub use master_key::{EnvMasterKeyProvider, MasterKeyProvider, SecretBytes, NONCE_LENGTH};
pub use service::{EncryptedData, EncryptionService};
