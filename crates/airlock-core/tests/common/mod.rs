//! Common test utilities for integration tests.
//!
//! Provides a test harness that starts an in-process server for testing.

#![allow(dead_code)]

use airlock_core::{NoopHooks, ProxyService, Server};
use airlock_providers::ProviderRegistry;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Duration;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

/// Starting port for test servers. Each test gets a unique port.
static PORT_COUNTER: AtomicU16 = AtomicU16::new(19000);

/// Get a unique port for a test server.
fn get_unique_port() -> u16 {
    PORT_COUNTER.fetch_add(1, Ordering::SeqCst)
}

/// Test server handle.
///
/// Provides access to a running test server and automatically
/// shuts it down when dropped.
pub struct TestServer {
    pub addr: SocketAddr,
    pub base_url: String,
    pub _shutdown_tx: oneshot::Sender<()>,
    pub _handle: JoinHandle<()>,
}

impl TestServer {
    /// Start a new test server with default configuration.
    ///
    /// Returns a handle that can be used to make requests.
    /// Server is automatically shut down when the handle is dropped.
    pub async fn start() -> Self {
        Self::start_with_hooks(NoopHooks).await
    }

    /// Start a new test server with custom hooks.
    pub async fn start_with_hooks<H: airlock_core::Hooks + 'static>(hooks: H) -> Self {
        let port = get_unique_port();
        let addr: SocketAddr = format!("127.0.0.1:{}", port).parse().unwrap();

        let registry = ProviderRegistry::new();
        let service = ProxyService::with_hooks(registry, hooks);
        let server = Server::with_hooks(addr, service);

        let (shutdown_tx, shutdown_rx) = oneshot::channel();

        // Spawn server in background
        let handle = tokio::spawn(async move {
            tokio::select! {
                result = server.run() => {
                    if let Err(e) = result {
                        eprintln!("Test server error: {}", e);
                    }
                }
                _ = shutdown_rx => {
                    // Graceful shutdown requested
                }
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

    /// Get the health endpoint URL.
    pub fn health_url(&self) -> String {
        format!("{}/health", self.base_url)
    }

    /// Get the chat completions endpoint URL.
    pub fn chat_url(&self) -> String {
        format!("{}/v1/chat/completions", self.base_url)
    }
}

/// Wait for server to become ready.
async fn wait_for_server(base_url: &str) {
    use bytes::Bytes;
    use http::Request;
    use http_body_util::Empty;
    use hyper_util::client::legacy::Client;
    use hyper_util::rt::TokioExecutor;

    let client = Client::builder(TokioExecutor::new()).build_http();
    let health_url = format!("{}/health", base_url);

    for _ in 0..50 {
        let req = Request::builder()
            .method("GET")
            .uri(&health_url)
            .body(Empty::<Bytes>::new())
            .unwrap();

        if let Ok(resp) =
            tokio::time::timeout(Duration::from_millis(100), client.request(req)).await
        {
            if resp.is_ok() {
                return;
            }
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    panic!("Server failed to start within timeout");
}

/// HTTP client helper for tests.
pub struct TestClient {
    client: hyper_util::client::legacy::Client<
        hyper_util::client::legacy::connect::HttpConnector,
        http_body_util::Empty<bytes::Bytes>,
    >,
}

impl TestClient {
    pub fn new() -> Self {
        use hyper_util::client::legacy::Client;
        use hyper_util::rt::TokioExecutor;

        Self {
            client: Client::builder(TokioExecutor::new()).build_http(),
        }
    }

    /// Make a GET request.
    pub async fn get(
        &self,
        url: &str,
    ) -> Result<http::Response<hyper::body::Incoming>, hyper_util::client::legacy::Error> {
        use bytes::Bytes;
        use http::Request;
        use http_body_util::Empty;

        let req = Request::builder()
            .method("GET")
            .uri(url)
            .body(Empty::<Bytes>::new())
            .unwrap();

        self.client.request(req).await
    }
}

impl Default for TestClient {
    fn default() -> Self {
        Self::new()
    }
}
