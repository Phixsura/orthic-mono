//! Provider API Key encryption.
//!
//! Provides AES-256-GCM encryption for Provider API keys with:
//! - DEK (Data Encryption Key) per scope (instance or organization)
//! - Master Key from environment or KMS
//!
//! # Architecture
//!
//! ```text
//! Master Key (from env/AWS KMS/GCP KMS/Vault)
//!     │ encrypts
//!     ▼
//! DEK (per instance or organization)
//!     │ encrypts
//!     ▼
//! Provider API Key
//! ```
//!
//! # Master Key Providers
//!
//! - `EnvMasterKeyProvider`: Read key from environment variable (dev/private)
//! - `AwsKmsMasterKeyProvider`: Use AWS KMS (production SaaS) - requires `aws-kms` feature
//! - `GcpKmsMasterKeyProvider`: Use GCP Cloud KMS (production SaaS) - requires `gcp-kms` feature

#[cfg(feature = "aws-kms")]
mod aws_kms;
#[cfg(feature = "gcp-kms")]
mod gcp_kms;
mod error;
mod factory;
mod master_key;
mod service;

#[cfg(feature = "aws-kms")]
pub use aws_kms::{AwsKmsConfig, AwsKmsMasterKeyProvider};
#[cfg(feature = "gcp-kms")]
pub use gcp_kms::{GcpKmsConfig, GcpKmsMasterKeyProvider};
pub use error::EncryptionError;
pub use factory::{create_encryption_service, create_master_key_provider};
pub use master_key::{EnvMasterKeyProvider, MasterKeyProvider, SecretBytes, NONCE_LENGTH};
pub use service::{EncryptedData, EncryptionService};
