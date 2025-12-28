//! Tests for logid generation and X-Log-Id response header.
//!
//! Uses in-process test server - no manual server startup required.

mod common;

use common::{TestClient, TestServer};
use std::collections::HashSet;

/// The header name for the log/trace ID.
const LOG_ID_HEADER: &str = "X-Log-Id";

/// Validate LogId format.
///
/// Format: timestamp(14) + ip(12) + millis(3) + random_hex(3) = 32 chars
/// Example: `20251222074822010200057207311001`
fn is_valid_logid(s: &str) -> bool {
    // Should be 32 characters
    if s.len() != 32 {
        return false;
    }

    // First 14 chars: timestamp (all digits)
    if !s[..14].chars().all(|c| c.is_ascii_digit()) {
        return false;
    }

    // Next 12 chars: IP (all digits)
    if !s[14..26].chars().all(|c| c.is_ascii_digit()) {
        return false;
    }

    // Next 3 chars: milliseconds (all digits)
    if !s[26..29].chars().all(|c| c.is_ascii_digit()) {
        return false;
    }

    // Last 3 chars: random hex (all hex digits)
    if !s[29..].chars().all(|c| c.is_ascii_hexdigit()) {
        return false;
    }

    true
}

#[test]
fn test_logid_format_validation() {
    // Valid format
    assert!(is_valid_logid("20251222074822010200057207311001"));
    assert!(is_valid_logid("20170111104055010006131078058EAC"));

    // Invalid formats
    assert!(!is_valid_logid("not-a-logid"));
    assert!(!is_valid_logid("123")); // too short
    assert!(!is_valid_logid("20251222074822010200057207311001extra")); // too long
}

/// Integration test: health endpoint returns logid.
#[tokio::test]
async fn test_health_returns_logid() {
    let server = TestServer::start().await;
    let client = TestClient::new();

    let response = client
        .get(&server.health_url())
        .await
        .expect("request failed");

    let logid = response
        .headers()
        .get(LOG_ID_HEADER)
        .expect("X-Log-Id header missing");

    let logid_str = logid.to_str().expect("invalid header value");
    assert!(
        is_valid_logid(logid_str),
        "logid '{}' is not valid format (expected 32 chars: timestamp+ip+millis+hex)",
        logid_str
    );
}

/// Integration test: verify unique logids per request.
#[tokio::test]
async fn test_unique_logids() {
    let server = TestServer::start().await;
    let client = TestClient::new();
    let mut logids = HashSet::new();

    for _ in 0..10 {
        let response = client
            .get(&server.health_url())
            .await
            .expect("request failed");

        let logid = response
            .headers()
            .get(LOG_ID_HEADER)
            .expect("X-Log-Id header missing")
            .to_str()
            .expect("invalid header value")
            .to_string();

        assert!(logids.insert(logid.clone()), "duplicate logid: {}", logid);
    }

    assert_eq!(logids.len(), 10, "should have 10 unique logids");
}

/// Integration test: concurrent requests get unique logids.
#[tokio::test]
async fn test_concurrent_requests_unique_logids() {
    let server = TestServer::start().await;

    // Make 50 concurrent requests
    let mut handles = Vec::new();
    for _ in 0..50 {
        let url = server.health_url();
        handles.push(tokio::spawn(async move {
            let client = TestClient::new();
            let response = client.get(&url).await.expect("request failed");
            response
                .headers()
                .get(LOG_ID_HEADER)
                .expect("X-Log-Id header missing")
                .to_str()
                .expect("invalid header value")
                .to_string()
        }));
    }

    let mut logids = HashSet::new();
    for handle in handles {
        let logid = handle.await.expect("task panicked");
        assert!(
            logids.insert(logid.clone()),
            "duplicate logid under concurrency: {}",
            logid
        );
    }

    assert_eq!(logids.len(), 50, "should have 50 unique logids");
}

/// Integration test: health endpoint returns 200 OK.
#[tokio::test]
async fn test_health_endpoint_status() {
    let server = TestServer::start().await;
    let client = TestClient::new();

    let response = client
        .get(&server.health_url())
        .await
        .expect("request failed");

    assert_eq!(response.status(), 200);
}

/// Integration test: unknown endpoint returns 404.
#[tokio::test]
async fn test_not_found() {
    let server = TestServer::start().await;
    let client = TestClient::new();

    let response = client
        .get(&format!("{}/unknown/path", server.base_url))
        .await
        .expect("request failed");

    assert_eq!(response.status(), 404);
}
