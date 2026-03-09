//! gRPC server for orthic-user.
//!
//! Provides gRPC API for user authentication and management.
//!
//! # Usage
//!
//! ```bash
//! # Run with default config
//! cargo run --bin orthic-user-grpc --features grpc
//!
//! # Run with custom config
//! ORTHIC_USER__GRPC__PORT=50051 cargo run --bin orthic-user-grpc --features grpc
//! ```

use orthic_telemetry::info_;
use orthic_user::init;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize all services
    let context = init::initialize().await?;

    // Get gRPC address from config (uses grpc_port if set, otherwise defaults to 50051)
    let grpc_port = context.config.server.grpc_port.unwrap_or(50051);
    let grpc_addr = format!("{}:{}", context.config.server.host, grpc_port);

    info_!(addr = %grpc_addr, "starting gRPC server");

    // Build gRPC state and server
    let grpc_state = context.into_grpc_state();
    let user_service = grpc_state.into_server();

    // Start gRPC server with graceful shutdown
    tonic::transport::Server::builder()
        .add_service(user_service)
        .serve_with_shutdown(grpc_addr.parse()?, shutdown_signal())
        .await?;

    info_!("gRPC server shutdown complete");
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
