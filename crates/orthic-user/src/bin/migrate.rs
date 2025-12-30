//! Database migration tool for orthic platform.
//!
//! This binary runs database schema initialization and exits.
//! Used as a Kubernetes Job before deploying services.
//!
//! Reads SQL files from schema/ directory in order:
//! 1. shared/ - Common tables (org, teams, audit)
//! 2. gateway/ - Gateway tables (providers, endpoints, etc.)
//! 3. user/ - User service tables (users, auth, etc.)

use sqlx::postgres::PgPoolOptions;
use std::env;
use std::path::Path;
use std::time::Duration;

/// Schema files in execution order (respecting foreign key dependencies)
const SCHEMA_FILES: &[&str] = &[
    // Shared tables first
    "shared/org.sql",
    "shared/teams.sql",
    "shared/audit.sql",
    // Gateway tables
    "gateway/providers.sql",
    "gateway/settings.sql",
    "gateway/pii.sql",
    "gateway/encryption.sql",
    "gateway/chat.sql",
    "gateway/credits.sql",
    "gateway/usage.sql",
    "gateway/webhooks.sql",
    // User tables
    "user/users.sql",
    "user/auth.sql",
    "user/identity.sql",
    "user/social.sql",
    "user/rbac.sql",
    "user/projects.sql",
];

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    println!("orthic-migrate: starting database schema initialization");

    // Get database URL from environment
    let database_url = env::var("USER_DATABASE__URL")
        .or_else(|_| env::var("DATABASE_URL"))
        .expect("USER_DATABASE__URL or DATABASE_URL must be set");

    // Get schema directory from environment or use default
    let schema_dir = env::var("SCHEMA_DIR").unwrap_or_else(|_| {
        // Try common paths
        if Path::new("/app/schema").exists() {
            "/app/schema".to_string()
        } else if Path::new("crates/orthic-storage/schema").exists() {
            "crates/orthic-storage/schema".to_string()
        } else {
            "../orthic-storage/schema".to_string()
        }
    });

    println!("Using schema directory: {}", schema_dir);
    println!("Connecting to database...");

    let pool = PgPoolOptions::new()
        .max_connections(2)
        .acquire_timeout(Duration::from_secs(30))
        .connect(&database_url)
        .await?;

    println!("Running schema initialization...");

    // Execute each schema file in order
    for schema_file in SCHEMA_FILES {
        let file_path = format!("{}/{}", schema_dir, schema_file);
        let path = Path::new(&file_path);

        if !path.exists() {
            println!("  [SKIP] {} (not found)", schema_file);
            continue;
        }

        print!("  [EXEC] {}...", schema_file);

        let sql = std::fs::read_to_string(path)?;

        // Execute the SQL (using raw execute to handle multiple statements)
        match sqlx::raw_sql(&sql).execute(&pool).await {
            Ok(_) => println!(" OK"),
            Err(e) => {
                // Check if error is due to objects already existing
                let err_str = e.to_string();
                if err_str.contains("already exists") || err_str.contains("duplicate key") {
                    println!(" SKIP (already exists)");
                } else {
                    println!(" ERROR");
                    return Err(anyhow::anyhow!("Failed to execute {}: {}", schema_file, e));
                }
            }
        }
    }

    println!("Schema initialization completed successfully!");

    Ok(())
}
