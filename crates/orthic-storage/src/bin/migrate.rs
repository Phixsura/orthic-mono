//! Database migration tool for orthic platform.
//!
//! This binary handles database schema management:
//! 1. Creates new tables from schema files
//! 2. Detects and adds new columns to existing tables
//! 3. Runs incremental migrations from migrations/ folder
//!
//! Schema organization:
//! - schema/shared/ - Common tables (org, teams, audit, workspaces)
//! - schema/gateway/ - Gateway tables (providers, endpoints, routes, etc.)
//! - schema/user/ - User service tables (users, auth, etc.)
//! - migrations/ - Incremental migrations (complex changes, indexes, etc.)

use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::Path;
use std::time::Duration;

/// Schema directories in execution order (respecting foreign key dependencies).
/// user/ must run before shared/ because organization_members references roles.
const SCHEMA_DIRS: &[&str] = &["user", "shared", "gateway"];

/// Parsed column definition
#[derive(Debug, Clone)]
struct ColumnDef {
    name: String,
    data_type: String,
    nullable: bool,
    default: Option<String>,
}

/// Parsed table definition
#[derive(Debug)]
struct TableDef {
    name: String,
    columns: Vec<ColumnDef>,
}

/// Remove SQL comments from a string, respecting string literals and dollar-quotes.
fn strip_comments(sql: &str) -> String {
    let mut result = String::with_capacity(sql.len());
    let chars: Vec<char> = sql.chars().collect();
    let len = chars.len();
    let mut i = 0;
    let mut in_single_quote = false;
    let mut in_dollar_quote = false;

    while i < len {
        // Track $$ dollar-quoting
        if !in_single_quote && i + 1 < len && chars[i] == '$' && chars[i + 1] == '$' {
            result.push('$');
            result.push('$');
            in_dollar_quote = !in_dollar_quote;
            i += 2;
            continue;
        }

        // Inside dollar-quoted block — pass through verbatim
        if in_dollar_quote {
            result.push(chars[i]);
            i += 1;
            continue;
        }

        // Track single-quoted strings (handle '' escapes)
        if chars[i] == '\'' && !in_dollar_quote {
            if in_single_quote {
                // Check for escaped quote ''
                if i + 1 < len && chars[i + 1] == '\'' {
                    result.push('\'');
                    result.push('\'');
                    i += 2;
                    continue;
                }
                in_single_quote = false;
            } else {
                in_single_quote = true;
            }
            result.push(chars[i]);
            i += 1;
            continue;
        }

        // Inside a string literal — pass through verbatim
        if in_single_quote {
            result.push(chars[i]);
            i += 1;
            continue;
        }

        // Check for single-line comment
        if i + 1 < len && chars[i] == '-' && chars[i + 1] == '-' {
            // Skip until end of line
            while i < len && chars[i] != '\n' {
                i += 1;
            }
            // Keep the newline
            if i < len {
                result.push('\n');
                i += 1;
            }
        }
        // Check for multi-line comment
        else if i + 1 < len && chars[i] == '/' && chars[i + 1] == '*' {
            i += 2;
            // Skip until */
            while i + 1 < len && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            // Skip the closing */
            if i + 1 < len {
                i += 2;
            }
            result.push(' '); // Replace comment with space
        } else {
            result.push(chars[i]);
            i += 1;
        }
    }

    result
}

/// Parse a CREATE TABLE statement to extract table name and columns
fn parse_create_table(sql: &str) -> Vec<TableDef> {
    // First strip all comments
    let clean_sql = strip_comments(sql);
    let mut tables = Vec::new();

    let sql_lower = clean_sql.to_lowercase();
    let mut pos = 0;

    while let Some(start) = sql_lower[pos..].find("create table") {
        let abs_start = pos + start;

        // Check for IF NOT EXISTS
        let after_create = &sql_lower[abs_start + 12..];
        let table_name_start = if after_create.trim_start().starts_with("if not exists") {
            abs_start + 12 + after_create.find("if not exists").unwrap_or(0) + 13
        } else {
            abs_start + 12
        };

        // Find table name
        let name_part = clean_sql[table_name_start..].trim_start();
        let name_end = name_part
            .find(|c: char| c == '(' || c.is_whitespace())
            .unwrap_or(name_part.len());
        let table_name = name_part[..name_end].trim().to_string();

        // Find the opening parenthesis
        if let Some(paren_start) = clean_sql[table_name_start..].find('(') {
            let columns_start = table_name_start + paren_start + 1;

            // Find matching closing parenthesis
            let mut depth = 1;
            let mut columns_end = columns_start;
            for (i, c) in clean_sql[columns_start..].chars().enumerate() {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            columns_end = columns_start + i;
                            break;
                        }
                    }
                    _ => {}
                }
            }

            let columns_str = &clean_sql[columns_start..columns_end];
            let columns = parse_columns(columns_str);

            if !table_name.is_empty() && !columns.is_empty() {
                tables.push(TableDef {
                    name: table_name,
                    columns,
                });
            }

            pos = columns_end;
        } else {
            pos = abs_start + 12;
        }
    }

    tables
}

/// Parse column definitions from CREATE TABLE body
fn parse_columns(columns_str: &str) -> Vec<ColumnDef> {
    let mut columns = Vec::new();

    // Split by comma, but be careful of commas inside parentheses
    let mut current = String::new();
    let mut depth = 0;

    for c in columns_str.chars() {
        match c {
            '(' => {
                depth += 1;
                current.push(c);
            }
            ')' => {
                depth -= 1;
                current.push(c);
            }
            ',' if depth == 0 => {
                if let Some(col) = parse_single_column(&current) {
                    columns.push(col);
                }
                current.clear();
            }
            _ => current.push(c),
        }
    }

    // Don't forget the last column
    if let Some(col) = parse_single_column(&current) {
        columns.push(col);
    }

    columns
}

/// Parse a single column definition
fn parse_single_column(col_str: &str) -> Option<ColumnDef> {
    let col_str = col_str.trim();
    if col_str.is_empty() {
        return None;
    }

    let col_lower = col_str.to_lowercase();

    // Skip constraints (PRIMARY KEY, FOREIGN KEY, UNIQUE, CHECK, CONSTRAINT)
    let skip_keywords = [
        "primary key",
        "foreign key",
        "unique(",
        "unique ",
        "check(",
        "check ",
        "constraint ",
    ];

    for keyword in &skip_keywords {
        if col_lower.starts_with(keyword) {
            return None;
        }
    }

    // Parse column name and type
    let parts: Vec<&str> = col_str.split_whitespace().collect();
    if parts.len() < 2 {
        return None;
    }

    // Column name - strip quotes
    let name = parts[0].trim_matches('"').trim_matches('\'').to_string();

    // Validate column name - must start with letter or underscore
    let first_char = name.chars().next()?;
    if !first_char.is_alphabetic() && first_char != '_' {
        return None;
    }

    // Skip if name looks like a constraint keyword
    let reserved = [
        "primary",
        "foreign",
        "unique",
        "check",
        "constraint",
        "index",
        "key",
    ];
    if reserved.contains(&name.to_lowercase().as_str()) {
        return None;
    }

    // Build data type - collect type tokens
    let mut data_type_parts = Vec::new();
    let mut i = 1;

    // Data type keywords that should stop parsing
    let stop_keywords = [
        "not",
        "null",
        "default",
        "primary",
        "references",
        "unique",
        "check",
        "constraint",
        "generated",
        "collate",
        "on",
        "cascade",
        "restrict",
        "set",
    ];

    while i < parts.len() {
        let part_lower = parts[i].to_lowercase();

        // Check if this is a stop keyword
        if stop_keywords.contains(&part_lower.as_str()) {
            break;
        }

        // Add to data type
        data_type_parts.push(parts[i].to_string());
        i += 1;
    }

    if data_type_parts.is_empty() {
        return None;
    }

    // Join and clean up data type
    let data_type = data_type_parts.join(" ");

    // Validate data type - should contain valid SQL type keywords
    let valid_types = [
        "varchar",
        "character",
        "text",
        "int",
        "integer",
        "bigint",
        "smallint",
        "serial",
        "boolean",
        "bool",
        "timestamp",
        "timestamptz",
        "date",
        "time",
        "numeric",
        "decimal",
        "real",
        "double",
        "float",
        "uuid",
        "jsonb",
        "json",
        "bytea",
        "array",
        "[]",
    ];

    let type_lower = data_type.to_lowercase();
    let has_valid_type = valid_types
        .iter()
        .any(|t| type_lower.contains(t) || type_lower.ends_with("[]"));

    if !has_valid_type {
        return None;
    }

    // Check for NOT NULL
    let nullable = !col_lower.contains("not null");

    // Extract default value
    let default = if let Some(default_pos) = col_lower.find(" default ") {
        let after_default = &col_str[default_pos + 9..];
        // Find end of default value (next keyword or end)
        let end_keywords = [
            " not ",
            " null",
            " primary",
            " references",
            " unique",
            " check",
            " constraint",
            " generated",
            ",",
        ];
        let mut end_pos = after_default.len();
        for keyword in &end_keywords {
            if let Some(pos) = after_default.to_lowercase().find(keyword) {
                if pos < end_pos {
                    end_pos = pos;
                }
            }
        }
        Some(after_default[..end_pos].trim().to_string())
    } else {
        None
    };

    Some(ColumnDef {
        name,
        data_type,
        nullable,
        default,
    })
}

/// Get existing columns for a table from the database
async fn get_table_columns(pool: &PgPool, table_name: &str) -> anyhow::Result<HashSet<String>> {
    let rows = sqlx::query(
        r#"
        SELECT column_name
        FROM information_schema.columns
        WHERE table_schema = 'public' AND table_name = $1
        "#,
    )
    .bind(table_name)
    .fetch_all(pool)
    .await?;

    let columns: HashSet<String> = rows
        .iter()
        .map(|r| r.get::<String, _>("column_name"))
        .collect();

    Ok(columns)
}

/// Check if a table exists in the database
async fn table_exists(pool: &PgPool, table_name: &str) -> anyhow::Result<bool> {
    let row = sqlx::query(
        r#"
        SELECT EXISTS (
            SELECT FROM information_schema.tables
            WHERE table_schema = 'public' AND table_name = $1
        ) as exists
        "#,
    )
    .bind(table_name)
    .fetch_one(pool)
    .await?;

    Ok(row.get::<bool, _>("exists"))
}

/// Generate ALTER TABLE statement to add a column
fn generate_add_column(table_name: &str, col: &ColumnDef) -> String {
    let mut sql = format!(
        r#"ALTER TABLE "{}" ADD COLUMN IF NOT EXISTS "{}" {}"#,
        table_name, col.name, col.data_type
    );

    // Handle default and nullability
    if let Some(ref default) = col.default {
        sql.push_str(&format!(" DEFAULT {}", default));
    }

    // For NOT NULL columns without default, we can't add them directly
    // So we only add NOT NULL if there's a default value
    if !col.nullable && col.default.is_some() {
        sql.push_str(" NOT NULL");
    }

    sql
}

/// Split SQL text into individual statements, respecting $$ dollar-quoted blocks.
/// PL/pgSQL functions contain `;` inside `$$...$$` that must not be split.
fn split_sql_statements(sql: &str) -> Vec<String> {
    let mut statements = Vec::new();
    let mut current = String::new();
    let mut in_dollar_quote = false;
    let chars: Vec<char> = sql.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        // Detect $$ delimiters
        if i + 1 < len && chars[i] == '$' && chars[i + 1] == '$' {
            current.push('$');
            current.push('$');
            in_dollar_quote = !in_dollar_quote;
            i += 2;
            continue;
        }

        if chars[i] == ';' && !in_dollar_quote {
            let trimmed = current.trim().to_string();
            if !trimmed.is_empty() {
                statements.push(trimmed);
            }
            current.clear();
        } else {
            current.push(chars[i]);
        }
        i += 1;
    }

    // Don't forget trailing statement without `;`
    let trimmed = current.trim().to_string();
    if !trimmed.is_empty() {
        statements.push(trimmed);
    }

    statements
}

/// Collect all SQL files from schema directories
fn collect_schema_files(schema_dir: &str) -> Vec<String> {
    let mut files = Vec::new();

    for dir in SCHEMA_DIRS {
        let dir_path = format!("{}/{}", schema_dir, dir);
        let path = Path::new(&dir_path);

        if !path.exists() || !path.is_dir() {
            println!("  [SKIP] {} (directory not found)", dir);
            continue;
        }

        let mut sql_files: Vec<String> = match fs::read_dir(path) {
            Ok(entries) => entries
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|ext| ext == "sql"))
                .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(String::from))
                .collect(),
            Err(e) => {
                println!("  [ERROR] Failed to read {}: {}", dir, e);
                continue;
            }
        };

        sql_files.sort();

        for file in sql_files {
            files.push(format!("{}/{}", dir, file));
        }
    }

    files
}

/// Collect migration files from migrations directory
fn collect_migration_files(base_dir: &str) -> Vec<String> {
    let migrations_dir = format!("{}/migrations", base_dir);
    let path = Path::new(&migrations_dir);

    if !path.exists() || !path.is_dir() {
        return Vec::new();
    }

    let mut files: Vec<String> = match fs::read_dir(path) {
        Ok(entries) => entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|ext| ext == "sql"))
            .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(String::from))
            .collect(),
        Err(_) => return Vec::new(),
    };

    files.sort();
    files
}

/// Ensure migrations tracking table exists
async fn ensure_migrations_table(pool: &PgPool) -> anyhow::Result<()> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS _orthic_migrations (
            id SERIAL PRIMARY KEY,
            filename VARCHAR(255) NOT NULL UNIQUE,
            applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Check if a migration has been applied
async fn is_migration_applied(pool: &PgPool, filename: &str) -> anyhow::Result<bool> {
    let row = sqlx::query("SELECT COUNT(*) as count FROM _orthic_migrations WHERE filename = $1")
        .bind(filename)
        .fetch_one(pool)
        .await?;
    let count: i64 = row.get("count");
    Ok(count > 0)
}

/// Record a migration as applied
async fn record_migration(pool: &PgPool, filename: &str) -> anyhow::Result<()> {
    sqlx::query("INSERT INTO _orthic_migrations (filename) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(filename)
        .execute(pool)
        .await?;
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    println!("=================================================");
    println!("  orthic-migrate: Database Schema Management");
    println!("=================================================\n");

    // Get database URL from environment
    let database_url = env::var("DATABASE_URL")
        .or_else(|_| env::var("USER_DATABASE__URL"))
        .expect("DATABASE_URL or USER_DATABASE__URL must be set");

    // Get base directory
    let base_dir = env::var("SCHEMA_DIR").unwrap_or_else(|_| {
        if Path::new("/app/schema").exists() {
            "/app".to_string()
        } else if Path::new("crates/orthic-storage/schema").exists() {
            "crates/orthic-storage".to_string()
        } else if Path::new("schema").exists() {
            ".".to_string()
        } else {
            "../orthic-storage".to_string()
        }
    });

    let schema_dir = format!("{}/schema", base_dir);
    println!("Base directory: {}", base_dir);
    println!("Schema directory: {}", schema_dir);
    println!("Connecting to database...\n");

    let pool = PgPoolOptions::new()
        .max_connections(2)
        .acquire_timeout(Duration::from_secs(30))
        .connect(&database_url)
        .await?;

    ensure_migrations_table(&pool).await?;

    // Phase 1: Process schema files with multi-pass statement execution.
    // Each SQL file is split into individual statements (by ';') and executed
    // one at a time. Multiple passes resolve cross-file FK dependencies:
    // e.g., organizations → roles → organization_members spans shared/ and user/.
    println!("=== Phase 1: Schema Synchronization ===\n");

    let schema_files = collect_schema_files(&schema_dir);
    println!("Found {} schema files\n", schema_files.len());

    // Collect all individual statements from all schema files
    let mut all_statements: Vec<(String, String)> = Vec::new(); // (file, statement)
    for schema_file in &schema_files {
        let file_path = format!("{}/{}", schema_dir, schema_file);
        let path = Path::new(&file_path);
        if !path.exists() {
            continue;
        }
        let sql = fs::read_to_string(path)?;
        let clean = strip_comments(&sql);
        for stmt in split_sql_statements(&clean) {
            let trimmed = stmt.trim();
            if !trimmed.is_empty() {
                all_statements.push((schema_file.clone(), trimmed.to_string()));
            }
        }
    }

    println!(
        "Parsed {} statements from schema files\n",
        all_statements.len()
    );

    let mut succeeded: HashSet<usize> = HashSet::new();
    let mut tables_created = 0;
    let mut columns_added = 0;
    let max_passes = 5;

    for pass in 1..=max_passes {
        let mut progress = 0;

        for (idx, (file, stmt)) in all_statements.iter().enumerate() {
            if succeeded.contains(&idx) {
                continue;
            }

            // Check if this is an ALTER TABLE for column additions
            let stmt_lower = stmt.to_lowercase();
            let is_alter_add =
                stmt_lower.contains("alter table") && stmt_lower.contains("add column");

            match sqlx::raw_sql(stmt).execute(&pool).await {
                Ok(_) => {
                    succeeded.insert(idx);
                    progress += 1;

                    // Categorize what succeeded
                    if stmt_lower.starts_with("create table") {
                        let tname = stmt_lower
                            .replace("create table if not exists", "")
                            .replace("create table", "");
                        let tname = tname.trim().split_whitespace().next().unwrap_or("?");
                        println!("  [pass {}] [CREATE] {} ({})", pass, tname, file);
                        tables_created += 1;
                    } else if is_alter_add {
                        columns_added += 1;
                    }
                    // Silently succeed for indexes, comments, inserts, functions
                }
                Err(e) => {
                    let err_str = e.to_string();
                    if err_str.contains("already exists")
                        || err_str.contains("duplicate")
                        || err_str.contains("multiple primary keys")
                    {
                        succeeded.insert(idx);
                        // Don't count as progress — already done
                    }
                    // Otherwise: leave for next pass (dependency not yet created)
                }
            }
        }

        let remaining = all_statements.len() - succeeded.len();
        println!(
            "  Pass {}: {} succeeded, {} remaining",
            pass, progress, remaining
        );

        if remaining == 0 || progress == 0 {
            break;
        }
    }

    // Report any statements that still failed after all passes
    let mut errors = 0;
    for (idx, (file, stmt)) in all_statements.iter().enumerate() {
        if succeeded.contains(&idx) {
            continue;
        }
        let preview: String = stmt.chars().take(80).collect();
        // Try one last time to get the actual error
        if let Err(e) = sqlx::raw_sql(stmt).execute(&pool).await {
            let err_str = e.to_string();
            if !err_str.contains("already exists") && !err_str.contains("duplicate") {
                println!("  [FAIL] {} — {}...", file, preview);
                println!("         {}", e);
                errors += 1;
            }
        }
    }

    println!(
        "\nPhase 1 Summary: {} tables created, {} columns added, {} errors\n",
        tables_created, columns_added, errors
    );

    // Phase 2: Run incremental migrations
    println!("=== Phase 2: Incremental Migrations ===\n");

    let migration_files = collect_migration_files(&base_dir);

    if migration_files.is_empty() {
        println!("No incremental migrations found\n");
    } else {
        println!("Found {} migration files\n", migration_files.len());

        let mut migrations_run = 0;

        for migration_file in &migration_files {
            if is_migration_applied(&pool, migration_file).await? {
                println!("[SKIP] {} (already applied)", migration_file);
                continue;
            }

            let file_path = format!("{}/migrations/{}", base_dir, migration_file);
            let path = Path::new(&file_path);

            if !path.exists() {
                continue;
            }

            print!("[EXEC] {}...", migration_file);

            let sql = fs::read_to_string(path)?;

            match sqlx::raw_sql(&sql).execute(&pool).await {
                Ok(_) => {
                    record_migration(&pool, migration_file).await?;
                    println!(" OK");
                    migrations_run += 1;
                }
                Err(e) => {
                    let err_str = e.to_string();
                    if err_str.contains("already exists") || err_str.contains("duplicate") {
                        record_migration(&pool, migration_file).await?;
                        println!(" SKIP (already applied)");
                    } else {
                        println!(" ERROR");
                        return Err(anyhow::anyhow!(
                            "Migration failed {}: {}",
                            migration_file,
                            e
                        ));
                    }
                }
            }
        }

        println!("\nPhase 2 Summary: {} migrations run\n", migrations_run);
    }

    if errors > 0 {
        println!("=================================================");
        println!("  Schema synchronization completed with {} errors", errors);
        println!("=================================================");
    } else {
        println!("=================================================");
        println!("  Schema synchronization completed successfully!");
        println!("=================================================");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_comments() {
        let sql = r#"
            -- This is a comment
            CREATE TABLE users (
                id VARCHAR(32), -- inline comment
                name TEXT /* block comment */
            );
        "#;

        let cleaned = strip_comments(sql);
        assert!(!cleaned.contains("This is a comment"));
        assert!(!cleaned.contains("inline comment"));
        assert!(!cleaned.contains("block comment"));
        assert!(cleaned.contains("CREATE TABLE"));
        assert!(cleaned.contains("id VARCHAR(32)"));
    }

    #[test]
    fn test_parse_create_table() {
        let sql = r#"
            -- User table
            CREATE TABLE IF NOT EXISTS users (
                id VARCHAR(32) PRIMARY KEY,
                email VARCHAR(255) NOT NULL UNIQUE,
                display_name VARCHAR(255),  -- User's name
                created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
            );
        "#;

        let tables = parse_create_table(sql);
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].name, "users");
        assert!(tables[0].columns.iter().any(|c| c.name == "id"));
        assert!(tables[0].columns.iter().any(|c| c.name == "email"));
        assert!(tables[0].columns.iter().any(|c| c.name == "display_name"));
        assert!(tables[0].columns.iter().any(|c| c.name == "created_at"));
    }

    #[test]
    fn test_parse_columns() {
        let columns_str = r#"
            id VARCHAR(32) PRIMARY KEY,
            name VARCHAR(255) NOT NULL,
            description TEXT,
            count INTEGER DEFAULT 0,
            CONSTRAINT fk_user FOREIGN KEY (user_id) REFERENCES users(id)
        "#;

        let columns = parse_columns(columns_str);
        // Should parse id, name, description, count (skip constraint)
        assert_eq!(columns.len(), 4);
        assert!(columns.iter().any(|c| c.name == "id"));
        assert!(columns.iter().any(|c| c.name == "name"));
        assert!(columns.iter().any(|c| c.name == "description"));
        assert!(columns.iter().any(|c| c.name == "count"));
    }

    #[test]
    fn test_parse_column_with_array_type() {
        let col_str = "allowed_route_ids TEXT[]";
        let col = parse_single_column(col_str);
        assert!(col.is_some());
        let col = col.unwrap();
        assert_eq!(col.name, "allowed_route_ids");
        assert!(col.data_type.contains("TEXT[]"));
    }

    #[test]
    fn test_parse_column_with_comment_in_type() {
        // This should NOT be parsed as a valid column
        let col_str = "-- Fallback information fallback_used BOOLEAN";
        let col = parse_single_column(col_str);
        // After stripping comments, this becomes empty or invalid
        assert!(
            col.is_none()
                || !col
                    .as_ref()
                    .map(|c| c.name.starts_with("-"))
                    .unwrap_or(true)
        );
    }

    #[test]
    fn test_generate_add_column() {
        let col = ColumnDef {
            name: "creator_id".to_string(),
            data_type: "VARCHAR(64)".to_string(),
            nullable: true,
            default: None,
        };

        let sql = generate_add_column("api_keys", &col);
        assert!(sql.contains("ALTER TABLE"));
        assert!(sql.contains("api_keys"));
        assert!(sql.contains("creator_id"));
        assert!(sql.contains("VARCHAR(64)"));
    }
}
