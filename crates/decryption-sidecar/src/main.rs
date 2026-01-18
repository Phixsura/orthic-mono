//! Decryption Sidecar binary.
//!
//! A secure process for decrypting Provider API keys.
//!
//! # Usage
//!
//! ```bash
//! # Start with default configuration
//! decryption-sidecar
//!
//! # Start with custom config file
//! decryption-sidecar --config /path/to/sidecar.toml
//!
//! # Configuration via environment variables
//! SIDECAR_SERVER_LISTEN_ADDR=0.0.0.0:50051 \
//! SIDECAR_ENCRYPTION_KEY_SOURCE=env \
//! ENCRYPTION_KEY=<hex-encoded-32-byte-key> \
//! decryption-sidecar
//! ```

use decryption_sidecar::{start_server, SidecarConfig};
use tracing::info;
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(EnvFilter::from_default_env().add_directive("decryption_sidecar=info".parse()?))
        .init();

    info!("Decryption Sidecar starting...");

    // Load configuration
    let config = SidecarConfig::load()?;

    info!(
        listen_addr = %config.server.listen_addr,
        key_source = %config.encryption.key_source,
        dek_strategy = %config.encryption.dek_strategy,
        "Configuration loaded"
    );

    // Start the server
    start_server(config).await?;

    Ok(())
}
