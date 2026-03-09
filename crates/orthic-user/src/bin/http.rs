//! HTTP server for orthic-user.
//!
//! Provides RESTful API for user authentication and management.
//!
//! # Usage
//!
//! ```bash
//! # Run with default config
//! cargo run --bin orthic-user-http --features http
//!
//! # Run with custom config
//! ORTHIC_USER__SERVER__PORT=3000 cargo run --bin orthic-user-http --features http
//! ```

use orthic_telemetry::info_;
use orthic_user::http::build_router;
use orthic_user::init;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize all services
    let context = init::initialize().await?;

    // Get server address before consuming context
    let addr = context.config.server.addr();

    // Build HTTP router
    let state = context.into_app_state();
    let app = build_router(state);

    // Start HTTP server
    info_!(addr = %addr, "starting HTTP server");

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    info_!("HTTP server shutdown complete");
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
        _ = ctrl_c => info_!("received SIGINT, starting graceful shutdown"),
        _ = terminate => info_!("received SIGTERM, starting graceful shutdown"),
    }
}
