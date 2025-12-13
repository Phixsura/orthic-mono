//! Tests for trace_id generation and X-Trace-Id response header.

use airlock_core::ProxyService;
use airlock_providers::ProviderRegistry;
use bytes::Bytes;
use http::Request;
use http_body_util::Empty;
use std::collections::HashSet;

/// Test trace_id format validation helper.
fn is_valid_uuid(s: &str) -> bool {
    // UUID format: 8-4-4-4-12 (36 chars total)
    if s.len() != 36 {
        return false;
    }

    let parts: Vec<&str> = s.split('-').collect();
    if parts.len() != 5 {
        return false;
    }

    let expected_lens = [8, 4, 4, 4, 12];
    for (part, &expected_len) in parts.iter().zip(&expected_lens) {
        if part.len() != expected_len {
            return false;
        }
        if !part.chars().all(|c| c.is_ascii_hexdigit()) {
            return false;
        }
    }

    true
}

#[test]
fn test_uuid_validation_helper() {
    assert!(is_valid_uuid("550e8400-e29b-41d4-a716-446655440000"));
    assert!(is_valid_uuid("123e4567-e89b-12d3-a456-426614174000"));
    assert!(!is_valid_uuid("not-a-uuid"));
    assert!(!is_valid_uuid("550e8400-e29b-41d4-a716")); // too short
    assert!(!is_valid_uuid("550e8400-e29b-41d4-a716-446655440000-extra")); // too long
}

/// Integration test: start server and make real HTTP requests.
/// Run with: cargo test --test trace_id_test -- --ignored
#[tokio::test]
#[ignore = "requires running server"]
async fn test_health_returns_trace_id_integration() {
    use hyper_util::client::legacy::Client;
    use hyper_util::rt::TokioExecutor;
    use std::time::Duration;

    let client = Client::builder(TokioExecutor::new()).build_http();

    // Assumes server is running on localhost:8080
    let req = Request::builder()
        .method("GET")
        .uri("http://localhost:8080/health")
        .body(Empty::<Bytes>::new())
        .unwrap();

    let response = tokio::time::timeout(Duration::from_secs(5), client.request(req))
        .await
        .expect("request timeout")
        .expect("request failed");

    let trace_id = response
        .headers()
        .get("X-Trace-Id")
        .expect("X-Trace-Id header missing");

    let trace_id_str = trace_id.to_str().expect("invalid header value");
    assert!(
        is_valid_uuid(trace_id_str),
        "trace_id '{}' is not valid UUID format",
        trace_id_str
    );
}

/// Integration test: verify unique trace_ids per request.
#[tokio::test]
#[ignore = "requires running server"]
async fn test_unique_trace_ids_integration() {
    use hyper_util::client::legacy::Client;
    use hyper_util::rt::TokioExecutor;
    use std::time::Duration;

    let client = Client::builder(TokioExecutor::new()).build_http();
    let mut trace_ids = HashSet::new();

    for _ in 0..10 {
        let req = Request::builder()
            .method("GET")
            .uri("http://localhost:8080/health")
            .body(Empty::<Bytes>::new())
            .unwrap();

        let response = tokio::time::timeout(Duration::from_secs(5), client.request(req))
            .await
            .expect("request timeout")
            .expect("request failed");

        let trace_id = response
            .headers()
            .get("X-Trace-Id")
            .expect("X-Trace-Id header missing")
            .to_str()
            .expect("invalid header value")
            .to_string();

        assert!(
            trace_ids.insert(trace_id.clone()),
            "duplicate trace_id: {}",
            trace_id
        );
    }

    assert_eq!(trace_ids.len(), 10, "should have 10 unique trace_ids");
}

/// Unit test: verify ProxyService can be created.
#[test]
fn test_proxy_service_creation() {
    let providers = ProviderRegistry::new();
    let _service = ProxyService::new(providers);
}
