//! HTTP server using hyper.

use super::hooks::{Hooks, NoopHooks};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use orthic_telemetry::{error_, info_};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;

pub mod format;
mod handler;
mod service;
pub mod stream;

pub use format::ResponseFormat;
pub use handler::{empty, error, full, health, not_found, stream as stream_body, BoxBody};
pub use service::ProxyService;
pub use stream::StreamTracker;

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

        loop {
            let (stream, _) = listener.accept().await?;
            let io = TokioIo::new(stream);
            let svc = self.service.clone();

            tokio::spawn(async move {
                let svc = service_fn(move |req| {
                    let svc = svc.clone();
                    async move { svc.handle(req).await }
                });

                if let Err(e) = http1::Builder::new().serve_connection(io, svc).await {
                    error_!(error = %e, "connection error");
                }
            });
        }
    }
}
