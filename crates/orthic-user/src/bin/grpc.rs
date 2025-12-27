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

    // TODO: Get gRPC port from config (add grpc config section)
    let grpc_addr = format!("{}:{}", context.config.server.host, 50051);

    info_!(addr = %grpc_addr, "starting gRPC server");

    // TODO: Implement gRPC service
    // The gRPC service would use context.services directly
    // Example:
    //
    // let user_service = UserServiceImpl::new(
    //     context.services.user_store,
    //     context.services.jwt_service,
    //     context.services.login_service,
    // );
    //
    // tonic::transport::Server::builder()
    //     .add_service(user_service_server::UserServiceServer::new(user_service))
    //     .serve(grpc_addr.parse()?)
    //     .await?;

    // Placeholder: keep the server running
    info_!("gRPC service not yet implemented, server ready for development");
    info_!(
        jwt_service = "ready",
        user_store = "ready",
        session_service = "ready",
        login_service = "ready",
        mfa_service = "ready",
        "all services initialized"
    );

    // Keep alive for development
    tokio::signal::ctrl_c().await?;
    info_!("shutting down gRPC server");

    Ok(())
}
