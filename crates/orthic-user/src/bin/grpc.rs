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

    // Start gRPC server
    tonic::transport::Server::builder()
        .add_service(user_service)
        .serve(grpc_addr.parse()?)
        .await?;

    Ok(())
}
