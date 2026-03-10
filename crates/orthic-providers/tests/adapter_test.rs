//! Integration tests for CompatibleAdapter timeout and retry logic.

use orthic_providers::{
    CompatibleAdapter, Provider, ProviderConfig, ProviderError, Role, UniversalMessage,
    UniversalRequest,
};
use std::sync::Once;
use std::time::{Duration, Instant};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Respond, ResponseTemplate};

static INIT: Once = Once::new();

fn init_crypto() {
    INIT.call_once(|| {
        rustls::crypto::ring::default_provider()
            .install_default()
            .expect("Failed to install rustls crypto provider");
    });
}

fn make_config(base_url: &str, timeout_ms: u64, max_retries: u32) -> ProviderConfig {
    ProviderConfig {
        name: "test".to_string(),
        base_url: base_url.to_string(),
        api_key: Some("test-key".to_string()),
        timeout_ms,
        max_retries,
        retry_base_ms: 1000,
        retry_cap_ms: 30000,
    }
}

fn make_request() -> UniversalRequest {
    UniversalRequest {
        model: "gpt-4".to_string(),
        messages: vec![UniversalMessage::text(Role::User, "Hello")],
        ..Default::default()
    }
}

fn success_response() -> String {
    r#"{
        "id": "chatcmpl-123",
        "object": "chat.completion",
        "created": 1677652288,
        "model": "gpt-4",
        "choices": [{
            "index": 0,
            "message": {"role": "assistant", "content": "Hello!"},
            "finish_reason": "stop"
        }],
        "usage": {"prompt_tokens": 5, "completion_tokens": 10, "total_tokens": 15}
    }"#
    .to_string()
}

// Test: Successful request
#[tokio::test]
async fn test_success() {
    init_crypto();
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_string(success_response()))
        .mount(&server)
        .await;

    let cfg = make_config(&server.uri(), 5000, 3);
    let adapter = CompatibleAdapter::new(cfg);

    let result = adapter.chat(&make_request()).await;
    assert!(result.is_ok());
    let resp = result.unwrap();
    // UniversalResponse has flat content, extract text from first block
    let text = resp
        .content
        .iter()
        .find_map(|b| match b {
            orthic_providers::ContentBlock::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .unwrap_or("");
    assert_eq!(text, "Hello!");
}

// Test: 401 Unauthorized - no retry
#[tokio::test]
async fn test_auth_error_no_retry() {
    init_crypto();
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(401).set_body_string("Unauthorized"))
        .expect(1) // Should only be called once (no retry)
        .mount(&server)
        .await;

    let cfg = make_config(&server.uri(), 5000, 3);
    let adapter = CompatibleAdapter::new(cfg);

    let result = adapter.chat(&make_request()).await;
    assert!(matches!(result, Err(ProviderError::Auth(_))));
}

// Test: 429 Rate Limited - retried (429 is retryable since it's transient)
#[tokio::test]
async fn test_rate_limited_retried() {
    init_crypto();
    let server = MockServer::start().await;

    // 429 is retryable, so with max_retries=3 it should try 4 times total
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(429).set_body_string("Too Many Requests"))
        .expect(4) // Initial + 3 retries
        .mount(&server)
        .await;

    let cfg = make_config(&server.uri(), 5000, 3);
    let adapter = CompatibleAdapter::new(cfg);

    let result = adapter.chat(&make_request()).await;
    assert!(matches!(result, Err(ProviderError::RateLimited)));
}

// Test: 500 Server Error - should retry
#[tokio::test]
async fn test_5xx_retry() {
    init_crypto();
    let server = MockServer::start().await;

    // First 2 requests return 500, third succeeds
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(500).set_body_string("Internal Server Error"))
        .up_to_n_times(2)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_string(success_response()))
        .mount(&server)
        .await;

    let cfg = make_config(&server.uri(), 5000, 3);
    let adapter = CompatibleAdapter::new(cfg);

    let start = Instant::now();
    let result = adapter.chat(&make_request()).await;
    let elapsed = start.elapsed();

    assert!(result.is_ok());
    // Should have retried with backoff (1s + 2s = ~3s minimum)
    assert!(elapsed >= Duration::from_secs(2), "Expected retry delays");
}

// Test: 500 exhausts retries
#[tokio::test]
async fn test_5xx_exhausts_retries() {
    init_crypto();
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(503).set_body_string("Service Unavailable"))
        .expect(4) // Initial + 3 retries
        .mount(&server)
        .await;

    let cfg = make_config(&server.uri(), 5000, 3);
    let adapter = CompatibleAdapter::new(cfg);

    let result = adapter.chat(&make_request()).await;
    assert!(matches!(result, Err(ProviderError::Request(_))));
}

// Custom responder that delays response
struct DelayedResponder {
    delay: Duration,
    template: ResponseTemplate,
}

impl Respond for DelayedResponder {
    fn respond(&self, _request: &wiremock::Request) -> ResponseTemplate {
        std::thread::sleep(self.delay);
        self.template.clone()
    }
}

// Test: Timeout
#[tokio::test]
async fn test_timeout() {
    init_crypto();
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(DelayedResponder {
            delay: Duration::from_secs(3),
            template: ResponseTemplate::new(200).set_body_string(success_response()),
        })
        .mount(&server)
        .await;

    // Very short timeout
    let cfg = make_config(&server.uri(), 500, 0); // 500ms timeout, no retries
    let adapter = CompatibleAdapter::new(cfg);

    let start = Instant::now();
    let result = adapter.chat(&make_request()).await;
    let elapsed = start.elapsed();

    assert!(matches!(result, Err(ProviderError::Timeout)));
    // Should timeout quickly, not wait for full response
    assert!(elapsed < Duration::from_secs(2));
}

// Test: Timeout with retry
#[tokio::test]
async fn test_timeout_retry_then_success() {
    init_crypto();
    let server = MockServer::start().await;

    // First request times out
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(DelayedResponder {
            delay: Duration::from_secs(2),
            template: ResponseTemplate::new(200).set_body_string(success_response()),
        })
        .up_to_n_times(1)
        .mount(&server)
        .await;

    // Second request succeeds immediately
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_string(success_response()))
        .mount(&server)
        .await;

    let cfg = make_config(&server.uri(), 500, 3); // 500ms timeout, 3 retries
    let adapter = CompatibleAdapter::new(cfg);

    let result = adapter.chat(&make_request()).await;
    assert!(result.is_ok());
}

// Test: Retry delay calculation
#[tokio::test]
async fn test_retry_delay_exponential_backoff() {
    init_crypto();
    let server = MockServer::start().await;

    // All requests return 500
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(500).set_body_string("Error"))
        .expect(3) // Initial + 2 retries
        .mount(&server)
        .await;

    let cfg = make_config(&server.uri(), 5000, 2); // 2 retries
    let adapter = CompatibleAdapter::new(cfg);

    let start = Instant::now();
    let _ = adapter.chat(&make_request()).await;
    let elapsed = start.elapsed();

    // Should have delays: 1s (after first fail) + 2s (after second fail) = ~3s
    // Jitter multiplier is 0.7-1.3x, so minimum = 1000*0.7 + 2000*0.7 = 2100ms
    assert!(
        elapsed >= Duration::from_millis(2000),
        "Expected ~3s delay (min ~2.1s with jitter), got {:?}",
        elapsed
    );
}

// Test: 403 Forbidden - no retry (auth error)
#[tokio::test]
async fn test_forbidden_no_retry() {
    init_crypto();
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(403).set_body_string("Forbidden"))
        .expect(1)
        .mount(&server)
        .await;

    let cfg = make_config(&server.uri(), 5000, 3);
    let adapter = CompatibleAdapter::new(cfg);

    let result = adapter.chat(&make_request()).await;
    assert!(matches!(result, Err(ProviderError::Auth(_))));
}

// Test: 400 Bad Request - no retry
#[tokio::test]
async fn test_bad_request_no_retry() {
    init_crypto();
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(400).set_body_string("Bad Request"))
        .expect(1)
        .mount(&server)
        .await;

    let cfg = make_config(&server.uri(), 5000, 3);
    let adapter = CompatibleAdapter::new(cfg);

    let result = adapter.chat(&make_request()).await;
    assert!(matches!(result, Err(ProviderError::Request(_))));
}

// Test: 429 retry then success (429 is retryable)
#[tokio::test]
async fn test_429_retry_then_success() {
    init_crypto();
    let server = MockServer::start().await;

    // First request returns 429
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(429).set_body_string("Too Many Requests"))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    // Second request succeeds
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_string(success_response()))
        .mount(&server)
        .await;

    let cfg = make_config(&server.uri(), 5000, 3);
    let adapter = CompatibleAdapter::new(cfg);

    let result = adapter.chat(&make_request()).await;
    assert!(result.is_ok(), "429 should be retried and succeed");
}

// Test: 429 exhausts all retries
#[tokio::test]
async fn test_429_exhausts_retries() {
    init_crypto();
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(429).set_body_string("Too Many Requests"))
        .expect(4) // Initial + 3 retries
        .mount(&server)
        .await;

    let cfg = make_config(&server.uri(), 5000, 3);
    let adapter = CompatibleAdapter::new(cfg);

    let result = adapter.chat(&make_request()).await;
    assert!(matches!(result, Err(ProviderError::RateLimited)));
}

// Test: Mixed error sequence (500, 429, 200)
#[tokio::test]
async fn test_mixed_errors_then_success() {
    init_crypto();
    let server = MockServer::start().await;

    // First: 500
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(500).set_body_string("Internal Error"))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    // Second: 429
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(429).set_body_string("Rate Limited"))
        .up_to_n_times(1)
        .mount(&server)
        .await;

    // Third: success
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_string(success_response()))
        .mount(&server)
        .await;

    let cfg = make_config(&server.uri(), 5000, 3);
    let adapter = CompatibleAdapter::new(cfg);

    let result = adapter.chat(&make_request()).await;
    assert!(result.is_ok(), "should succeed after 500 and 429 retries");
}

// Test: Zero retries means single attempt
#[tokio::test]
async fn test_zero_retries() {
    init_crypto();
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(ResponseTemplate::new(500).set_body_string("Error"))
        .expect(1) // Only initial attempt, no retries
        .mount(&server)
        .await;

    let cfg = make_config(&server.uri(), 5000, 0); // 0 retries
    let adapter = CompatibleAdapter::new(cfg);

    let result = adapter.chat(&make_request()).await;
    assert!(matches!(result, Err(ProviderError::Request(_))));
}
