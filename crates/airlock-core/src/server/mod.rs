//! HTTP server using hyper.

use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use orthic_telemetry::{error_, info_};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;

mod handler;
mod service;

pub use handler::{empty, error, full, health, not_found, stream, BoxBody};
pub use service::ProxyService;

pub struct Server {
    addr: SocketAddr,
    service: Arc<ProxyService>,
}

impl Server {
    pub fn new(addr: SocketAddr, service: ProxyService) -> Self {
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
