# Testing Guide

This guide covers how to run tests and add new tests to the Orthic project.

## Quick Start

```bash
# Run all tests
cargo test

# Run tests for a specific crate
cargo test -p airlock-core

# Run a specific test
cargo test -p airlock-core test_chat_completion_success

# Run tests with output
cargo test -- --nocapture
```

## Test Structure

```
orthic/
├── crates/
│   └── airlock-core/
│       ├── src/                    # Unit tests (inline)
│       ├── tests/                  # Integration tests
│       │   ├── common/mod.rs       # Test utilities
│       │   ├── trace_id_test.rs    # LogId tests
│       │   └── chat_flow_test.rs   # Chat flow tests
│       └── benches/                # Benchmarks
│           └── health_endpoint.rs
└── tests/
    └── load/                       # k6 load tests
        ├── health.js
        ├── chat.js
        └── README.md
```

## Test Types

### 1. Unit Tests

Located inline with source code in `src/`. Test individual functions and modules.

```rust
// src/my_module.rs
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_my_function() {
        assert_eq!(my_function(1, 2), 3);
    }

    #[tokio::test]
    async fn test_async_function() {
        let result = async_function().await;
        assert!(result.is_ok());
    }
}
```

### 2. Integration Tests

Located in `tests/` directory. Test complete request flows with in-process servers.

```rust
// tests/my_test.rs
mod common;

use common::TestServer;

#[tokio::test]
async fn test_full_flow() {
    let server = TestServer::start().await;
    // Make requests and verify responses
}
```

### 3. Benchmarks

Located in `benches/` directory. Use Criterion for performance testing.

```bash
# Run benchmarks
cargo bench -p airlock-core

# Run specific benchmark
cargo bench -p airlock-core -- health_endpoint
```

### 4. Load Tests

Located in `tests/load/`. Use k6 for load testing.

```bash
# Install k6
brew install k6  # macOS

# Run load test
k6 run tests/load/health.js

# Custom parameters
k6 run --vus 100 --duration 60s tests/load/health.js
```

## Writing Integration Tests

### Test Server Setup

Use the provided `TestServer` utility for in-process testing:

```rust
mod common;

use airlock_core::{NoopHooks, ProxyService, Server};
use airlock_providers::ProviderRegistry;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU16, Ordering};
use tokio::sync::oneshot;

static PORT_COUNTER: AtomicU16 = AtomicU16::new(20000);

async fn start_test_server() -> (String, oneshot::Sender<()>) {
    let port = PORT_COUNTER.fetch_add(1, Ordering::SeqCst);
    let addr: SocketAddr = format!("127.0.0.1:{}", port).parse().unwrap();
    let base_url = format!("http://{}", addr);

    let registry = ProviderRegistry::new();
    let service = ProxyService::new(registry);
    let server = Server::new(addr, service);

    let (shutdown_tx, shutdown_rx) = oneshot::channel();

    tokio::spawn(async move {
        tokio::select! {
            _ = server.run() => {}
            _ = shutdown_rx => {}
        }
    });

    // Wait for server to be ready
    wait_for_health(&base_url).await;

    (base_url, shutdown_tx)
}
```

### Mock Provider

Create a mock provider for testing without real API calls:

```rust
use airlock_providers::{ChatRequest, ChatResponse, ChatStream, Provider, ProviderError};
use std::sync::Arc;

struct MockProvider {
    name: String,
}

#[async_trait::async_trait]
impl Provider for MockProvider {
    fn name(&self) -> &str {
        &self.name
    }

    async fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        // Return mock response
        Ok(ChatResponse {
            id: "mock-123".to_string(),
            object: "chat.completion".to_string(),
            created: 1234567890,
            model: req.model.clone(),
            choices: vec![/* ... */],
            usage: Some(Usage { prompt_tokens: 10, completion_tokens: 20, total_tokens: 30 }),
        })
    }

    async fn chat_stream(&self, req: &ChatRequest) -> Result<ChatStream, ProviderError> {
        // Return mock stream
        let chunks = vec![/* SSE chunks */];
        Ok(Box::pin(futures::stream::iter(chunks.into_iter().map(Ok))))
    }
}
```

### Making HTTP Requests

Use `hyper` client for test requests:

```rust
use bytes::Bytes;
use http::Request;
use http_body_util::{BodyExt, Full};
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use serde_json::json;

#[tokio::test]
async fn test_chat_request() {
    let (base_url, _shutdown) = start_test_server().await;

    let client = Client::builder(TokioExecutor::new())
        .build(hyper_util::client::legacy::connect::HttpConnector::new());

    let body = json!({
        "model": "test",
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

    assert_eq!(resp.status(), 200);
    assert!(resp.headers().contains_key("x-log-id"));

    let body = resp.collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["object"], "chat.completion");
}
```

## Test Patterns

### Error Testing

Test error conditions by using special model names or request patterns:

```rust
#[tokio::test]
async fn test_provider_error() {
    // Use model name that triggers error in mock
    let body = json!({
        "model": "mock-error",
        "messages": [{"role": "user", "content": "Hello"}]
    });

    let resp = client.request(req).await.unwrap();
    assert_eq!(resp.status(), 502);
}

#[tokio::test]
async fn test_invalid_json() {
    let req = Request::builder()
        .method("POST")
        .uri(format!("{}/v1/chat/completions", base_url))
        .header("Content-Type", "application/json")
        .body(Full::new(Bytes::from("not valid json")))
        .unwrap();

    let resp = client.request(req).await.unwrap();
    assert_eq!(resp.status(), 400);
}
```

### Concurrent Request Testing

Test concurrent handling with unique identifiers:

```rust
#[tokio::test]
async fn test_concurrent_requests() {
    let (base_url, _shutdown) = start_test_server().await;

    let mut handles = Vec::new();
    for i in 0..10 {
        let base_url = base_url.clone();
        handles.push(tokio::spawn(async move {
            // Make request and return log_id
            let resp = make_request(&base_url).await;
            resp.headers().get("x-log-id").unwrap().to_str().unwrap().to_string()
        }));
    }

    let mut log_ids = std::collections::HashSet::new();
    for handle in handles {
        log_ids.insert(handle.await.unwrap());
    }

    // All log IDs should be unique
    assert_eq!(log_ids.len(), 10);
}
```

### Streaming Response Testing

Test SSE streaming responses:

```rust
#[tokio::test]
async fn test_streaming() {
    let body = json!({
        "model": "mock",
        "messages": [{"role": "user", "content": "Hello"}],
        "stream": true
    });

    let resp = client.request(req).await.unwrap();

    assert_eq!(resp.status(), 200);
    assert_eq!(
        resp.headers().get("content-type").unwrap().to_str().unwrap(),
        "text/event-stream"
    );

    let body = resp.collect().await.unwrap().to_bytes();
    let body_str = String::from_utf8_lossy(&body);

    assert!(body_str.contains("data: "));
    assert!(body_str.contains("[DONE]"));
}
```

## Benchmarking

### Adding Benchmarks

Create benchmarks in `benches/` directory:

```rust
// benches/my_benchmark.rs
use criterion::{criterion_group, criterion_main, Criterion, Throughput};

fn bench_my_function(c: &mut Criterion) {
    let mut group = c.benchmark_group("my_group");
    group.throughput(Throughput::Elements(1));

    group.bench_function("operation", |b| {
        b.iter(|| {
            // Operation to benchmark
        });
    });

    group.finish();
}

criterion_group!(benches, bench_my_function);
criterion_main!(benches);
```

Add to `Cargo.toml`:

```toml
[[bench]]
name = "my_benchmark"
harness = false
```

### Async Benchmarks

```rust
use tokio::runtime::Runtime;

fn bench_async_operation(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();

    c.bench_function("async_op", |b| {
        b.to_async(&rt).iter(|| async {
            // Async operation
        });
    });
}
```

## Load Testing

### k6 Test Structure

```javascript
// tests/load/my_test.js
import http from 'k6/http';
import { check, sleep } from 'k6';
import { Rate, Trend } from 'k6/metrics';

const errorRate = new Rate('errors');
const latency = new Trend('latency_ms');

export const options = {
    stages: [
        { duration: '10s', target: 10 },   // Warm up
        { duration: '30s', target: 50 },   // Ramp up
        { duration: '30s', target: 50 },   // Sustain
        { duration: '10s', target: 0 },    // Ramp down
    ],
    thresholds: {
        http_req_duration: ['p(95)<100'],
        http_req_failed: ['rate<0.01'],
    },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:8080';

export default function () {
    const response = http.get(`${BASE_URL}/health`);

    const success = check(response, {
        'status is 200': (r) => r.status === 200,
        'response time < 50ms': (r) => r.timings.duration < 50,
    });

    errorRate.add(!success);
    latency.add(response.timings.duration);

    sleep(0.01);
}

export function setup() {
    const response = http.get(`${BASE_URL}/health`);
    if (response.status !== 200) {
        throw new Error(`Server not ready: ${response.status}`);
    }
}
```

### Running Load Tests

```bash
# Start server first
cargo run --release &

# Quick smoke test
k6 run --vus 5 --duration 10s tests/load/health.js

# Sustained load
k6 run --vus 50 --duration 5m tests/load/health.js

# Stress test
k6 run --vus 200 --duration 2m tests/load/health.js

# Export results
k6 run --out json=results.json tests/load/health.js
```

## CI Integration

### GitHub Actions Example

```yaml
name: Tests

on: [push, pull_request]

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install Rust
        uses: dtolnay/rust-action@stable

      - name: Run tests
        run: cargo test --all

      - name: Run clippy
        run: cargo clippy --all -- -D warnings

  benchmark:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Run benchmarks
        run: cargo bench --all

  load-test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Build release
        run: cargo build --release

      - name: Start server
        run: |
          ./target/release/airlock &
          sleep 5

      - name: Install k6
        run: |
          sudo gpg -k
          sudo gpg --no-default-keyring --keyring /usr/share/keyrings/k6-archive-keyring.gpg --keyserver hkp://keyserver.ubuntu.com:80 --recv-keys C5AD17C747E3415A3642D57D77C6C491D6AC1D69
          echo "deb [signed-by=/usr/share/keyrings/k6-archive-keyring.gpg] https://dl.k6.io/deb stable main" | sudo tee /etc/apt/sources.list.d/k6.list
          sudo apt-get update
          sudo apt-get install k6

      - name: Run load test
        run: k6 run --vus 20 --duration 30s tests/load/health.js
```

## Best Practices

1. **Unique Ports**: Use atomic counter for test ports to avoid conflicts
2. **Server Cleanup**: Use `oneshot` channels for graceful shutdown
3. **Async Tests**: Use `#[tokio::test]` for async test functions
4. **Mock Providers**: Create mock providers instead of calling real APIs
5. **Error Cases**: Test error paths, not just happy paths
6. **Concurrency**: Test concurrent request handling
7. **Benchmarks**: Add benchmarks for hot paths
8. **Load Tests**: Run load tests before major releases
