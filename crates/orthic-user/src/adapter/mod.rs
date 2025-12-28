//! Adapter layer for orthic-user.
//!
//! This module contains transport adapters (HTTP, gRPC) that provide thin
//! wrappers around the service layer. Adapters are responsible for:
//!
//! - Request parsing and validation
//! - Converting transport-specific types to/from DTOs
//! - Calling service layer methods
//! - Formatting responses
//!
//! All business logic lives in the service layer, not here.

#[cfg(feature = "http")]
pub mod http;

#[cfg(feature = "grpc")]
pub mod grpc;
