#!/opt/homebrew/bin/bash
#
# Generate models from database schema or SQL file.
#
# Usage:
#   ./scripts/gen-model.sh [OPTIONS]
#
# Options:
#   --sql FILE       Read schema from SQL file(s), can be glob pattern
#   --schema DIR     Read schema from modular SQL files (schema/{module}/*.sql)
#   --db URL         Read schema from database (default: postgres://localhost:5432/airlock)
#   --output FILE    Output file (default: crates/orthic-storage/src/models.rs)
#   --modular DIR    Output to separate files in DIR (one per table)
#   --help           Show this help
#
# Examples:
#   ./scripts/gen-model.sh --sql migrations/*.sql --output src/models.rs
#   ./scripts/gen-model.sh --db postgres://localhost/mydb
#   ./scripts/gen-model.sh --modular crates/orthic-storage/src/models
#   ./scripts/gen-model.sh --schema crates/orthic-storage/schema --modular crates/orthic-storage/src/models
#   ./scripts/gen-model.sh  # uses database, default output

set -e

# Defaults
SQL_FILES=""
SCHEMA_DIR=""
DB_URL=""
OUTPUT_FILE="crates/orthic-storage/src/models.rs"
MODULAR_DIR=""

# Parse arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        --sql)
            SQL_FILES="$2"
            shift 2
            ;;
        --schema)
            SCHEMA_DIR="$2"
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
        --modular)
            MODULAR_DIR="$2"
            shift 2
            ;;
        --help|-h)
            sed -n '2,22p' "$0" | sed 's/^# //' | sed 's/^#//'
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
        user_identities) echo "UserIdentitie" ;;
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

# Parse CREATE TABLE from SQL files - returns: module\ttable\tcolumn\ttype\tnullable
parse_sql_files_with_module() {
    local dir="$1"

    # Process each subdirectory (module)
    for module_dir in "$dir"/*/; do
        [ -d "$module_dir" ] || continue
        local module=$(basename "$module_dir")

        # Process each SQL file in the module
        for sql_file in "$module_dir"/*.sql; do
            [ -f "$sql_file" ] || continue
            local sql_name=$(basename "$sql_file" .sql)

            cat "$sql_file" 2>/dev/null | perl -0777 -ne '
                my $module = "'"$module"'";
                my $sql_name = "'"$sql_name"'";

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

                            print "$module\t$sql_name\t$table\t$name\t$type\t$nullable\n";
                        }
                    }
                }
            '
        done
    done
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

# ============================================================
# Modular Schema Mode (--schema)
# ============================================================
if [ -n "$SCHEMA_DIR" ]; then
    if [ -z "$MODULAR_DIR" ]; then
        echo "Error: --schema requires --modular"
        exit 1
    fi

    echo "Reading schema from: $SCHEMA_DIR"
    echo "Output: $MODULAR_DIR/ (modular mode)"

    # Parse schema with module info
    parse_sql_files_with_module "$SCHEMA_DIR" > "$SCHEMA_TMP"

    if [ ! -s "$SCHEMA_TMP" ]; then
        echo "Error: No schema found"
        exit 1
    fi

    # Track modules and tables for mod.rs generation
    declare -A MODULE_TABLES  # module -> table list
    declare -a ALL_MODULES

    # Create module directories and clean up
    for module_dir in "$SCHEMA_DIR"/*/; do
        [ -d "$module_dir" ] || continue
        module=$(basename "$module_dir")
        ALL_MODULES+=("$module")
        mkdir -p "$MODULAR_DIR/$module"

        # Clear existing generated files in module (preserve _*.rs)
        for f in "$MODULAR_DIR/$module"/*.rs; do
            [ -f "$f" ] || continue
            case "$(basename "$f")" in
                _*|mod.rs) ;; # preserve _*.rs and mod.rs
                *) rm -f "$f" ;;
            esac
        done
    done

    # Track current state
    CURRENT_MODULE=""
    CURRENT_SQL=""
    CURRENT_TABLE=""
    declare -a ENTITY_FIELDS
    declare -a CHANGESET_FIELDS

    flush_table_modular() {
        [ -z "$CURRENT_TABLE" ] && return

        local struct_name=$(get_struct_name "$CURRENT_TABLE")
        local out_file="$MODULAR_DIR/$CURRENT_MODULE/${CURRENT_TABLE}.rs"

        # Track table for this module
        MODULE_TABLES[$CURRENT_MODULE]+=" $CURRENT_TABLE"

        # Write file header
        cat > "$out_file" << EOF
//! ${struct_name} entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

EOF

        # Write entity
        cat >> "$out_file" << EOF
/// ${struct_name} entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ${struct_name} {
EOF

        for field in "${ENTITY_FIELDS[@]}"; do
            echo "    $field" >> "$out_file"
        done
        echo "}" >> "$out_file"
        echo "" >> "$out_file"

        # Write changeset
        cat >> "$out_file" << EOF
/// ${struct_name} changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ${struct_name}Changeset {
EOF

        for field in "${CHANGESET_FIELDS[@]}"; do
            echo "    $field" >> "$out_file"
        done
        echo "}" >> "$out_file"
        echo "" >> "$out_file"

        # Write impl
        cat >> "$out_file" << EOF
impl ${struct_name}Changeset {
    pub fn new() -> Self {
        Self::default()
    }

EOF

        cat "$BUILDER_TMP" >> "$out_file"
        echo "}" >> "$out_file"
        echo "" >> "$out_file"

        > "$BUILDER_TMP"
    }

    # Process schema with module info
    while IFS=$'\t' read -r module sql_name table_name column_name data_type nullable; do
        [ -z "$table_name" ] && continue

        # New table?
        if [ "$table_name" != "$CURRENT_TABLE" ] || [ "$module" != "$CURRENT_MODULE" ]; then
            flush_table_modular
            CURRENT_MODULE="$module"
            CURRENT_SQL="$sql_name"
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

    flush_table_modular

    # Generate module-level mod.rs files
    for module in "${ALL_MODULES[@]}"; do
        mod_file="$MODULAR_DIR/$module/mod.rs"
        cat > "$mod_file" << EOF
//! ${module} module - Auto-generated from schema/${module}/*.sql

EOF

        # Get unique sorted tables for this module
        tables=$(echo "${MODULE_TABLES[$module]}" | tr ' ' '\n' | sort -u | grep -v '^$')

        for table in $tables; do
            echo "pub mod ${table};" >> "$mod_file"
        done

        echo "" >> "$mod_file"
        echo "// Re-exports" >> "$mod_file"
        for table in $tables; do
            echo "pub use ${table}::*;" >> "$mod_file"
        done

        # Include manual modules (_*.rs)
        has_manual=false
        for f in "$MODULAR_DIR/$module"/_*.rs; do
            [ -f "$f" ] || continue
            has_manual=true
            manual_mod=$(basename "$f" .rs)
            echo "" >> "$mod_file"
            echo "#[path = \"${manual_mod}.rs\"]" >> "$mod_file"
            echo "pub mod ${manual_mod#_};" >> "$mod_file"
            echo "pub use ${manual_mod#_}::*;" >> "$mod_file"
        done
    done

    # Generate top-level mod.rs
    mod_file="$MODULAR_DIR/mod.rs"
    cat > "$mod_file" << 'HEADER'
//! Database models - Auto-generated from schema.
//!
//! Regenerate: ./scripts/gen-model.sh --schema crates/orthic-storage/schema --modular crates/orthic-storage/src/models
//!
//! Pattern: Entity + Changeset
//! - Entity: Complete database row (FromRow, for queries)
//! - Changeset: Mutation parameters (all Option, for insert/update)

HEADER

    # Sort and write module declarations
    IFS=$'\n' sorted_modules=($(printf '%s\n' "${ALL_MODULES[@]}" | sort -u)); unset IFS

    for mod in "${sorted_modules[@]}"; do
        echo "pub mod ${mod};" >> "$mod_file"
    done

    echo "" >> "$mod_file"
    echo "// Re-exports from all modules" >> "$mod_file"
    for mod in "${sorted_modules[@]}"; do
        echo "pub use ${mod}::*;" >> "$mod_file"
    done

    # Include manual modules in root (_*.rs)
    for f in "$MODULAR_DIR"/_*.rs; do
        [ -f "$f" ] || continue
        manual_mod=$(basename "$f" .rs)
        echo "" >> "$mod_file"
        echo "#[path = \"${manual_mod}.rs\"]" >> "$mod_file"
        echo "pub mod ${manual_mod#_};" >> "$mod_file"
        echo "pub use ${manual_mod#_}::*;" >> "$mod_file"
    done

    # Count tables
    total_tables=0
    for module in "${ALL_MODULES[@]}"; do
        count=$(echo "${MODULE_TABLES[$module]}" | tr ' ' '\n' | grep -v '^$' | wc -l)
        total_tables=$((total_tables + count))
    done

    echo ""
    echo "Generated ${#sorted_modules[@]} modules with $total_tables tables in $MODULAR_DIR/"
    echo "Done!"
    exit 0
fi

# ============================================================
# Legacy Mode (flat --modular or single file)
# ============================================================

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

# Modular mode setup
if [ -n "$MODULAR_DIR" ]; then
    echo "Output: $MODULAR_DIR/ (modular mode)"
    mkdir -p "$MODULAR_DIR"
    # Clear existing generated files (preserve files starting with _ which are manual)
    for f in "$MODULAR_DIR"/*.rs; do
        [ -f "$f" ] || continue
        case "$(basename "$f")" in
            _*|mod.rs) ;; # preserve _*.rs and mod.rs
            *) rm -f "$f" ;;
        esac
    done
    declare -a MODULES
else
    echo "Output: $OUTPUT_FILE"
fi

# Write header (only for single file mode)
if [ -z "$MODULAR_DIR" ]; then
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
fi

# Track current table
CURRENT_TABLE=""
declare -a ENTITY_FIELDS
declare -a CHANGESET_FIELDS

flush_table() {
    [ -z "$CURRENT_TABLE" ] && return

    local pascal_name=$(to_pascal "$CURRENT_TABLE")
    local struct_name=$(get_struct_name "$CURRENT_TABLE")

    # Determine output file
    local out_file
    if [ -n "$MODULAR_DIR" ]; then
        out_file="$MODULAR_DIR/${CURRENT_TABLE}.rs"
        MODULES+=("$CURRENT_TABLE")

        # Write file header
        cat > "$out_file" << EOF
//! ${struct_name} entity and changeset.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

EOF
    else
        out_file="$OUTPUT_FILE"
        cat >> "$out_file" << EOF
// ============================================================================
// ${struct_name}
// ============================================================================

EOF
    fi

    # Write entity
    cat >> "$out_file" << EOF
/// ${struct_name} entity.
#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
pub struct ${struct_name} {
EOF

    for field in "${ENTITY_FIELDS[@]}"; do
        echo "    $field" >> "$out_file"
    done
    echo "}" >> "$out_file"
    echo "" >> "$out_file"

    # Write changeset
    cat >> "$out_file" << EOF
/// ${struct_name} changeset for create/update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ${struct_name}Changeset {
EOF

    for field in "${CHANGESET_FIELDS[@]}"; do
        echo "    $field" >> "$out_file"
    done
    echo "}" >> "$out_file"
    echo "" >> "$out_file"

    # Write impl
    cat >> "$out_file" << EOF
impl ${struct_name}Changeset {
    pub fn new() -> Self {
        Self::default()
    }

EOF

    cat "$BUILDER_TMP" >> "$out_file"
    echo "}" >> "$out_file"
    echo "" >> "$out_file"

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

# Finalize output
if [ -n "$MODULAR_DIR" ]; then
    # Generate mod.rs
    mod_file="$MODULAR_DIR/mod.rs"
    cat > "$mod_file" << 'HEADER'
//! Database models - Auto-generated from schema.
//!
//! Regenerate: ./scripts/gen-model.sh --modular crates/orthic-storage/src/models
//!
//! Pattern: Entity + Changeset
//! - Entity: Complete database row (FromRow, for queries)
//! - Changeset: Mutation parameters (all Option, for insert/update)

HEADER

    # Sort modules and write
    IFS=$'\n' sorted=($(sort -u <<< "${MODULES[*]}")); unset IFS

    for mod in "${sorted[@]}"; do
        echo "pub mod ${mod};" >> "$mod_file"
    done

    echo "" >> "$mod_file"
    echo "// Re-exports" >> "$mod_file"
    for mod in "${sorted[@]}"; do
        echo "pub use ${mod}::*;" >> "$mod_file"
    done

    # Include manual modules (_*.rs)
    for f in "$MODULAR_DIR"/_*.rs; do
        [ -f "$f" ] || continue
        manual_mod=$(basename "$f" .rs)
        echo "" >> "$mod_file"
        echo "#[path = \"${manual_mod}.rs\"]" >> "$mod_file"
        echo "pub mod ${manual_mod#_};" >> "$mod_file"
        echo "pub use ${manual_mod#_}::*;" >> "$mod_file"
    done

    echo ""
    echo "Generated ${#sorted[@]} modules in $MODULAR_DIR/"
else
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
fi

echo "Done!"
