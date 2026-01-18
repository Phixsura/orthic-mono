//! Integration tests for chat completions flow.
//!
//! Tests the complete request/response flow through the proxy including:
//! - Non-streaming chat completions
//! - Streaming chat completions
//! - Error handling (provider errors)
//! - Request validation

mod common;

use airlock_providers::{
    ChatRequest, ChatResponse, ChatStream, Choice, Message, Provider, ProviderError,
    ProviderRegistry, Role, Usage,
};
use bytes::Bytes;
use common::TestServer;
use futures::stream;
use http::Request;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// Mock provider for testing.
struct MockProvider {
    name: String,
    call_count: AtomicUsize,
}

#[allow(dead_code)]
impl MockProvider {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            call_count: AtomicUsize::new(0),
        }
    }

    fn call_count(&self) -> usize {
        self.call_count.load(Ordering::SeqCst)
    }
}

#[async_trait::async_trait]
impl Provider for MockProvider {
    fn name(&self) -> &str {
        &self.name
    }

    async fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        self.call_count.fetch_add(1, Ordering::SeqCst);

        // Check for special model names that trigger errors
        if req.model.contains("error") {
            return Err(ProviderError::Request("simulated error".to_string()));
        }

        if req.model.contains("auth-fail") {
            return Err(ProviderError::Auth("invalid credentials".to_string()));
        }

        if req.model.contains("rate-limit") {
            return Err(ProviderError::RateLimited);
        }

        // Generate mock response
        let response_text = format!(
            "Mock response to: {}",
            req.messages
                .last()
                .map(|m| m.content.as_str())
                .unwrap_or("")
        );

        Ok(ChatResponse {
            id: "chatcmpl-mock-123".to_string(),
            object: "chat.completion".to_string(),
            created: 1234567890,
            model: req.model.clone(),
            choices: vec![Choice {
                index: 0,
                message: Message {
                    role: Role::Assistant,
                    content: response_text,
                },
                finish_reason: Some("stop".to_string()),
            }],
            usage: Some(Usage {
                prompt_tokens: 10,
                completion_tokens: 20,
                total_tokens: 30,
                cached_input_tokens: None,
                cache_creation_input_tokens: None,
            }),
        })
    }

    async fn chat_stream(&self, req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        self.call_count.fetch_add(1, Ordering::SeqCst);

        // Check for special model names that trigger errors
        if req.model.contains("error") {
            return Err(ProviderError::Request("simulated error".to_string()));
        }

        // Generate mock streaming response
        let chunks = vec![
            format!("data: {{\"id\":\"chatcmpl-mock\",\"object\":\"chat.completion.chunk\",\"created\":1234567890,\"model\":\"{}\",\"choices\":[{{\"index\":0,\"delta\":{{\"role\":\"assistant\"}},\"finish_reason\":null}}]}}\n\n", req.model),
            "data: {\"id\":\"chatcmpl-mock\",\"object\":\"chat.completion.chunk\",\"created\":1234567890,\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Hello\"},\"finish_reason\":null}]}\n\n".to_string(),
            "data: {\"id\":\"chatcmpl-mock\",\"object\":\"chat.completion.chunk\",\"created\":1234567890,\"choices\":[{\"index\":0,\"delta\":{\"content\":\" world\"},\"finish_reason\":null}]}\n\n".to_string(),
            "data: {\"id\":\"chatcmpl-mock\",\"object\":\"chat.completion.chunk\",\"created\":1234567890,\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":5,\"total_tokens\":15}}\n\n".to_string(),
            "data: [DONE]\n\n".to_string(),
        ];

        let stream = stream::iter(chunks.into_iter().map(|s| Ok(Bytes::from(s))));
        Ok(Box::pin(stream))
    }
}

/// Test server with mock provider.
#[allow(dead_code)]
async fn start_mock_server() -> (TestServer, Arc<MockProvider>) {
    let provider = Arc::new(MockProvider::new("mock"));
    let provider_clone = provider.clone();

    // Create registry with mock provider
    let mut registry = ProviderRegistry::new();
    registry.register(MockProviderWrapper(provider.clone()));
    registry.set_default("mock");

    // Start server (need custom start method)
    let server = TestServerWithProvider::start(registry).await;

    (server.into_test_server(), provider_clone)
}

/// Wrapper to allow Arc<MockProvider> to implement Provider
struct MockProviderWrapper(Arc<MockProvider>);

#[async_trait::async_trait]
impl Provider for MockProviderWrapper {
    fn name(&self) -> &str {
        self.0.name()
    }

    async fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        self.0.chat(req).await
    }

    async fn chat_stream(&self, req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        self.0.chat_stream(req).await
    }
}

/// Test server with custom provider registry.
#[allow(dead_code)]
struct TestServerWithProvider {
    addr: std::net::SocketAddr,
    base_url: String,
    _shutdown_tx: tokio::sync::oneshot::Sender<()>,
    _handle: tokio::task::JoinHandle<()>,
}

#[allow(dead_code)]
impl TestServerWithProvider {
    async fn start(registry: ProviderRegistry) -> Self {
        use airlock_core::{NoopHooks, ProxyService, Server};
        use std::sync::atomic::{AtomicU16, Ordering};

        static PORT_COUNTER: AtomicU16 = AtomicU16::new(19500);
        let port = PORT_COUNTER.fetch_add(1, Ordering::SeqCst);
        let addr: std::net::SocketAddr = format!("127.0.0.1:{}", port).parse().unwrap();

        let service = ProxyService::with_hooks(registry, NoopHooks);
        let server = Server::with_hooks(addr, service);

        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();

        let handle = tokio::spawn(async move {
            tokio::select! {
                result = server.run() => {
                    if let Err(e) = result {
                        eprintln!("Test server error: {}", e);
                    }
                }
                _ = shutdown_rx => {}
            }
        });

        // Wait for server to be ready
        let base_url = format!("http://{}", addr);
        wait_for_server(&base_url).await;

        Self {
            addr,
            base_url,
            _shutdown_tx: shutdown_tx,
            _handle: handle,
        }
    }

    fn into_test_server(self) -> TestServer {
        // Safe conversion: both structs have identical field layouts
        TestServer {
            addr: self.addr,
            base_url: self.base_url,
            _shutdown_tx: self._shutdown_tx,
            _handle: self._handle,
        }
    }
}

async fn wait_for_server(base_url: &str) {
    let client = Client::builder(TokioExecutor::new()).build_http();
    let health_url = format!("{}/health", base_url);

    for _ in 0..50 {
        let req = Request::builder()
            .method("GET")
            .uri(&health_url)
            .body(http_body_util::Empty::<Bytes>::new())
            .unwrap();

        if let Ok(Ok(_)) =
            tokio::time::timeout(std::time::Duration::from_millis(100), client.request(req)).await
        {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    panic!("Server failed to start within timeout");
}

// ============================================================================
// Non-streaming chat tests
// ============================================================================

#[tokio::test]
async fn test_chat_completion_success() {
    let port = get_test_port();
    let (base_url, _shutdown) = start_test_server_with_mock(port).await;

    let client = Client::builder(TokioExecutor::new())
        .build(hyper_util::client::legacy::connect::HttpConnector::new());

    let body = json!({
        "model": "mock",
        "messages": [{"role": "user", "content": "Hello, world!"}],
        "stream": false
    });

    let req = Request::builder()
        .method("POST")
        .uri(format!("{}/v1/chat/completions", base_url))
        .header("Content-Type", "application/json")
        .header("Authorization", "Bearer test-key")
        .body(Full::new(Bytes::from(body.to_string())))
        .unwrap();

    let resp = client.request(req).await.unwrap();

    assert_eq!(resp.status(), 200);
    assert!(resp.headers().contains_key("x-log-id"));

    let body = resp.collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();

    assert_eq!(json["object"], "chat.completion");
    assert!(!json["choices"].as_array().unwrap().is_empty());
    assert!(json["usage"]["total_tokens"].as_u64().unwrap() > 0);
}

#[tokio::test]
async fn test_chat_completion_invalid_json() {
    let port = get_test_port();
    let (base_url, _shutdown) = start_test_server_with_mock(port).await;

    let client = Client::builder(TokioExecutor::new())
        .build(hyper_util::client::legacy::connect::HttpConnector::new());

    let req = Request::builder()
        .method("POST")
        .uri(format!("{}/v1/chat/completions", base_url))
        .header("Content-Type", "application/json")
        .header("Authorization", "Bearer test-key")
        .body(Full::new(Bytes::from("not valid json")))
        .unwrap();

    let resp = client.request(req).await.unwrap();

    assert_eq!(resp.status(), 400);
}

#[tokio::test]
async fn test_chat_completion_missing_model() {
    let port = get_test_port();
    let (base_url, _shutdown) = start_test_server_with_mock(port).await;

    let client = Client::builder(TokioExecutor::new())
        .build(hyper_util::client::legacy::connect::HttpConnector::new());

    let body = json!({
        "messages": [{"role": "user", "content": "Hello"}]
    });

    let req = Request::builder()
        .method("POST")
        .uri(format!("{}/v1/chat/completions", base_url))
        .header("Content-Type", "application/json")
        .header("Authorization", "Bearer test-key")
        .body(Full::new(Bytes::from(body.to_string())))
        .unwrap();

    let resp = client.request(req).await.unwrap();

    assert_eq!(resp.status(), 400);
}

#[tokio::test]
async fn test_chat_completion_provider_error() {
    let port = get_test_port();
    let (base_url, _shutdown) = start_test_server_with_mock(port).await;

    let client = Client::builder(TokioExecutor::new())
        .build(hyper_util::client::legacy::connect::HttpConnector::new());

    // Use special model name that triggers error
    let body = json!({
        "model": "mock-error",
        "messages": [{"role": "user", "content": "Hello"}],
        "stream": false
    });

    let req = Request::builder()
        .method("POST")
        .uri(format!("{}/v1/chat/completions", base_url))
        .header("Content-Type", "application/json")
        .header("Authorization", "Bearer test-key")
        .body(Full::new(Bytes::from(body.to_string())))
        .unwrap();

    let resp = client.request(req).await.unwrap();

    assert_eq!(resp.status(), 502); // Bad Gateway for provider errors
}

#[tokio::test]
async fn test_chat_completion_auth_error() {
    let port = get_test_port();
    let (base_url, _shutdown) = start_test_server_with_mock(port).await;

    let client = Client::builder(TokioExecutor::new())
        .build(hyper_util::client::legacy::connect::HttpConnector::new());

    // Use special model name that triggers auth error
    let body = json!({
        "model": "mock-auth-fail",
        "messages": [{"role": "user", "content": "Hello"}],
        "stream": false
    });

    let req = Request::builder()
        .method("POST")
        .uri(format!("{}/v1/chat/completions", base_url))
        .header("Content-Type", "application/json")
        .header("Authorization", "Bearer test-key")
        .body(Full::new(Bytes::from(body.to_string())))
        .unwrap();

    let resp = client.request(req).await.unwrap();

    assert_eq!(resp.status(), 401);
}

#[tokio::test]
async fn test_chat_completion_rate_limit() {
    let port = get_test_port();
    let (base_url, _shutdown) = start_test_server_with_mock(port).await;

    let client = Client::builder(TokioExecutor::new())
        .build(hyper_util::client::legacy::connect::HttpConnector::new());

    // Use special model name that triggers rate limit
    let body = json!({
        "model": "mock-rate-limit",
        "messages": [{"role": "user", "content": "Hello"}],
        "stream": false
    });

    let req = Request::builder()
        .method("POST")
        .uri(format!("{}/v1/chat/completions", base_url))
        .header("Content-Type", "application/json")
        .header("Authorization", "Bearer test-key")
        .body(Full::new(Bytes::from(body.to_string())))
        .unwrap();

    let resp = client.request(req).await.unwrap();

    assert_eq!(resp.status(), 429);
}

// ============================================================================
// Streaming chat tests
// ============================================================================

#[tokio::test]
async fn test_chat_stream_success() {
    let port = get_test_port();
    let (base_url, _shutdown) = start_test_server_with_mock(port).await;

    let client = Client::builder(TokioExecutor::new())
        .build(hyper_util::client::legacy::connect::HttpConnector::new());

    let body = json!({
        "model": "mock",
        "messages": [{"role": "user", "content": "Hello"}],
        "stream": true
    });

    let req = Request::builder()
        .method("POST")
        .uri(format!("{}/v1/chat/completions", base_url))
        .header("Content-Type", "application/json")
        .header("Authorization", "Bearer test-key")
        .body(Full::new(Bytes::from(body.to_string())))
        .unwrap();

    let resp = client.request(req).await.unwrap();

    assert_eq!(resp.status(), 200);
    assert_eq!(
        resp.headers()
            .get("content-type")
            .unwrap()
            .to_str()
            .unwrap(),
        "text/event-stream"
    );
    assert!(resp.headers().contains_key("x-log-id"));

    // Collect stream chunks
    let body = resp.collect().await.unwrap().to_bytes();
    let body_str = String::from_utf8_lossy(&body);

    // Verify stream format
    assert!(body_str.contains("data: "));
    assert!(body_str.contains("[DONE]"));
    assert!(body_str.contains("Hello"));
    assert!(body_str.contains("world"));
}

#[tokio::test]
async fn test_chat_stream_provider_error() {
    let port = get_test_port();
    let (base_url, _shutdown) = start_test_server_with_mock(port).await;

    let client = Client::builder(TokioExecutor::new())
        .build(hyper_util::client::legacy::connect::HttpConnector::new());

    // Use special model name that triggers error
    let body = json!({
        "model": "mock-error",
        "messages": [{"role": "user", "content": "Hello"}],
        "stream": true
    });

    let req = Request::builder()
        .method("POST")
        .uri(format!("{}/v1/chat/completions", base_url))
        .header("Content-Type", "application/json")
        .header("Authorization", "Bearer test-key")
        .body(Full::new(Bytes::from(body.to_string())))
        .unwrap();

    let resp = client.request(req).await.unwrap();

    // Errors during stream setup return error status
    assert_eq!(resp.status(), 502);
}

// ============================================================================
// Helper functions
// ============================================================================

use std::sync::atomic::AtomicU16;

static TEST_PORT_COUNTER: AtomicU16 = AtomicU16::new(20000);

fn get_test_port() -> u16 {
    TEST_PORT_COUNTER.fetch_add(1, Ordering::SeqCst)
}

async fn start_test_server_with_mock(port: u16) -> (String, tokio::sync::oneshot::Sender<()>) {
    use airlock_core::{NoopHooks, ProxyService, Server};

    let addr: std::net::SocketAddr = format!("127.0.0.1:{}", port).parse().unwrap();
    let base_url = format!("http://{}", addr);

    // Create registry with mock provider
    let mut registry = ProviderRegistry::new();
    let mock = MockProvider::new("mock");
    registry.register(MockProviderWrapper(Arc::new(mock)));
    registry.set_default("mock");

    let service = ProxyService::with_hooks(registry, NoopHooks);
    let server = Server::with_hooks(addr, service);

    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();

    tokio::spawn(async move {
        tokio::select! {
            result = server.run() => {
                if let Err(e) = result {
                    eprintln!("Test server error: {}", e);
                }
            }
            _ = shutdown_rx => {}
        }
    });

    // Wait for server
    wait_for_server(&base_url).await;

    (base_url, shutdown_tx)
}

// ============================================================================
// Response verification tests
// ============================================================================

#[tokio::test]
async fn test_response_includes_usage() {
    let port = get_test_port();
    let (base_url, _shutdown) = start_test_server_with_mock(port).await;

    let client = Client::builder(TokioExecutor::new())
        .build(hyper_util::client::legacy::connect::HttpConnector::new());

    let body = json!({
        "model": "mock",
        "messages": [{"role": "user", "content": "Test message"}],
        "stream": false
    });

    let req = Request::builder()
        .method("POST")
        .uri(format!("{}/v1/chat/completions", base_url))
        .header("Content-Type", "application/json")
        .header("Authorization", "Bearer test-key")
        .body(Full::new(Bytes::from(body.to_string())))
        .unwrap();

    let resp = client.request(req).await.unwrap();
    let body = resp.collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();

    // Verify usage is present
    assert!(json.get("usage").is_some());
    assert_eq!(json["usage"]["prompt_tokens"], 10);
    assert_eq!(json["usage"]["completion_tokens"], 20);
    assert_eq!(json["usage"]["total_tokens"], 30);
}

#[tokio::test]
async fn test_response_includes_choices() {
    let port = get_test_port();
    let (base_url, _shutdown) = start_test_server_with_mock(port).await;

    let client = Client::builder(TokioExecutor::new())
        .build(hyper_util::client::legacy::connect::HttpConnector::new());

    let body = json!({
        "model": "mock",
        "messages": [{"role": "user", "content": "Test message"}],
        "stream": false
    });

    let req = Request::builder()
        .method("POST")
        .uri(format!("{}/v1/chat/completions", base_url))
        .header("Content-Type", "application/json")
        .header("Authorization", "Bearer test-key")
        .body(Full::new(Bytes::from(body.to_string())))
        .unwrap();

    let resp = client.request(req).await.unwrap();
    let body = resp.collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();

    // Verify choices structure
    let choices = json["choices"].as_array().unwrap();
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0]["index"], 0);
    assert_eq!(choices[0]["message"]["role"], "assistant");
    assert!(choices[0]["message"]["content"]
        .as_str()
        .unwrap()
        .contains("Test message"));
    assert_eq!(choices[0]["finish_reason"], "stop");
}

#[tokio::test]
async fn test_concurrent_requests() {
    let port = get_test_port();
    let (base_url, _shutdown) = start_test_server_with_mock(port).await;

    let client = Client::builder(TokioExecutor::new())
        .build(hyper_util::client::legacy::connect::HttpConnector::new());

    // Spawn 10 concurrent requests
    let mut handles = Vec::new();
    for i in 0..10 {
        let client = client.clone();
        let base_url = base_url.clone();

        handles.push(tokio::spawn(async move {
            let body = json!({
                "model": "mock",
                "messages": [{"role": "user", "content": format!("Request {}", i)}],
                "stream": false
            });

            let req = Request::builder()
                .method("POST")
                .uri(format!("{}/v1/chat/completions", base_url))
                .header("Content-Type", "application/json")
                .header("Authorization", "Bearer test-key")
                .body(Full::new(Bytes::from(body.to_string())))
                .unwrap();

            let resp = client.request(req).await.unwrap();
            assert_eq!(resp.status(), 200);

            // Verify unique log IDs
            resp.headers()
                .get("x-log-id")
                .unwrap()
                .to_str()
                .unwrap()
                .to_string()
        }));
    }

    // Collect all log IDs
    let mut log_ids = std::collections::HashSet::new();
    for handle in handles {
        let log_id = handle.await.unwrap();
        log_ids.insert(log_id);
    }

    // All log IDs should be unique
    assert_eq!(log_ids.len(), 10);
}
