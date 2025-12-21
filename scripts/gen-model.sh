#!/bin/bash
#
# Generate models.rs from database schema or SQL file.
#
# Usage:
#   ./scripts/gen-model.sh [OPTIONS]
#
# Options:
#   --sql FILE       Read schema from SQL file(s), can be glob pattern
#   --db URL         Read schema from database (default: postgres://localhost:5432/airlock)
#   --output FILE    Output file (default: crates/orthic-storage/src/models.rs)
#   --help           Show this help
#
# Examples:
#   ./scripts/gen-model.sh --sql migrations/*.sql --output src/models.rs
#   ./scripts/gen-model.sh --db postgres://localhost/mydb
#   ./scripts/gen-model.sh  # uses database, default output

set -e

# Defaults
SQL_FILES=""
DB_URL=""
OUTPUT_FILE="crates/orthic-storage/src/models.rs"

# Parse arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        --sql)
            SQL_FILES="$2"
            shift 2
            ;;
        --db)
            DB_URL="$2"
            shift 2
            ;;
        --output)
            OUTPUT_FILE="$2"
            shift 2
            ;;
        --help|-h)
            sed -n '2,17p' "$0" | sed 's/^# //' | sed 's/^#//'
            exit 0
            ;;
        *)
            echo "Unknown option: $1"
            exit 1
            ;;
    esac
done

# Temp files
SCHEMA_TMP=$(mktemp)
BUILDER_TMP=$(mktemp)
trap "rm -f $SCHEMA_TMP $BUILDER_TMP" EXIT

# Convert snake_case to PascalCase
to_pascal() {
    echo "$1" | perl -pe 's/(^|_)(\w)/\U$2/g'
}

# Table name to struct name mapping
get_struct_name() {
    local table="$1"
    case "$table" in
        model_providers|providers) echo "Provider" ;;
        endpoints) echo "Endpoint" ;;
        api_keys) echo "ApiKey" ;;
        usage_records) echo "UsageRecord" ;;
        audit_logs) echo "AuditLog" ;;
        organizations) echo "Organization" ;;
        organization_members) echo "OrganizationMember" ;;
        teams) echo "Team" ;;
        team_members) echo "TeamMember" ;;
        webhooks) echo "Webhook" ;;
        webhook_deliveries) echo "WebhookDelivery" ;;
        byok_monthly_usage) echo "ByokMonthlyUsage" ;;
        credit_accounts) echo "CreditAccount" ;;
        credit_transactions) echo "CreditTransaction" ;;
        pricing_rules) echo "PricingRule" ;;
        *)
            # Default: remove trailing 's' and convert to PascalCase
            local singular="${table%s}"
            to_pascal "$singular"
            ;;
    esac
}

# Map SQL type to Rust type
sql_to_rust() {
    local sql_type="$1"
    local nullable="$2"
    local rust_type=""

    # Normalize type (lowercase, remove size specs)
    sql_type=$(echo "$sql_type" | tr '[:upper:]' '[:lower:]' | sed 's/([^)]*)//g' | xargs)

    case "$sql_type" in
        text|varchar|character\ varying|char|character|name|uuid)
            rust_type="String"
            ;;
        integer|int|int4|smallint|int2|serial)
            rust_type="i32"
            ;;
        bigint|int8|bigserial)
            rust_type="i64"
            ;;
        boolean|bool)
            rust_type="bool"
            ;;
        real|float4)
            rust_type="f32"
            ;;
        double\ precision|float8|float)
            rust_type="f64"
            ;;
        timestamp\ with\ time\ zone|timestamptz|timestamp)
            rust_type="DateTime<Utc>"
            ;;
        date)
            rust_type="chrono::NaiveDate"
            ;;
        jsonb|json)
            rust_type="serde_json::Value"
            ;;
        text\[\]|varchar\[\])
            rust_type="Vec<String>"
            ;;
        integer\[\]|int\[\])
            rust_type="Vec<i32>"
            ;;
        bigint\[\])
            rust_type="Vec<i64>"
            ;;
        *)
            rust_type="String"  # fallback
            ;;
    esac

    if [ "$nullable" = "true" ]; then
        echo "Option<$rust_type>"
    else
        echo "$rust_type"
    fi
}

# Parse CREATE TABLE from SQL files
parse_sql_files() {
    local files="$1"

    # Use perl for more robust parsing
    cat $files 2>/dev/null | perl -0777 -ne '
        # Remove SQL comments
        s/--[^\n]*//g;
        s!/\*.*?\*/!!gs;

        # Find all CREATE TABLE statements
        while (/CREATE\s+TABLE\s+(?:IF\s+NOT\s+EXISTS\s+)?(\w+)\s*\(([^;]+)\)/gi) {
            my $table = $1;
            my $body = $2;

            # Split by comma, but not commas inside parentheses
            my @parts;
            my $depth = 0;
            my $current = "";
            for my $char (split //, $body) {
                if ($char eq "(") { $depth++; }
                elsif ($char eq ")") { $depth--; }
                elsif ($char eq "," && $depth == 0) {
                    push @parts, $current;
                    $current = "";
                    next;
                }
                $current .= $char;
            }
            push @parts, $current if $current;

            for my $col (@parts) {
                $col =~ s/^\s+|\s+$//g;  # trim

                # Skip constraints
                next if $col =~ /^(PRIMARY|FOREIGN|UNIQUE|CHECK|CONSTRAINT)/i;

                # Parse: column_name TYPE ...
                if ($col =~ /^(\w+)\s+(\w+(?:\([^)]+\))?(?:\[\])?)/i) {
                    my $name = $1;
                    my $type = $2;

                    # Check NOT NULL (PRIMARY KEY implies NOT NULL)
                    my $nullable = ($col =~ /NOT\s+NULL/i || $col =~ /PRIMARY\s+KEY/i) ? "false" : "true";

                    # Skip if type looks like a constraint keyword
                    next if $type =~ /^(PRIMARY|REFERENCES|UNIQUE|CHECK)/i;

                    print "$table\t$name\t$type\t$nullable\n";
                }
            }
        }
    '
}

# Parse schema from database
parse_database() {
    local db_url="$1"

    PSQL=$(which psql 2>/dev/null || echo "/opt/homebrew/opt/postgresql@16/bin/psql")

    if [ ! -x "$PSQL" ]; then
        echo "Error: psql not found" >&2
        exit 1
    fi

    "$PSQL" "$db_url" -t -A -F $'\t' -c "
        SELECT
            t.table_name,
            c.column_name,
            c.data_type,
            CASE WHEN c.is_nullable = 'YES' THEN 'true' ELSE 'false' END
        FROM information_schema.tables t
        JOIN information_schema.columns c
            ON t.table_name = c.table_name
            AND t.table_schema = c.table_schema
        WHERE t.table_schema = 'public'
            AND t.table_type = 'BASE TABLE'
            AND t.table_name NOT LIKE '_sqlx%'
        ORDER BY t.table_name, c.ordinal_position;
    " 2>/dev/null
}

# Get schema
if [ -n "$SQL_FILES" ]; then
    echo "Parsing SQL files: $SQL_FILES"
    parse_sql_files "$SQL_FILES" > "$SCHEMA_TMP"
else
    DB_URL="${DB_URL:-postgres://localhost:5432/airlock}"
    echo "Reading from database: $DB_URL"
    parse_database "$DB_URL" > "$SCHEMA_TMP"
fi

if [ ! -s "$SCHEMA_TMP" ]; then
    echo "Error: No schema found"
    exit 1
fi

echo "Output: $OUTPUT_FILE"

# System fields to skip in changeset
SYSTEM_FIELDS="id created_at updated_at"

is_system_field() {
    local field="$1"
    for sf in $SYSTEM_FIELDS; do
        [ "$field" = "$sf" ] && return 0
    done
    return 1
}

# Rust reserved words
RESERVED="type self super crate mod pub use fn struct enum trait impl let mut const static ref match if else loop while for in break continue return as where move async await dyn"

escape_reserved() {
    local name="$1"
    for rw in $RESERVED; do
        [ "$name" = "$rw" ] && echo "r#${name}" && return
    done
    echo "$name"
}

# Write header
cat > "$OUTPUT_FILE" << 'HEADER'
//! Database models - Auto-generated from schema.
//!
//! Regenerate: ./scripts/gen-model.sh --sql migrations/*.sql --output src/models.rs
//!
//! Pattern: Entity + Changeset
//! - Entity: Complete database row (FromRow, for queries)
//! - Changeset: Mutation parameters (all Option, for insert/update)

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

HEADER

# Track current table
CURRENT_TABLE=""
declare -a ENTITY_FIELDS
declare -a CHANGESET_FIELDS

flush_table() {
    [ -z "$CURRENT_TABLE" ] && return

    local pascal_name=$(to_pascal "$CURRENT_TABLE")
    local struct_name=$(get_struct_name "$CURRENT_TABLE")

    # Write entity
    cat >> "$OUTPUT_FILE" << EOF
// ============================================================================
// ${struct_name}
// ============================================================================

/// ${struct_name} entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ${struct_name} {
EOF

    for field in "${ENTITY_FIELDS[@]}"; do
        echo "    $field" >> "$OUTPUT_FILE"
    done
    echo "}" >> "$OUTPUT_FILE"
    echo "" >> "$OUTPUT_FILE"

    # Write changeset
    cat >> "$OUTPUT_FILE" << EOF
/// ${struct_name} changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ${struct_name}Changeset {
EOF

    for field in "${CHANGESET_FIELDS[@]}"; do
        echo "    $field" >> "$OUTPUT_FILE"
    done
    echo "}" >> "$OUTPUT_FILE"
    echo "" >> "$OUTPUT_FILE"

    # Write impl
    cat >> "$OUTPUT_FILE" << EOF
impl ${struct_name}Changeset {
    pub fn new() -> Self {
        Self::default()
    }

EOF

    cat "$BUILDER_TMP" >> "$OUTPUT_FILE"
    echo "}" >> "$OUTPUT_FILE"
    echo "" >> "$OUTPUT_FILE"

    > "$BUILDER_TMP"
}

# Process schema
while IFS=$'\t' read -r table_name column_name data_type nullable; do
    [ -z "$table_name" ] && continue

    # New table?
    if [ "$table_name" != "$CURRENT_TABLE" ]; then
        flush_table
        CURRENT_TABLE="$table_name"
        ENTITY_FIELDS=()
        CHANGESET_FIELDS=()
        > "$BUILDER_TMP"
    fi

    rust_type=$(sql_to_rust "$data_type" "$nullable")
    field_name=$(escape_reserved "$column_name")

    # Entity field
    ENTITY_FIELDS+=("pub ${field_name}: ${rust_type},")

    # Changeset field (skip system fields)
    if ! is_system_field "$column_name"; then
        if [[ "$rust_type" == Option* ]]; then
            CHANGESET_FIELDS+=("pub ${field_name}: Option<${rust_type}>,")
            inner="${rust_type#Option<}"
            inner="${inner%>}"
            cat >> "$BUILDER_TMP" << EOF
    pub fn ${field_name}(mut self, v: Option<${inner}>) -> Self {
        self.${field_name} = Some(v);
        self
    }

EOF
        elif [[ "$rust_type" == "String" ]]; then
            CHANGESET_FIELDS+=("pub ${field_name}: Option<String>,")
            cat >> "$BUILDER_TMP" << EOF
    pub fn ${field_name}(mut self, v: impl Into<String>) -> Self {
        self.${field_name} = Some(v.into());
        self
    }

EOF
        else
            CHANGESET_FIELDS+=("pub ${field_name}: Option<${rust_type}>,")
            cat >> "$BUILDER_TMP" << EOF
    pub fn ${field_name}(mut self, v: ${rust_type}) -> Self {
        self.${field_name} = Some(v);
        self
    }

EOF
        fi
    fi

done < "$SCHEMA_TMP"

flush_table

# Add special structs
cat >> "$OUTPUT_FILE" << 'FOOTER'
// ============================================================================
// Special Types
// ============================================================================

/// API Key with secret (returned only on creation).
#[derive(Debug, Clone, Serialize)]
pub struct ApiKeyWithSecret {
    #[serde(flatten)]
    pub key: ApiKey,
    pub secret: String,
}
FOOTER

echo ""
echo "Generated $(grep -c "^pub struct" "$OUTPUT_FILE" 2>/dev/null || echo 0) structs"
echo "Done!"
