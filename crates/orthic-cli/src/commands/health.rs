//! Gateway health check.

use crate::client::ApiClient;
use anyhow::Result;
use clap::Args;
use colored::Colorize;

#[derive(Args)]
pub struct HealthArgs {
    /// Gateway URL to check (overrides --api-url for this command).
    #[arg(long)]
    gateway_url: Option<String>,
}

pub async fn run(client: &ApiClient, args: HealthArgs) -> Result<()> {
    println!("Checking gateway health...\n");

    // Check console API health
    match client.get("/api/admin/health").await {
        Ok(resp) => {
            let status = resp
                .get("status")
                .and_then(|s| s.as_str())
                .unwrap_or("unknown");
            if status == "ok" || status == "healthy" {
                println!("  Console API: {}", "healthy".green());
            } else {
                println!("  Console API: {} ({})", "degraded".yellow(), status);
            }
        }
        Err(e) => {
            println!("  Console API: {} ({})", "unreachable".red(), e);
        }
    }

    // Check gateway health if URL provided
    if let Some(gw_url) = &args.gateway_url {
        let gw_client = ApiClient::new(gw_url, None);
        match gw_client.get("/health").await {
            Ok(_) => {
                println!("  Gateway:     {}", "healthy".green());
            }
            Err(e) => {
                println!("  Gateway:     {} ({})", "unreachable".red(), e);
            }
        }
    }

    Ok(())
}
