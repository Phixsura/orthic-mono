//! Shared HTTPS client builder for gateway modules.
//!
//! Consolidates the common pattern of constructing a hyper HTTPS client
//! with HTTP/1 + HTTP/2 support, native TLS roots, and a 5-second
//! connect timeout. Used by webhook, alert, moderation, and tool modules.

use bytes::Bytes;
use http_body_util::Full;
use hyper_util::client::legacy::{connect::HttpConnector, Client};
use hyper_util::rt::TokioExecutor;
use std::time::Duration;

use crate::HttpsConnector;

/// Pre-configured HTTPS client with sensible defaults for outbound calls.
pub(crate) type HttpClient = Client<HttpsConnector, Full<Bytes>>;

/// Build a shared HTTPS client with default settings.
///
/// Configuration:
/// - 5-second connect timeout
/// - HTTP/1 + HTTP/2 enabled
/// - HTTPS and HTTP allowed (for flexibility with internal endpoints)
/// - Native TLS root certificates
pub(crate) fn build_https_client() -> Result<HttpClient, String> {
    let mut http_connector = HttpConnector::new();
    http_connector.enforce_http(false);
    http_connector.set_connect_timeout(Some(Duration::from_secs(5)));

    let https_connector = hyper_rustls::HttpsConnectorBuilder::new()
        .with_native_roots()
        .map_err(|e| format!("failed to load TLS root certificates: {}", e))?
        .https_or_http()
        .enable_http1()
        .enable_http2()
        .wrap_connector(http_connector);

    let client = Client::builder(TokioExecutor::new()).build(https_connector);

    Ok(client)
}
