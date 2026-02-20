//! Usage statistics.

use crate::client::ApiClient;
use anyhow::Result;
use clap::Args;

#[derive(Args)]
pub struct StatsArgs {
    /// Time period: today, week, month.
    #[arg(long, default_value = "today")]
    period: String,
}

pub async fn run(client: &ApiClient, args: StatsArgs) -> Result<()> {
    println!(
        "Fetching usage statistics (period: {})...\n",
        args.period
    );

    match client
        .get(&format!(
            "/api/admin/metrics/summary?period={}",
            args.period
        ))
        .await
    {
        Ok(resp) => {
            if let Some(obj) = resp.as_object() {
                for (key, value) in obj {
                    println!("  {}: {}", key, value);
                }
            } else {
                println!("{}", serde_json::to_string_pretty(&resp)?);
            }
        }
        Err(e) => {
            eprintln!("Failed to fetch statistics: {}", e);
            eprintln!("\nNote: Make sure the console API is running and accessible.");
        }
    }

    Ok(())
}
