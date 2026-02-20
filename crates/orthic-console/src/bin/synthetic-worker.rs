//! Standalone synthetic traffic worker binary.
//!
//! This binary is designed to run as a Kubernetes CronJob or standalone process.
//! It processes one batch of synthetic traffic and exits.
//!
//! # Usage
//!
//! ```bash
//! # Run single batch (for CronJob)
//! synthetic-worker --once
//!
//! # Run continuously (for standalone deployment)
//! synthetic-worker
//! ```
//!
//! # Environment Variables
//!
//! - `DATABASE_URL`: PostgreSQL connection string (required)
//! - `WORKER_INTERVAL_SECS`: Interval between batches in continuous mode (default: 5)

use orthic_console::worker::SyntheticTrafficWorker;
use orthic_storage::Store;
use orthic_telemetry::{error_, info_};
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize telemetry
    orthic_telemetry::init();

    info_!("synthetic-worker starting");

    // Parse arguments
    let args: Vec<String> = std::env::args().collect();
    let run_once = args.iter().any(|a| a == "--once" || a == "-1");

    // Get database URL
    let database_url = std::env::var("DATABASE_URL")
        .map_err(|_| anyhow::anyhow!("DATABASE_URL environment variable is required"))?;

    // Get interval (for continuous mode)
    let interval_secs: u64 = std::env::var("WORKER_INTERVAL_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(5);

    // Connect to database
    info_!(database_url = %mask_password(&database_url), "connecting to database");

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .min_connections(1)
        .connect(&database_url)
        .await?;

    // Verify connection
    sqlx::query("SELECT 1").execute(&pool).await?;
    info_!("database connection established");

    // Create store and worker
    let store = Store::new(pool);
    let worker = Arc::new(SyntheticTrafficWorker::new(store));

    if run_once {
        // Single batch mode (for CronJob)
        info_!("running single batch");
        if let Err(e) = worker.run_once().await {
            error_!(error = %e, "batch processing failed");
            return Err(e);
        }
        info_!("batch completed successfully");
    } else {
        // Continuous mode
        info_!(interval_secs = interval_secs, "running in continuous mode");
        let handle = worker.start();

        // Wait for shutdown signal
        tokio::signal::ctrl_c().await?;
        info_!("received shutdown signal");

        handle.stop();
    }

    info_!("synthetic-worker stopped");
    Ok(())
}

/// Mask password in database URL for logging.
fn mask_password(url: &str) -> String {
    if let Some(at_pos) = url.find('@') {
        if let Some(colon_pos) = url[..at_pos].rfind(':') {
            let scheme_end = url.find("://").map(|p| p + 3).unwrap_or(0);
            if colon_pos > scheme_end {
                return format!("{}:****{}", &url[..colon_pos], &url[at_pos..]);
            }
        }
    }
    url.to_string()
}
