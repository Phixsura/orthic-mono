//! Orthic CLI - Command-line tool for managing the Orthic Gateway.

mod client;
mod commands;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "orthic", version, about = "Orthic Gateway CLI")]
struct Cli {
    /// Console API base URL.
    #[arg(long, env = "ORTHIC_API_URL", default_value = "http://localhost:3000")]
    api_url: String,

    /// API key for authentication.
    #[arg(long, env = "ORTHIC_API_KEY")]
    api_key: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Validate a route configuration YAML file.
    Config(commands::config::ConfigArgs),
    /// Check gateway health.
    Health(commands::health::HealthArgs),
    /// Query usage statistics.
    Stats(commands::stats::StatsArgs),
    /// Query chat logs.
    Logs(commands::logs::LogsArgs),
    /// Bootstrap platform (create org, workspace, API key, JWT token).
    Bootstrap(commands::bootstrap::BootstrapArgs),
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    // Bootstrap doesn't need the API client
    if let Commands::Bootstrap(args) = cli.command {
        return commands::bootstrap::run(args).await;
    }

    let client = client::ApiClient::new(&cli.api_url, cli.api_key.as_deref());

    match cli.command {
        Commands::Config(args) => commands::config::run(args).await,
        Commands::Health(args) => commands::health::run(&client, args).await,
        Commands::Stats(args) => commands::stats::run(&client, args).await,
        Commands::Logs(args) => commands::logs::run(&client, args).await,
        Commands::Bootstrap(_) => unreachable!(),
    }
}
