//! Decryption Sidecar client.
//!
//! Provides gRPC client for communicating with the Decryption Sidecar process.
//! The Sidecar handles Provider Key decryption in a separate process for security.
//!
//! Security Model (Proxy Mode - Most Secure):
//! - Use `forward_request` or `forward_stream_request` for maximum security
//! - Gateway sends encrypted key + request data to Sidecar
//! - Sidecar decrypts key, adds Authorization header, forwards to provider
//! - Plaintext API keys NEVER leave the Sidecar process memory

mod client;
mod proto;

pub use client::{
    ForwardResponse, ForwardStream, OptionalSidecar, SidecarClient, SidecarConfig, SidecarError,
};
