//! HTTP server using hyper.

use super::hooks::{Hooks, NoopHooks};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use orthic_telemetry::{error_, info_, warn_};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;

pub mod format;
mod handler;
mod service;
pub mod stream;

pub use format::ResponseFormat;
pub use handler::{empty, error, full, health, not_found, stream as stream_body, BoxBody};
pub use service::ProxyService;
pub use stream::StreamTracker;

/// Drain timeout: how long to wait for active connections to finish after shutdown signal.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(30);

/// HTTP server for ProxyService.
///
/// Generic over `H: Hooks` to support custom hooks.
/// Use `Server::new()` for the default no-op hooks.
pub struct Server<H: Hooks = NoopHooks> {
    addr: SocketAddr,
    service: Arc<ProxyService<H>>,
}

impl Server<NoopHooks> {
    /// Create a new server with default no-op hooks.
    ///
    /// This maintains backward compatibility with existing code.
    pub fn new(addr: SocketAddr, service: ProxyService<NoopHooks>) -> Self {
        Self {
            addr,
            service: Arc::new(service),
        }
    }
}

impl<H: Hooks> Server<H> {
    /// Create a new server with custom hooks.
    pub fn with_hooks(addr: SocketAddr, service: ProxyService<H>) -> Self {
        Self {
            addr,
            service: Arc::new(service),
        }
    }

    pub async fn run(self) -> std::io::Result<()> {
        let listener = TcpListener::bind(self.addr).await?;
        info_!(addr = %self.addr, "server started");

        let active_connections = Arc::new(AtomicUsize::new(0));
        let shutdown = shutdown_signal();
        tokio::pin!(shutdown);

        loop {
            tokio::select! {
                result = listener.accept() => {
                    let (stream, _) = result?;
                    let io = TokioIo::new(stream);
                    let svc = self.service.clone();
                    let conns = active_connections.clone();

                    conns.fetch_add(1, Ordering::Relaxed);

                    tokio::spawn(async move {
                        let svc = service_fn(move |req| {
                            let svc = svc.clone();
                            async move { svc.handle(req).await }
                        });

                        if let Err(e) = http1::Builder::new().serve_connection(io, svc).await {
                            error_!(error = %e, "connection error");
                        }

                        conns.fetch_sub(1, Ordering::Relaxed);
                    });
                }
                _ = &mut shutdown => {
                    info_!("shutdown signal received, draining connections");
                    break;
                }
            }
        }

        // Drain: wait for active connections to finish
        let drain_start = tokio::time::Instant::now();
        loop {
            let active = active_connections.load(Ordering::Relaxed);
            if active == 0 {
                info_!("all connections drained, server shutdown complete");
                break;
            }
            if drain_start.elapsed() > DRAIN_TIMEOUT {
                warn_!(active = active, "drain timeout reached, forcing shutdown");
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        Ok(())
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
