//! Chat log querying.

use crate::client::ApiClient;
use anyhow::Result;
use clap::Args;

#[derive(Args)]
pub struct LogsArgs {
    /// Number of recent logs to show.
    #[arg(long, default_value = "10")]
    limit: u32,

    /// Filter by route ID.
    #[arg(long)]
    route: Option<String>,

    /// Filter by status (success, error).
    #[arg(long)]
    status: Option<String>,

    /// Output format: table, json.
    #[arg(long, default_value = "table")]
    format: String,
}

pub async fn run(client: &ApiClient, args: LogsArgs) -> Result<()> {
    let mut query = format!("/api/admin/chat-logs?limit={}", args.limit);
    if let Some(ref route) = args.route {
        query.push_str(&format!("&route_id={}", route));
    }
    if let Some(ref status) = args.status {
        query.push_str(&format!("&status={}", status));
    }

    match client.get(&query).await {
        Ok(resp) => {
            if args.format == "json" {
                println!("{}", serde_json::to_string_pretty(&resp)?);
                return Ok(());
            }

            // Table format
            if let Some(items) = resp.get("items").and_then(|i| i.as_array()) {
                if items.is_empty() {
                    println!("No logs found.");
                    return Ok(());
                }

                println!(
                    "{:<20} {:<12} {:<20} {:<10} {:<8} {:<10}",
                    "Timestamp", "Status", "Model", "Tokens", "Latency", "Cost"
                );
                println!("{}", "-".repeat(80));

                for item in items {
                    let timestamp = item
                        .get("created_at")
                        .and_then(|t| t.as_str())
                        .unwrap_or("-");
                    let short_ts = if timestamp.len() > 19 {
                        &timestamp[..19]
                    } else {
                        timestamp
                    };
                    let status_code =
                        item.get("status_code").and_then(|s| s.as_i64()).unwrap_or(0);
                    let status = if (200..300).contains(&status_code) {
                        "ok"
                    } else {
                        "error"
                    };
                    let model = item.get("model").and_then(|m| m.as_str()).unwrap_or("-");
                    let tokens = item
                        .get("total_tokens")
                        .and_then(|t| t.as_i64())
                        .unwrap_or(0);
                    let latency = item
                        .get("latency_ms")
                        .and_then(|l| l.as_i64())
                        .unwrap_or(0);
                    let cost = item
                        .get("cost_usd")
                        .and_then(|c| c.as_f64())
                        .unwrap_or(0.0);

                    println!(
                        "{:<20} {:<12} {:<20} {:<10} {:<8}ms ${:<.4}",
                        short_ts, status, model, tokens, latency, cost
                    );
                }

                println!(
                    "\nShowing {} of {} total logs",
                    items.len(),
                    resp.get("total")
                        .and_then(|t| t.as_i64())
                        .unwrap_or(items.len() as i64)
                );
            } else {
                println!("{}", serde_json::to_string_pretty(&resp)?);
            }
        }
        Err(e) => {
            eprintln!("Failed to fetch logs: {}", e);
            eprintln!("\nNote: Make sure the console API is running and accessible.");
        }
    }

    Ok(())
}
