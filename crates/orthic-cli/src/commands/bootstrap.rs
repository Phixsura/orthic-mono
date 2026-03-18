//! Bootstrap command: seed database for no-user-service mode.
//!
//! Creates organization, workspace, credit account, API key, and JWT token
//! so the platform works without orthic-user (enterprise/POC deployment).

use anyhow::{bail, Context, Result};
use chrono::{Duration, Utc};
use clap::Args;
use jsonwebtoken::{encode, EncodingKey, Header};
use orthic_storage::{
    ApiKeyChangeset, BillingStore, OrganizationChangeset, OrganizationStore, Store,
    WorkspaceChangeset, WorkspaceStore,
};
use serde::{Deserialize, Serialize};

/// Bootstrap the Orthic platform without orthic-user.
#[derive(Args)]
pub struct BootstrapArgs {
    /// PostgreSQL connection URL.
    #[arg(long, env = "DATABASE_URL")]
    database_url: String,

    /// JWT signing secret (HS256, minimum 32 bytes).
    #[arg(long, env = "CONSOLE_JWT__SECRET")]
    jwt_secret: String,

    /// JWT issuer claim (must match console config).
    #[arg(long, default_value = "orthic-user")]
    jwt_issuer: String,

    /// Organization name.
    #[arg(long)]
    org_name: String,

    /// Organization slug (derived from org-name if omitted).
    #[arg(long)]
    org_slug: Option<String>,

    /// Admin email embedded in JWT token.
    #[arg(long)]
    admin_email: String,

    /// Workspace name.
    #[arg(long, default_value = "Default")]
    workspace_name: String,

    /// Initial credit in microcents (default: 100_000_000 = $1.00).
    #[arg(long, default_value = "100000000")]
    initial_credit: i64,

    /// JWT token expiry in days.
    #[arg(long, default_value = "30")]
    jwt_expiry_days: i64,
}

/// JWT claims matching orthic-console's middleware/auth.rs Claims struct.
#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: String,
    iss: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    aud: Option<String>,
    exp: i64,
    iat: i64,
    nbf: i64,
    jti: String,
    email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    org_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    workspace_id: Option<String>,
    #[serde(default)]
    roles: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sid: Option<String>,
    #[serde(default)]
    claims_version: i64,
}

pub async fn run(args: BootstrapArgs) -> Result<()> {
    // Validate JWT secret length
    if args.jwt_secret.len() < 32 {
        bail!("--jwt-secret must be at least 32 bytes");
    }

    let slug = args
        .org_slug
        .unwrap_or_else(|| slugify(&args.org_name));

    println!("Bootstrapping Orthic platform...\n");

    // Connect to database
    let pool = orthic_storage::create_pool(Some(&args.database_url))
        .await
        .context("failed to connect to database")?;

    let org_store = OrganizationStore::new(pool.clone());
    let ws_store = WorkspaceStore::new(pool.clone());
    let billing_store = BillingStore::new(pool.clone());
    let store = Store::new(pool.clone());

    const BOOTSTRAP_USER_ID: &str = "usr_bootstrap";
    let user_id = BOOTSTRAP_USER_ID;

    // 0. Ensure bootstrap user exists in users table (FK target for organizations)
    sqlx::query(
        "INSERT INTO users (id, email, email_verified, display_name, status)
         VALUES ($1, $2, true, 'Bootstrap Admin', 'active')
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(user_id)
    .bind(&args.admin_email)
    .execute(&pool)
    .await
    .context("failed to create bootstrap user")?;

    // 1. Create or reuse organization
    let org = match org_store.get_organization_by_slug(&slug).await {
        Ok(existing) => {
            println!("  Organization already exists: {} ({})", existing.name, existing.id);
            existing
        }
        Err(_) => {
            let changeset = OrganizationChangeset::new()
                .name(&args.org_name)
                .slug(&slug)
                .owner_user_id(user_id)
                .org_type("team");
            let created = org_store
                .create_organization(changeset)
                .await
                .context("failed to create organization")?;
            println!("  Created organization: {} ({})", created.name, created.id);
            created
        }
    };

    // 2. Create or reuse default workspace
    let ws_slug = slugify(&args.workspace_name);
    let workspace = match ws_store.get_workspace_by_slug(&org.id, &ws_slug).await {
        Ok(existing) => {
            println!("  Workspace already exists: {} ({})", existing.name, existing.id);
            existing
        }
        Err(_) => {
            let changeset = WorkspaceChangeset::new()
                .organization_id(&org.id)
                .name(&args.workspace_name)
                .slug(&ws_slug)
                .workspace_type("team")
                .environment("production")
                .is_default(true)
                .creator_id(user_id);
            let created = ws_store
                .create_workspace(changeset)
                .await
                .context("failed to create workspace")?;
            println!("  Created workspace: {} ({})", created.name, created.id);
            created
        }
    };

    // 3. Create credit account and top up
    let _account = billing_store
        .get_or_create_account(&workspace.id)
        .await
        .context("failed to create credit account")?;

    if args.initial_credit > 0 {
        billing_store
            .topup(
                &workspace.id,
                args.initial_credit,
                Some("bootstrap"),
                Some("Initial bootstrap credit"),
            )
            .await
            .context("failed to top up credit")?;
    }
    let credit_dollars = args.initial_credit as f64 / 1_000_000.0;
    println!("  Credit account: ${:.2} ({} microcents)", credit_dollars, args.initial_credit);

    // 4. Create API key
    let api_key_result = store
        .create_api_key(
            ApiKeyChangeset::new()
                .workspace_id(&workspace.id)
                .organization_id(&org.id)
                .name(Some("Bootstrap Key".to_string()))
                .creator_id(user_id),
        )
        .await
        .context("failed to create API key")?;
    println!("  Created API key: {}", api_key_result.key.key_prefix);

    // 5. Generate JWT token
    let now = Utc::now();
    let exp = now + Duration::days(args.jwt_expiry_days);
    let claims = Claims {
        sub: user_id.to_string(),
        iss: args.jwt_issuer.clone(),
        aud: Some("orthic".to_string()),
        exp: exp.timestamp(),
        iat: now.timestamp(),
        nbf: now.timestamp(),
        jti: uuid::Uuid::new_v4().to_string(),
        email: args.admin_email.clone(),
        org_id: Some(org.id.clone()),
        workspace_id: Some(workspace.id.clone()),
        roles: vec!["org_owner".to_string(), "ws_admin".to_string()],
        sid: None,
        claims_version: 1,
    };

    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(args.jwt_secret.as_bytes()),
    )
    .context("failed to generate JWT token")?;

    // Output
    println!("\n=== Orthic Bootstrap Complete ===\n");
    println!("Organization:  {} ({})", org.name, org.id);
    println!("Workspace:     {} ({})", workspace.name, workspace.id);
    println!("Credit:        ${:.2} ({} microcents)", credit_dollars, args.initial_credit);
    println!("\n--- Console Access ---");
    println!("JWT Token:     {} (expires: {})", token, exp.format("%Y-%m-%d"));
    println!("\n--- Gateway Access ---");
    println!("API Key:       {} (SAVE THIS - shown only once)", api_key_result.secret);
    println!("\n--- Quick Test ---");
    println!(
        "curl http://localhost:8080/v1/chat/completions \\\n  \
         -H \"Authorization: Bearer {}\" \\\n  \
         -H \"Content-Type: application/json\" \\\n  \
         -d '{{\"model\":\"your-route\",\"messages\":[{{\"role\":\"user\",\"content\":\"hello\"}}]}}'",
        api_key_result.secret
    );

    Ok(())
}

/// Convert a name to a URL-friendly slug.
fn slugify(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
