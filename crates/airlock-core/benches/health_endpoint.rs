//! Benchmark for health endpoint performance.
//!
//! Run with: cargo bench -p airlock-core

use airlock_core::{NoopHooks, ProxyService, Server};
use airlock_providers::ProviderRegistry;
use bytes::Bytes;
use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use http::Request;
use http_body_util::Empty;
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::oneshot;

static PORT_COUNTER: AtomicU16 = AtomicU16::new(18000);

fn get_unique_port() -> u16 {
    PORT_COUNTER.fetch_add(1, Ordering::SeqCst)
}

struct BenchServer {
    base_url: String,
    _shutdown_tx: oneshot::Sender<()>,
}

impl BenchServer {
    fn start(rt: &Runtime) -> Self {
        let port = get_unique_port();
        let addr: SocketAddr = format!("127.0.0.1:{}", port).parse().unwrap();
        let base_url = format!("http://{}", addr);

        let registry = ProviderRegistry::new();
        let service = ProxyService::with_hooks(registry, NoopHooks);
        let server = Server::with_hooks(addr, service);

        let (shutdown_tx, shutdown_rx) = oneshot::channel();

        rt.spawn(async move {
            tokio::select! {
                result = server.run() => {
                    if let Err(e) = result {
                        eprintln!("Bench server error: {}", e);
                    }
                }
                _ = shutdown_rx => {}
            }
        });

        // Wait for server to be ready
        let check_url = format!("{}/health", base_url);
        rt.block_on(async {
            let client = Client::builder(TokioExecutor::new()).build_http();
            for _ in 0..50 {
                let req = Request::builder()
                    .method("GET")
                    .uri(&check_url)
                    .body(Empty::<Bytes>::new())
                    .unwrap();
                if client.request(req).await.is_ok() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            panic!("Server failed to start");
        });

        Self {
            base_url,
            _shutdown_tx: shutdown_tx,
        }
    }
}

fn bench_health_endpoint(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let server = BenchServer::start(&rt);
    let health_url = format!("{}/health", server.base_url);

    let mut group = c.benchmark_group("health_endpoint");
    group.throughput(Throughput::Elements(1));

    // Single request latency
    group.bench_function("single_request", |b| {
        b.to_async(&rt).iter(|| async {
            let client = Client::builder(TokioExecutor::new()).build_http();
            let req = Request::builder()
                .method("GET")
                .uri(&health_url)
                .body(Empty::<Bytes>::new())
                .unwrap();
            client.request(req).await.unwrap()
        });
    });

    group.finish();
}

fn bench_concurrent_requests(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    let server = BenchServer::start(&rt);
    let health_url = format!("{}/health", server.base_url);

    let mut group = c.benchmark_group("concurrent_requests");

    for concurrency in [1, 10, 50, 100].iter() {
        group.throughput(Throughput::Elements(*concurrency as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(concurrency),
            concurrency,
            |b, &concurrency| {
                b.to_async(&rt).iter(|| {
                    let url = health_url.clone();
                    async move {
                        let mut handles = Vec::new();
                        for _ in 0..concurrency {
                            let url = url.clone();
                            handles.push(tokio::spawn(async move {
                                let client = Client::builder(TokioExecutor::new()).build_http();
                                let req = Request::builder()
                                    .method("GET")
                                    .uri(&url)
                                    .body(Empty::<Bytes>::new())
                                    .unwrap();
                                client.request(req).await.unwrap()
                            }));
                        }
                        for handle in handles {
                            handle.await.unwrap();
                        }
                    }
                });
            },
        );
    }

    group.finish();
}

criterion_group!(benches, bench_health_endpoint, bench_concurrent_requests);
criterion_main!(benches);
