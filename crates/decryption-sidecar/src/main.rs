//! Decryption Sidecar binary.
//!
//! A secure process for decrypting Provider API keys.
//!
//! # Security Features
//!
//! - PR_SET_DUMPABLE=0: Prevents /proc/[pid]/mem and /proc/[pid]/environ access
//! - Environment variable cleared after reading: Removes key from environ
//! - Memory locked (mlock): Prevents key from being swapped to disk
//! - Read-only filesystem: Cannot write malware (container-level)
//! - Dropped capabilities: No CAP_SYS_PTRACE etc (container-level)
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

use decryption_sidecar::{
    harden_process, platform_security_info, start_server, verify_hardening, SidecarConfig,
};
use tracing::{error, info, warn};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // SECURITY: Apply process hardening BEFORE loading any sensitive data
    // This sets PR_SET_DUMPABLE=0 to prevent memory/environ dumps
    if let Err(e) = harden_process() {
        let is_production = std::env::var("SIDECAR_ENV")
            .or_else(|_| std::env::var("ORTHIC_ENV"))
            .unwrap_or_default()
            == "production";
        if is_production {
            eprintln!("FATAL: Process hardening failed in production: {}", e);
            return Err(e.into());
        }
        eprintln!("SECURITY WARNING: Process hardening failed: {}", e);
        // Continue anyway for development, but log prominently
    }

    // Initialize logging
    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(EnvFilter::from_default_env().add_directive("decryption_sidecar=info".parse()?))
        .init();

    info!(
        platform = %platform_security_info(),
        arch = %std::env::consts::ARCH,
        os = %std::env::consts::OS,
        "Decryption Sidecar starting..."
    );

    // Verify security hardening is in effect
    if !verify_hardening() {
        warn!("Security hardening verification failed - /proc/self/environ may be readable");
    } else {
        info!("Security hardening verified");
    }

    // Load and validate configuration
    let config = SidecarConfig::load()?;
    config.validate().map_err(|e| {
        error!(error = %e, "configuration validation failed");
        e
    })?;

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
