//! Route configuration validation.

use anyhow::{Context, Result};
use clap::Args;
use colored::Colorize;
use orthic_route_protocol::ParsedRouteConfig;
use std::path::PathBuf;

#[derive(Args)]
pub struct ConfigArgs {
    /// Path to the route configuration YAML file.
    path: PathBuf,
}

pub async fn run(args: ConfigArgs) -> Result<()> {
    let content = std::fs::read_to_string(&args.path)
        .with_context(|| format!("failed to read {}", args.path.display()))?;

    match ParsedRouteConfig::from_yaml(&content) {
        Ok(config) => {
            println!("{} Configuration is valid\n", "OK".green().bold());

            // Print summary
            if let Some(routing) = &config.routing {
                println!(
                    "  Routing: {} target(s), strategy: {}",
                    routing.targets.len(),
                    routing
                        .strategy
                        .as_ref()
                        .map(|s| s.as_str())
                        .unwrap_or("default")
                );
            }
            if let Some(quota) = &config.quota {
                if let Some(rpm) = quota.rpm {
                    println!("  Rate limit: {} RPM", rpm);
                }
                if let Some(budget) = &quota.budget {
                    if let Some(daily) = budget.daily_usd {
                        println!("  Budget: ${:.2}/day", daily);
                    }
                }
            }
            if let Some(guardrails) = &config.guardrails {
                let mut features = Vec::new();
                if guardrails
                    .input
                    .as_ref()
                    .and_then(|i| i.pii.as_ref())
                    .and_then(|p| p.enabled)
                    .unwrap_or(false)
                {
                    features.push("PII detection");
                }
                if guardrails
                    .input
                    .as_ref()
                    .and_then(|i| i.injection.as_ref())
                    .and_then(|j| j.enabled)
                    .unwrap_or(false)
                {
                    features.push("injection detection");
                }
                if !features.is_empty() {
                    println!("  Guardrails: {}", features.join(", "));
                }
            }
            if config.cache.is_some() {
                println!("  Caching: enabled");
            }
            if config.policy.is_some() {
                println!("  Policy engine: enabled");
            }

            Ok(())
        }
        Err(e) => {
            eprintln!(
                "{} Configuration validation failed\n",
                "FAIL".red().bold()
            );
            eprintln!("  Error: {}", e);
            std::process::exit(1);
        }
    }
}
