//! orthic-console HTTP server binary.
//!
//! # Usage
//!
//! ```bash
//! # Run with default config
//! cargo run -p orthic-console
//!
//! # Run with custom config
//! CONSOLE_CONFIG=/path/to/config.yaml cargo run -p orthic-console
//!
//! # Run with environment variable overrides
//! DATABASE_URL="postgres://localhost:5432/orthic" \
//! CONSOLE_JWT__SECRET="your-secret-here" \
//! cargo run -p orthic-console
//! ```

use orthic_console::worker::WorkerHandle;
use orthic_console::{build_router, initialize, SyntheticTrafficWorker};
use orthic_storage::Store;
use orthic_telemetry::info_;
use std::sync::Arc;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize all services
    let context = initialize().await?;

    // Get server address
    let addr = context.config.server.addr();

    // Build HTTP router
    let app = build_router(context.state);

    // Start synthetic traffic worker based on configuration
    let worker_handle: Option<WorkerHandle> = if context.config.worker.should_run_embedded() {
        let store = Store::new(context.pool.clone());
        let worker = Arc::new(SyntheticTrafficWorker::new(store));
        let handle = worker.start();
        info_!(mode = "embedded", "synthetic traffic worker started");
        Some(handle)
    } else {
        info_!(
            mode = ?context.config.worker.mode,
            in_k8s = orthic_console::config::is_running_in_kubernetes(),
            "synthetic traffic worker not started (external mode)"
        );
        None
    };

    // Start HTTP server
    info_!(addr = %addr, "starting HTTP server");

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    info_!("server shut down gracefully");

    // Stop worker on shutdown
    if let Some(handle) = worker_handle {
        handle.stop();
    }

    Ok(())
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
