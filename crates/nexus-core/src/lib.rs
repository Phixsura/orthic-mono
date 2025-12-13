//! Nexus Agent OS - workflow engine core.

pub mod router;
pub mod runtime;
pub mod scheduler;
pub mod state;
pub mod traits;
pub mod workflow;

pub use router::create_router;
pub use state::AppState;

use axum::Router;
use orthic_telemetry::info_;
use std::net::SocketAddr;
use tokio::net::TcpListener;

pub struct NexusServer {
    addr: SocketAddr,
    router: Router,
}

impl NexusServer {
    pub fn new(addr: SocketAddr, state: AppState) -> Self {
        let router = create_router(state);
        Self { addr, router }
    }

    pub async fn run(self) -> std::io::Result<()> {
        let listener = TcpListener::bind(self.addr).await?;
        info_!(addr = %self.addr, "server started");
        axum::serve(listener, self.router).await
    }
}
